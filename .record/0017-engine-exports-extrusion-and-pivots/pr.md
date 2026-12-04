# feat(export): add engine exports, tile extrusion, and per-asset pivots

## Summary
Adds per-asset `(x, y)` pivots (with `top-left`, `center`, and `bottom-center` presets) persisted in `.conjure/` without altering content-addressed hashes or pixel blobs, 0–4px border extrusion and 0–16px transparent cell padding on sheet exports, and deterministic engine-native export formats for Godot 4 (`.png.import` + `.tres` `SpriteFrames`/`AtlasTexture`/`TileSet`), Aseprite (JSON-array with `frameTags` & `slices`), and Unity (`.png.meta` `TextureImporter` with Y-up rects & normalized pivots) across `conjure-core`, `conjure-store`, `conjure-export`, `conjure-cli`, `conjure-mcp`, and `conjure-app` Studio.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | Per-asset pivots (`conjure pivot`, `show --meta`, `--clear`, `manifest.json` `origin`) | `ac1_pivot_presets_and_explicit_coords_resolve_and_validate`, `ac1_store_set_get_clear_pivot_preserves_hash_and_populates_asset_meta`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` | pass |
| AC-2 | 1px+ tile extrusion & padding with inner rects and pre-0017 `0,0` byte-identity | `ac2_extrude_and_padding_duplicate_edges_and_keep_zero_byte_identical` | pass |
| AC-3 | Godot 4 `.png.import` + `.tres` (`SpriteFrames`, `AtlasTexture`, `TileSet`, mixed strip) | `ac3_godot_exports_animation_sprite_tileset_and_mixed_strip_deterministically` | pass |
| AC-4 | Aseprite JSON-array with ordered frames, durations, `frameTags`, and pivot `slices` | `ac4_aseprite_exports_ordered_frames_durations_tags_and_pivot_slices` | pass |
| AC-5 | Unity `.png.meta` with deterministic `guid`, Y-up rects, and normalized pivots | `ac5_unity_exports_deterministic_meta_yup_rects_and_normalized_pivots` | pass |
| AC-6 | MCP `conjure_set_pivot` and `conjure_export` inline engine files & backcompat | `ac6_mcp_set_pivot_and_engine_exports_return_inline_files_with_backcompat` | pass |
| AC-7 | Studio Inspector Pivot controls and Export Format/Extrude/Padding controls | `ac7_studio_pivot_controls_persist_and_export_formats_match_cli` | pass |

## Checks
All automated checks passed on `844e210`: tests (`cargo test --workspace`), lint (`cargo clippy --workspace --all-targets -- -D warnings`), format (`cargo fmt --all -- --check`), type-check (covered by clippy and build), build (`cargo build --workspace`), skills (`bash scripts/check-skills.sh`), and Specflow rule checks. `audit` skipped (`cargo-audit` not installed locally and 0 dependencies changed).

## Review
3 rounds across 8 personas. Fixed before PR: 0 blocking, 2 should-fix (`F-1` MCP docs, `F-2` Studio stepper labels), 1 nit (`F-3` CLI pivot output docs).

## Follow-ups
- None.

## Record
`.record/0017-engine-exports-extrusion-and-pivots/`
