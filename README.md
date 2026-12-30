# openai-wire

The smgglrs-ai org's shared **OpenAI wire layer**: the ChatCompletion /
Completion request+response types, the SSE `chat.completion.chunk`
codec, and the bearer-token auth middleware.

**Semantic authority: [tempura](https://github.com/smgglrs-ai/tempura).**
Every type, serde attribute, default, and alias is extracted
byte-faithfully from tempura's `server/src/api.rs` + `server/src/sse.rs`
+ `engine/src/tool_call.rs` (org issue
[#4](https://github.com/smgglrs-ai/org/issues/4)). This crate adds no
semantics — when tempura changes a wire shape, tempura lands first and
this crate follows.

## What's in it

| Module | Contents | Consumers |
|---|---|---|
| `types` | ChatCompletion + Completion request/response types, tool serde shapes, `Usage`, `ModelList` (serde-only) | servers validating requests, clients parsing responses |
| `chunk` | The SSE chunk types (`chat.completion.chunk`) | stream emitters + parsers |
| `sse` | The strict, fail-closed SSE line parser (`SseParser`, `parse_data_payload`, `ErrorObject`) + axum event emitters (`chunk_to_event`, `done_event`) | streaming clients (tools/bench class), stream relays |
| `auth` (feature `axum`) | Bearer/`x-api-key` middleware with tempura's open-path/prefix semantics and navra's constant-time comparison | OpenAI-compatible servers |

The `axum` feature (default) gates the middleware and event emitters;
client-side consumers parse streams with `default-features = false`
and pull no HTTP stack.

## Consuming it

```toml
[dependencies]
openai-wire = { git = "https://github.com/smgglrs-ai/openai-wire", tag = "v0.1.1" }
```

The consumer surface — every wire type, the SSE parse surface, the
serde default fns, and the auth middleware — is re-exported at the
crate root; no module-qualified paths are needed.

## The fail-closed contract

- A payload tempura accepts that this crate rejects is a **defect**
  (pinned by `tests/golden_roundtrip.rs` against goldens taken from
  tempura's own test battery).
- A `data:` payload that is neither a chunk nor an OpenAI error object
  is a **hard parse error**, never a silent skip
  (`ParseError::MalformedData`).
- Strict-vs-loose parity (`tests/loose_parity.rs`): everything
  navra-model-server's Value passthrough accepted stays accepted;
  the malformed payloads it used to swallow are now rejected
  deliberately, and each rejection is pinned as a test.

## Verification

Wire format is **Tier-0 class** under the org's risk-tiered
verification policy. The mandatory empirical battery ships in
`tests/` (golden round-trips, parity, middleware behavior). The
formal battery (Kani harnesses for the line parser, a Verus proof for
`constant_time_eq`) is tracked in
[`docs/verification-debt.md`](docs/verification-debt.md) — a recorded
deliverable, never a silent skip.
