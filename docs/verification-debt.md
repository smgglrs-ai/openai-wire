# openai-wire verification debt

Deferred proofs under the org's risk-tiered policy (2026-12-23).
Wire format is Tier-0 class: the full battery applies, and each
deferral below is a tracked deliverable with a named trigger — never
a silent skip.

## What holds today (the empirical battery, mandatory and fail-closed)

- `tests/golden_roundtrip.rs` — byte-exact chunk/response round-trips
  and field-level request round-trips against goldens pinned from
  tempura's own test battery (`server/src/sse.rs` tests,
  `server/tests/streaming_boundaries.rs` contracts, `server/src/api.rs`
  test bodies) plus navra-model's tool-call-delta goldens; arbitrary
  stream fragmentation reassembly (the chunk-edge invariance).
- `tests/loose_parity.rs` — strict-vs-loose parity against
  navra-model-server's replicated Value passthrough: acceptance
  preserved, rejections pinned as the deliberate strictness gain.
- `tests/auth_middleware.rs` — the middleware behavior battery
  (tempura's auth test set + navra's).
- In-crate unit tests for the parser's edge cases (partial lines,
  CRLF, keep-alives, fail-closed malformed payloads).

## Debt entries

### D1 — Kani harnesses for the SSE line parser

- **WHAT:** bounded safety (no panic, no OOB) for
  `SseParser::feed`/`finish`/`process_line` over symbolic fragment
  sequences (buffer drain/slice arithmetic) and
  `parse_data_payload`'s two-stage fallback.
- **WHY deferred:** Kani never runs on the laptop (org-wide absolute
  ban after the OOM incidents); the first fishtank window after this
  crate's landing is the earliest validatable slot.
- **HOLDING GATE:** the fragmentation/roundtrip battery above +
  `cargo test` in CI on every push.
- **TRIGGER:** the next fishtank verification window, or the
  `kani-matrix.yml@v1` adoption round (org #5 rung A) — the harness
  set is small enough to enumerate by hand (feed-bounded,
  finish-bounded, process-line-bounded).
- **ADDED:** 2026-12-26 (org #4 round).

### D2 — Verus proof for `constant_time_eq`

- **WHAT:** the constant-time comparison loop (pure integer/bit, no
  floats) proven for ALL inputs: result ⟺ byte equality, no early
  exit (the CWE-208 property).
- **WHY deferred:** same toolchain constraint as D1; Verus runs on
  fishtank per the org's standing discipline.
- **HOLDING GATE:** the unit battery (`constant_time_compare` +
  middleware behavior tests) + navra-model-server's own test of the
  same function this crate replaces.
- **TRIGGER:** the next fishtank verification window.
- **ADDED:** 2026-12-26 (org #4 round).

### D3 — real-server captured stream corpus

- **WHAT:** a captured SSE body from a live tempura serve (real
  model, real tokenizer) added to the golden corpus — today's goldens
  are pinned from tempura's deterministic test fixtures, which pin
  the same contracts but not a live capture.
- **WHY deferred:** a live capture needs a served model on a compute
  host (fishtank GPU is lease-held through 2026-12-26).
- **HOLDING GATE:** the fixture-derived goldens cover every emitted
  shape (content/role/reasoning/tool/usage/error/[DONE]) with
  byte-exact round-trips.
- **TRIGGER:** the next tempura serving round with a free GPU window.
- **ADDED:** 2026-12-26 (org #4 round).
