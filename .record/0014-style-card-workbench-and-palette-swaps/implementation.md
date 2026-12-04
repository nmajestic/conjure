# Implementation: Style card workbench, palette file import, and zero-cost palette swaps

- **Run:** 0014-style-card-workbench-and-palette-swaps
- **Plan:** plan.md (approved, r1)

## Tasks
| ID | Commit | Status | Notes |
|---|---|---|---|
| T1 | `e9d12ab` | DONE | Pure `.hex`/`.gpl`/`.pal` parser, index-`0` synthesis, `StyleCard.swaps` |
| T2 | `39475a8` | DONE | Bounded palette file reader (`64 KiB`) and `Store::resolve_palette_swap` |
| T3 | `92e41de` | DONE | `Manifest.palette_swap`, `export_png_with_palette`, `export_manifest_with_palette` |
| T4 | `cf2c811` | DONE | `conjure palette import` and `conjure export --palette-swap` |
| T5 | `c8d3733` | DONE | `ExportParams.palette_swap` and `conjure_export` swap wiring |
| T6 | `a70c7f4` | DONE | Studio `CardEditorState`, fork/clone, palette/swap import, `ActivePaletteSwap` |
| T7 | `a4fff05` | DONE | Updated `docs/reference/{store,export,mcp,desktop-app}.md` and `README.md` |

## Fixes
| ID | Commit | Trigger | Summary |
|---|---|---|---|
| F1 | `9272eec` | Wave 2 check | Preserve ambiguous prefix error in `Store::resolve_palette_swap` |
| F2 | `61e9b7e` | Wave 3 check | Use `fork_copy` naming, non-colliding `add_color`, inline card editor mode |
| F3 | `b7722c4` | Wave 3 check | Approved frozen-test harness fix (`rt.invalidate()`, `slime_a.{png,json}`) |

## Follow-ups
- None.
