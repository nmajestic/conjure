# Spec: DrawSpec layered pixel DSL, smart verifier, and procedural offline fallback

- **Run:** 0010-draw-spec-and-smart-verifier
- **Type:** feat
- **Scale:** L
- **Issue:** none
- **Status:** approved

## Problem
Conjure's generation engine currently forces models to emit flat character-by-character pixel grids for every sprite and tileset, validates only structural dimensions/bounds, and falls back to uniform random noise static:
1. Emitting raw character rows at 16×16 or 32×32 causes frequent spatial drift, high token counts on local models, and poor adherence to style-card outlines and shading.
2. The verifier only checks dimensions, pixel counts, palette bounds, and asset count — completely transparent assets, single-color blobs, duplicate tiles in a tileset, and missing outlines on outlined style cards all pass unchecked.
3. Offline generation (`conjure generate`) and exhausted-repair fallbacks produce uniform random confetti instead of structured, readable pixel silhouettes and tiles.

## Scope & Behavior
1. **Pure deterministic layered pixel DSL (`sprite_draw` / `tileset_draw`):**
   - Extend the compact spec contract backwards-compatibly with two structured drawing variants alongside existing `sprite` (raw rows) and `tileset` (raw tile rows):
     - `sprite_draw`: describes a single sprite canvas via ordered drawing operations (`fill`, `rect`, `ellipse`, `line`, `polygon`, `flood_fill`, `pixel`, `patch`), optional symmetry (`mirror_x`, `mirror_y`), optional style-card post-passes (`auto_outline`, `auto_shade`), and optional post-symmetry `overlay` operations for asymmetric fine details.
     - `tileset_draw`: describes a list of tile canvases (`tiles`), each using the same layered canvas structure.
   - Expanding a `sprite_draw` or `tileset_draw` spec deterministically rasterizes it into standard palette-indexed `Asset` grids using pure integer geometry:
     - Out-of-canvas coordinates clip safely without panicking.
     - `mirror_x` mirrors drawn pixels left-to-right across the canvas vertical center; `mirror_y` mirrors top-to-bottom.
     - `auto_shade` applies deterministic directional top-left lighting according to the style card's `shading` token (`flat` is a no-op; `two_tone` darkens bottom-right interior pixels; `dither` applies a deterministic 2×2 Bayer checkerboard transition).
     - `auto_outline` adds a deterministic border around opaque shapes according to the style card's `outline` token (`none` is a no-op; `one` draws a 1px 4-connected border; `two` draws a 2px border; `heavy` draws an 8-connected border) using the palette index matching `style.outline_color` (or the darkest opaque palette index if `outline_color` is not in the palette).
     - `overlay` operations render after mirroring, shading, and outlining so asymmetric details (e.g. a held weapon or specular highlight) stay intact.
   - Validation rejects empty draw specs (zero `ops` and zero `overlay` ops), out-of-range palette color indices, polygons with fewer than 3 vertices, invalid characters in `patch` rows (only palette chars and `'.'` skip are allowed), wrong tile counts, and kind mismatches — collecting all defects in one error message (capped at 20 + summary line).
   - Existing `sprite` and `tileset` raw-row specs continue to parse and expand identically.
2. **Smart pixel-art verifier (`DiagnosticCode` extensions + quality verification):**
   - Add four new typed diagnostic codes (`empty_asset`, `monochrome_asset`, `duplicate_tile`, `missing_outline`) with actionable error messages:
     - `empty_asset`: every pixel in an asset is index `0` (transparent).
     - `monochrome_asset`: an asset with at least 16 pixels under a style card having at least 3 palette colors uses fewer than 2 distinct non-transparent palette indices.
     - `duplicate_tile`: two tiles in a tileset have identical pixel buffers (naming both tile indices, e.g. `tile 1 is identical to tile 0`).
     - `missing_outline`: a sprite under a style card whose `outline` is not `none` has opaque pixels but zero pixels using the card's outline palette index (matching `style.outline_color`).
   - Preserve 100% backwards compatibility of existing structural verification (`verify_asset`, `verify_tileset`, `verify_request`) for store, export, and existing callers.
   - Provide a pure quality verification entrypoint (`verify_quality`) that checks both the hard structural contract and the four pixel-art quality checks.
3. **Procedural deterministic offline generator:**
   - Replace uniform random noise in offline deterministic generation (`generate(request, seed)`) with pure procedural pixel-art synthesis:
     - Sprites produce centered, horizontally symmetric silhouettes with transparent index `0` margins, multi-tone interior shading, and automatic style-card outlines when `outline != none`.
     - Tilesets produce `count` distinct structured tile patterns (brick, bevel, masonry, speckled stone, framed border) seeded deterministically per tile index.
   - Same `(request, seed)` always produces identical pixel output; distinct seeds produce distinct output; handles extreme seeds (`0`, `u64::MAX`), tiny dimensions (`1×1`, `2×2`), and small/empty palettes without panicking; and for valid cards (`palette.len() >= 3`) and standard sizes (`>= 8×8`) passes both structural and quality verification.
4. **Agent DSL prompting & opt-in quality repair loop:**
   - Update asset generation system prompts to document the `sprite_draw` / `tileset_draw` layered JSON schema alongside the existing `rows` / `tiles` schema (preserving existing prompt structure and schema tokens), recommending layered draw specs for grids `>= 12×12`.
   - Asset generation accepts both raw-row and draw-spec replies transparently.
   - Add an opt-in quality-check mode (`check_quality`, defaulting to `false` for backwards compatibility) to generation options; when enabled, quality diagnostics (`empty_asset`, `monochrome_asset`, `duplicate_tile`, `missing_outline`) trigger repair turns with all diagnostics fed back to the model.
5. **Documentation:**
   - Update `docs/architecture.md` to document `sprite_draw` / `tileset_draw`, the new `DiagnosticCode`s (`verify_quality`), and procedural offline generation.

## Non-goals
- HTTP `response_format` JSON schema parameters, visual/grid self-critique, or `conjure bench` CLI (Part 3 / Run `0011`).
- Store schema changes, provenance, or studio UI toggles for quality verification (Parts 4–5 / Runs `0012`–`0013`).
- Animations, autotiles, or engine exporters (Parts 7–8 / Runs `0015`–`0016`).
- Adding external crate dependencies or cloud/credentialed model calls (`docs/rules.md` §4, §6).

## Acceptance criteria
- **AC-1:** Given a `sprite_draw` spec containing `rect`, `ellipse`, `line`, `polygon`, `flood_fill`, `pixel`, and `patch` ops with `mirror_x: true`, `auto_shade: true`, `auto_outline: true`, and an asymmetric `overlay` pixel, when expanded against a valid 16×16 outlined style card, then expansion succeeds deterministically into a 16×16 indexed `Asset` where mirrored base pixels are symmetric, the `overlay` pixel appears only on its specified side, outline pixels wrap the opaque silhouette in the card's outline color index, and expansion passes both `verify_request` and `verify_quality`.
- **AC-2:** Given a `tileset_draw` spec with 2 distinct tile canvases (using `fill`, `rect`, `line`, `patch`), when expanded for a 2-tile 8×8 tileset request, then expansion produces 2 distinct 8×8 `Asset`s passing both `verify_request` and `verify_quality`; and existing `sprite` and `tileset` raw-row specs continue to expand identically.
- **AC-3:** Given a `sprite_draw` or `tileset_draw` spec with multiple defects (e.g. out-of-bounds palette color index, polygon with `< 3` points, invalid char in `patch`, or empty op list), when expanded, then expansion fails with a single error reporting all defects (capped at 20 + summary line) without panicking, including when coordinates lie outside canvas bounds (clipped safely).
- **AC-4:** Given assets triggering each pixel-art defect — (a) all-zero sprite, (b) 16×16 single-opaque-color sprite on a 4-color card, (c) tileset with 2 identical tiles, and (d) opaque sprite on an `Outline::One` card with zero outline-color pixels — when `verify_quality` runs, then each emits the exact typed `DiagnosticCode` (`empty_asset`, `monochrome_asset`, `duplicate_tile`, `missing_outline`) with an actionable message; meanwhile `verify_request` remains backwards-compatible on structurally valid fixtures.
- **AC-5:** Given a valid `dungeon-16bit` 16×16 sprite request and a 3-tile 8×8 tileset request, when deterministic offline `generate(request, seed)` runs, then repeated calls with the same seed return identical assets, distinct seeds return distinct assets, the generated sprite is horizontally symmetric with transparent `0` border pixels, the generated tileset produces 3 distinct tiles, and both pass `verify_request` and `verify_quality`.
- **AC-6:** Given a model-backed asset generation run against a local mock HTTP server, when the model replies with a valid `sprite_draw` JSON spec, then `conjure-agent` expands and verifies it on attempt 0 (`repairs_used == 0`, `!used_fallback`) and the system prompt sent to the model documents both raw-row and `sprite_draw` schemas; and when `check_quality: true` is enabled and attempt 0 returns an all-transparent or monochrome spec, the agent emits `VerifyFailed`, sends the quality diagnostic back on repair turn 1, and succeeds when attempt 1 fixes it.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | `DrawOp` coordinates negative or exceeding canvas width/height (e.g. `rect` at `(-4, -2)` size `10×10`, `line` to `(999, -50)`, `flood_fill` out of bounds) | Clips safely to canvas bounds without panicking and produces exact `w * h` pixels | test |
| E-2 | `sprite_draw` with `auto_outline: true` when `style.outline_color` is not present in `palette`, or `style.outline == Outline::None` | Falls back to darkest opaque palette index when outlined; draws no outline when `Outline::None` | test |
| E-3 | `verify_quality` on a 2-color style card (`transparent` + 1 opaque color) or tiny `< 16` pixel sprite | Does NOT emit `monochrome_asset` falsely when palette has only 2 colors or asset is `< 16` pixels | test |
| E-4 | Offline procedural `generate(request, seed)` with `1×1` dimensions, 0/1/2-color palette, or `seed == 0` / `u64::MAX` | Does not panic; returns valid dimensions and in-bounds indices | test |
| E-5 | `tileset_draw` used on a sprite request or `sprite_draw` used on a tileset request | Rejected cleanly with actionable kind-mismatch error | test |
| E-6 | `patch` row containing `'.'` skip characters over previously drawn pixels | Leaves underlying pixels unchanged where `'.'` appears | test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): `conjure-core` remains pure (`serde` only, no I/O, no `unwrap`/`expect`/`panic!`).
- Zero new external crate dependencies (`docs/rules.md` §6).
- Every new `DiagnosticCode` has a dedicated unit test (`docs/rules.md` §3, §9).
- All existing workspace tests continue to pass untouched.
- Update `docs/architecture.md` in the same PR (`docs/rules.md` §11).

## Split
Part 2 of 9 of the 10× Conjure roadmap (Part 1 / Run `0009` merged in PR #11; this spec covers **Part 2 / Run `0010` only**):
1. **Part 1 — Run `0009-reliability-and-bugfix-pack` (merged PR #11):** Phase 0 bugfixes, collect-all-errors expansion, non-destructive 2D repair, concurrent non-blocking discovery, and HTTP client reuse.
2. **Part 2 — Run `0010-draw-spec-and-smart-verifier` (this spec):** Pure deterministic `DrawSpec` layered pixel DSL (`sprite_draw`/`tileset_draw`), richer pixel-art verifier `DiagnosticCode`s (`verify_quality`), procedural offline generator, and agent DSL + opt-in quality repair loop.
3. **Part 3 — Run `0011-structured-gen-critique-and-bench`:** Local HTTP structured JSON outputs (`response_format`/`seed`/`temperature`), grid/vision self-critique repair loop, and `conjure bench` model reliability harness.
4. **Part 4 — Run `0012-provenance-and-library-ergonomics`:** Store generation provenance (`prompt`, `model`, `provider`, `repairs_used`, `parent_hash`, `spec_json`), natural numeric sorting, `sets` grouping, `untag`/`rename`/`delete`, and `--tag`/`--set` export selectors.
5. **Part 5 — Run `0013-studio-workbench-essentials`:** Desktop studio multi-select + batch sheet export, library pixel thumbnails, search/tag/delete controls, backdrop/grid/3×3 tile preview, session persistence, and detailed live event diagnostics.
6. **Part 6 — Run `0014-style-card-workbench-and-palette-swaps`:** Inline Style Card editor & fork/clone, `.hex`/`.gpl`/`.pal` palette import, and zero-cost palette swaps across core, export, CLI, MCP, and Studio.
7. **Part 7 — Run `0015-animations-autotiles-and-consistency-wall`:** First-class `AssetKind::Animation` + frame-coherent generation, autotile roles + `SeamMismatch` verifier, cohesive pack generator, Studio animation player, and Consistency Wall.
8. **Part 8 — Run `0016-engine-exporters`:** Godot 4 (`.tres` `TileSet`/`SpriteFrames` + `.png.import`), Aseprite JSON, Unity `.meta`, 1px tile extrusion & padding, and per-asset pivots.
9. **Part 9 — Run `0017-agent-grade-mcp-and-packaging`:** Typed `schemars` MCP tool schemas, PNG `ImageContent` visual feedback, MCP resources, tool parity, and cross-platform release packaging (`cargo-dist`).

## Open questions
None.
