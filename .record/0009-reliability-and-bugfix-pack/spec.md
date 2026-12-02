# Spec: Phase 0 reliability and bugfix pack

- **Run:** 0009-reliability-and-bugfix-pack
- **Type:** fix
- **Scale:** M
- **Issue:** none
- **Status:** approved

## Problem
Several live reliability bugs and friction points degrade model-backed generation, deterministic repair, starter cards, and studio responsiveness:
1. Model-backed style card generation prompts list invalid `style.outline` enum values (`"dark" | "none" | "colored"`), causing compliant models to fail schema parsing on attempt 0 because only `"none" | "one" | "two" | "heavy"` are valid.
2. The embedded OpenCode `conjure` agent system prompt hardcodes pixel-grid row-count and palette-chart instructions, contradicting non-grid schemas such as style card generation.
3. The built-in `gameboy-4color` starter card places its lightest visible shade (`#e0f8d0`) at palette index `0`, which Conjure always renders and exports as transparent, leaving only 3 visible opaque colors.
4. `CompactSpec` expansion stops at the first malformed row or character, forcing the agent repair loop to burn multiple turns discovering one error at a time.
5. Deterministic repair shears 2D pixel rows when resizing mismatched dimensions and wraps out-of-bounds palette indices modulo palette length (turning invalid pixels into transparent index `0`).
6. Local HTTP model discovery probes endpoints sequentially, and in the desktop studio model discovery blocks the background command thread while local HTTP and OpenCode probes run back-to-back.

## Scope & Behavior
1. **Valid `style.outline` schema in style card prompts:**
   - Style card generation system prompts list `"none" | "one" | "two" | "heavy"` as the allowed `style.outline` values and never instruct `"dark"` or `"colored"`.
2. **Schema-agnostic OpenCode `conjure` agent prompt:**
   - The embedded OpenCode `conjure` agent configuration keeps every tool denied and instructs JSON-only replies obeying the user prompt's schema and constraints, without pixel-grid row-count or palette-chart assumptions.
3. **Explicit transparent slot in `gameboy-4color` starter card:**
   - `gameboy-4color` has 5 palette entries: index `0` is a dedicated `"transparent"` slot (with a unique hex distinct from the 4 visible shades) and indices `1..=4` hold all 4 opaque Game Boy shades (`#e0f8d0`, `#88c070`, `#346856`, `#0f380f`), matching the convention used by `dungeon-16bit` and `cozy-pastel`.
4. **Collect-all-errors `CompactSpec` expansion:**
   - Expanding a sprite or tileset `CompactSpec` checks all provided rows and tiles and reports every detected defect (wrong tile count, wrong row count, wrong row lengths, invalid characters, out-of-bounds palette indices) in a single error message (one defect per line, capped at 20 defects with a trailing `"... and N more error(s)"` line when more than 20 occur).
   - When exactly 1 defect is present, the error text remains unchanged for backwards compatibility.
   - During model-backed asset generation, all reported expansion defects are sent back in the repair turn so the model can correct multiple rows/tiles in 1 repair turn.
5. **Non-destructive 2D deterministic repair:**
   - When an input asset has a coherent 2D pixel buffer (`width > 0`, `height > 0`, and `pixels.len() == width * height`), resizing to the requested dimensions copies each pixel at `(x, y)` within `min(src_w, dst_w) × min(src_h, dst_h)` without shearing rows, padding added columns/rows with index `0`.
   - When an input asset's pixel count does not match `width * height` (or either dimension is `0`), repair falls back to flat truncation/zero-padding to the requested pixel count.
   - Out-of-bounds palette indices (`idx >= palette_len`, when `palette_len > 0`) are clamped to `palette_len - 1` (highest valid index) instead of wrapping modulo `palette_len` into transparent `0`.
6. **Concurrent non-blocking model discovery and connection reuse:**
   - Probing multiple local HTTP model discovery URLs runs concurrently while preserving the input URL order in results.
   - Local HTTP chat requests reuse a pooled HTTP client while continuing to send zero `Authorization` headers.
   - In the desktop studio, model discovery runs asynchronously without blocking start or cancel generation commands, and probes local HTTP endpoints and OpenCode models concurrently.

## Non-goals
- Adding `DrawSpec` primitives, new verifier `DiagnosticCode`s, or changing offline seeded noise output (Part 2 / Run `0010`).
- Structured HTTP `response_format` parameters, visual self-critique, or `conjure bench` (Part 3 / Run `0011`).
- Store schema changes, studio multi-select/UI redesign, style card editor, animations, engine exporters, or MCP schema rewrites (Parts 4–9).
- Adding cloud endpoints, API keys, or authentication headers (forbidden by Conjure's local-first rule).

## Reproduction
1. **Outline prompt mismatch:** Call model-backed style card generation and inspect the system prompt sent to the model.
   - **Expected:** `style.outline` lists `"none" | "one" | "two" | "heavy"`.
   - **Actual:** `style.outline` lists `"dark" | "none" | "colored"`, causing valid model replies using `"dark"` or `"colored"` to fail JSON parsing.
2. **OpenCode system prompt mismatch:** Inspect the embedded OpenCode `conjure` agent configuration used for `card-generate --provider opencode`.
   - **Expected:** Schema-agnostic JSON-only instruction with all tools denied.
   - **Actual:** Hardcodes `"The user message contains a palette chart, dimensions, and a JSON schema... Every row must be exactly the specified character count."`
3. **Game Boy transparency:** Load `gameboy-4color` starter card and inspect index `0` in preview or indexed PNG export.
   - **Expected:** Index `0` is `"transparent"`, and all 4 Game Boy shades remain opaque (`indices 1..=4`).
   - **Actual:** Index `0` is `"lightest"` (`#e0f8d0`), making the lightest Game Boy shade transparent.
4. **Fail-fast expansion:** Expand a 4×4 sprite where row 0 has 3 chars and row 2 contains `'w'`.
   - **Expected:** Error reports both row 0's length mismatch and row 2's invalid char.
   - **Actual:** Error stops at row 0 and hides row 2's error.
5. **Destructive repair:** Repair a 3×2 asset `[1, 2, 3, 1, 2, 4]` against a 4×2 sprite request with a 4-color palette.
   - **Expected:** Row 0 is `[1, 2, 3, 0]`, row 1 is `[1, 2, 3, 0]` (2D coordinates preserved, out-of-bounds `4` clamped to `3`).
   - **Actual:** Row 0 becomes `[1, 2, 3, 1]` (sheared!) and `4 % 4` becomes `0` (transparent hole).
6. **Sequential blocking discovery:** Probe 4 local HTTP servers that each delay 300ms, or trigger studio model refresh while running offline/model generation.
   - **Expected:** Discovery completes in concurrent wall time (`< 800ms`) in input URL order, and studio generation is not stalled by in-flight discovery.
   - **Actual:** Discovery takes `>= 1200ms` sequentially and blocks the studio generation worker thread.

## Acceptance criteria
- **AC-1:** Given a style card generation request against a local mock HTTP server or stub OpenCode binary, when style card generation runs, then the system prompt sent to the model lists `"none"`, `"one"`, `"two"`, and `"heavy"` for `style.outline` and does NOT list `"dark"` or `"colored"` as outline values; and a model reply using `"outline": "one"` succeeds on attempt 0 with `repairs_used == 0`.
- **AC-2:** Given the embedded OpenCode `conjure` agent configuration, when inspected directly and when passed via environment to an OpenCode subprocess, then every tool permission remains `"deny"` and its system prompt contains no `"Every row must be"` or `"palette chart"` requirement while still instructing JSON-only output without markdown fences or commentary.
- **AC-3:** Given the built-in starter cards catalog, when `gameboy-4color` is retrieved, validated, previewed, and exported to indexed PNG, then `palette.len() == 5`, `palette[0].name == "transparent"` with a unique hex, `palette[1..=4]` hold `#e0f8d0`, `#88c070`, `#346856`, and `#0f380f`, and all 4 Game Boy shades render and export as opaque while index `0` is transparent.
- **AC-4:** Given a sprite `CompactSpec` with 3 defects across multiple rows (e.g. row 0 wrong width, row 2 invalid char `'w'`, row 3 out-of-bounds index) or a tileset with defects in tile 0 and tile 1, when expanded, then the returned error mentions all 3 defects in one error string; given a single-defect `CompactSpec`, the error text matches the exact existing single-error message; and when model-backed asset generation receives a multi-defect spec on attempt 0, the repair prompt on attempt 1 includes all reported defects and recovers in 1 repair turn.
- **AC-5:** Given a valid 2D 3×2 asset `[1, 2, 3, 2, 1, 5]` repaired for a 4×2 sprite request with a 4-color palette, when deterministic repair runs, then the output is `4×2` with pixels `[1, 2, 3, 0, 2, 1, 3, 0]` (2D coordinates preserved, padded with `0`, index `5` clamped to `3` instead of wrapped to `0`), passes verification, and is idempotent; and cropping a 4×4 asset to 2×2 preserves the top-left 2×2 coordinates intact.
- **AC-6:** Given 4 local HTTP discovery URLs where each responds after a 300ms delay, when model discovery runs, then it finishes in under 800ms and returns servers in the exact order of the input URLs; and in the desktop studio, while a slow discovery command is in flight, starting or cancelling a generation is not blocked by discovery.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | `CompactSpec` containing >20 defects (e.g. 25 invalid characters across rows) | Error reports the first 20 defects followed by `"... and 5 more error(s)"` | test |
| E-2 | `CompactSpec` with both wrong row count and a wrong-width row among the provided rows | Error reports both the row-count mismatch and the row-width defect in one pass | test |
| E-3 | Deterministic repair on a malformed buffer (`pixels.len() != width * height`), `width == 0`, or empty palette | Does not panic; produces exact requested pixel count and passes verification when palette is non-empty | test |
| E-4 | Deterministic repair cropping a larger 2D asset (4×4 → 2×2) and padding a smaller 2D asset (2×2 → 3×3) | Preserves top-left `(x, y)` coordinates in both directions without row shear | test |
| E-5 | Local HTTP discovery with an empty URL slice or unreachable endpoints | Returns an empty list promptly without panicking | no test |
| E-6 | Sequential HTTP chat requests to a local server via pooled client | Zero `Authorization` header sent on every request and responses match server output | test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): `conjure-core` remains pure (`serde` only, no I/O, no `unwrap`/`expect`/`panic!`).
- Zero new external crate dependencies (`docs/rules.md` §6); reuse workspace `tokio` and `reqwest`.
- Keep existing public struct fields backwards-compatible (including `conjure_inference::Client { base_url, model }` struct literals).
- Preserve local-first, zero-credentials rule (`docs/rules.md` §4).
- All tests remain 100% deterministic and offline with in-process mocks (`docs/rules.md` §9).
- Keep non-record production code diff under ~400 lines and update any affected docs (`docs/rules.md` §11).

## Split
Part 1 of 9 of the 10× Conjure roadmap (each part runs as its own independent Specflow run and PR after the previous PR merges; this spec covers **Part 1 / Run `0009` only**):
1. **Part 1 — Run `0009-reliability-and-bugfix-pack` (this spec):** Phase 0 bugfixes, collect-all-errors expansion, non-destructive 2D repair, concurrent non-blocking discovery, and HTTP client reuse.
2. **Part 2 — Run `0010-draw-spec-and-smart-verifier`:** Pure deterministic `DrawSpec` layered pixel DSL (`mirror_x`/`mirror_y`, primitives, auto-outline, directional shading/dither, pixel patches), richer pixel-art verifier `DiagnosticCode`s (`EmptyAsset`, `MonochromeAsset`, `DuplicateTile`, `MissingOutline`), and procedural offline fallback.
3. **Part 3 — Run `0011-structured-gen-critique-and-bench`:** Local HTTP structured JSON outputs (`response_format`/`seed`/`temperature`), grid/vision self-critique repair loop, and `conjure bench` model reliability harness.
4. **Part 4 — Run `0012-provenance-and-library-ergonomics`:** Store generation provenance (`prompt`, `model`, `provider`, `repairs_used`, `parent_hash`, `spec_json`), natural numeric sorting, `sets` grouping, `untag`/`rename`/`delete`, and `--tag`/`--set` export selectors.
5. **Part 5 — Run `0013-studio-workbench-essentials`:** Desktop studio multi-select + batch sheet export, library pixel thumbnails, search/tag/delete controls, backdrop/grid/3×3 tile preview, session persistence, and detailed live event diagnostics.
6. **Part 6 — Run `0014-style-card-workbench-and-palette-swaps`:** Inline Style Card editor & fork/clone, `.hex`/`.gpl`/`.pal` palette import, and zero-cost palette swaps across core, export, CLI, MCP, and Studio.
7. **Part 7 — Run `0015-animations-autotiles-and-consistency-wall`:** First-class `AssetKind::Animation` + frame-coherent generation, autotile roles + `SeamMismatch` verifier, cohesive pack generator, Studio animation player, and Consistency Wall.
8. **Part 8 — Run `0016-engine-exporters`:** Godot 4 (`.tres` `TileSet`/`SpriteFrames` + `.png.import`), Aseprite JSON, Unity `.meta`, 1px tile extrusion & padding, and per-asset pivots.
9. **Part 9 — Run `0017-agent-grade-mcp-and-packaging`:** Typed `schemars` MCP tool schemas, PNG `ImageContent` visual feedback, MCP resources, tool parity, and cross-platform release packaging (`cargo-dist`).

## Open questions
None.
