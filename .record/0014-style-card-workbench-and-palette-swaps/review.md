# Review: Style card workbench and palette swaps

- **Run:** 0014-style-card-workbench-and-palette-swaps
- **Verdict:** approved

## Round 1 — Full — master..HEAD

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | FINDINGS 1 |
| attacker | CLEAR (skipped: no security-sensitive surface) |
| performance | CLEAR (skipped: no hot-path/scale change) |
| reliability | CLEAR (skipped: no persistence/concurrency change) |
| maintainer | CLEAR (skipped: small/medium diff) |
| test-skeptic | CLEAR (skipped: no test-quality flags) |
| consumer | FINDINGS 1 |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | yes | `crates/conjure-core/src/palette.rs:1-290` (`parse_palette_with_filename`, index-`0` non-colliding transparent slot, dedup, `.gpl` names), `crates/conjure-cli/src/main.rs` (`conjure palette import`), `crates/conjure-core/tests/palette_and_swaps.rs` (`parse_palette_imports_hex_gpl_pal_with_non_colliding_transparent_and_dedup`), `crates/conjure-cli/tests/palette_and_swaps.rs` (`cli_palette_import_prints_json_and_saves_card_or_named_swap`) |
| AC-2 | yes | `crates/conjure-core/src/style.rs` (`StyleCard.swaps` with `skip_serializing_if = "BTreeMap::is_empty"` and swap validation), `crates/conjure-core/tests/palette_and_swaps.rs` (`style_card_swaps_preserve_empty_json_and_validate_named_swaps`), `crates/conjure-cli/tests/palette_and_swaps.rs` (`cli_palette_import_prints_json_and_saves_card_or_named_swap`) |
| AC-3 | yes | `crates/conjure-store/src/palette.rs` (`Store::resolve_palette_swap`), `crates/conjure-export/src/lib.rs` (`export_png_with_palette`, `export_manifest_with_palette`), `crates/conjure-export/src/manifest.rs` (`Manifest.palette_swap`), `crates/conjure-cli/src/main.rs` (`--palette-swap`), `crates/conjure-export/tests/palette_swap_export.rs` (`export_with_palette_swap_preserves_indices_and_records_manifest_swap`), `crates/conjure-cli/tests/palette_and_swaps.rs` (`cli_export_palette_swap_supports_named_card_and_file_overrides`) |
| AC-4 | yes | `crates/conjure-mcp/src/params.rs` (`ExportParams.palette_swap`), `crates/conjure-mcp/src/server.rs` (`conjure_export` swap wiring), `crates/conjure-mcp/tests/palette_swap_export.rs` (`mcp_export_supports_named_card_and_file_palette_swaps`) |
| AC-5 | yes | `crates/conjure-app/src/card_editor.rs` (`CardEditorState`), `crates/conjure-app/src/store_io.rs` (`start_edit_card`, `start_fork_card`, `save_edited_card`, `import_palette_into_editor`, `import_swap_into_editor`), `crates/conjure-app/src/ui.rs` (`card-inspector-edit`, `card-inspector-fork`, `card-editor`), `crates/conjure-app/tests/card_workbench_and_swaps.rs` (`studio_card_editor_and_fork_saves_new_card_preserving_original`) |
| AC-6 | yes | `crates/conjure-app/src/pixels.rs` (`compose_with_palette`), `crates/conjure-app/src/state.rs` (`ActivePaletteSwap`), `crates/conjure-app/src/store_io.rs` (`set_active_swap`, `compatible_swap_cards`), `crates/conjure-app/src/ui.rs` (`preview-palette-swap`), `crates/conjure-app/tests/card_workbench_and_swaps.rs` (`studio_palette_swap_preview_export_and_reset_on_project_or_card_switch`) |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| F-1 | should-fix | `crates/conjure-app/src/card_editor.rs:204-223` | `CardEditorState::add_color` appends a slot to `self.palette` without appending a corresponding slot to each `SwapDraft` in `self.swaps`, unlike `remove_color`, `move_color_up`, and `move_color_down`. | A style card with one or more swaps has a color added in the card editor; `to_style_card()` fails `StyleCard::validate()` on swap length mismatch and prevents saving. | In `CardEditorState::add_color`, append a matching `PaletteSlotDraft` (with a unique hex within each swap) to each `swap.palette` in `&mut self.swaps`. | bug-hunter-1 |
| F-2 | should-fix | `docs/reference/store.md:120-130` | States that `conjure palette import` without `--card` creates and saves a new `StyleCard`, and lists `RIFF` alongside `JASC-PAL` for `.pal`. | A user runs `conjure palette import palette.hex` expecting a saved `StyleCard` in `.conjure/` (actual behavior prints JSON to stdout without modifying `.conjure/`). | Update `docs/reference/store.md` to state that omitting `--card` prints the parsed palette entries as JSON without modifying `.conjure/`, and remove the `RIFF` mention for `.pal`. | consumer-1 |

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

**Result:** FINDINGS 2

## Round 2 — Fix — 90448ff..2266558

| Persona | Result | Notes |
|---|---|---|
| consumer | CLEAR | `F-2` fixed in `2057315` |
| bug-hunter | CLEAR | `F-1` disproved by `spec.md` `E-3` (`card_workbench_and_swaps.rs` explicitly tests `add_swap` + `add_color` length mismatch refusal) |

**Result:** CLEAR (approved)
