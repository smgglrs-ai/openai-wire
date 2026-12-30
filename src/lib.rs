//! `openai-wire` — the smgglrs-ai org's shared OpenAI wire layer:
//! the ChatCompletion / Completion request+response types, the SSE
//! `chat.completion.chunk` codec, and the bearer-token auth
//! middleware.
//!
//! **Semantic authority: tempura.** Every type, serde attribute,
//! default, and alias is extracted byte-faithfully from tempura's
//! `server/src/api.rs` + `server/src/sse.rs` + `engine/src/
//! tool_call.rs` (org issue #4). This crate adds NO semantics: no
//! field relaxations, no leniency tempura doesn't have, no
//! "improvements". When tempura changes a wire shape, tempura lands
//! first and this crate follows.
//!
//! The additive derives (`Deserialize` on response types,
//! `Serialize` on request types, `Clone`/`PartialEq`) exist so
//! consumers can round-trip payloads; they change no wire byte.
//!
//! ## Layout
//!
//! - [`types`] — request/response wire types (serde-only, no HTTP
//!   stack).
//! - [`chunk`] — the SSE chunk types.
//! - [`sse`] — the strict, fail-closed SSE line parser
//!   ([`SseParser`]) + axum event emitters (feature `axum`).
//! - [`auth`] — the bearer-token middleware (feature `axum`):
//!   tempura's open-path/prefix + `Bearer`/`x-api-key` semantics,
//!   navra-model-server's constant-time comparison.
//!
//! The crate root re-exports the consumer surface — every wire type,
//! the SSE parse surface, the serde default fns, and
//! `auth_middleware` — so no consumer needs a module-qualified path
//! (the v0.1.1 close of the rung-A qualification gap, org #4).
//!
//! ## Verification tier
//!
//! Wire format = Tier-0 class under the org's risk-tiered policy.
//! The mandatory empirical battery (golden round-trips, strict-vs-
//! loose parity, middleware behavior) ships in `tests/`; the formal
//! battery (Kani harnesses for the line parser, a Verus proof for
//! `constant_time_eq`) is tracked in `docs/verification-debt.md` —
//! a recorded deliverable, never a silent skip.

pub mod chunk;
pub mod sse;
pub mod types;

#[cfg(feature = "axum")]
pub mod auth;

pub use chunk::{
    ChatCompletionChunk, ChunkChoice, ChunkDelta, ChunkFunction, ChunkToolCall, ChunkUsage,
};
pub use sse::{parse_data_payload, ErrorDetail, ErrorObject, ParseError, SseItem, SseParser};
pub use types::{
    default_max_tokens, default_n, default_temperature, ChatChoice, ChatCompletionRequest,
    ChatCompletionResponse, ChatMessage, ChoiceLogprobs, CompletionChoice, CompletionRequest,
    CompletionResponse, FunctionCall, FunctionDefinition, JsonSchemaSpec, ModelInfo, ModelList,
    ResponseFormat, StreamOptions, StringOrArray, TokenLogprobInfo, ToolCall, ToolChoice,
    ToolChoiceFunction, ToolDefinition, TopLogprobInfo, Usage,
};

#[cfg(feature = "axum")]
pub use auth::{auth_middleware, constant_time_eq, AuthConfig, DEFAULT_OPEN_PATHS};
