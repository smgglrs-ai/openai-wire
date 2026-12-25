//! Strict-vs-loose parity: navra-model-server's Value-passthrough
//! accepts everything the strict types accept.
//!
//! navra-model-server parses `/v1/chat/completions` as
//! `{model: String, #[serde(flatten)] rest: Value}` today (the loose
//! passthrough). Porting it to the strict types must not reject any
//! payload the loose form handled: for every VALID payload in the
//! corpus, both parses succeed and the fields the navra handler
//! consumes (messages, tools, model) survive identically.
//!
//! The reverse delta is the point of the port and is pinned too: the
//! strict types REJECT malformed payloads the loose form silently
//! accepted (type errors flow into the backend unchecked today) —
//! each rejection below is a bug class the port closes, fail-closed.

use openai_wire::ChatCompletionRequest;
use serde::Deserialize;

/// navra-model-server's current request shape, replicated verbatim
/// (api.rs `struct ChatRequest`).
#[derive(Debug, Deserialize)]
struct LooseChatRequest {
    model: String,
    #[serde(flatten)]
    rest: serde_json::Value,
}

fn valid_corpus() -> Vec<serde_json::Value> {
    vec![
        // minimal
        serde_json::json!({"model": "m", "messages": [{"role": "user", "content": "hi"}]}),
        // streaming_boundaries' own request body
        serde_json::json!({
            "model": "test",
            "messages": [{"role": "user", "content": "The capital of France is"}],
            "max_tokens": 8, "temperature": 0.0, "seed": 42,
            "stream": true, "timeout_secs": 60
        }),
        // GuideLLM's typed-parts content form
        serde_json::json!({
            "model": "m",
            "messages": [{"role": "user", "content": [
                {"type": "text", "text": "hello "},
                {"type": "text", "text": "world"}
            ]}]
        }),
        // the full sampling-parameter body
        serde_json::json!({
            "model": "m", "messages": [],
            "min_p": 0.05, "typical_p": 0.9, "repeat_penalty": 1.1,
            "penalty_last_n": 32, "top_k": 40, "mirostat": 2,
            "mirostat_tau": 5.0, "mirostat_eta": 0.1,
            "logit_bias": {"42": 1.5}, "dry_multiplier": 0.8,
            "dry_base": 1.75, "dry_allowed_length": 3
        }),
        // tools + tool_choice (object form)
        serde_json::json!({
            "model": "m", "messages": [],
            "tools": [{"type": "function", "function": {
                "name": "f", "parameters": {"type": "object"}}}],
            "tool_choice": {"type": "function", "function": {"name": "f"}}
        }),
        // tool_choice (string form) + stop array + response_format
        serde_json::json!({
            "model": "m", "messages": [],
            "tool_choice": "auto", "stop": ["a", "b"],
            "response_format": {"type": "json_object"}
        }),
        // alias + stream_options + thinking passthrough
        serde_json::json!({
            "model": "m", "messages": [], "max_completion_tokens": 64,
            "stream_options": {"include_usage": true},
            "enable_thinking": true, "reasoning_effort": "high",
            "cache_salt": "tenant-a", "logprobs": true, "top_logprobs": 5,
            "n": 3, "presence_penalty": 0.5, "frequency_penalty": 0.25,
            "timeout_secs": 30, "top_p": 0.9
        }),
        // assistant tool-call history (multi-turn tool use)
        serde_json::json!({
            "model": "m",
            "messages": [
                {"role": "user", "content": "weather?"},
                {"role": "assistant", "tool_calls": [
                    {"id": "call_1", "type": "function",
                     "function": {"name": "get_weather", "arguments": "{}"}}]},
                {"role": "tool", "tool_call_id": "call_1", "content": "sunny"}
            ]
        }),
        // unknown extra fields pass (tempura ignores unknown fields)
        serde_json::json!({
            "model": "m", "messages": [],
            "some_future_openai_field": {"nested": [1, 2, 3]}
        }),
    ]
}

#[test]
fn loose_passthrough_accepts_everything_strict_accepts() {
    for payload in valid_corpus() {
        let strict: ChatCompletionRequest = serde_json::from_value(payload.clone())
            .unwrap_or_else(|e| panic!("strict must accept {payload}: {e}"));
        let loose: LooseChatRequest = serde_json::from_value(payload.clone())
            .unwrap_or_else(|e| panic!("loose must accept {payload}: {e}"));

        // the fields the navra handler routes on survive identically
        assert_eq!(loose.model, strict.model, "model: {payload}");
        if let Some(msgs) = loose.rest.get("messages").and_then(|m| m.as_array()) {
            assert_eq!(msgs.len(), strict.messages.len(), "messages: {payload}");
        }
        let loose_tools_present = loose
            .rest
            .get("tools")
            .and_then(|t| t.as_array())
            .is_some_and(|a| !a.is_empty());
        let strict_tools_present = strict.tools.as_ref().is_some_and(|t| !t.is_empty());
        assert_eq!(
            loose_tools_present, strict_tools_present,
            "tools: {payload}"
        );
    }
}

#[test]
fn strict_struct_reparse_matches() {
    // struct-level stability: parse -> serialize -> parse is the identity
    for payload in valid_corpus() {
        let strict: ChatCompletionRequest = serde_json::from_value(payload).unwrap();
        let re: ChatCompletionRequest =
            serde_json::from_value(serde_json::to_value(&strict).unwrap()).unwrap();
        assert_eq!(strict, re);
    }
}

/// Each entry is a payload the loose form ACCEPTS silently today and
/// the strict types REJECT — the bug classes the port closes. The
/// rejection is the contract; these parse failures must never regress
/// into acceptance.
#[test]
fn strict_rejects_what_loose_swallowed() {
    let malformed = vec![
        // wrong types on core fields (the `model` field itself is
        // typed in navra's loose shape too — the delta lives in the
        // flattened `rest` fields below)
        serde_json::json!({"model": "m", "messages": "hello"}),
        serde_json::json!({"model": "m", "messages": [{"role": 42, "content": "x"}]}),
        serde_json::json!({"model": "m", "messages": [{"content": "x"}]}),
        // numeric fields as strings / out-of-range
        serde_json::json!({"model": "m", "messages": [], "max_tokens": "8"}),
        serde_json::json!({"model": "m", "messages": [], "max_tokens": -1}),
        serde_json::json!({"model": "m", "messages": [], "temperature": "0.5"}),
        serde_json::json!({"model": "m", "messages": [], "stream": "true"}),
        serde_json::json!({"model": "m", "messages": [], "seed": "42"}),
        serde_json::json!({"model": "m", "messages": [], "top_k": -5}),
        serde_json::json!({"model": "m", "messages": [], "mirostat": 300}),
        serde_json::json!({"model": "m", "messages": [], "top_logprobs": 20.5}),
        // sampling maps with wrong value types
        serde_json::json!({"model": "m", "messages": [], "logit_bias": {"42": "1.5"}}),
        // malformed tool shapes
        serde_json::json!({"model": "m", "messages": [],
            "tools": [{"type": "function", "function": {"name": 42}}]}),
        serde_json::json!({"model": "m", "messages": [],
            "tool_choice": {"type": "function", "function": 42}}),
        // malformed nested request options
        serde_json::json!({"model": "m", "messages": [], "stream_options": "yes"}),
        serde_json::json!({"model": "m", "messages": [],
            "response_format": {"type": 42}}),
    ];

    for payload in malformed {
        let strict_err = serde_json::from_value::<ChatCompletionRequest>(payload.clone());
        assert!(
            strict_err.is_err(),
            "strict must reject malformed payload: {payload}"
        );
        let loose: Result<LooseChatRequest, _> = serde_json::from_value(payload.clone());
        assert!(
            loose.is_ok(),
            "the corpus entry must be loose-accepted to prove the delta: {payload}"
        );
    }
}
