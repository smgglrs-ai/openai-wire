# openai-wire status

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
