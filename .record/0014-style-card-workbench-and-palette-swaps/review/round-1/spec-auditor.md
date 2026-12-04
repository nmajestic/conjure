# Review: spec-auditor (Round 1)

## AC check

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-core/src/palette.rs:1-290` (`parse_palette_with_filename`, index-`0` non-colliding transparent slot, dedup, `.gpl` names), `crates/conjure-cli/src/main.rs` (`conjure palette import`), `crates/conjure-core/tests/palette_and_swaps.rs` (`parse_palette_imports_hex_gpl_pal_with_non_colliding_transparent_and_dedup`), `crates/conjure-cli/tests/palette_and_swaps.rs` (`cli_palette_import_prints_json_and_saves_card_or_named_swap`) |
| AC-2 | Yes | `crates/conjure-core/src/style.rs` (`StyleCard.swaps` with `skip_serializing_if = "BTreeMap::is_empty"` and swap validation), `crates/conjure-core/tests/palette_and_swaps.rs` (`style_card_swaps_preserve_empty_json_and_validate_named_swaps`), `crates/conjure-cli/tests/palette_and_swaps.rs` (`cli_palette_import_prints_json_and_saves_card_or_named_swap`) |
| AC-3 | Yes | `crates/conjure-store/src/palette.rs` (`Store::resolve_palette_swap`), `crates/conjure-export/src/lib.rs` (`export_png_with_palette`, `export_manifest_with_palette`), `crates/conjure-export/src/manifest.rs` (`Manifest.palette_swap`), `crates/conjure-cli/src/main.rs` (`--palette-swap`), `crates/conjure-export/tests/palette_swap_export.rs` (`export_with_palette_swap_preserves_indices_and_records_manifest_swap`), `crates/conjure-cli/tests/palette_and_swaps.rs` (`cli_export_palette_swap_supports_named_card_and_file_overrides`) |
| AC-4 | Yes | `crates/conjure-mcp/src/params.rs` (`ExportParams.palette_swap`), `crates/conjure-mcp/src/server.rs` (`conjure_export` swap wiring), `crates/conjure-mcp/tests/palette_swap_export.rs` (`mcp_export_supports_named_card_and_file_palette_swaps`) |
| AC-5 | Yes | `crates/conjure-app/src/card_editor.rs` (`CardEditorState`), `crates/conjure-app/src/store_io.rs` (`start_edit_card`, `start_fork_card`, `save_edited_card`, `import_palette_into_editor`, `import_swap_into_editor`), `crates/conjure-app/src/ui.rs` (`card-inspector-edit`, `card-inspector-fork`, `card-editor`), `crates/conjure-app/tests/card_workbench_and_swaps.rs` (`studio_card_editor_and_fork_saves_new_card_preserving_original`) |
| AC-6 | Yes | `crates/conjure-app/src/pixels.rs` (`compose_with_palette`), `crates/conjure-app/src/state.rs` (`ActivePaletteSwap`), `crates/conjure-app/src/store_io.rs` (`set_active_swap`, `compatible_swap_cards`), `crates/conjure-app/src/ui.rs` (`preview-palette-swap`), `crates/conjure-app/tests/card_workbench_and_swaps.rs` (`studio_palette_swap_preview_export_and_reset_on_project_or_card_switch`) |

All edge cases (`E-1` through `E-7`), planned interfaces in `plan.md`, and documentation updates (`docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, `docs/reference/desktop-app.md`, `README.md`) are implemented with no untraced scope or non-goals.

CLEAR
