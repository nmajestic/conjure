## Summary
- Fix `card_system_prompt` in `conjure-agent` to list valid `style.outline` enum values (`"none" | "one" | "two" | "heavy"`).
- Generalize `.opencode/opencode.json` `agents.conjure.system` to be schema-agnostic JSON-only while preserving all 4 `"deny"` tool permissions.
- Add an explicit index-0 `"transparent"` (`#000000`) slot to `gameboy-4color` in `conjure-core` so all 4 Game Boy shades (`1..=4`) render and export opaque.
- Upgrade `CompactSpec::expand` to collect all row/tile/char/palette defects in one pass (capped at 20 + summary line, preserving single-defect messages).
- Upgrade `conjure_core::repair` to preserve 2D `(x, y)` coordinates on coherent buffers and clamp out-of-bounds palette indices to `palette_len - 1`.
- Pool `reqwest::Client` via `OnceLock` in `conjure-inference`, parallelize `discover()` preserving input URL order, and run studio `GenCommand::Discover` asynchronously with `tokio::join!` so generation and cancellation are never blocked.

## Acceptance criteria
- [x] AC-1: `card_system_prompt` lists valid `style.outline` enum values and succeeds on attempt 0 (`crates/conjure-agent/tests/reliability_pack.rs`)
- [x] AC-2: Embedded OpenCode `conjure` config is schema-agnostic and denies all tools (`crates/conjure-inference/tests/reliability_pack.rs`)
- [x] AC-3: `gameboy-4color` has 5 palette entries with index-0 transparent and 4 opaque Game Boy shades (`crates/conjure-core/tests/reliability_pack.rs`, `crates/conjure-app/tests/reliability_pack.rs`)
- [x] AC-4: `expand` collects all defects in one pass and repair turns include them (`crates/conjure-core/tests/reliability_pack.rs`, `crates/conjure-agent/tests/reliability_pack.rs`)
- [x] AC-5: `repair` preserves 2D coordinates and clamps out-of-bounds indices (`crates/conjure-core/tests/reliability_pack.rs`)
- [x] AC-6: `discover` probes concurrently in input order and studio discovery does not block generation (`crates/conjure-inference/tests/reliability_pack.rs`, `crates/conjure-app/tests/reliability_pack.rs`)

## Checks
- `tests`: `cargo test --workspace` — PASS (including 11 new frozen tests)
- `lint`: `cargo clippy --workspace --all-targets -- -D warnings` — PASS
- `format`: `cargo fmt --all -- --check` — PASS
- `build`: `cargo build --workspace` — PASS
- `audit`: `cargo audit` — PASS (pre-existing `RUSTSEC-2026-0592` on `url 2.5.8` only; zero new deps)
- `skills`: `bash scripts/check-skills.sh` — PASS

## Review
Round 1 Full across all 8 personas: 8/8 `CLEAR`, `Verdict: approved` (`.record/0009-reliability-and-bugfix-pack/review.md`).

## Follow-ups
- Part 2 of 9: Run `0010-draw-spec-and-smart-verifier` (`DrawSpec` layered pixel DSL, richer pixel-art verifier `DiagnosticCode`s, and procedural offline fallback).

## Record
- [spec](.record/0009-reliability-and-bugfix-pack/spec.md)
- [plan](.record/0009-reliability-and-bugfix-pack/plan.md)
- [tests](.record/0009-reliability-and-bugfix-pack/tests.md)
- [implementation](.record/0009-reliability-and-bugfix-pack/implementation.md)
- [verify](.record/0009-reliability-and-bugfix-pack/verify.md)
- [review](.record/0009-reliability-and-bugfix-pack/review.md)
