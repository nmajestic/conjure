# Verify: Usable studio shell, project switcher, and fixed desktop controls

- **Run:** 0002-studio-shell-and-controls

## Round 1 — 6fa12a7 — FAIL

| Check | Command | Status | Excerpt |
|---|---|---|---|
| clean-tree | `git status --porcelain` | PASS | |
| tests | `cargo test --workspace --offline` | FAIL | `studio_shell`: 4 failed (`ac1`, `ac6`, `e1`, `e2` — pre-selection asset list & `ac6` parity bug) |
| lint | `cargo clippy --workspace --all-targets --offline -- -D warnings` | PASS | 0 warnings |
| format | `cargo fmt --all -- --check` | PASS | |
| type-check | — | SKIPPED | N/A in plan: covered by clippy and build |
| build | `cargo build --workspace --offline` | PASS | |
| audit | `/home/nmajestic/.cargo/bin/cargo-audit audit --no-fetch` | PASS | pre-existing advisories only (`RUSTSEC-2026-0592` + 4 unmaintained warnings), no dep changes (`deps PASS`) |
| skills | `bash scripts/check-skills.sh` | PASS | PASS all skill checks |
| ac-tests | — | FAIL | 4 tests in `studio_shell.rs` failed |
| test-budget | — | PASS | 9 / 9 |
| frozen-tests | — | PASS | |
| deps | — | PASS | no manifest changes |
| hygiene | — | PASS | |
| secrets | pattern-scan | PASS | |

Sent to implement: `tests` (`.git/specflow/logs/0002/verify-r1-tests.log`) + user-approved `ac6` frozen test fix
