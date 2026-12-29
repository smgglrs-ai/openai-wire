# openai-wire status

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
