CLEAR

## AC check
| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-core/src/pivot.rs:1966-2060`, `crates/conjure-store/src/store.rs:4426-4491`, `crates/conjure-cli/src/main.rs:1174-1412`; tests `ac1_pivot_presets_and_explicit_coords_resolve_and_validate`, `ac1_store_set_get_clear_pivot_preserves_hash_and_populates_asset_meta`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-2 | Yes | `crates/conjure-export/src/lib.rs:2677-3068`, `crates/conjure-export/src/manifest.rs:3069-3092`; tests `ac2_extrude_and_padding_duplicate_edges_and_keep_zero_byte_identical`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-3 | Yes | `crates/conjure-export/src/formats.rs:2124-2662`, `crates/conjure-export/src/lib.rs:2680-3068`; tests `ac3_godot_exports_animation_sprite_tileset_and_mixed_strip_deterministically`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-4 | Yes | `crates/conjure-export/src/formats.rs:2124-2662`, `crates/conjure-export/src/lib.rs:2680-3068`; tests `ac4_aseprite_exports_ordered_frames_durations_tags_and_pivot_slices`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-5 | Yes | `crates/conjure-export/src/formats.rs:2124-2662`, `crates/conjure-export/src/lib.rs:2680-3068`; tests `ac5_unity_exports_deterministic_meta_yup_rects_and_normalized_pivots`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-6 | Yes | `crates/conjure-mcp/src/params.rs:3621-3692`, `crates/conjure-mcp/src/results.rs:3693-3716`, `crates/conjure-mcp/src/server.rs:3717-3936`; test `ac6_mcp_set_pivot_and_engine_exports_return_inline_files_with_backcompat` |
| AC-7 | Yes | `crates/conjure-app/src/session.rs:30-108`, `crates/conjure-app/src/state.rs:109-171`, `crates/conjure-app/src/store_io.rs:172-538`, `crates/conjure-app/src/ui.rs:539-818`; test `ac7_studio_pivot_controls_persist_and_export_formats_match_cli` |
