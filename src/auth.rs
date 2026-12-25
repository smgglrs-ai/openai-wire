//! The bearer-token auth middleware.
//!
//! Extracted from tempura's `server/src/auth.rs` (the semantic
//! authority for the wire layer) with navra-model-server's
//! constant-time comparison folded in — that hardening (CWE-208) is
//! the one deliberate divergence from tempura's byte-wise `==`
//! comparison, changes no wire byte, and keeps navra's security
//! posture when it adopts this middleware.
//!
//! Semantics (tempura's, unchanged):
//! - `api_key: None` disables auth entirely — every request passes.
//! - Paths in `open_paths` (health/readiness/metrics probes) skip
//!   auth.
//! - Paths starting with any `open_prefixes` entry skip auth
//!   (tempura's `/tempura/v1/pd/` internal coordinator channel).
//! - Otherwise the key arrives as `Authorization: Bearer <key>`
//!   (trimmed) or `x-api-key: <key>`.
//! - A wrong or missing key yields `401` with the OpenAI-style error
//!   body:
//!   `{"error": {"message": "Invalid API key", "type":
//!   "invalid_request_error", "code": "invalid_api_key"}}`.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;
use axum::Json;

/// tempura's open-path set (health / readiness / metrics probes).
pub const DEFAULT_OPEN_PATHS: &[&str] = &["/health", "/health/inference", "/ready", "/metrics"];

/// Constant-time byte comparison (CWE-208): no early exit on the
/// first differing byte.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Middleware state: the expected API key (None disables auth), the
/// paths and path prefixes that skip auth.
#[derive(Debug, Clone, Default)]
pub struct AuthConfig {
    pub api_key: Option<String>,
    pub open_paths: Vec<String>,
    pub open_prefixes: Vec<String>,
}

impl AuthConfig {
    /// tempura's default posture: the standard open-path set, no
    /// open prefixes, auth enforced by the given key.
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: Some(api_key.into()),
            open_paths: DEFAULT_OPEN_PATHS.iter().map(|s| s.to_string()).collect(),
            open_prefixes: Vec::new(),
        }
    }

    /// Auth disabled: every request passes.
    pub fn disabled() -> Self {
        Self {
            api_key: None,
            ..Self::default()
        }
    }

    /// Extend the open-path set (e.g. a server's own probe routes).
    pub fn with_open_paths(mut self, paths: &[&str]) -> Self {
        self.open_paths.extend(paths.iter().map(|s| s.to_string()));
        self
    }

    /// Add open path prefixes (e.g. tempura's `/tempura/v1/pd/`
    /// trusted cluster-internal channel).
    pub fn with_open_prefixes(mut self, prefixes: &[&str]) -> Self {
        self.open_prefixes
            .extend(prefixes.iter().map(|s| s.to_string()));
        self
    }
}

/// The 401 body: tempura's OpenAI-shaped auth error.
pub fn unauthorized_error_body() -> serde_json::Value {
    serde_json::json!({
        "error": {
            "message": "Invalid API key",
            "type": "invalid_request_error",
            "code": "invalid_api_key"
        }
    })
}

/// The bearer-token auth middleware. Wire it with
/// `axum::middleware::from_fn_with_state(config, auth_middleware)`.
pub async fn auth_middleware(
    State(config): State<AuthConfig>,
    req: Request,
    next: Next,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    let Some(ref expected_key) = config.api_key else {
        return Ok(next.run(req).await);
    };

    if config.open_paths.iter().any(|p| p == req.uri().path()) {
        return Ok(next.run(req).await);
    }

    if config
        .open_prefixes
        .iter()
        .any(|p| req.uri().path().starts_with(p))
    {
        return Ok(next.run(req).await);
    }

    let provided = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(str::trim)
        .or_else(|| req.headers().get("x-api-key").and_then(|v| v.to_str().ok()));

    let authorized =
        provided.is_some_and(|p| constant_time_eq(p.as_bytes(), expected_key.as_bytes()));

    if authorized {
        Ok(next.run(req).await)
    } else {
        Err((StatusCode::UNAUTHORIZED, Json(unauthorized_error_body())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_compare() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
        assert!(constant_time_eq(b"", b""));
    }

    #[test]
    fn config_builders() {
        let c = AuthConfig::new("k").with_open_prefixes(&["/tempura/v1/pd/"]);
        assert_eq!(c.api_key.as_deref(), Some("k"));
        assert_eq!(c.open_paths.len(), DEFAULT_OPEN_PATHS.len());
        assert_eq!(c.open_prefixes, vec!["/tempura/v1/pd/".to_string()]);

        let d = AuthConfig::disabled();
        assert!(d.api_key.is_none());
    }
}
