# spec-auditor (Round 1)

CLEAR

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-core/src/pivot.rs:1-95`, `crates/conjure-store/src/store.rs:540-615`, `crates/conjure-cli/src/main.rs:77` (`run_pivot`); `ac1_pivot_presets_and_explicit_coords_resolve_and_validate`, `ac1_store_set_get_clear_pivot_preserves_hash_and_populates_asset_meta`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-2 | Yes | `crates/conjure-export/src/lib.rs` (`export_bundle`, `MAX_EXTRUDE`, `MAX_PADDING`), `crates/conjure-export/src/manifest.rs:45-48`; `ac2_extrude_and_padding_duplicate_edges_and_keep_zero_byte_identical`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-3 | Yes | `crates/conjure-export/src/formats.rs:1-533` (`format_godot`, `.png.import`, `SpriteFrames`, `AtlasTexture`, `TileSet`); `ac3_godot_exports_animation_sprite_tileset_and_mixed_strip_deterministically`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-4 | Yes | `crates/conjure-export/src/formats.rs` (`format_aseprite`); `ac4_aseprite_exports_ordered_frames_durations_tags_and_pivot_slices`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-5 | Yes | `crates/conjure-export/src/formats.rs` (`format_unity`, `unity_hex32`); `ac5_unity_exports_deterministic_meta_yup_rects_and_normalized_pivots`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-6 | Yes | `crates/conjure-mcp/src/params.rs:147-218`, `crates/conjure-mcp/src/results.rs:96-107`, `crates/conjure-mcp/src/server.rs` (`conjure_set_pivot`, `conjure_export`); `ac6_mcp_set_pivot_and_engine_exports_return_inline_files_with_backcompat` |
| AC-7 | Yes | `crates/conjure-app/src/state.rs`, `crates/conjure-app/src/store_io.rs`, `crates/conjure-app/src/ui.rs`, `crates/conjure-app/src/session.rs`; `ac7_studio_pivot_controls_persist_and_export_formats_match_cli` |
| E-1 | Yes | `crates/conjure-core/src/pivot.rs:17-31,66-95`, `crates/conjure-store/src/store.rs:542-567`, `crates/conjure-mcp/src/params.rs:189-218`; `e1_pivot_spec_rejects_out_of_bounds_negative_and_unknown_presets`, `e1_to_e3_cli_rejects_invalid_pivots_card_hashes_bad_flags_and_unsafe_stems` |
| E-2 | Yes | `crates/conjure-export/src/lib.rs`, `crates/conjure-cli/src/main.rs:1456-1505`; `ac2_extrude_and_padding_duplicate_edges_and_keep_zero_byte_identical`, `e1_to_e3_cli_rejects_invalid_pivots_card_hashes_bad_flags_and_unsafe_stems` |
| E-3 | Yes | `crates/conjure-export/src/formats.rs:136-168` (`escape_godot_string`, `escape_yaml_scalar`), `crates/conjure-cli/src/main.rs`; `ac5_unity_exports_deterministic_meta_yup_rects_and_normalized_pivots`, `e1_to_e3_cli_rejects_invalid_pivots_card_hashes_bad_flags_and_unsafe_stems` |
| E-4 | Yes | `crates/conjure-export/src/formats.rs` (`format_godot` mixed-width `SpriteFrames` branch); `ac3_godot_exports_animation_sprite_tileset_and_mixed_strip_deterministically` |
| E-5 | Yes | `crates/conjure-mcp/src/results.rs:109`, `crates/conjure-mcp/src/server.rs` (`png_size_check`); `e5_mcp_export_refuses_extruded_scaled_png_over_8_mib_cap` |
| E-6 | Yes | `crates/conjure-app/src/ui.rs`, `crates/conjure-app/src/store_io.rs`; `e6_studio_hides_pivots_on_unsaved_preview_and_resets_cleanly_on_project_switch` |
| E-7 | Yes | `crates/conjure-store/src/store.rs:309-313` (`CREATE TABLE IF NOT EXISTS asset_pivots`); `e7_pre_0017_store_migrates_idempotently_with_default_pivots` |
