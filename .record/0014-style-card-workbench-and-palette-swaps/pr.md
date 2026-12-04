# feat: style card workbench, palette import, and zero-cost palette swaps

## Summary
Adds standard `.hex` (Lospec), `.gpl` (GIMP), and `.pal` (JASC-PAL) palette file import (`conjure palette import`) with automatic non-colliding index-`0` transparent slot synthesis and deduplication. Extends `StyleCard` with optional named swap palettes (`swaps`, omitted from JSON when empty for byte-identical pre-0014 hashes) and adds zero-cost palette-swapped PNG/manifest export across `conjure-export`, `conjure export --palette-swap`, and MCP `conjure_export` (`palette_swap`). Adds an inline Style Card editor, fork/clone, palette/swap import, and live Asset Preview palette swap selector + export in `conjure-app`.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | `.hex`/`.gpl`/`.pal` import prepends non-colliding index-`0` transparent slot, deduplicates, preserves `.gpl` names, and `--card` saves a new card | `parse_palette_imports_hex_gpl_pal_with_non_colliding_transparent_and_dedup`, `cli_palette_import_prints_json_and_saves_card_or_named_swap` | pass |
| AC-2 | Empty `swaps` preserves canonical JSON/hash; named swaps round-trip and validate | `style_card_swaps_preserve_empty_json_and_validate_named_swaps`, `cli_palette_import_prints_json_and_saves_card_or_named_swap` | pass |
| AC-3 | `conjure export --palette-swap` (named swap, card prefix, `.hex` file) preserves `IDAT` indices, swaps `PLTE`, preserves `tRNS`, and sets `manifest.palette_swap` | `export_with_palette_swap_preserves_indices_and_records_manifest_swap`, `cli_export_palette_swap_supports_named_card_and_file_overrides` | pass |
| AC-4 | MCP `conjure_export` `palette_swap` matches CLI PNG/manifest output | `mcp_export_supports_named_card_and_file_palette_swaps` | pass |
| AC-5 | Studio inline Style Card editor & fork saves new card without mutating original card or assets | `studio_card_editor_and_fork_saves_new_card_preserving_original` | pass |
| AC-6 | Studio Asset Preview **Palette swap** selector re-renders & exports swapped sheet with zero store writes | `studio_palette_swap_preview_export_and_reset_on_project_or_card_switch` | pass |

## Checks
All automated checks passed on `2266558`: tests (`cargo test --workspace`), lint (`cargo clippy --workspace --all-targets -- -D warnings`), format (`cargo fmt --all -- --check`), build (`cargo build --workspace`), skills (`bash scripts/check-skills.sh`), and Specflow rule checks. `type-check` is covered by clippy/build; `audit` skipped locally (`cargo-audit` not installed; zero new external dependencies).

## Review
2 rounds across applicable personas. Fixed before PR: 0 blocking, 1 should-fix (`docs/reference/store.md` `palette import` behavior), 0 nits (`F-1` disproved by `E-3` test coverage).

## Follow-ups
- None.

## Record
`.record/0014-style-card-workbench-and-palette-swaps/`
