# Verification: Studio workbench essentials

- **Run:** 0013-studio-workbench-essentials

## Round 1 (FAIL)
| Check | Command | Status | Excerpt / Log |
|---|---|---|---|
| clean-tree | `git status --porcelain` | PASS | — |
| frozen-tests | `git diff ee8df38..HEAD` | PASS | approved changes recorded |
| deps | manifest check | PASS | no manifest changes |
| hygiene | pattern scan | PASS | — |
| secrets | pattern scan | PASS | — |
| tests | `cargo test --workspace` | FAIL | `studio_workbench.rs` compile error (`PendingPreview`, `poll: Some(record)`), `.git/specflow/logs/0013/verify-r1-tests.log` |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | FAIL | 9 clippy errors in `conjure-app`, `.git/specflow/logs/0013/verify-r1-lint.log` |
| format | `cargo fmt --all -- --check` | FAIL | formatting diffs, `.git/specflow/logs/0013/verify-r1-format.log` |
| build | `cargo build --workspace` | PASS | — |
| type-check | — | SKIPPED | covered by lint and build |
| audit | — | SKIPPED | zero new dependencies; cargo-audit not installed in this environment |

## Round 4 (PASS)
| Check | Command | Status | Excerpt / Log |
|---|---|---|---|
| clean-tree | `git status --porcelain` | PASS | — |
| frozen-tests | `git diff ee8df38..HEAD` | PASS | approved changes recorded |
| deps | manifest check | PASS | no manifest changes |
| hygiene | pattern scan | PASS | — |
| secrets | pattern scan | PASS | — |
| tests | `cargo test --workspace` | PASS | all workspace + frozen tests pass |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | PASS | 0 warnings |
| format | `cargo fmt --all -- --check` | PASS | 0 diffs |
| build | `cargo build --workspace` | PASS | — |
| type-check | — | SKIPPED | covered by lint and build |
| audit | — | SKIPPED | zero new dependencies; cargo-audit not installed in this environment |

## Round 5 (PASS)
| Check | Command | Status | Excerpt / Log |
|---|---|---|---|
| clean-tree | `git status --porcelain` | PASS | — |
| frozen-tests | `git diff ee8df38..HEAD` | PASS | approved changes recorded |
| deps | manifest check | PASS | no manifest changes |
| hygiene | pattern scan | PASS | — |
| secrets | pattern scan | PASS | — |
| tests | `cargo test --workspace` | PASS | all workspace + frozen tests pass |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | PASS | 0 warnings |
| format | `cargo fmt --all -- --check` | PASS | 0 diffs |
| build | `cargo build --workspace` | PASS | — |
| type-check | — | SKIPPED | covered by lint and build |
| audit | — | SKIPPED | zero new dependencies; cargo-audit not installed in this environment |

## Round 6 (PASS)
| Check | Command | Status | Excerpt / Log |
|---|---|---|---|
| clean-tree | `git status --porcelain` | PASS | — |
| frozen-tests | `git diff ee8df38..HEAD` | PASS | approved changes recorded |
| deps | manifest check | PASS | no manifest changes |
| hygiene | pattern scan | PASS | — |
| secrets | pattern scan | PASS | — |
| tests | `cargo test --workspace` | PASS | all workspace + frozen tests pass |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | PASS | 0 warnings |
| format | `cargo fmt --all -- --check` | PASS | 0 diffs |
| build | `cargo build --workspace` | PASS | — |
| type-check | — | SKIPPED | covered by lint and build |
| audit | — | SKIPPED | zero new dependencies; cargo-audit not installed in this environment |
