# openai-wire

The org's shared OpenAI wire layer: ChatCompletion/Completion wire
types, the SSE `chat.completion.chunk` codec, and the bearer-auth
middleware. **tempura is the semantic authority** (org issue
[#4](https://github.com/smgglrs-ai/org/issues/4)): this crate is a
byte-faithful extraction of tempura's
`server/src/{api,sse,auth}.rs` + `engine/src/tool_call.rs` serde
shapes. It adds no semantics; when tempura changes a wire shape,
tempura lands first and this crate follows in the same round.

Rules a future session must follow:

- **No leniency beyond tempura's own.** A payload tempura accepts
  that this crate rejects is a defect (fail closed). Conversely, do
  not "helpfully" relax a field — that is semantic drift from the
  authority.
- **Additive derives only** (`Deserialize` on responses, `Serialize`
  on requests, `Clone`/`PartialEq`) — they change no wire byte.
- **The parse side must accept exactly what tempura's serialization
  emits**: the golden corpus in `tests/golden_roundtrip.rs` is pinned
  from tempura's own test battery — extend it when tempura's shapes
  change, in the same change.
- **Wire format is Tier-0 class** (org verification policy). The
  empirical battery (golden round-trips, strict-vs-loose parity,
  auth behavior) is mandatory per round; deferred formal proofs go
  to `docs/verification-debt.md` with named triggers — never silent
  skips.
- `cargo kani`/cbmc NEVER runs on the laptop (org-wide ban); the
  crate's Kani debt burns down on fishtank under a memory cap.
- Commits are signed (`git commit -s`); push per step; tag releases
  (the latest tag is the pin consumers' git deps point at).
- **Commit gate (org practice 22, `org@e8b7581`)**: `.githooks/pre-commit`
  gates every commit — after cloning, run `git config core.hooksPath
  .githooks`; `--no-verify` is forbidden. The gate mirrors ci.yml's lint
  steps (`fmt --check` always; clippy `-D warnings` in both feature states
  when the staged set touches `*.rs`/`Cargo.*`; actionlint on staged
  workflow yml).
- Consumers: navra-model-server (ported, staged diff), tempura
  server (rung A), navra-model-runtime/embedded.rs (rung B),
  navra-model/chat.rs (rung C — has an explicit
  strict-vs-tolerant decision point), tools/bench (rung D). The
  rung details live on org #4.
