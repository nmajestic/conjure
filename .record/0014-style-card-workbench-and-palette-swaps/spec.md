# Spec: Style card workbench, palette file import, and zero-cost palette swaps

- **Run:** 0014-style-card-workbench-and-palette-swaps
- **Type:** feat
- **Scale:** L
- **Issue:** none
- **Status:** approved

## Problem
Conjure's indexed-pixel architecture makes palettes first-class contracts, yet editing a style card or recoloring assets still hits three workflow walls:
1. **Read-only Style Cards in Studio:** Developers can generate or inspect style cards, but cannot tweak palette colors, reorder/add/remove slots, edit grid/style tokens, or fork an existing card into a variant without hand-editing raw JSON and calling `conjure save-card`.
2. **No standard palette file import:** Curated pixel-art palettes from Lospec (`.hex`), GIMP (`.gpl`), and JASC-PAL (`.pal`) cannot be imported directly into a style card or CLI workflow.
3. **No zero-cost palette swaps:** Because stored assets hold palette indices (`0..N`), producing day/night, elemental, or faction recolors requires zero model calls and zero pixel edits—yet neither export, CLI, MCP, nor Studio supports named swap palettes or ad-hoc palette-swapped previews and exports.

## Scope & Behavior
1. **Standard palette file import (`.hex`, `.gpl`, `.pal`):**
   - Support importing three standard text palette formats:
     - **Lospec `.hex`:** one 6-digit hex color per line (with or without leading `#`, ignoring blank lines and `#`-prefixed comments only when not a valid 6-digit hex color, or `//` comments).
     - **GIMP `.gpl`:** `GIMP Palette` header, optional metadata lines (`Name:`, `Columns:`, `#` comments), followed by `R G B [optional color name]` rows (`0..=255`).
     - **JASC-PAL `.pal`:** 3-line header (`JASC-PAL`, `0100`, `<count>`) followed by `<count>` `R G B` rows (`0..=255`).
   - Format detection uses the file extension when provided (`.hex`, `.gpl`, `.pal`, case-insensitive) or content header (`GIMP Palette`, `JASC-PAL`, otherwise `.hex`).
   - **Index-`0` transparency & deduplication rules:**
     - Automatically prepend a dedicated index-`0` `transparent` slot so none of the imported visible colors are lost to transparency.
     - Choose `#000000` for index `0` when `#000000` is not among the imported colors; if `#000000` is present in the imported colors, pick a deterministic non-colliding hex (such as `#010001`, incrementing if needed) so `#000000` remains an opaque color at index ≥ `1` with zero duplicate-hex errors.
     - Collapse duplicate imported hex colors (case-insensitive), preserving first occurrence order.
     - Preserve color names from `.gpl` rows when non-empty; assign deterministic names (such as `color_1`, `color_2`, …) to unnamed entries.
     - Reject empty files, malformed headers/rows, out-of-range RGB values (`> 255`), mismatched JASC-PAL counts, or files with more than `31` unique imported colors (which would exceed the 32-color palette maximum once index `0` is prepended) with an actionable error.
   - **CLI command (`conjure palette import`):**
     - `conjure palette import <file>` prints the parsed palette entries as JSON (index-`0` transparent slot + imported colors).
     - `conjure palette import <file> --card <hash-or-prefix>` creates and saves a new content-addressed style card based on the resolved card with its base palette replaced by the imported palette (printing the new card hash; leaving the original card and its assets intact).
     - `conjure palette import <file> --card <hash-or-prefix> --as-swap <swap-name>` adds or updates a named swap palette on a new content-addressed copy of that card (validating that the imported palette length matches the card's base palette length).

2. **Optional named palette swaps on Style Cards:**
   - Style Cards gain an optional collection of named swap palettes (mapping non-empty swap names to alternate color lists, defaulting to empty and omitted from serialized JSON when empty).
   - A Style Card with zero named swaps serializes byte-for-byte identically to pre-0014 JSON and produces the exact same content hash.
   - Validation rules for every named swap on a Style Card:
     - Swap name must be non-empty (after trimming) and unique.
     - Swap palette length must equal the base card's palette length (`card.palette.len()`).
     - Every entry in the swap palette must have a non-empty color name, a valid hex color, and unique hex colors within that swap palette.

3. **Zero-cost palette-swapped export (Export engine, CLI, and MCP):**
   - Exporting supports an optional palette swap override resolved by:
     1. A **named swap** defined on the exported assets' style card (e.g. `night`),
     2. A **saved style card hash or unambiguous prefix** in `.conjure/` (using that card's base palette), or
     3. A **palette file path** (`.hex`, `.gpl`, or `.pal`, parsed with the index-`0` auto-prepend rule).
   - **Validation rule for ad-hoc overrides:** Any valid `2..=32` color palette (valid unique hexes, non-empty names) is accepted if it covers every pixel index actually used across the exported assets (`palette.len() > max_pixel_index`); if any exported asset pixel references an index `>= swap_palette.len()`, export is refused with an actionable error and writes no files.
   - **Output behavior:**
     - The exported indexed PNG writes the exact same pixel indices (`IDAT`) while populating `PLTE` with the swapped RGB colors and preserving `tRNS` transparency on index `0`.
     - The exported JSON manifest records the active swapped palette entries in `style_card.palette` and includes an optional `palette_swap` field (omitted when no swap is used) naming the applied swap.
     - Stored assets and style cards in `.conjure/` are never mutated during export.
   - **CLI:** `conjure export` accepts optional `--palette-swap <name-or-card-prefix-or-file>` in any flag position alongside existing hash, `--tag`, and `--set` selectors.
   - **MCP:** `conjure_export` accepts optional `palette_swap` (`string`) using the exact same resolution, validation, and manifest/PNG parity as the CLI.

4. **Studio inline Style Card editor and Fork/Clone:**
   - In the Style Card Inspector (for both saved and unsaved style cards), provide:
     - **edit card:** switches the inspector into inline editing mode for the card's fields: display `name`, `id`, grid `tile_size` (`w`, `h`) and `unit_scale`, style tokens (`outline` selector, `outline_color`, `shading` selector, `proportions`, `era`, `theme`, `notes`), per-slot palette `name` and `hex` inputs (with index `0` marked transparent), controls to **add color** (up to 32), **remove color** (down to 2; index `0` cannot be removed), and **move up / move down** to reorder opaque slots (`1..N`), plus **import palette** (file picker for `.hex`/`.gpl`/`.pal`) and named swap management (**add swap**, **import swap**, **remove swap**, and per-slot hex editing on a swap).
     - **fork card:** creates an editable unsaved copy of the inspected card with `"-copy"` appended to `id` and `" (copy)"` appended to `name` (leaving the original card untouched).
     - **save card:** validates the edited card; if invalid, refuses save, displays the exact validation error notice, keeps the editor open with edits preserved, and writes nothing to `.conjure/`; if valid, saves the new content-addressed card to `.conjure/`, closes the editor, refreshes the Library, selects the saved card in the inspector and Generate panel, and leaves the original card and all previously saved assets intact with unchanged hashes.
     - **cancel edit:** discards unsaved editor changes and returns to the read-only Style Card Inspector.

5. **Studio zero-cost Palette Swap preview and export:**
   - When viewing a saved asset in the Asset Preview, provide a **Palette swap** selector listing `Base` (the asset's own style card palette), every named swap defined on that card, and any other compatible saved style card in the library.
   - Selecting a swap immediately re-renders the Asset Preview using the swapped palette (affecting opaque indices while keeping index `0` transparent over the active `Checker`/`Dark`/`Light`/`Magenta` backdrop, 1px pixel grid, and `3×3` tile repeat modes) with zero model calls and zero store writes.
   - Clicking **Export** while a palette swap is active exports the selected asset(s) using that active swapped palette (refusing with an actionable error and writing no files if any selected asset references a pixel index out of range for the selected swap).
   - Switching projects via **open folder** discards any unsaved Style Card editor draft and resets the active palette swap to `Base`; selecting an asset on a different card resets an incompatible palette swap to `Base`.

6. **Documentation:**
   - Update `docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, `docs/reference/desktop-app.md`, and `README.md` to document `.hex`/`.gpl`/`.pal` palette import (`conjure palette import`), named Style Card swaps, `--palette-swap` / `palette_swap` export, and Studio's Style Card editor, fork/clone, and palette swap preview/export.

## Non-goals
- First-class `AssetKind::Animation`, multi-frame animation playback, autotiles, or Consistency Wall (Part 7 / Run `0015`).
- Engine-specific export formats (Godot, Aseprite, Unity), tile extrusion/padding, or per-asset pivots (Part 8 / Run `0016`).
- Adding new MCP tools for card editing or palette import (Part 9 / Run `0017` handles MCP tool parity and typed `schemars` migration; this run extends existing `conjure_export` only).
- Destructive in-place mutation of stored style cards or re-hashing existing saved assets.
- Importing indexed PNG/image files to extract palettes.
- Persisting active ad-hoc palette swaps across sessions in `studio-session.json`.

## Acceptance criteria
- **AC-1:** Given a Lospec `.hex` file (with `#000000`, `#ff0000`, duplicate `#FF0000`, and `#00ff00`), a GIMP `.gpl` file with named RGB entries, and a JASC-PAL `.pal` file with 3 RGB entries, when parsed and imported via `conjure palette import <file>` and `conjure palette import <file> --card <prefix>`, then each parsed palette prepends a non-colliding index-`0` transparent slot (choosing a hex other than `#000000` when `#000000` is present in the `.hex` file), collapses duplicate hexes preserving first-seen order, preserves `.gpl` color names, passes style card validation, and `--card` saves a new content-addressed card leaving the original card untouched.
- **AC-2:** Given a style card `C` with no named swaps and a copy `C_swaps` adding named swap `"night"` (matching `C.palette.len()` colors), when serialized, validated, and saved/loaded in `.conjure/`, then `C` produces the exact same canonical JSON and content hash as before this change, `C_swaps` passes validation and round-trips its `"night"` swap through `.conjure/` intact, and `C` and `C_swaps` coexist as distinct content-addressed cards.
- **AC-3:** Given saved assets under style card `C` (with named swap `"night"`), an alternate saved style card `C2`, and a `.hex` file `ice.hex`, when `conjure export <prefix> --palette-swap night --out <d1>`, `conjure export <prefix> --palette-swap <C2-prefix> --out <d2>`, and `conjure export <prefix> --palette-swap ice.hex --out <d3>` run, then every command exits `0`, each exported PNG has byte-identical decoded pixel indices (`IDAT`) to the unswapped export while its `PLTE` RGB colors and `manifest.json` `style_card.palette` match the swapped palette (with `tRNS` preserving index-`0` transparency and `manifest.json` recording `palette_swap`), and `.conjure/` assets and cards remain unchanged.
- **AC-4:** Given the same store, style card `C` (with named swap `"night"`), alternate card `C2`, and `ice.hex`, when MCP `conjure_export` runs with `palette_swap: "night"`, `palette_swap: "<C2-prefix>"`, and `palette_swap: "<path/to/ice.hex>"`, then each call succeeds with the exact same swapped PNG `PLTE` colors, pixel indices, and manifest `palette_swap` metadata as `conjure export`.
- **AC-5:** Given a saved style card `C` (referenced by saved asset `A`) in Studio's Style Card Inspector, when the user clicks **fork card** (or **edit card**), edits the card's name, id, grid tile size, style tokens, edits a palette slot's name/hex, adds/reorders/removes an opaque color slot, imports a `.hex`/`.gpl`/`.pal` file, adds a named swap `"dusk"`, and clicks **save card**, then Studio saves the new valid card to `.conjure/`, selects it in the Library and Generate panel, closes the editor, and leaves original card `C` and saved asset `A` intact with unchanged hashes.
- **AC-6:** Given a saved asset `A` under card `C` (which defines named swap `"night"`) and a second saved card `C2` in Studio, when the user selects `A`, picks `"night"` (and then `C2`) in the Asset Preview **Palette swap** selector, toggles backdrop/grid/3×3 preview modes, and runs **Export**, then the Asset Preview immediately renders `A`'s opaque pixels in the swapped palette (leaving index `0` transparent over the active backdrop) with zero model calls and zero store writes, and **Export** writes the spritesheet PNG and manifest using that active swapped palette.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Importing an empty file, malformed `.hex`/`.gpl`/`.pal` (bad header, non-hex line, RGB > 255, wrong JASC count), or a file with 32+ unique colors (> 31 opaque colors) | Returns an actionable error (CLI exits `2`) and writes nothing to `.conjure/` | test |
| E-2 | Importing a `.hex`/`.gpl`/`.pal` file containing `#000000` | Index `0` transparent slot picks a deterministic non-colliding hex (not `#000000`), `#000000` is retained as an opaque color at index ≥ `1`, and the palette passes validation | test |
| E-3 | Validating/saving a style card whose named swap has wrong palette length (≠ base `card.palette.len()`), empty swap name, invalid hex, or duplicate hexes (via core, CLI `--as-swap`, or Studio) | Refused with an actionable validation error (CLI exits `2`; Studio shows notice and keeps editor open) with zero store mutations | test |
| E-4 | Exporting (CLI or MCP) with `--palette-swap` / `palette_swap` referencing an unknown swap/card/missing file, OR an ad-hoc swap palette whose length is too short for a pixel index used in the asset(s) (e.g. pixel uses index `5` on a 4-color swap) | Exits `2` (or MCP `isError: true`) with an actionable error and writes zero files | test |
| E-5 | Ad-hoc export with a 4-color swap palette for an asset stored on an 8-color card whose pixels only use indices `0..=3` | Succeeds deterministically, producing a valid 4-color `PLTE` PNG and manifest | test |
| E-6 | Submitting invalid edits in Studio's Style Card editor (empty name/id, invalid hex `#zzzzzz`, duplicate palette hexes, attempting to remove below 2 colors or add beyond 32 colors) | Refuses save, displays exact validation error notice, keeps editor open with user edits intact, and writes nothing to `.conjure/` | test |
| E-7 | Switching projects via **open folder** while editing a style card or previewing a palette swap, or selecting an asset on a different style card while a card-specific swap is active | Project switch discards unsaved editor draft and resets active palette swap to `Base`; selecting an asset on a different card resets an incompatible swap to `Base` | test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): `conjure-core` remains pure (`serde` only, no I/O, no `unwrap`/`expect`/`panic!` outside tests); palette parsing and swap validation live in `conjure-core`; shells (`conjure-cli`, `conjure-mcp`, `conjure-app`) hold no business logic.
- Zero new external crate dependencies (`docs/rules.md` §6).
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4).
- Preserve backwards compatibility of all existing style card hashes (when `swaps` is empty), asset hashes, manifest JSON (when `palette_swap` is absent), CLI flags, MCP tools, and all existing workspace and headless UI tests (`docs/rules.md` §8).
- All tests remain 100% deterministic, offline, and runnable headlessly (`docs/rules.md` §9).
- Update `docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, `docs/reference/desktop-app.md`, and `README.md` in the same PR (`docs/rules.md` §11).

## Split
Part 6 of 9 of the 10× Conjure roadmap (Parts 1–5 merged in PRs #11–#15; this spec covers **Part 6 / Run `0014` only**):
1. **Part 1 — Run `0009-reliability-and-bugfix-pack` (merged PR #11):** Phase 0 bugfixes, collect-all-errors expansion, non-destructive 2D repair, concurrent non-blocking discovery, and HTTP client reuse.
2. **Part 2 — Run `0010-draw-spec-and-smart-verifier` (merged PR #12):** Pure deterministic `DrawSpec` layered pixel DSL (`sprite_draw`/`tileset_draw`), richer pixel-art verifier `DiagnosticCode`s (`verify_quality`), procedural offline generator, and agent DSL + opt-in quality repair loop.
3. **Part 3 — Run `0011-structured-gen-critique-and-bench` (merged PR #13):** Local HTTP structured JSON outputs (`response_format`/`seed`/`temperature`), grid self-critique repair loop, and `conjure bench` model reliability harness.
4. **Part 4 — Run `0012-provenance-and-library-ergonomics` (merged PR #14):** Store generation provenance (`prompt`, `model`, `provider`, `repairs_used`, `parent_hash`, `spec_json`), natural numeric sorting, `sets` grouping, `untag`/`rename`/`delete`, and `--tag`/`--set` export selectors.
5. **Part 5 — Run `0013-studio-workbench-essentials` (merged PR #15):** Desktop studio multi-select + batch sheet export, library pixel thumbnails, search/tag/delete controls, backdrop/grid/3×3 tile preview, per-project session persistence, quality/critique toggles, detailed live event diagnostics, and Studio provenance saving.
6. **Part 6 — Run `0014-style-card-workbench-and-palette-swaps` (this spec):** Inline Style Card editor & fork/clone, `.hex`/`.gpl`/`.pal` palette import, optional named swap palettes on Style Cards, and zero-cost palette swaps across core, export, CLI, MCP, and Studio.
7. **Part 7 — Run `0015-animations-autotiles-and-consistency-wall`:** First-class `AssetKind::Animation` + frame-coherent generation, autotile roles + `SeamMismatch` verifier, cohesive pack generator, Studio animation player, and Consistency Wall.
8. **Part 8 — Run `0016-engine-exporters`:** Godot 4 (`.tres` `TileSet`/`SpriteFrames` + `.png.import`), Aseprite JSON, Unity `.meta`, 1px tile extrusion & padding, and per-asset pivots.
9. **Part 9 — Run `0017-agent-grade-mcp-and-packaging`:** Typed `schemars` MCP tool schemas, PNG `ImageContent` visual feedback, MCP resources, tool parity, and cross-platform release packaging (`cargo-dist`).

## Open questions
None.
