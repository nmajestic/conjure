# Tests: Upgrade Rune revision and enable crisp pixel-art preview scaling

- **Run:** 0004-upgrade-rune-nearest-preview
- **Frozen test commit:** 38a8d04
- **Frozen test files:** crates/conjure-app/tests/nearest_preview.rs
- **Budget:** 4 / 4
- **Baseline:** existing suite PASS (47 tests)

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `ac1_upscaled_sprite_preview_has_crisp_nearest_edges` | `crates/conjure-app/tests/nearest_preview.rs` | Bilinear texture filtering blurs adjacent contrasting pixels when upscaled | `found 55292 blurred interior pixels differing by >10 from all allowed colors` |
| AC-2 | `ac2_workspace_pins_target_rune_revision` | `crates/conjure-app/tests/nearest_preview.rs` | Workspace still pinned to old Rune revision `1505f921` instead of `49e88231` | `Cargo.toml must pin anomalyco/rune to 49e88231aa09fdd9467d2febd2180b5c396ef8d6` |
| AC-3 | `ac3_transparent_and_opaque_preview_crisp_across_zoom_levels` | `crates/conjure-app/tests/nearest_preview.rs` | Checkerboard/opaque boundaries blur across zoom levels or zoom fails to clamp | `zoom 1x: expected color [44, 44, 50] in 280x280 preview` |
| E-1 | `e1_non_square_sprite_preserves_aspect_and_crisp_edges` | `crates/conjure-app/tests/nearest_preview.rs` | Non-square `2×4` sprite distorts aspect ratio or blurs texel boundaries | `found 32480 blurred interior pixels differing by >10 from all allowed colors` |

## Stubs
| File | Signatures stubbed |
|---|---|

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
