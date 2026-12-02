# Implementation: DrawSpec layered pixel DSL, smart verifier, and procedural offline fallback

- **Run:** 0010-draw-spec-and-smart-verifier
- **Branch:** `feat/draw-spec-and-smart-verifier`

## Tasks
| Task | Commit | Summary |
|---|---|---|
| T1 | `89ad3da` | Added `conjure_core::draw` (`DrawOp`, `DrawCanvas`, `rasterize_canvas`, Bresenham/Cohen-Sutherland clipping, ellipse, scanline polygon, flood fill, patch, mirror, auto_shade, auto_outline, overlay) and `CompactSpec::SpriteDraw` / `TilesetDraw` in `compact.rs`. |
| T2 | `ffc2e8f` | Added `DiagnosticCode::{EmptyAsset, MonochromeAsset, DuplicateTile, MissingOutline}` and `verify_quality()` in `conjure_core::verify`. |
| T3 | `e202b45`, `ec37d44` | Replaced random-noise `generate()` with deterministic procedural `DrawCanvas` sprite & tileset synthesis in `conjure_core::generate` (varied across seeds at all dimensions, including `4x4` and `Outline::{None,One,Two,Heavy}`). |
| T4 | (committed after workspace verify) | Updated `conjure_agent::prompt` to document `sprite_draw`/`tileset_draw` and added opt-in `GenOpts.check_quality` in `conjure_agent::gen`. |
| T5 | `93e2eee` | Documented `DrawSpec`, `verify_quality`, and procedural `generate()` in `docs/architecture.md`. |
