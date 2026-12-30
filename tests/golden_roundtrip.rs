//! Golden round-trip tests against REAL captured payload shapes — the
//! goldens are pinned as the bytes tempura puts on the wire, taken
//! from tempura's own test battery:
//!
//! - chunk shapes from `server/src/sse.rs`'s tests +
//!   `server/tests/streaming_boundaries.rs`'s pinned contracts
//!   (`created: 0`, the empty-choices usage tail, `[DONE]`
//!   termination, reasoning deltas);
//! - request/response shapes from `server/src/api.rs`'s tests (the
//!   sampling-parameter body, content string-or-parts coercion, the
//!   `max_completion_tokens` alias, tool shapes);
//! - tool-call delta shapes from navra-model's `parse_stream_chunk`
//!   goldens (the same wire objects, re-pinned against the strict
//!   types).
//!
//! Fail-closed contract: a payload tempura accepts that these tests
//! reject (or that round-trips to different bytes) is a defect in
//! this crate.

use openai_wire::*;

// --- chunk goldens: byte-exact round-trips -----------------------------------
//
// The chunk types carry tempura's exact skip rules, so
// serialize(parse(golden)) == golden byte-for-byte when the golden is
// written in declaration order with tempura's field visibility.

const CONTENT_CHUNK: &str = r#"{"id":"chatcmpl-test","object":"chat.completion.chunk","created":1700000000,"model":"test-model","choices":[{"index":0,"delta":{"content":"Hello"},"finish_reason":null}]}"#;

const ROLE_CHUNK: &str = r#"{"id":"chatcmpl-1","object":"chat.completion.chunk","created":1700000000,"model":"m","choices":[{"index":0,"delta":{"role":"assistant"},"finish_reason":null}]}"#;

const FINISH_CHUNK: &str = r#"{"id":"chatcmpl-test","object":"chat.completion.chunk","created":1700000000,"model":"test-model","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#;

const REASONING_CHUNK: &str = r#"{"id":"chatcmpl-t","object":"chat.completion.chunk","created":0,"model":"m","choices":[{"index":0,"delta":{"reasoning_content":"thinking..."},"finish_reason":null}]}"#;

// The include_usage tail: the final JSON event before [DONE] — empty
// choices, usage present (streaming_boundaries pins all three
// contracts).
const USAGE_CHUNK: &str = r#"{"id":"chatcmpl-x","object":"chat.completion.chunk","created":0,"model":"m","choices":[],"usage":{"prompt_tokens":10,"completion_tokens":8,"total_tokens":18}}"#;

// tool-call start (navra-model chat.rs golden) + an arguments-only
// continuation delta (the split-JSON case its hand-parser exists for)
const TOOLCALL_CHUNK: &str = r#"{"id":"chatcmpl-t","object":"chat.completion.chunk","created":0,"model":"m","choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"call_abc","type":"function","function":{"name":"get_weather","arguments":""}}]},"finish_reason":null}]}"#;

const TOOLCALL_ARGS_DELTA_CHUNK: &str = r#"{"id":"chatcmpl-t","object":"chat.completion.chunk","created":0,"model":"m","choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":"{\"loc"}}]},"finish_reason":null}]}"#;

#[test]
fn chunk_goldens_round_trip_byte_exact() {
    for golden in [
        CONTENT_CHUNK,
        ROLE_CHUNK,
        FINISH_CHUNK,
        REASONING_CHUNK,
        USAGE_CHUNK,
        TOOLCALL_CHUNK,
        TOOLCALL_ARGS_DELTA_CHUNK,
    ] {
        let chunk: ChatCompletionChunk = serde_json::from_str(golden)
            .unwrap_or_else(|e| panic!("golden must parse: {golden}: {e}"));
        let bytes = serde_json::to_string(&chunk).unwrap();
        assert_eq!(bytes, golden, "round-trip must be byte-exact");
    }
}

#[test]
fn chunk_goldens_parse_through_the_sse_parser() {
    let mut p = SseParser::new();
    let mut items = p
        .feed(&format!(
            "data: {CONTENT_CHUNK}\n\ndata: {USAGE_CHUNK}\n\ndata: [DONE]\n\n"
        ))
        .unwrap();
    items.extend(p.finish().unwrap());
    assert_eq!(items.len(), 3);
    assert!(matches!(items[0], SseItem::Chunk(_)));
    match &items[1] {
        SseItem::Chunk(c) => {
            assert!(c.choices.is_empty());
            let usage = c.usage.as_ref().expect("usage tail carries usage");
            assert_eq!(usage.total_tokens, 18);
        }
        other => panic!("expected usage chunk, got {other:?}"),
    }
    assert_eq!(items[2], SseItem::Done);
}

/// The full wire stream exactly as tempura's relay emits it (one
/// `data: <json>\n\n` event per token, keep-alive comments possible
/// between events, `data: [DONE]` terminator), fed through the parser
/// in fragments split at ARBITRARY byte offsets — the chunk-edge
/// invariance streaming_boundaries pins end-to-end.
#[test]
fn full_stream_parses_under_arbitrary_fragmentation() {
    let events = [
        CONTENT_CHUNK,
        ROLE_CHUNK,
        REASONING_CHUNK,
        TOOLCALL_CHUNK,
        TOOLCALL_ARGS_DELTA_CHUNK,
        FINISH_CHUNK,
        USAGE_CHUNK,
    ];
    let mut stream = String::new();
    stream.push_str(": keep-alive\n\n");
    for e in &events {
        stream.push_str(&format!("data: {e}\n\n"));
    }
    stream.push_str("data: [DONE]\n\n");

    // split at every 7th byte — mid-token, mid-JSON, anywhere
    let mut p = SseParser::new();
    let mut got = Vec::new();
    let bytes = stream.as_bytes();
    for chunk in bytes.chunks(7) {
        let frag = std::str::from_utf8(chunk).unwrap();
        got.extend(p.feed(frag).unwrap());
    }
    got.extend(p.finish().unwrap());

    assert_eq!(got.len(), events.len() + 1);
    for (i, expected) in events.iter().enumerate() {
        match &got[i] {
            SseItem::Chunk(c) => {
                let bytes = serde_json::to_string(c).unwrap();
                assert_eq!(&bytes, expected, "chunk {i} must survive fragmentation");
            }
            other => panic!("expected chunk at {i}, got {other:?}"),
        }
    }
    assert_eq!(*got.last().unwrap(), SseItem::Done);
}

/// The reassembly contract: concatenated content deltas equal the
/// full text (streaming_boundaries (a), at the parser level).
#[test]
fn parsed_content_deltas_reassemble() {
    let deltas = ["Hello", " ", "world", "!"];
    let mut stream = String::new();
    for d in deltas {
        let chunk = format!(
            r#"{{"id":"c","object":"chat.completion.chunk","created":0,"model":"m","choices":[{{"index":0,"delta":{{"content":"{d}"}},"finish_reason":null}}]}}"#
        );
        stream.push_str(&format!("data: {chunk}\n\n"));
    }
    stream.push_str("data: [DONE]\n\n");

    let mut p = SseParser::new();
    let items = p.feed(&stream).unwrap();
    let assembled: String = items
        .iter()
        .filter_map(|i| match i {
            SseItem::Chunk(c) => c.choices[0].delta.content.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(assembled, "Hello world!");
}

// --- request goldens: parse + struct-level round-trip ---------------------------
//
// Requests serialize every field (tempura declares no skip rules on
// request types), so byte-equality with a minimal golden does not
// hold; the round-trip is asserted at the struct level and every
// parsed field against tempura's recorded test expectations.

#[test]
fn minimal_request_gets_tempura_defaults() {
    let req: ChatCompletionRequest =
        serde_json::from_str(r#"{"model":"test","messages":[{"role":"user","content":"hi"}]}"#)
            .unwrap();
    assert_eq!(req.model, "test");
    assert_eq!(req.messages.len(), 1);
    // tempura's defaults: max_tokens 256, temperature 1.0, n 1 —
    // pinned by value AND tied to the crate-root default fns (the
    // v0.1.1 re-exports, name-resolved here via the glob import).
    assert_eq!(req.max_tokens, 256);
    assert_eq!(req.max_tokens, default_max_tokens());
    assert_eq!(req.temperature, 1.0);
    assert_eq!(req.temperature, default_temperature());
    assert_eq!(req.n, 1);
    assert_eq!(req.n, default_n());
    assert!(!req.stream);
    assert!(req.top_p.is_none());
    assert!(req.tools.is_none());
    assert!(req.enable_thinking.is_none());
}

#[test]
fn request_round_trips_through_value() {
    let golden = r#"{"model":"test","messages":[{"role":"user","content":"The capital of France is"}],"max_tokens":8,"temperature":0.0,"seed":42,"stream":true,"timeout_secs":60}"#;
    let req: ChatCompletionRequest = serde_json::from_str(golden).unwrap();
    assert_eq!(req.max_tokens, 8);
    assert_eq!(req.temperature, 0.0);
    assert_eq!(req.seed, Some(42));
    assert!(req.stream);
    assert_eq!(req.timeout_secs, Some(60));
    let value = serde_json::to_value(&req).unwrap();
    let re: ChatCompletionRequest = serde_json::from_value(value).unwrap();
    assert_eq!(req, re);
}

#[test]
fn max_completion_tokens_alias_is_accepted() {
    let req: ChatCompletionRequest =
        serde_json::from_str(r#"{"model":"m","messages":[],"max_completion_tokens":99}"#).unwrap();
    assert_eq!(req.max_tokens, 99);
}

#[test]
fn message_content_string_parts_and_absent() {
    // tempura api.rs: chat_message_content_accepts_string_and_typed_parts
    let plain: ChatMessage = serde_json::from_str(r#"{"role":"user","content":"hello"}"#).unwrap();
    assert_eq!(plain.content.as_deref(), Some("hello"));

    let parts: ChatMessage = serde_json::from_str(
        r#"{"role":"user","content":[{"type":"text","text":"hello "},{"type":"text","text":"world"},{"type":"image_url","image_url":{"url":"x"}}]}"#,
    )
    .unwrap();
    assert_eq!(parts.content.as_deref(), Some("hello world"));

    let none: ChatMessage = serde_json::from_str(r#"{"role":"user"}"#).unwrap();
    assert_eq!(none.content, None);
    assert_eq!(none.content_str(), "");
}

#[test]
fn full_sampling_parameter_body_parses() {
    // tempura api.rs's own sampling test body, field-for-field
    let req: ChatCompletionRequest = serde_json::from_str(
        r#"{"model":"m","messages":[],"min_p":0.05,"typical_p":0.9,"repeat_penalty":1.1,"penalty_last_n":32,"top_k":40,"mirostat":2,"mirostat_tau":5.0,"mirostat_eta":0.1,"logit_bias":{"42":1.5,"100":-2.0},"dry_multiplier":0.8,"dry_base":1.75,"dry_allowed_length":3}"#,
    )
    .unwrap();
    assert_eq!(req.min_p, Some(0.05));
    assert_eq!(req.typical_p, Some(0.9));
    assert_eq!(req.repeat_penalty, Some(1.1));
    assert_eq!(req.penalty_last_n, Some(32));
    assert_eq!(req.top_k, Some(40));
    assert_eq!(req.mirostat, Some(2));
    assert_eq!(req.mirostat_tau, Some(5.0));
    assert_eq!(req.mirostat_eta, Some(0.1));
    let biases = req.logit_bias.unwrap();
    assert_eq!(biases.get("42"), Some(&1.5));
    assert_eq!(biases.get("100"), Some(&-2.0));
    assert_eq!(req.dry_multiplier, Some(0.8));
    assert_eq!(req.dry_base, Some(1.75));
    assert_eq!(req.dry_allowed_length, Some(3));
}

#[test]
fn stop_sequences_string_and_array() {
    let single: ChatCompletionRequest =
        serde_json::from_str(r#"{"model":"m","messages":[],"stop":"stop me"}"#).unwrap();
    assert_eq!(
        single.stop.map(|s| s.into_vec()),
        Some(vec!["stop me".to_string()])
    );

    // tempura's into_vec caps arrays at 4
    let many: ChatCompletionRequest =
        serde_json::from_str(r#"{"model":"m","messages":[],"stop":["a","b","c","d","e"]}"#)
            .unwrap();
    assert_eq!(
        many.stop.map(|s| s.into_vec()),
        Some(
            vec!["a", "b", "c", "d"]
                .into_iter()
                .map(String::from)
                .collect()
        )
    );
}

#[test]
fn tools_and_tool_choice_parse() {
    let req: ChatCompletionRequest = serde_json::from_str(
        r#"{"model":"m","messages":[],"tools":[{"type":"function","function":{"name":"get_weather","description":"weather","parameters":{"type":"object"}}}],"tool_choice":{"type":"function","function":{"name":"get_weather"}}}"#,
    )
    .unwrap();
    let tools = req.tools.unwrap();
    assert_eq!(tools[0].tool_type, "function");
    assert_eq!(tools[0].function.name, "get_weather");
    assert_eq!(tools[0].function.description.as_deref(), Some("weather"));
    assert!(tools[0].function.parameters.is_some());
    let tc = req.tool_choice.unwrap();
    assert_eq!(tc.specific_function(), Some("get_weather"));
    assert!(!tc.is_none());
    assert!(!tc.is_required());

    let mode: ToolChoice = serde_json::from_str(r#""auto""#).unwrap();
    assert!(!mode.is_none() && !mode.is_required());
    let none: ToolChoice = serde_json::from_str(r#""none""#).unwrap();
    assert!(none.is_none());
    let required: ToolChoice = serde_json::from_str(r#""required""#).unwrap();
    assert!(required.is_required());
}

#[test]
fn assistant_tool_calls_and_response_format_parse() {
    let req: ChatCompletionRequest = serde_json::from_str(
        r#"{"model":"m","messages":[{"role":"assistant","content":null,"reasoning_content":"thought","tool_calls":[{"id":"call_1","type":"function","function":{"name":"f","arguments":"{}"}}],"tool_call_id":"call_1"}],"response_format":{"type":"json_schema","json_schema":{"name":"out","schema":{"type":"object"}}},"stream_options":{"include_usage":true},"enable_thinking":false,"reasoning_effort":"low"}"#,
    )
    .unwrap();
    let msg = &req.messages[0];
    assert_eq!(msg.role, "assistant");
    assert_eq!(msg.content, None);
    assert_eq!(msg.reasoning_content.as_deref(), Some("thought"));
    assert_eq!(msg.tool_calls.as_ref().unwrap()[0].id, "call_1");
    assert_eq!(msg.tool_call_id.as_deref(), Some("call_1"));
    let rf = req.response_format.clone().unwrap();
    assert_eq!(rf.format_type, "json_schema");
    assert_eq!(rf.json_schema.unwrap().name, "out");
    assert!(req.stream_options.unwrap().include_usage);
    assert_eq!(req.enable_thinking, Some(false));
    assert_eq!(req.reasoning_effort.as_deref(), Some("low"));
}

#[test]
fn completion_request_parses_with_alias_and_defaults() {
    let req: CompletionRequest = serde_json::from_str(
        r#"{"model":"m","prompt":"once upon","max_completion_tokens":32,"logprobs":5}"#,
    )
    .unwrap();
    assert_eq!(req.prompt, "once upon");
    assert_eq!(req.max_tokens, 32);
    assert_eq!(req.logprobs, Some(5));
    assert_eq!(req.temperature, 1.0);

    let minimal: CompletionRequest = serde_json::from_str(r#"{"model":"m","prompt":"x"}"#).unwrap();
    assert_eq!(minimal.max_tokens, 256);
    assert_eq!(minimal.n, 1);
}

// --- response goldens: byte-exact round-trips -----------------------------------

#[test]
fn chat_completion_response_round_trips() {
    let golden = r#"{"id":"chatcmpl-1","object":"chat.completion","created":0,"model":"test","system_fingerprint":"tempura-0.1.0","choices":[{"index":0,"message":{"role":"assistant","content":"Hello world!"},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":3,"total_tokens":8}}"#;
    let resp: ChatCompletionResponse = serde_json::from_str(golden).unwrap();
    assert_eq!(resp.object, "chat.completion");
    assert_eq!(resp.system_fingerprint, "tempura-0.1.0");
    assert_eq!(resp.choices[0].finish_reason, "stop");
    assert_eq!(resp.choices[0].message.content_str(), "Hello world!");
    assert!(resp.choices[0].logprobs.is_none());
    assert_eq!(resp.usage.total_tokens, 8);
    assert_eq!(serde_json::to_string(&resp).unwrap(), golden);
}

#[test]
fn chat_completion_response_with_logprobs_round_trips() {
    let golden = r#"{"id":"chatcmpl-2","object":"chat.completion","created":0,"model":"test","system_fingerprint":"tempura-0.1.0","choices":[{"index":0,"message":{"role":"assistant","content":"hi"},"finish_reason":"stop","logprobs":{"content":[{"token":"token_5","logprob":-0.25,"top_logprobs":[{"token":"token_3","logprob":-1.5}]}]}}],"usage":{"prompt_tokens":1,"completion_tokens":1,"total_tokens":2}}"#;
    let resp: ChatCompletionResponse = serde_json::from_str(golden).unwrap();
    let lp = resp.choices[0].logprobs.as_ref().unwrap();
    assert_eq!(lp.content[0].token, "token_5");
    assert_eq!(lp.content[0].top_logprobs[0].token, "token_3");
    assert_eq!(serde_json::to_string(&resp).unwrap(), golden);
}

#[test]
fn completion_response_and_model_list_round_trip() {
    let completion = r#"{"id":"cmpl-1","object":"text_completion","created":0,"model":"test","choices":[{"index":0,"text":"Hello world! ","finish_reason":"length"}],"usage":{"prompt_tokens":2,"completion_tokens":3,"total_tokens":5}}"#;
    let resp: CompletionResponse = serde_json::from_str(completion).unwrap();
    assert_eq!(resp.object, "text_completion");
    assert_eq!(resp.choices[0].text, "Hello world! ");
    assert_eq!(serde_json::to_string(&resp).unwrap(), completion);

    let models =
        r#"{"object":"list","data":[{"id":"test","object":"model","owned_by":"tempura"}]}"#;
    let list: ModelList = serde_json::from_str(models).unwrap();
    assert_eq!(list.data[0].id, "test");
    assert_eq!(list.data[0].owned_by, "tempura");
    assert_eq!(serde_json::to_string(&list).unwrap(), models);
}

// --- the mid-stream error payload ----------------------------------------------

#[test]
fn mid_stream_error_object_parses_and_round_trips() {
    // tempura's kv_pool_pressure mid-stream failure payload
    let golden = r#"{"error":{"message":"kv pool pressure","type":"server_error","code":"kv_pool_pressure"}}"#;
    let err: ErrorObject = serde_json::from_str(golden).unwrap();
    assert_eq!(err.error.message, "kv pool pressure");
    assert_eq!(err.error.error_type, "server_error");
    assert_eq!(err.error.code.as_deref(), Some("kv_pool_pressure"));
    assert_eq!(serde_json::to_string(&err).unwrap(), golden);

    // through the parser
    let mut p = SseParser::new();
    let items = p
        .feed(&format!("data: {golden}\n\ndata: [DONE]\n\n"))
        .unwrap();
    assert_eq!(items.len(), 2);
    assert!(matches!(items[0], SseItem::Error(_)));
    assert_eq!(items[1], SseItem::Done);
}

#[test]
fn error_object_without_code_parses() {
    let e: ErrorObject =
        serde_json::from_str(r#"{"error":{"message":"boom","type":"server_error"}}"#).unwrap();
    assert_eq!(e.error.code, None);
}
