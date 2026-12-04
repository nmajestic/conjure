# Spec: First-class animations, autotile seam verification, cohesive pack generation, and Studio animation player & Consistency Wall

- **Run:** 0016-animations-autotiles-and-consistency-wall
- **Type:** feat
- **Scale:** L
- **Issue:** none
- **Status:** approved

## Problem
Conjure currently treats every multi-frame output as a static tileset and every asset in isolation, creating four workflow gaps:
1. **No first-class animations:** Animations have no dedicated asset kind, frame-coherent generation, or `fps` / `looping` metadata across core, store, export, CLI, MCP, and Studio.
2. **No autotile seam verification:** Tilesets cannot declare autotile seam layouts (`seamless` or 3×3 9-slice `nw..se`) or verify opposite-edge continuity via a dedicated `SeamMismatch` verifier diagnostic.
3. **No cohesive pack generator:** Generating a multi-asset pack (sprites + tilesets + animations sharing a style card) requires manual scripting and lacks automatic cross-asset reference exemplar chaining and set grouping.
4. **No Studio playback or Consistency Wall:** Studio has no live animation player (play/pause, step, FPS, loop/ping-pong, onion-skin) and no side-by-side Consistency Wall to inspect all visible assets for a style card together.

## Scope & Behavior
1. **First-class animations (`AssetKind::Animation`):**
   - Represent animations with frame dimensions (`size`), frame count (`frames`: `1..=64`), playback speed (`fps`: `> 0`), and `looping` flag.
   - Support compact multi-frame specs (grid rows or layered draw ops) expanding into `frames` indexed assets verified for frame count, dimensions, and palette indices.
   - Persist animation frames in `.conjure/` with kind `animation`, names `<name>#0`..`<name>#(frames-1)`, and animation metadata (`fps`, `looping`) via idempotent schema migration preserving all pre-0016 stores, cards, assets, tags, sets, and provenance.
   - Export animation frames as an indexed PNG spritesheet whose `manifest.json` includes optional animation metadata (`fps`, `looping`; omitted when exporting non-animation assets).
   - Support CLI and MCP `validate`, `expand`, `save`, and `export` with full animation parity.

2. **Frame-coherent animation generation:**
   - Generate frame `0` first and verify it; generate each subsequent frame (`1..frames`) supplying frame `0` (and the immediately preceding frame when available) as anchor references in the prompt so silhouette, proportions, and palette stay consistent across frames.
   - Route invalid frame replies through the repair loop with actionable diagnostics; fall back deterministically per frame with `used_fallback: true` if repairs exhaust.

3. **Autotile layouts & `SeamMismatch` quality diagnostic:**
   - Allow tileset requests to carry an optional autotile layout (`seamless` for single/multi-tile wrapping edges, or `grid_3x3` for 9-slice roles `nw`, `n`, `ne`, `w`, `center`, `e`, `sw`, `s`, `se` requiring `count == 9`), omitted/defaulting to none so all existing tilesets remain 100% backwards-compatible.
   - In quality verification, check opposite-edge pixel continuity across adjacent tile pairs (passing when opposite edges meet ≥75% pixel match on non-empty edges, failing with `SeamMismatch` naming the offending tile index/indices and edge pair such as `tile 0 right edge vs tile 1 left edge`).

4. **Cohesive pack generator (`conjure pack`):**
   - Accept a pack JSON definition specifying a style card and an ordered list of items (sprites, tilesets, animations) plus `--base-url`/`--provider`/`--model`, optional `--set <name>`, and optional `--keep-going`.
   - Generate items sequentially, automatically chaining up to 2 earlier generated pack assets as reference exemplars into subsequent items, saving every verified item to `.conjure/` with provenance, adding saved assets to `--set <name>` in order when specified, and printing a structured JSON summary of per-item results and hashes.
   - On an empty item list or invalid pack definition, exit `2` writing nothing; on a mid-pack generation failure, stop by default (reporting completed items and error) or continue remaining items when `--keep-going` is passed.

5. **Studio Animation Player:**
   - When inspecting a saved animation asset (all frames of the animation loaded in order) or a multi-selection of ≥2 equal-sized saved assets, display an inline Animation Player with **Play / Pause**, **Step Prev / Next**, **FPS** selector (`4`, `8`, `12`, `16`, `24`, defaulting to stored animation `fps` or `8`), **Loop / Ping-Pong** toggle, and **Onion-skin** overlay toggle (blending the previous frame faintly behind the active frame over the active backdrop, pixel grid, and palette swap).
   - Advance frames deterministically from elapsed frame delta time (`dt`) with zero store writes; disable/hide playback controls cleanly for 1-frame assets or mismatched-dimension multi-selections.
   - Add an `animation` generation mode in Studio's Generate cockpit (frame count, FPS, loop toggle) that previews generated frames in the inline animation player before saving.

6. **Studio Consistency Wall:**
   - Provide a **Wall** view toggle switching the center workbench into a side-by-side grid of all visible assets for the active style card (respecting active search query and tag filter, or showing an empty-state message when zero assets match).
   - Render every wall tile at uniform nearest-neighbor zoom sharing the active backdrop, pixel grid, and active palette swap (zero store writes).
   - Clicking any tile selects that asset and switches back to the single-asset inspector.
   - Switching projects via **open folder** stops playback, resets frame index to `0`, disables onion-skin, and exits Consistency Wall mode.

7. **Documentation:**
   - Update `docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, `docs/reference/desktop-app.md`, and `README.md` in the same PR.

## Non-goals
- Engine-specific export formats (Godot `.tres`/`.png.import`, Aseprite JSON, Unity `.meta`), 1px tile extrusion/padding, or per-asset pivots (Part 8 / Run `0017`).
- Typed `schemars` MCP tool schemas, PNG `ImageContent` visual feedback, MCP resources, or cross-platform release packaging (Part 9 / Run `0018`).
- 47-tile Blob autotile layouts or collision polygons.
- Variable per-frame durations or animated GIF/WebP/APNG binary export.

## Acceptance criteria
- **AC-1:** Given an animation request (`size: 8x8`, `frames: 4`, `fps: 12`, `looping: true`) and a matching compact multi-frame spec, when expanded, verified, saved to `.conjure/`, and exported, then `.conjure/` stores `kind = "animation"` with `<name>#0..3` and `fps: 12, looping: true`, and `manifest.json` includes `animation: { fps: 12, looping: true }` (omitted for non-animations).
- **AC-2:** Given a 4-frame animation generation against an in-process mock model server, when generated, then frame `0` is generated and verified first, frames `1..3` receive frame `0` as an anchor reference, invalid frame replies trigger repair turns, and exhausted repairs fall back deterministically per frame with `used_fallback: true`.
- **AC-3:** Given a tileset request with `seamless` or `grid_3x3` autotile layout, when quality verification runs, then matching opposite edges pass, mismatched edges emit `SeamMismatch` naming the offending tile index/indices and edge pair, and tilesets without an autotile layout skip seam checks.
- **AC-4:** Given a pack JSON with a style card and 3 ordered items (sprite, tileset, animation), when `conjure pack <pack.json> --base-url <mock> --model <id> --set dungeon-pack` runs, then items generate sequentially, later items receive up to 2 earlier pack assets as reference exemplars, all verified items save to `.conjure/` with provenance and join set `dungeon-pack` in order, and the CLI exits `0` with a structured JSON summary.
- **AC-5:** Given a saved 4-frame animation (or 2+ equal-sized selected assets) in Studio, when the user clicks **Play**, advances frames via `dt`, clicks **Step Prev / Next**, changes **FPS** (`4`/`8`/`12`/`16`/`24`), and toggles **Loop / Ping-Pong** and **Onion-skin** over the active backdrop and palette swap, then the preview updates deterministically with zero store writes.
- **AC-6:** Given multiple saved assets under a style card in Studio, when the user toggles **Wall**, then all visible assets render side-by-side at uniform zoom sharing the active backdrop, pixel grid, and palette swap with zero store writes, and clicking a tile selects that asset and returns to single-asset preview.
- **AC-7:** Given Studio's Generate cockpit in `animation` mode, when generating an animation, then the pending frames preview in the inline Animation Player before saving, and CLI/MCP `validate`, `expand`, `save`, and `export` support `animation` requests with manifest parity.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Invalid animation request (`frames == 0`, `fps == 0`, `frames > 64`) or compact spec frame count mismatch | Rejected with actionable error (`CountMismatch` in verifier); zero store writes | test |
| E-2 | `grid_3x3` autotile tileset request with `count != 9` | Rejected with actionable validation error requiring 9 tiles | test |
| E-3 | `SeamMismatch` on `seamless` 1-tile wrapping (top≠bottom or left≠right) and on `grid_3x3` adjacent inner pairs (`center` vs `e`/`s`) | Emits `SeamMismatch` naming tile index/indices and edge pair | test |
| E-4 | `conjure pack` with empty item list / invalid pack, or mid-pack failure with default stop vs `--keep-going` | Empty/invalid exits `2` writing nothing; default stops on failure; `--keep-going` finishes remaining items and reports per-item status in JSON summary | test |
| E-5 | Studio Animation Player on 1-frame asset or mismatched-dimension multi-select; **open folder** while playing or in Wall mode | Playback controls hidden/disabled without panic; **open folder** stops playback, resets frame `0`, disables onion-skin, and exits Wall mode | test |
| E-6 | Consistency Wall with active search/tag filter or zero matches | Renders only matching assets (or clean empty state) and honors active palette swap with zero store writes | test |
| E-7 | Opening a pre-0016 `.conjure/` SQLite store | Migrates idempotently, preserving all existing cards, assets, tags, sets, provenance, and exact hashes | test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): `conjure-core` stays pure (`serde` only, no I/O, no `unwrap`/`expect`/`panic!` outside tests); shells hold no business logic.
- New `DiagnosticCode::SeamMismatch` must have a unit test (`docs/rules.md` §3, §9).
- Zero new external crate dependencies (`docs/rules.md` §6).
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4).
- Preserve backwards compatibility of all pre-0016 stores, style cards, assets, and manifests (`docs/rules.md` §8).
- All tests remain 100% deterministic, offline, and runnable headlessly (`docs/rules.md` §9).
- Update `docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, `docs/reference/desktop-app.md`, and `README.md` in the same PR (`docs/rules.md` §11).

## Split
Part 7 of 9 of the 10× Conjure roadmap (Parts 1–6 merged in PRs #11–#16; CI fix merged in PR #17; this spec covers **Part 7 / Run `0016` only**; Parts 8–9 follow in `0017` and `0018`).

## Open questions
None.
