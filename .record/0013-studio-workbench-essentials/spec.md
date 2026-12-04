# Spec: Studio workbench essentials (multi-select export, thumbnails, search/tag/delete, preview modes, session persistence, and live diagnostics)

- **Run:** 0013-studio-workbench-essentials
- **Type:** feat
- **Scale:** L
- **Issue:** none
- **Status:** approved

## Problem
The desktop Studio lets a developer browse saved assets, preview one asset at a time on a fixed checkerboard, export a single selected asset, and run basic generation, but six everyday workbench gaps slow down real asset production:
1. **No multi-select for batch export:** Even though sheet export supports combining multiple assets into a strip or grid, the Library only allows single-selecting one asset at a time.
2. **Text-only Library rows:** Assets appear only as names and hashes, forcing the user to click through rows one by one to recognize sprites and tiles.
3. **No in-Studio search, tagging, or deletion:** Finding assets in a growing library, adding or removing tags, or deleting unwanted assets and unused style cards requires leaving the Studio for the CLI.
4. **Fixed checkerboard preview only:** Developers cannot check silhouette contrast against dark, light, or magenta chroma backdrops, inspect exact texel boundaries with a pixel grid, or verify tile seamlessness in a 3×3 repeat view.
5. **No session memory:** Provider, local server URL, model, active style card, preview settings, export settings, and generation toggles reset to defaults on every launch or project switch.
6. **Opaque generation runs and missing Studio provenance:** Live run events only report an error count on verification failures without the specific diagnostic messages or elapsed timing, the Generate panel cannot opt into quality checks or self-critique, and saving generated assets from Studio does not record full generation provenance.

## Scope & Behavior
1. **Multi-select and batch sheet export:**
   - Each asset row in the Library includes a multi-select checkbox alongside the clickable row body.
   - Clicking an asset row body retains existing single-select behavior (selecting only that asset and displaying it in the Asset Preview).
   - Toggling a row's multi-select checkbox adds or removes that asset from the current selection without clearing other checked assets; when one or more assets are selected, the Asset Preview displays the active/most recently selected asset.
   - The Library provides **Select all visible** (selects all assets currently shown under active card, search, and tag filters, in displayed natural order) and **Clear selection** (empties the selection) controls.
   - The Export panel displays the number of currently selected assets and exports all selected assets in selection order as a single spritesheet PNG and manifest (using the configured layout, column count, and scale). When selected assets belong to more than one style card, export refuses with the CLI's exact mixed-style-card error text and writes no files.

2. **Library pixel thumbnails:**
   - Each saved asset row in the Library renders a crisp nearest-neighbor pixel thumbnail of the asset in its style card's palette (with transparent index `0` composited over the thumbnail backdrop) alongside the asset's name, kind, dimensions, short hash, and tags.
   - Thumbnails are sized to a compact preview bound so large assets never exceed memory limits.
   - If an asset's pixel blob is missing or unreadable on disk, the row still renders its metadata without a thumbnail image and does not crash or hide other rows.

3. **Library search, tag management, and deletion:**
   - **Search and tag filtering:** The Library provides a search text input that filters visible assets case-insensitively across asset names and tags (combining with any active style-card filter), plus a tag filter selector populated from tags present in the library (with an option to show all tags).
   - **Tagging on selected assets:** When a saved asset is selected, the Studio provides controls to add a new tag (rejecting empty or whitespace-only tags with an actionable notice and no store mutation) and to remove (`untag`) any existing tag on that asset; both persist immediately to `.conjure/` and refresh the Library and tag filter options.
   - **Deletion:**
     - A saved asset can be deleted from the Studio; deletion removes the asset record (along with its tags, stored names, set memberships, and provenance) from `.conjure/`, removes it from the current selection and preview, and refreshes the Library while leaving underlying pixel blobs on disk for `conjure gc` so other assets sharing the same pixels remain intact.
     - A saved style card inspected in the Style Card Inspector can be deleted; if no saved assets reference the card, it is removed from `.conjure/` and the Library; if any saved asset still references it, deletion is refused with an actionable notice and the card remains intact.

4. **Preview backdrop switcher, 1px pixel grid overlay, and 3×3 tile repeat:**
   - The Asset Preview toolbar (available for both selected saved assets and unsaved pending generation previews) adds three visual controls alongside existing `1×`–`8×` zoom controls:
     - **Backdrop switcher:** `Checker` (default two-tone checkerboard), `Dark` (solid dark), `Light` (solid light), and `Magenta` (solid `#ff00ff` chroma key). Changing the backdrop updates transparent pixels (index `0`) while leaving non-zero palette pixels unchanged.
     - **Pixel grid overlay toggle:** Off by default. When enabled and zoom is `4×` or higher, renders crisp 1-pixel grid lines along texel boundaries; when zoom is below `4×` (`1×`–`3×`), omits grid lines so small previews remain unobstructed.
     - **3×3 tile repeat toggle:** Off by default. When enabled, composites a seamless 3×3 tiled grid of the active asset using the chosen backdrop and pixel grid overlay (when zoom ≥ `4×`).
   - All composite previews enforce the existing 16,777,216-pixel preview buffer limit (clamping effective scale if a large asset combined with 3×3 repeat and high zoom would otherwise exceed the cap) and never panic.

5. **Per-project non-secret session persistence:**
   - Studio saves non-secret user preferences per project to `<project>/.conjure/studio-session.json` whenever preferences change: provider, HTTP server URL, model name, selected style card hash, preview zoom, preview backdrop, pixel grid overlay toggle, 3×3 tile repeat toggle, export layout, export grid columns, export scale, quality check toggle, and self-critique toggle.
   - Opening a project reads `<project>/.conjure/studio-session.json` and restores all valid saved preferences (ignoring a saved style card hash if that card no longer exists in the library).
   - If `studio-session.json` is missing, unreadable, malformed JSON, or contains invalid/out-of-range values, the Studio silently falls back to defaults for any missing or invalid fields without showing a blocking error or crashing.
   - Switching projects via **open folder** loads the newly opened project's saved session (or defaults if none exists) without leaking the previous project's settings into the new project's session file.
   - `studio-session.json` must never store API keys, tokens, credentials, or authentication headers, and `conjure gc` leaves `studio-session.json` untouched.

6. **Detailed live event diagnostics, generation toggles, and Studio provenance saving:**
   - **Generation toggles:** In Generate (`asset` mode), add two opt-in toggles (both off by default): **quality check** (enables pixel-art quality verification during generation and repair) and **self-critique** (enables the post-verification critique pass, streaming critique events when enabled).
   - **Detailed live events:** When verification fails during asset or style card generation, the live event log displays the specific verification diagnostic message(s) (not only the failure count). Live run events and completion lines include elapsed run timing (for example `+42ms` or `1.2s`).
   - **Full provenance on save:** Clicking **save** on a staged generated asset persists full non-secret provenance (`prompt`, `model`, `provider`, `repairs_used`, `parent_hash` when the staged preview was produced by refining a saved asset, and `spec_json` on non-fallback model runs, leaving `spec_json` unset on deterministic fallback/offline runs) to `.conjure/`, observable via `conjure show --meta <hash>`.

7. **Documentation:**
   - Update `docs/reference/desktop-app.md` (and `README.md` if applicable) to document multi-select batch export, Library thumbnails, search/tag/delete controls, preview backdrop/grid/3×3 controls, per-project session persistence, quality/critique toggles, live event diagnostics, and Studio provenance saving.

## Non-goals
- Inline Style Card color/field editing, card cloning/forking, palette file import (`.hex`/`.gpl`/`.pal`), or palette swaps (Part 6 / Run `0014`).
- Animation playback, multi-frame animation assets, autotiles, or Consistency Wall views (Part 7 / Run `0015`).
- Engine-specific export formats (Godot, Aseprite, Unity) or tile extrusion/padding/pivots (Part 8 / Run `0016`).
- Asset rename UI or set management UI in Studio (CLI/MCP already support `rename` and `sets`; keeping Part 5 focused on core workbench essentials).
- Direct pixel-by-pixel drawing/painting editor or image file import.
- Storing any credentials, tokens, or API keys in `studio-session.json` or provenance records.

## Acceptance criteria
- **AC-1:** Given a library with three saved sprites `hero`, `slime`, and `chest` on style card `C` plus `alt` on style card `D`, when the user toggles the multi-select checkboxes on `hero` and `chest`, clicks **Select all visible** while filtered to card `C`, and runs **Export** to an output directory, then clicking a row body single-selects only that row, toggling checkboxes maintains multi-selection, **Select all visible** selects `[chest, hero, slime]` in displayed natural order, Export displays the selected count `3` and writes one spritesheet PNG and manifest containing all 3 assets in selection order, and **Clear selection** resets the selected count to `0`.
- **AC-2:** Given a library with saved sprites and tilesets under one or more style cards, when the Studio renders the Library list, then each readable asset row displays a nearest-neighbor pixel thumbnail whose pixels match the asset's indices resolved through its style card's palette (with index `0` rendered transparently over the thumbnail backdrop), and changing or saving a new asset updates the Library thumbnails accordingly.
- **AC-3:** Given a library with saved assets `hero` (tags `["player"]`), `slime` (tags `["enemy"]`), and `potion` (no tags) on style card `C`, plus unreferenced style card `U`, when the user searches `"HERO"`, filters by tag `"enemy"`, adds tag `"boss"` to `slime`, removes tag `"enemy"` from `slime`, deletes `potion`, and deletes card `U`, then search matches `hero` case-insensitively, tag filter narrows to tagged matches, adding/removing tags persists in `.conjure/` immediately, deleting `potion` removes it from `.conjure/` and the UI while leaving blobs on disk for `conjure gc`, and deleting `U` removes `U` from `.conjure/` and the Library.
- **AC-4:** Given an active Asset Preview (either a selected saved asset or an unsaved pending preview) containing transparent index `0` pixels and opaque palette pixels, when the user switches the backdrop across `Checker`, `Dark`, `Light`, and `Magenta`, toggles the 1px pixel grid overlay at zoom `3×` and `4×`, and toggles 3×3 tile repeat, then transparent pixels render with each selected backdrop while opaque pixels remain exact palette colors, grid lines appear at zoom `4×` (and higher) and do not appear at zoom `3×` (and lower), and 3×3 tile repeat produces a tiled composite with 3× width and 3× height (subject to the 16,777,216-pixel preview buffer limit) where all 9 tiles repeat the asset seamlessly.
- **AC-5:** Given an open project library, when the user changes provider, HTTP server URL, model, selected style card, preview zoom (`6×`), backdrop (`Magenta`), pixel grid overlay (`on`), 3×3 tile repeat (`on`), export layout (`grid`, columns `4`, scale `3`), quality check (`on`), and self-critique (`on`), and then reopens the project, then `<project>/.conjure/studio-session.json` exists with those non-secret values (and zero credential fields), reopening restores every saved setting, and `conjure gc` does not delete `studio-session.json`.
- **AC-6:** Given a stubbed model server that fails verification on turn 1 with a specific diagnostic error, succeeds on turn 2, and runs a self-critique turn when **self-critique** is enabled, when the user enables **quality check** and **self-critique**, generates an asset, and clicks **save**, then the live event log contains the specific verification failure diagnostic text (not only an error count), critique turn event(s), and elapsed timing markers, and `conjure show --meta <saved-hash>` reports the saved asset's `prompt`, `model`, `provider`, `repairs_used` (`1`), and non-null `spec_json`.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Multi-selecting assets from two different style cards and triggering **Export** | Export refuses with the exact mixed-style-cards error text, writes no files, and preserves the current selection | test |
| E-2 | Opening a project whose `.conjure/studio-session.json` is missing, malformed JSON, contains out-of-range zoom/scale or unknown backdrop/layout values, or references a deleted style card hash | Studio opens without crashing or error banners and falls back to safe defaults for missing or invalid fields | test |
| E-3 | Switching from Project A (with non-default session preferences) to Project B (no session file or different saved preferences) via **open folder** | Active generation is cancelled, Project A's selection/preview are cleared, Project B's own preferences (or defaults) are loaded, and Project A's preferences are not written to Project B's `studio-session.json` | test |
| E-4 | Deleting a selected asset that shares a pixel blob with another saved asset, or attempting to delete a style card still referenced by saved assets | Deleting the asset removes it from `.conjure/`, selection, and preview while the sibling asset still loads with verified pixels; attempting to delete a referenced card leaves the card and assets intact and shows an actionable notice | test |
| E-5 | Enabling 3×3 tile repeat at `8×` zoom on a `128×128` asset (where `128 * 3 * 8` exceeds 16,777,216 pixels if uncapped) | Preview clamps effective scale within the 16,777,216-pixel buffer limit and renders without panicking | test |
| E-6 | Asset row whose pixel blob is missing or corrupt on disk during Library render, or submitting an empty/whitespace-only tag | Library still renders all rows without crashing (omitting the unreadable thumbnail); empty/whitespace tag is rejected with an actionable notice and makes no store mutation | test |
| E-7 | Refining a saved asset (hash `P`) and clicking **save**, vs generating an offline/fallback asset and clicking **save** | Refined asset records `parent_hash: P` in provenance (`conjure show --meta`); offline/fallback asset records `prompt` and `provider` with `spec_json: null` | test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): `conjure-core` remains pure (`serde` only); UI/shell modules stay thin over core/store/agent/export logic.
- Zero new external crate dependencies (`docs/rules.md` §6).
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4): neither `studio-session.json` nor saved provenance may store or transmit API keys, tokens, or auth headers.
- Preserve backwards compatibility of existing store hashes, CLI/MCP outputs, and all existing workspace and headless UI tests.
- All tests remain 100% deterministic, offline, and runnable headlessly with software Vulkan (`docs/rules.md` §9).
- Update `docs/reference/desktop-app.md` (and `README.md` if needed) in the same PR (`docs/rules.md` §11).

## Split
Part 5 of 9 of the 10× Conjure roadmap (Parts 1–4 merged in PRs #11–#14; this spec covers **Part 5 / Run `0013` only**):
1. **Part 1 — Run `0009-reliability-and-bugfix-pack` (merged PR #11):** Phase 0 bugfixes, collect-all-errors expansion, non-destructive 2D repair, concurrent non-blocking discovery, and HTTP client reuse.
2. **Part 2 — Run `0010-draw-spec-and-smart-verifier` (merged PR #12):** Pure deterministic `DrawSpec` layered pixel DSL (`sprite_draw`/`tileset_draw`), richer pixel-art verifier `DiagnosticCode`s (`verify_quality`), procedural offline generator, and agent DSL + opt-in quality repair loop.
3. **Part 3 — Run `0011-structured-gen-critique-and-bench` (merged PR #13):** Local HTTP structured JSON outputs (`response_format`/`seed`/`temperature`), grid self-critique repair loop, and `conjure bench` model reliability harness.
4. **Part 4 — Run `0012-provenance-and-library-ergonomics` (merged PR #14):** Store generation provenance (`prompt`, `model`, `provider`, `repairs_used`, `parent_hash`, `spec_json`), natural numeric sorting, `sets` grouping, `untag`/`rename`/`delete`, and `--tag`/`--set` export selectors.
5. **Part 5 — Run `0013-studio-workbench-essentials` (this spec):** Desktop studio multi-select + batch sheet export, library pixel thumbnails, search/tag/delete controls, backdrop/grid/3×3 tile preview, per-project session persistence, quality/critique toggles, detailed live event diagnostics, and Studio provenance saving.
6. **Part 6 — Run `0014-style-card-workbench-and-palette-swaps`:** Inline Style Card editor & fork/clone, `.hex`/`.gpl`/`.pal` palette import, and zero-cost palette swaps across core, export, CLI, MCP, and Studio.
7. **Part 7 — Run `0015-animations-autotiles-and-consistency-wall`:** First-class `AssetKind::Animation` + frame-coherent generation, autotile roles + `SeamMismatch` verifier, cohesive pack generator, Studio animation player, and Consistency Wall.
8. **Part 8 — Run `0016-engine-exporters`:** Godot 4 (`.tres` `TileSet`/`SpriteFrames` + `.png.import`), Aseprite JSON, Unity `.meta`, 1px tile extrusion & padding, and per-asset pivots.
9. **Part 9 — Run `0017-agent-grade-mcp-and-packaging`:** Typed `schemars` MCP tool schemas, PNG `ImageContent` visual feedback, MCP resources, tool parity, and cross-platform release packaging (`cargo-dist`).

## Open questions
None.
