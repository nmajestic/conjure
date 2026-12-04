## consumer-1: `docs/reference/mcp.md` documents nonexistent `conjure_set_pivot` parameters
- **Where:** docs/reference/mcp.md:62
- **Problem:** The reference table lists `conjure_set_pivot` parameters as `x` (optional `i32`), `y` (optional `i32`), `preset` (optional), and `clear` (optional `bool`), but `SetPivotParams` in `crates/conjure-mcp/src/params.rs:3631-3639` actually takes `hash` and `pivot` (a preset string, `{ x, y }` object, or `null`/omitted to clear).
- **Fails when:** A user or MCP client follows `docs/reference/mcp.md` and passes `x`, `y`, `preset`, or `clear` to `conjure_set_pivot`; the `pivot` field is omitted, so the pivot is cleared instead of set.
- **Fix:** Update the `conjure_set_pivot` row in `docs/reference/mcp.md` to document `hash` and `pivot` (preset string `"top-left"` / `"center"` / `"bottom-center"`, `{"x", "y"}` object, or `null`/omitted to clear).
- **Severity (proposed):** should-fix
- **Confidence:** high

## consumer-2: Studio `export-extrude` and `export-padding` steppers have no labels
- **Where:** crates/conjure-app/src/ui.rs:1380
- **Problem:** `export_panel` renders `- <value> +` stepper buttons for `export-extrude` and `export-padding` without any text label indicating which control is extrude and which is padding.
- **Fails when:** A user opens the Export panel in Studio and sees two identical `- 0 +` steppers side-by-side with no way to tell them apart.
- **Fix:** Add `"extrude"` and `"padding"` labels next to their respective stepper controls in `export_panel`.
- **Severity (proposed):** should-fix
- **Confidence:** high

## consumer-3: `docs/reference/store.md` says `conjure pivot` prints nothing
- **Where:** docs/reference/store.md:175
- **Problem:** The CLI table in `docs/reference/store.md` states `conjure pivot` outputs `nothing`, whereas `run_pivot` in `crates/conjure-cli/src/main.rs:1399` prints the resolved full asset hash (`println!("{hash}")`).
- **Fails when:** A user or script relies on `docs/reference/store.md` expecting empty stdout from `conjure pivot`.
- **Fix:** Update the output column for `conjure pivot` in `docs/reference/store.md` to `the resolved asset hash`.
- **Severity (proposed):** nit
- **Confidence:** high
