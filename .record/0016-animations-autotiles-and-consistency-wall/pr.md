## Summary
- Add first-class `AssetKind::Animation { size, frames, fps, looping }` across `conjure-core`, `conjure-store` (`asset_animations` table + idempotent migration), `conjure-export` (`manifest.animation`), `conjure-cli`, and `conjure-mcp`.
- Add frame-0-anchored sequential animation generation with per-frame repair and deterministic fallback in `conjure-agent`.
- Add optional `AutotileLayout` (`seamless`, `grid_3x3`) on `AssetKind::Tileset` and `DiagnosticCode::SeamMismatch` opposite-edge continuity checks in `verify_quality`.
- Add cohesive pack generation (`conjure pack` + `conjure_agent::run_pack`) chaining up to 2 earlier pack assets as reference exemplars and grouping saved assets into `--set`.
- Add Studio inline Animation Player (Play/Pause, Step Prev/Next, FPS `4/8/12/16/24`, Loop/Ping-Pong, Onion-skin), `animation` Generate mode, and Consistency Wall view (`Wall` toggle) in `conjure-app`.
- Update `docs/reference/{store,export,mcp,desktop-app}.md` and `README.md`.

## Acceptance criteria
- [x] AC-1: `AssetKind::Animation` expand, verify, store (`kind = "animation"`, `<name>#0..N-1`, `fps`/`looping`), and `manifest.animation` export parity (omitted for non-animations).
- [x] AC-2: Frame-0-anchored sequential animation generation with repair turns and per-frame deterministic fallback.
- [x] AC-3: `AutotileLayout` (`seamless`, `grid_3x3`) seam verification emitting `DiagnosticCode::SeamMismatch` naming tile indices and edge pairs, skipped when omitted.
- [x] AC-4: `conjure pack` sequential generation, exemplar chaining, `--set` grouping, and structured JSON summary.
- [x] AC-5: Studio inline Animation Player (`dt` playback, step, FPS presets, Loop/Ping-Pong, Onion-skin, zero store writes).
- [x] AC-6: Studio Consistency Wall side-by-side grid sharing zoom, backdrop, pixel grid, and palette swap with click-to-select.
- [x] AC-7: Studio Generate cockpit `animation` mode preview + CLI/MCP `validate`, `expand`, `save`, `export` animation parity.

## Checks
- `cargo test --workspace` — PASS (all existing + 14 frozen tests)
- `cargo clippy --workspace --all-targets -- -D warnings` — PASS
- `cargo fmt --all -- --check` — PASS
- `cargo build --workspace` — PASS
- `bash scripts/check-skills.sh` — PASS

## Review
- Round 1 (Full): 3 findings (`F1` blocking, `F2`/`F3` should-fix) — fixed.
- Round 2 (Fix): 3/3 personas CLEAR.
- Round 3 (Final Full): 8/8 personas CLEAR (`Verdict: approved`).

## Follow-ups
- None.

## Record
- `.record/0016-animations-autotiles-and-consistency-wall/`
