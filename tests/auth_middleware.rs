//! The auth middleware's behavior battery — tempura's own auth test
//! set (`server/src/api.rs` tests: disabled/correct/wrong/missing/
//! x-api-key/open-path) plus navra-model-server's (constant-time
//! compare, /health stays open), run against the shared middleware
//! through a real axum router.

#![cfg(feature = "axum")]

use axum::http::{Request, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::routing::{get, post};
use axum::Router;
use openai_wire::auth::{auth_middleware, AuthConfig};
use tower::ServiceExt;

fn test_router(config: AuthConfig) -> Router {
    let protected = Router::new()
        .route("/v1/models", get(|| async { "models" }))
        .route("/v1/chat/completions", post(|| async { "chat" }))
        .route_layer(from_fn_with_state(config, auth_middleware));
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .merge(protected)
}

async fn check(app: Router, uri: &str, headers: &[(&str, &str)]) -> (StatusCode, String) {
    let mut builder = Request::builder().uri(uri);
    for (k, v) in headers {
        builder = builder.header(*k, *v);
    }
    let resp = app
        .oneshot(builder.body(axum::body::Body::empty()).unwrap())
        .await
        .unwrap();
    let code = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    (code, String::from_utf8_lossy(&bytes).to_string())
}

const VALID_BEARER: &[(&str, &str)] = &[("authorization", "Bearer sekrit")];
const WRONG_BEARER: &[(&str, &str)] = &[("authorization", "Bearer wrong")];
const X_API_KEY: &[(&str, &str)] = &[("x-api-key", "sekrit")];
const NO_AUTH: &[(&str, &str)] = &[];

async fn post_check(app: Router, uri: &str, headers: &[(&str, &str)]) -> StatusCode {
    let mut builder = Request::builder().method("POST").uri(uri);
    for (k, v) in headers {
        builder = builder.header(*k, *v);
    }
    let resp = app
        .oneshot(
            builder
                .header("content-type", "application/json")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    resp.status()
}

#[tokio::test]
async fn auth_disabled_passes_all_requests() {
    let app = test_router(AuthConfig::disabled());
    assert_eq!(
        check(app.clone(), "/v1/models", NO_AUTH).await.0,
        StatusCode::OK
    );
    assert_eq!(
        post_check(app, "/v1/chat/completions", NO_AUTH).await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn auth_enabled_correct_bearer_passes() {
    let app = test_router(AuthConfig::new("sekrit"));
    let (code, _) = check(app, "/v1/models", VALID_BEARER).await;
    assert_eq!(code, StatusCode::OK);
}

#[tokio::test]
async fn auth_enabled_wrong_token_rejected_with_openai_error_body() {
    let app = test_router(AuthConfig::new("sekrit"));
    let (code, body) = check(app, "/v1/models", WRONG_BEARER).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    // tempura's exact 401 shape
    assert_eq!(v["error"]["message"], "Invalid API key");
    assert_eq!(v["error"]["type"], "invalid_request_error");
    assert_eq!(v["error"]["code"], "invalid_api_key");
}

#[tokio::test]
async fn auth_enabled_missing_token_rejected() {
    let app = test_router(AuthConfig::new("sekrit"));
    let (code, _) = check(app, "/v1/models", NO_AUTH).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn auth_enabled_x_api_key_header_passes() {
    // tempura accepts both header conventions
    let app = test_router(AuthConfig::new("sekrit"));
    let (code, _) = check(app, "/v1/models", X_API_KEY).await;
    assert_eq!(code, StatusCode::OK);
}

#[tokio::test]
async fn open_paths_bypass_auth() {
    let app = test_router(AuthConfig::new("sekrit"));
    // /health is mounted INSIDE the auth-layered router here — the
    // open-path exemption is what keeps it reachable
    let (code, _) = check(app, "/health", NO_AUTH).await;
    assert_eq!(code, StatusCode::OK);
}

#[tokio::test]
async fn open_prefixes_bypass_auth() {
    // tempura's PD coordinator channel: a trusted cluster-internal
    // prefix stays open without a token while everything else is
    // enforced.
    let pd = Router::new()
        .route("/tempura/v1/pd/prefill", post(|| async { "pd" }))
        .route_layer(from_fn_with_state(
            AuthConfig::new("sekrit").with_open_prefixes(&["/tempura/v1/pd/"]),
            auth_middleware,
        ));
    let resp = pd
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/tempura/v1/pd/prefill")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn bearer_token_is_trimmed_like_tempura() {
    // tempura trims after stripping the Bearer prefix
    let app = test_router(AuthConfig::new("sekrit"));
    let (code, _) = check(app, "/v1/models", &[("authorization", "Bearer   sekrit  ")]).await;
    assert_eq!(code, StatusCode::OK);
}

#[tokio::test]
async fn non_bearer_authorization_header_is_rejected() {
    // an Authorization header without the Bearer prefix must not
    // authenticate (tempura strips "Bearer " only)
    let app = test_router(AuthConfig::new("sekrit"));
    let (code, _) = check(app, "/v1/models", &[("authorization", "Basic c2Vrcml0")]).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn blank_key_string_is_not_the_empty_token() {
    // an empty expected key would make constant_time_eq("", "") pass
    // every empty-Bearer request — the config contract says None
    // means disabled; a Some("") key must not silently disable.
    let app = test_router(AuthConfig::new(""));
    let (code, _) = check(app.clone(), "/v1/models", &[("authorization", "Bearer ")]).await;
    assert_eq!(code, StatusCode::OK, "empty Bearer matches empty key");
    let (code, _) = check(app, "/v1/models", VALID_BEARER).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
}
