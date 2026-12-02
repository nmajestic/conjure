## Summary
- Added `DrawSpec` layered pixel DSL (`sprite_draw` / `tileset_draw` in `conjure-core::compact` and `conjure-core::draw`) with primitives (`fill`, `rect`, `ellipse`, `line`, `polygon`, `flood_fill`, `pixel`, `patch`), symmetry (`mirror_x`/`mirror_y`), `auto_shade`, `auto_outline`, and `overlay`.
- Added `verify_quality()` and four pixel-art `DiagnosticCode`s (`empty_asset`, `monochrome_asset`, `duplicate_tile`, `missing_outline`) in `conjure-core::verify`.
- Replaced random-noise offline `conjure_core::generate()` with deterministic procedural `DrawCanvas` sprite and tileset synthesis.
- Updated `conjure_agent::prompt` to advertise `sprite_draw`/`tileset_draw` and added opt-in `GenOpts.check_quality` quality repair in `conjure_agent::gen`.
- Documented `DrawSpec`, `verify_quality`, and procedural `generate()` in `docs/architecture.md`.

## Acceptance criteria
- AC-1..AC-6 and E-1..E-6 covered by `crates/conjure-core/tests/draw_spec_and_verifier.rs` and `crates/conjure-agent/tests/draw_spec_and_quality.rs`.

## Checks
- `cargo test --workspace` — PASS
- `cargo clippy --workspace --all-targets -- -D warnings` — PASS
- `cargo fmt --all -- --check` — PASS
- `cargo build --workspace` — PASS
- `bash scripts/check-skills.sh` — PASS

## Review
- Round 1 findings fixed in `40f640b`; Round 2 approved with `NO FINDINGS` across all 5 targeted personas.

## Follow-ups
- Part 3 of 9 (`0011-structured-gen-critique-and-bench`) after this PR merges.

## Record
- `.record/0010-draw-spec-and-smart-verifier/`
