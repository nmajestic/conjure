# fix(app): upgrade rune and use nearest-neighbor preview filtering

## Summary
Upgrades the pinned `anomalyco/rune` UI framework revision (and its required `[patch.crates-io]` overrides) from `1505f9210322e9bc75bf0f67c4134dde950fa9d2` to `49e88231aa09fdd9467d2febd2180b5c396ef8d6` and enables `ImageFilter::Nearest` on the desktop app's `"preview"` element. Upscaled pixel-art sprites and tilesets now render with crisp nearest-neighbor texel edges and exact palette/checkerboard colors instead of bilinearly blurred boundaries.

**Dependency notes (`docs/rules.md` §6):**
- Bumped `rune` and expanded `[patch.crates-io]` in `Cargo.toml` from 5 to 9 crates (`naga`, `sctk-adwaita`, `accesskit_atspi_common`, `accesskit_unix` added) to match Rune's vendored patches at `49e88231`.
- Added `png = "0.18"` to `crates/conjure-app` `[dev-dependencies]` (reusing `png 0.18.1` already locked via `conjure-export`; zero new transitive crates) to decode `--snap --crop preview` PNGs in `nearest_preview.rs`.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | 2×2 opaque 4-color sprite renders upscaled at `1×` zoom with 0 blurred boundary pixels | `ac1_upscaled_sprite_preview_has_crisp_nearest_edges` | pass |
| AC-2 | Workspace pins `anomalyco/rune` to `49e88231`, all checks pass, and `--snap` smoke succeeds | `ac2_workspace_pins_target_rune_revision` | pass |
| AC-3 | Transparent + opaque sprite shows checkerboard + exact palette across `1×`–`8×` with clamped zoom | `ac3_transparent_and_opaque_preview_crisp_across_zoom_levels` | pass |
| E-1 | Non-square `2×4` sprite preserves `1:2` aspect ratio and crisp nearest-neighbor edges | `e1_non_square_sprite_preserves_aspect_and_crisp_edges` | pass |

## Checks
All automated checks passed on `1ae7923` (verified at `b97d7ba`): tests (`cargo test --workspace`), lint (`cargo clippy --workspace --all-targets -- -D warnings`), format (`cargo fmt --all -- --check`), build (`cargo build --workspace`), audit (`cargo audit` — pre-existing `RUSTSEC-2026-0592` baseline only, 0 new vulnerabilities), and Specflow rule checks. `type-check` is N/A (covered by `clippy` and `build`); `skills` is N/A (`.agents/`, `scripts/`, and `AGENTS.md` unchanged).

## Review
1 round (Full) across all 8 personas: 8/8 `CLEAR`. Fixed before PR: 0 blocking, 0 should-fix, 0 nits.

## Follow-ups
- None.

## Record
`.record/0004-upgrade-rune-nearest-preview/`
