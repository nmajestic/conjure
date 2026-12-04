# Tests: Style card workbench, palette file import, and zero-cost palette swaps

- **Run:** 0014-style-card-workbench-and-palette-swaps
- **Frozen test commit:** 9f6daf8
- **Frozen test files:** crates/conjure-core/tests/palette_and_swaps.rs,crates/conjure-export/tests/palette_swap_export.rs,crates/conjure-cli/tests/palette_and_swaps.rs,crates/conjure-mcp/tests/palette_swap_export.rs,crates/conjure-app/tests/card_workbench_and_swaps.rs
- **Budget:** 13 / 13
- **Baseline:** existing suite PASS

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1, E-2 | `parse_palette_imports_hex_gpl_pal_with_non_colliding_transparent_and_dedup` | `crates/conjure-core/tests/palette_and_swaps.rs` | Colliding `#000000` at index 0, duplicate hexes not collapsed, or lost `.gpl` names | `todo!()` in `parse_palette_with_filename` |
| E-1 | `parse_palette_rejects_empty_malformed_and_oversized_files` | `crates/conjure-core/tests/palette_and_swaps.rs` | Empty, malformed `.hex`/`.gpl`/`.pal`, or >31 opaque color files accepted | `todo!()` in `parse_palette` |
| AC-2, E-3 | `style_card_swaps_preserve_empty_json_and_validate_named_swaps` | `crates/conjure-core/tests/palette_and_swaps.rs` | Empty `swaps` breaks canonical JSON/hash or invalid named swaps pass `validate()` | `todo!()` / missing swap validation |
| AC-3 | `export_with_palette_swap_preserves_indices_and_records_manifest_swap` | `crates/conjure-export/tests/palette_swap_export.rs` | Swapped export alters `IDAT` indices, drops `tRNS`, or omits `manifest.palette_swap` | `todo!()` in `export_png_with_palette` |
| E-4, E-5 | `export_with_palette_swap_validates_used_pixel_indices` | `crates/conjure-export/tests/palette_swap_export.rs` | Out-of-bounds pixel index exported silently or valid shorter ad-hoc swap rejected | `todo!()` in `export_png_with_palette` |
| AC-1, AC-2, E-3 | `cli_palette_import_prints_json_and_saves_card_or_named_swap` | `crates/conjure-cli/tests/palette_and_swaps.rs` | `conjure palette import` fails to print JSON, save card, or validate `--as-swap` | `unknown command "palette"` |
| AC-3 | `cli_export_palette_swap_supports_named_card_and_file_overrides` | `crates/conjure-cli/tests/palette_and_swaps.rs` | `conjure export --palette-swap` fails on named swap, card prefix, or `.hex` file | `--palette-swap` not wired |
| E-1, E-4 | `cli_palette_import_and_export_reject_invalid_inputs` | `crates/conjure-cli/tests/palette_and_swaps.rs` | Invalid palette file or out-of-range swap exits 0 or writes partial files | `palette` / `--palette-swap` unimplemented |
| AC-4 | `mcp_export_supports_named_card_and_file_palette_swaps` | `crates/conjure-mcp/tests/palette_swap_export.rs` | `conjure_export` `palette_swap` diverges from CLI PNG/manifest output | `palette_swap` ignored in `conjure_export` |
| E-4, E-5 | `mcp_export_validates_palette_swap_and_pixel_index_bounds` | `crates/conjure-mcp/tests/palette_swap_export.rs` | `conjure_export` fails to return `isError: true` on bad/short swap | `palette_swap` ignored in `conjure_export` |
| AC-5 | `studio_card_editor_and_fork_saves_new_card_preserving_original` | `crates/conjure-app/tests/card_workbench_and_swaps.rs` | Studio fork/edit mutates original card or fails to save new card | missing `card-inspector-fork` / `todo!()` |
| E-6, E-3 | `studio_card_editor_rejects_invalid_edits_and_keeps_draft` | `crates/conjure-app/tests/card_workbench_and_swaps.rs` | Invalid edits close editor, lose draft, or write to `.conjure/` | missing `card-inspector-edit` / `todo!()` |
| AC-6, E-7 | `studio_palette_swap_preview_export_and_reset_on_project_or_card_switch` | `crates/conjure-app/tests/card_workbench_and_swaps.rs` | Preview swap mutates store, fails to re-render/export, or leaks across projects | missing `preview-swap-named-night` / `todo!()` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-core/src/palette.rs` | `PaletteFormat`, `detect_palette_format`, `parse_palette`, `parse_palette_with_filename`, `validate_palette_entries`, `validate_palette_for_assets`, `max_palette_index` |
| `crates/conjure-core/src/style.rs` | `StyleCard.swaps`, `StyleCard::with_palette`, `StyleCard::fork_copy` |
| `crates/conjure-store/src/palette.rs` | `MAX_PALETTE_FILE_BYTES`, `ResolvedPaletteSwap`, `read_palette_file`, `Store::resolve_palette_swap` |
| `crates/conjure-export/src/manifest.rs` | `Manifest.palette_swap` |
| `crates/conjure-export/src/lib.rs` | `PaletteSwapRef`, `export_png_with_palette`, `export_manifest_with_palette` |
| `crates/conjure-mcp/src/params.rs` | `ExportParams.palette_swap` |
| `crates/conjure-app/src/card_editor.rs` | `PaletteSlotDraft`, `SwapDraft`, `CardEditorState` + methods |
| `crates/conjure-app/src/pixels.rs` | `palette_entries_rgba`, `compose_rgba_with_palette`, `compose_with_palette` |
| `crates/conjure-app/src/state.rs` | `ActivePaletteSwap`, `AppState.card_editor`, `AppState.active_swap`, `AppState.preview_max_index` |
| `crates/conjure-app/src/store_io.rs` | `start_edit_card`, `start_fork_card`, `cancel_edit_card`, `save_edited_card`, `import_palette_into_editor`, `import_swap_into_editor`, `set_active_swap`, `compatible_swap_cards` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-03 | `crates/conjure-app/tests/card_workbench_and_swaps.rs` (all 3 tests) | Add `rt.invalidate(); rt.frame(1.0 / 60.0);` after direct `rt.state` mutations and advance frame in `press_key`; assert `slime_a.json` / `slime_a.png` instead of `manifest.json` / `spritesheet.png` | Fix Rune retained UI tree invalidation and match Conjure's `<first_asset_stem>.{png,json}` export naming contract | `b7722c4` |
| 2026-12-04 | `crates/conjure-cli/tests/palette_and_swaps.rs` (`save_card`, `save_asset`, `cli_export_palette_swap_supports_named_card_and_file_overrides`) | Parse `card_hash`/`asset_hashes[0]` from JSON output, pass `Vec<Asset>` to `conjure save`, and read `hero_idle.{png,json}` | Fix Stage 3 test fixture JSON shape and match Conjure's `<first_asset_stem>.{png,json}` export naming contract | `4c19ff5` |
