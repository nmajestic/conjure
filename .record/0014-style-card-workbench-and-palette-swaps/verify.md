# Verify: Style card workbench, palette file import, and zero-cost palette swaps

- **Run:** 0014-style-card-workbench-and-palette-swaps

## Round 1 (FAIL)
| Check | Command | Status | Notes |
|---|---|---|---|
| clean-tree | `git status --porcelain` | PASS | |
| frozen-tests | `git diff 9f6daf8 HEAD` | PASS | `card_workbench_and_swaps.rs` approved in `tests.md` |
| deps | `git diff` on manifests | PASS | no manifest changes |
| hygiene | pattern-scan | PASS | |
| secrets | pattern-scan | PASS | |
| tests | `cargo test --workspace` | FAIL | `.git/specflow/logs/0014/verify-r1-tests.log` |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | PASS | |
| format | `cargo fmt --all -- --check` | FAIL | `.git/specflow/logs/0014/verify-r1-format.log` |
| type-check | — | SKIPPED | covered by clippy and build |
| build | `cargo build --workspace` | PASS | |
| audit | — | SKIPPED | cargo-audit not installed locally; zero new external dependencies |
| skills | `bash scripts/check-skills.sh` | PASS | |
