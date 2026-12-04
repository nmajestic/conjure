# Verify: Engine-specific exports (Godot, Aseprite, Unity), 1px tile extrusion & padding, and per-asset pivots

- **Run:** 0017-engine-exports-extrusion-and-pivots

## Round 1 — PASS

| Check | Status | Command / Note |
|---|---|---|
| tests | PASS | `cargo test --workspace` |
| lint | PASS | `cargo clippy --workspace --all-targets -- -D warnings` |
| format | PASS | `cargo fmt --all -- --check` |
| type-check | SKIPPED | covered by clippy and build |
| build | PASS | `cargo build --workspace` |
| audit | SKIPPED | `cargo-audit` not installed locally and 0 dependencies change |
| skills | PASS | `bash scripts/check-skills.sh` |
| clean-tree | PASS | — |
| frozen-tests | PASS | `dad56ef` (approved fixture fixes logged in `tests.md`) |
| deps | PASS | no manifest changes |
| hygiene | PASS | — |
| secrets | PASS | pattern-scan |
| ac-tests | PASS | 14 / 14 tests in `tests.md` |
| test-budget | PASS | 14 / 14 |

## Round 2 — PASS

| Check | Status | Command / Note |
|---|---|---|
| tests | PASS (FLAKY retry) | `cargo test --workspace` (pre-existing `httpmock` race passed on rerun) |
| lint | PASS | `cargo clippy --workspace --all-targets -- -D warnings` |
| format | PASS | `cargo fmt --all -- --check` |
| type-check | SKIPPED | covered by clippy and build |
| build | PASS | `cargo build --workspace` |
| audit | SKIPPED | `cargo-audit` not installed locally and 0 dependencies change |
| skills | PASS | `bash scripts/check-skills.sh` |
| clean-tree | PASS | — |
| frozen-tests | PASS | `dad56ef` (approved fixture fixes logged in `tests.md`) |
| deps | PASS | no manifest changes |
| hygiene | PASS | — |
| secrets | PASS | pattern-scan |
| ac-tests | PASS | 14 / 14 tests in `tests.md` |
| test-budget | PASS | 14 / 14 |
