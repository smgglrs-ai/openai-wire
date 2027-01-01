# openai-wire status

## 2027-01-01 — the commit-gate wiring round (org #10, practice 22)

The repo's execution of the owner's tool-gating ruling (org
[#10](https://github.com/smgglrs-ai/org/issues/10), practice 22, landed
at `org@e8b7581`): the fmt/clippy/actionlint set now gates every commit
through a tracked `.githooks/pre-commit` — setup after clone is `git
config core.hooksPath .githooks` (AGENTS.md carries the line), and
`--no-verify` is forbidden for agent commits. The hook mirrors ci.yml's
lint steps exactly (never invented, never weakened): `cargo fmt
--check` always (sub-second); `cargo clippy --all-targets
--all-features -- -D warnings` and its no-default twin only when the
staged set touches `*.rs`/`Cargo.toml`/`Cargo.lock` (docs-only commits
skip the build arms); actionlint only when `.github/workflows/*.yml`
is staged. `~/.cargo/bin` is prepended to PATH inside the hook so the
rustup proxies resolve the shared 1.101.0 pin (the distro cargo on the
plain PATH ignores rust-toolchain.toml); missing tools fail closed with
install one-liners.

- **Debt pass: zero drift** — the full gate set on the pre-round tree
  (tip `4067b9c`, where CI is green): fmt clean, clippy `-D warnings`
  clean in both feature states, actionlint clean on both workflow
  files. Counts 0/0/0; no drift-fix commits needed.
- **Negative controls** (each blocked the commit as designed, then torn
  down with `git rm --cached` + `rm`; HEAD never moved): an unformatted
  one-liner in `tests/` blocked at the fmt arm with cargo fmt's diff; a
  rustfmt-clean `tests/` file with an unused variable blocked at the
  clippy all-features arm (`error: unused variable ... -D warnings`);
  a workflow yml with a dangling `needs:` blocked at the actionlint arm
  (`[job-needs]`) with the clippy arms correctly skipped (non-Rust
  staged set). The real wiring commit then went through clean — fix
  path confirmed.
- **Scope note**: ci.yml also runs `cargo test` in both feature states;
  per the ruling's fmt/clippy/actionlint class those stay CI-side. This
  round touched no Rust source — the 2026-12-30 entry's battery counts
  (41/0 all-features, 29/0 no-default) stand unchanged.
- Commits: `fc33156` (the wiring commit — hook + AGENTS.md setup
  rule); this status entry rides its own docs-only commit on top.

## 2026-12-30 — the v0.1.1 release round (org #4, the rung-A close)

The small crate round Epic L's tempura close framed: the crate root
now re-exports the serde default fns (`default_max_tokens`,
`default_n`, `default_temperature`) and `auth_middleware`, closing
the root-re-export gap recorded at v0.1.0 — org #4 rung A's note
(tempura's `openai_wire::types::{...}` default-fn import) and noren
rung 1's deviation #2 (`openai_wire::auth::auth_middleware`
qualified; "a v0.1.1 root re-export can ride the next crate round").

- **Zero semantics changed**: name-resolution surface only — no wire
  byte, no leniency, no parser path; tempura stays the semantic
  authority (org #4). The `sse` event emitters
  (`chunk_to_event`/`done_event`/`keep_alive`) stay module-only —
  no consumer wires them through the crate (tempura keeps its
  emitters local); deliberate scope, recorded here.
- **What it un-blocks** (their rounds, not this one — tempura is
  held by another arc): tempura's next round simplifies
  `server/src/api.rs`'s `openai_wire::types::{default_max_tokens,
  default_temperature}` to the root path; noren's
  `openai_wire::auth::auth_middleware` becomes
  `openai_wire::auth_middleware`.
- **The re-exports are pinned by the battery**, not merely
  nameable: the auth battery (10 tests through a real axum router)
  now imports `openai_wire::{auth_middleware, AuthConfig}` at the
  root — exactly the path consumers write; the golden defaults test
  ties the parsed serde defaults to the root fns by value (256 /
  1.0 / 1).
- **Battery under the pinned 1.101.0 floor**: fmt clean; clippy
  `-D warnings` clean in both feature states; tests **41/0**
  all-features (lib 10, auth_middleware 10, golden_roundtrip 18,
  loose_parity 3) and **29/0** no-default (lib 8, auth_middleware 0,
  golden_roundtrip 18, loose_parity 3) + 0 doc-tests — identical
  counts to the pre-round baseline, zero drift by construction.
- **Release**: Cargo.toml 0.1.1, tag `v0.1.1` — the consumers'
  git-dep pin (README's consuming snippet + AGENTS.md's pointer
  updated to the evergreen latest-tag phrasing). CI green on the
  release commit `ddfdde5`: ci run 52705721390 (fmt, clippy both
  feature states, tests both feature states — every step ran) + the
  cargo-deny supply-chain gate run 52705722563; the tag points at
  this entry's commit (docs-only delta, same code).

## 2026-12-30 — the toolchain-alignment round (org #9, the 2026-12-30 rulings)

The repo's execution of the org-wide toolchain ruling: the floor is now
pinned at rustc 1.101.0 (4fe83d837, 2026-12-22), the most recent stable.
The sibling ruling (model-hub v0.1.3) doesn't touch this repo — it
consumes neither model-hub nor Kani, so the round is toolchain-only.
Full record: org
[#9](https://github.com/smgglrs-ai/org/issues/9#issuecomment-8213742237).

- **The pin set is one alignment class** (`5676f2c`): a new
  `rust-toolchain.toml` at the repo root (channel 1.101.0, components
  clippy + rustfmt), and the CI's `dtolnay/rust-toolchain@stable` step
  gains `toolchain: 1.101.0` with the components line kept. `@stable`
  had resolved 1.101.0 on runners since 2026-12-22, so the pin is
  zero-CI-behavior-change reproducibility hardening. Consumers are
  unaffected — the `v0.1.0` git tag is the consumption seam, and rustup
  only reads the toml for invocations inside this tree.
- **Battery under 1.101.0** (rustfmt 1.12.0-stable, clippy 0.1.101; run
  via the rustup proxies with `~/.cargo/bin` prepended to PATH — the
  plain PATH resolves Fedora 1.100.0, and even under the proxies the
  child `rustc`/`clippy-driver`/`rustfmt` resolve through it): fmt
  clean; clippy `-D warnings` clean in both feature states; tests
  41 passed / 0 failed all-features (lib 10, auth_middleware 10,
  golden_roundtrip 18, loose_parity 3) and 29 passed / 0 failed
  no-default (the parse-only graph: lib 8, auth_middleware 0,
  golden_roundtrip 18, loose_parity 3), + 0 doc-tests in both.
- **Green CI:** run 52703800841 (48 s, all steps ✓, the log confirms
  the runner drove rustc 1.101.0 (4fe83d837)) and the org cargo-deny
  gate run 52703801715, both on `5676f2c`. Zero version churn: no tag,
  no dependency changes, no wire-type changes (tempura stays the
  semantic authority, org #4).

## 2026-12-29 — the org #9 dependency-versions sweep round

The first repo of the org-wide dependency sweep (org
[#9](https://github.com/smgglrs-ai/org/issues/9), the noren #6 template
shape). Findings and outcome:

- **Zero advisory/license/ban/source debt** on the freshly-resolved
  all-features tree (cargo-deny 0.21.0, the org shared default policy):
  no RUSTSEC, no yanked pins, license tree exactly covered by the shared
  allowlist, sources clean. serde_json resolves at 1.0.157 (the
  RUSTSEC-2026-0649/0650/0659-clearing pin), serde at 1.0.230 (post-yank).
- **The Cargo.lock is untracked by convention** (library crate consumed
  via the `v0.1.0` git tag pin; consumers resolve their own trees), so
  the lock carries no in-tree version debt; the loose minor requirements
  in Cargo.toml resolve fresh at install time.
- **The cargo-deny gate is wired and green** (org #5 rung C): the
  reusable workflow `smgglrs-ai/.github/.github/workflows/cargo-deny.yml@v4`,
  shared default policy, fail-closed, every push to main + every PR.
  First green run 52534941135 (21 s). The adoption surfaced and cleared
  two bugs in the reusable workflow itself (v3 `action_ref`, v4
  container-relative config path + fail-closed resolve) — details and
  run numbers in the .github repo's README versioning section and the
  org #9 round comment.
- Battery: fmt clean; clippy `-D warnings` clean in both feature states
  (all-features / no-default-features — the client-side-parse-only
  graph); tests 41 passed / 0 failed in both states (lib 10,
  auth_middleware 10, golden_roundtrip 18 — the Tier-0 empirical
  battery, loose_parity 3) + 0 doc-tests.

Commits: `f44ff7c` (gate adoption), `6eef39a` (@v3 pin),
`e716197` (@v4 pin).
