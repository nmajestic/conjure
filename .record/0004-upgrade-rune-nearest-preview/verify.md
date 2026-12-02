# Verify: Upgrade Rune revision and enable crisp pixel-art preview scaling

- **Run:** 0004-upgrade-rune-nearest-preview

## Round 1 — 1ae7923 — PASS

| Check | Command | Status | Excerpt |
|---|---|---|---|
| clean-tree | `git status --porcelain` | PASS | |
| tests | `cargo test --workspace` | PASS | all workspace + 4 `nearest_preview` tests passed |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | PASS | 0 warnings |
| format | `cargo fmt --all -- --check` | PASS | |
| type-check | `N/A` | SKIPPED | N/A in plan: covered by clippy and build |
| build | `cargo build --workspace` | PASS | |
| audit | `cargo audit` | PASS | pre-existing baseline `RUSTSEC-2026-0592` (`url 2.5.8`) only; 0 new vulnerabilities |
| ac-tests | — | PASS | AC-1, AC-2, AC-3, E-1 all covered and passing |
| test-budget | — | PASS | 4 / 4 |
| frozen-tests | — | PASS | `crates/conjure-app/tests/nearest_preview.rs` (approved fix `18b41f9` recorded) |
| deps | — | PASS | `png = "0.18"` dev-dep + 4 Rune `[patch.crates-io]` crates match `plan.md → Risks` |
| hygiene | — | PASS | |
| secrets | `gitleaks` / pattern-scan | PASS | |

Sent to implement: none
