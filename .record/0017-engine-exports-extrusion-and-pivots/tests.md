# Tests: Engine-specific exports (Godot, Aseprite, Unity), 1px tile extrusion & padding, and per-asset pivots

- **Run:** 0017-engine-exports-extrusion-and-pivots
- **Frozen test commit:** dad56ef
- **Frozen test files:** `crates/conjure-core/tests/pivot_spec.rs`, `crates/conjure-store/tests/pivot_store.rs`, `crates/conjure-export/tests/engine_exports_and_extrusion.rs`, `crates/conjure-cli/tests/engine_exports_and_pivots.rs`, `crates/conjure-mcp/tests/engine_exports_and_pivots.rs`, `crates/conjure-app/tests/studio_pivots_and_exports.rs`
- **Budget:** 14 / 14
- **Baseline:** existing suite PASS (known `httpmock` flake `ac4_critique_approved_invalid_kept_and_skipped_on_fallback` passed on retry)

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `ac1_pivot_presets_and_explicit_coords_resolve_and_validate` | `crates/conjure-core/tests/pivot_spec.rs` | Unimplemented/incorrect preset parsing, coordinate resolution, bounds validation, or JSON roundtrip | `parse_pivot_spec` stub returns `Err` |
| E-1 | `e1_pivot_spec_rejects_out_of_bounds_negative_and_unknown_presets` | `crates/conjure-core/tests/pivot_spec.rs` | Missing rejection of out-of-bounds, negative, malformed, or unknown preset pivot inputs | Passes against `Err` stub (negative-input check) |
| AC-1, E-1 | `ac1_store_set_get_clear_pivot_preserves_hash_and_populates_asset_meta` | `crates/conjure-store/tests/pivot_store.rs` | Pivot persistence mutating asset hashes/pixels, `AssetMeta.pivot` mismatch, or `clear_pivot`/`delete_asset` failures | `get_pivot` stub returns `Err` |
| E-7 | `e7_pre_0017_store_migrates_idempotently_with_default_pivots` | `crates/conjure-store/tests/pivot_store.rs` | Non-idempotent `asset_pivots` migration or data/hash/metadata loss when reopening pre-0017 SQLite stores | `get_pivot` stub returns `Err` |
| AC-2, E-2 | `ac2_extrude_and_padding_duplicate_edges_and_keep_zero_byte_identical` | `crates/conjure-export/tests/engine_exports_and_extrusion.rs` | Missing/incorrect edge extrusion, transparent gutter padding, zero-extrude byte-identity, or out-of-range/pixel-cap validation | `export_bundle` stub returns `Err` |
| AC-3, E-4 | `ac3_godot_exports_animation_sprite_tileset_and_mixed_strip_deterministically` | `crates/conjure-export/tests/engine_exports_and_extrusion.rs` | Missing/non-deterministic `.png.import`/`.tres` generation across Godot `SpriteFrames`, `AtlasTexture`, `TileSet`, and mixed-width `StripHorizontal` | `export_bundle` stub returns `Err` |
| AC-4 | `ac4_aseprite_exports_ordered_frames_durations_tags_and_pivot_slices` | `crates/conjure-export/tests/engine_exports_and_extrusion.rs` | Frame-order, duration, `frameTags` repeat/bounds, or scaled pivot `slices` mismatches in Aseprite JSON-array output | `export_bundle` stub returns `Err` |
| AC-5, E-3 | `ac5_unity_exports_deterministic_meta_yup_rects_and_normalized_pivots` | `crates/conjure-export/tests/engine_exports_and_extrusion.rs` | Non-deterministic/invalid GUIDs, missing `TextureImporter` fields, Y-up rect/normalized pivot math errors, or unescaped frame names | `export_bundle` stub returns `Err` |
| AC-1..AC-5 | `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` | `crates/conjure-cli/tests/engine_exports_and_pivots.rs` | Regressions in `conjure pivot` / `show --meta` / `--clear`, extruded+padded PNGs & manifests, and `godot`/`aseprite`/`unity` CLI exports | `conjure pivot` not yet wired in CLI |
| E-1..E-3 | `e1_to_e3_cli_rejects_invalid_pivots_card_hashes_bad_flags_and_unsafe_stems` | `crates/conjure-cli/tests/engine_exports_and_pivots.rs` | Missing exit-2 validation or premature `--out` dir creation for invalid pivots, card hashes, bad flags, and unsafe stems | Passes against exit-2 unknown command/flag |
| AC-6, E-1 | `ac6_mcp_set_pivot_and_engine_exports_return_inline_files_with_backcompat` | `crates/conjure-mcp/tests/engine_exports_and_pivots.rs` | Regressions in `conjure_set_pivot` persistence/validation and `conjure_export` inline engine files vs default `{ png_base64, manifest }` | `conjure_set_pivot` tool not yet registered |
| E-5 | `e5_mcp_export_refuses_extruded_scaled_png_over_8_mib_cap` | `crates/conjure-mcp/tests/engine_exports_and_pivots.rs` | Missing 8 MiB inline PNG cap enforcement or stray file writes on oversized extruded MCP exports | `format`/`extrude` not yet wired in `conjure_export` |
| AC-7 | `ac7_studio_pivot_controls_persist_and_export_formats_match_cli` | `crates/conjure-app/tests/studio_pivots_and_exports.rs` | Studio pivot controls failing to persist/reload or Studio Godot/Aseprite/Unity exports diverging from `export_bundle` | `pivot-bottom-center` UI & `get_pivot` stubbed |
| E-6 | `e6_studio_hides_pivots_on_unsaved_preview_and_resets_cleanly_on_project_switch` | `crates/conjure-app/tests/studio_pivots_and_exports.rs` | Pivot widgets appearing/writing on unsaved previews or stale pivot/export state bleeding across `open_project` | `open_project` / `export` panel not yet wired |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-core/src/pivot.rs` | `Pivot`, `PivotPreset`, `parse_pivot_spec` |
| `crates/conjure-store/src/store.rs` | `AssetMeta.pivot`, `Store::{set_pivot, clear_pivot, get_pivot, get_pivots}` |
| `crates/conjure-export/src/manifest.rs` | `ManifestImage.{extrude, padding}` |
| `crates/conjure-export/src/lib.rs` | `MAX_EXTRUDE`, `MAX_PADDING`, `ExportFormat`, `ExportBundleOpts`, `ExportFile`, `ExportBundle`, `export_bundle` |
| `crates/conjure-app/src/state.rs` | `ExportPanel.{format, extrude, padding}`, `AppState.selected_pivot` |
| `crates/conjure-app/src/store_io.rs` | `set_selected_pivot`, `set_selected_pivot_preset`, `adjust_selected_pivot` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-04 | `crates/conjure-store/tests/pivot_store.rs` | Use 6-digit hex palette, distinct pixel patterns across sprite/anim_frames, and `save_assets_with_provenance` for prompt | Existing `StyleCard` / BLAKE3 / provenance contract in test fixtures | `d5233c7` |
| 2026-12-04 | `crates/conjure-cli/tests/engine_exports_and_pivots.rs` | Use `conjure save` for animation, parse `show --meta` as JSON, remove nonexistent `--name` flag, use `../escape`/`.hidden` asset names for E-3, use valid palette indices `0..=3` | Existing CLI subcommand/flag/output contract in test fixtures | `d5233c7`, `41449c2` |
| 2026-12-04 | `crates/conjure-mcp/tests/engine_exports_and_pivots.rs` | Use `conjure_save_card`/`conjure_save` schemas, omit nonexistent `name` on `conjure_export`, use 32-color card in `e5` | Existing MCP tool parameter schemas and deflate compression in test fixtures | `d5233c7` |
