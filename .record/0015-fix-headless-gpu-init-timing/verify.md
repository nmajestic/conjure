# Verify: Exclude cold GPU initialization from headless UI test frame-loop timing bound

- **Run:** 0015-fix-headless-gpu-init-timing

## Round 1 (PASS)
| Check | Command | Status | Notes |
|---|---|---|---|
| clean-tree | `git status --porcelain` | PASS | |
| frozen-tests | `git diff 3e3aa01 HEAD` | PASS | |
| deps | `git diff` on manifests | PASS | no manifest changes |
| hygiene | pattern-scan | PASS | |
| secrets | pattern-scan | PASS | |
| tests | `cargo test --workspace` | PASS | |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | PASS | |
| format | `cargo fmt --all -- --check` | PASS | |
| type-check | — | SKIPPED | covered by clippy and build |
| build | `cargo build --workspace` | PASS | |
| audit | — | SKIPPED | cargo-audit not installed locally; zero new external dependencies |
| skills | `bash scripts/check-skills.sh` | PASS | |
| ac-tests | `tests.md` | PASS | 2 / 4 budget |
| test-budget | `tests.md` | PASS | 2 / 4 |
