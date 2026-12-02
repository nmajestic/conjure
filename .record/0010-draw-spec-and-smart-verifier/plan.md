# Plan: DrawSpec layered pixel DSL, smart verifier, and procedural offline fallback

- **Run:** 0010-draw-spec-and-smart-verifier
- **Spec:** spec.md (approved)
- **Scale:** L
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-core/src/draw.rs` — NEW: pure integer rasterizer (`DrawOp`, `DrawCanvas`, validation, symmetry, directional shading/dither, auto-outline)
  - `crates/conjure-core/src/compact.rs` — `CompactSpec` enum (`Sprite`, `Tileset`, `SpriteDraw`, `TilesetDraw`), `ErrorCollector`, `expand`
  - `crates/conjure-core/src/verify.rs` — `DiagnosticCode` (+4 pixel-art codes) and `verify_quality`
  - `crates/conjure-core/src/generate.rs` — procedural deterministic offline pixel-art generator built on `DrawCanvas`
  - `crates/conjure-core/src/lib.rs` — public crate re-exports (`draw`, `DrawCanvas`, `DrawOp`, `verify_quality`)
  - `crates/conjure-agent/src/prompt.rs` — asset system prompt documenting both raw-row and layered `sprite_draw`/`tileset_draw` schemas
  - `crates/conjure-agent/src/gen.rs` — `GenOpts.check_quality` and quality verification dispatch in `generate_with_context`
  - `crates/conjure-app/src/gen.rs`, `crates/conjure-mcp/src/server.rs`, `crates/conjure-agent/tests/card_generation.rs`, `crates/conjure-agent/tests/exemplars_and_refinement.rs` — update existing `GenOpts { ... }` struct literals to include `..GenOpts::default()` / `check_quality: false`
  - `docs/architecture.md` — document `sprite_draw`/`tileset_draw`, `verify_quality`, and procedural offline generation
- **Conventions:** Pure `conjure-core` (`serde` only, no I/O, no floats needed, no `unwrap`/`expect`/`panic!` outside tests), internally tagged `snake_case` enums (`docs/rules.md` §8), dedicated unit test per new `DiagnosticCode` (`docs/rules.md` §3), frozen integration tests in `crates/<crate>/tests/*.rs`.
- **Reuse:** `ErrorCollector` (cap 20 + summary) from `compact.rs` (make `pub(crate)`), `char_to_index` / `index_to_char` from `compact.rs`, `PaletteColor::rgb` and `style::parse_hex_rgb` from `style.rs`.
- **Landmines:**
  - Existing `verify_asset`/`verify_tileset`/`verify_request` unit & integration tests pass all-zero (`vec![0; 64]`) or single-color fixture assets; keep `verify_asset`, `verify_tileset`, and `verify_request` strictly structural and backwards-compatible, putting pixel-art quality checks in `verify_quality`.
  - `crates/conjure-agent/src/gen.rs` unit test `system_prompt_lists_palette_schema_and_constraints` checks exact ordering `role < palette < transparent < schema < allowed < style < hard` and exact substring `"type":"sprite","rows":["4 chars per row, 4 rows"]`; emit the raw-row schema line first in `append_schema` and place the layered draw-op schema immediately after it inside `append_schema`.
  - `Line` op must clip endpoints to canvas bounds (Cohen-Sutherland integer clip in `i64`) before stepping Bresenham so extreme coordinates like `(i32::MIN, i32::MAX)` cannot cause unbounded loops.
  - `GenOpts` is constructed as an explicit 2-field struct literal in `conjure-app/src/gen.rs`, `conjure-mcp/src/server.rs`, and 2 older agent test files (`card_generation.rs`, `exemplars_and_refinement.rs`); update all 4 files cleanly when adding `pub check_quality: bool` (default `false`).
  - `cargo audit` has a pre-existing baseline advisory (`RUSTSEC-2026-0592` on `url 2.5.8`); zero new dependencies are introduced.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests use Mesa Vulkan software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `cargo audit` | pre-existing `RUSTSEC-2026-0592` baseline on `url 2.5.8` only |
| skills | `N/A: .agents/, scripts/, AGENTS.md unchanged` | |
| ci | `.github/workflows/ci.yml` | runs skills, fmt, clippy, test |

## Approach
Add a pure, integer-math layered rasterizer in `conjure-core/src/draw.rs` exposed as two backwards-compatible `CompactSpec` variants (`SpriteDraw` and `TilesetDraw`) expanded seamlessly by `conjure_core::expand`. Add four typed `DiagnosticCode` variants (`EmptyAsset`, `MonochromeAsset`, `DuplicateTile`, `MissingOutline`) evaluated by a new pure `verify_quality` entrypoint while leaving structural `verify_request` untouched. Rebuild `conjure_core::generate` on top of `DrawCanvas` to emit symmetric outlined pixel silhouettes and distinct procedural tiles. Wire `sprite_draw`/`tileset_draw` into `conjure-agent`'s asset system prompt and add opt-in `GenOpts.check_quality` (default `false`) to drive quality repair turns.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Quality verification entrypoint | Keep `verify_request` structural; add `verify_quality` + opt-in `GenOpts.check_quality` (default `false`) | Fail `verify_request` directly on quality heuristics | Preserves store/export/fixture compatibility (`docs/rules.md` §3) while enabling full quality enforcement on demand |
| Where `check_quality` lives | Add `pub check_quality: bool` on `GenOpts` (update 4 existing struct-literal call sites) | Add a 3rd `generate_with_quality` function | Single canonical options struct (`docs/rules.md` §10) matching spec AC-6 |

## Interfaces
```rust
// crates/conjure-core/src/draw.rs (re-exported from conjure-core)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DrawOp {
    Fill { color: u8 },
    Rect { x: i32, y: i32, w: u32, h: u32, color: u8, #[serde(default = "default_true")] filled: bool },
    Ellipse { cx: i32, cy: i32, rx: u32, ry: u32, color: u8, #[serde(default = "default_true")] filled: bool },
    Line { x0: i32, y0: i32, x1: i32, y1: i32, color: u8 },
    Polygon { points: Vec<[i32; 2]>, color: u8 },
    FloodFill { x: i32, y: i32, color: u8 },
    Pixel { x: i32, y: i32, color: u8 },
    Patch { x: i32, y: i32, rows: Vec<String> },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawCanvas {
    #[serde(default)] pub ops: Vec<DrawOp>,
    #[serde(default)] pub mirror_x: bool,
    #[serde(default)] pub mirror_y: bool,
    #[serde(default)] pub auto_outline: bool,
    #[serde(default)] pub auto_shade: bool,
    #[serde(default)] pub overlay: Vec<DrawOp>,
}

// crates/conjure-core/src/compact.rs
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CompactSpec {
    Sprite { rows: Vec<String> },
    Tileset { tiles: Vec<Vec<String>> },
    SpriteDraw { #[serde(flatten)] canvas: DrawCanvas },
    TilesetDraw { tiles: Vec<DrawCanvas> },
}

// crates/conjure-core/src/verify.rs (re-exported from conjure-core)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCode {
    DimensionsMismatch,
    PixelCountMismatch,
    PaletteIndexOutOfBounds,
    CountMismatch,
    EmptyAsset,
    MonochromeAsset,
    DuplicateTile,
    MissingOutline,
}
pub fn verify_quality(request: &AssetRequest, assets: &[Asset]) -> ValidationReport;

// crates/conjure-agent/src/gen.rs
pub struct GenOpts {
    pub max_repairs: u32,
    pub on_event: Option<GenObserver>,
    pub check_quality: bool, // Default::default() => false
}
```

## Tasks

### T1: Implement DrawSpec pure rasterizer and CompactSpec draw expansion
- **Commit:** `feat(core): add deterministic DrawSpec layered pixel DSL and expand support [T1]`
- **Files:** `CREATE crates/conjure-core/src/draw.rs`, `MODIFY crates/conjure-core/src/compact.rs`
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, E-1, E-2, E-5, E-6
- **Change:**
  - In `crates/conjure-core/src/compact.rs`: make `ErrorCollector` `pub(crate)` (with `pub(crate)` `push`, `is_empty`, `finish`), add `CompactSpec::SpriteDraw { #[serde(flatten)] canvas: DrawCanvas }` and `CompactSpec::TilesetDraw { tiles: Vec<DrawCanvas> }`, and extend `expand` to handle `(AssetKind::Sprite, CompactSpec::SpriteDraw)`, `(AssetKind::Tileset, CompactSpec::TilesetDraw)`, and reject mismatched kinds (`Sprite` with `TilesetDraw` → `"spec is a tileset but request expects a sprite"`, `Tileset` with `SpriteDraw` → `"spec is a sprite but request expects a tileset"`).
  - Create `crates/conjure-core/src/draw.rs` containing `DrawOp`, `DrawCanvas`, `pub(crate) fn validate_canvas(canvas, palette_len, subject, prefix, errors: &mut ErrorCollector)`, and `pub(crate) fn rasterize_canvas(canvas: &DrawCanvas, size: Dimensions, card: &StyleCard) -> Vec<u8>`:
    - Pure integer math only (`i64` for intermediate coordinates/squares), zero `unwrap`/`expect`/`panic!`.
    - Clip every op safely to `[0, size.w) × [0, size.h)` (Cohen-Sutherland `i64` line clip before Bresenham; clamped rect/ellipse/polygon scanline bounds; bounded iterative `Vec` stack for `FloodFill`).
    - `Patch` skips `'.'` chars and writes valid palette chars (`'0'-'9'`, `'a'-'v'`).
    - Apply pipeline in exact order: `ops` → `mirror_x` (exact horizontal symmetry: copy non-zero left `x < w/2` to `w-1-x`, else non-zero right to left) → `mirror_y` (same vertically) → `auto_shade` (when `card.style.shading != Flat`: top-left light source darkening bottom-right rim pixels using next darker opaque palette color by integer luminance `299*r + 587*g + 114*b`, full rim for `TwoTone`, 2×2 checkerboard `(x + y) % 2 == 0` for `Dither`) → `auto_outline` (when `card.style.outline != None`: resolve outline index by RGB match on `style.outline_color` across `palette[1..]`, falling back to darkest opaque palette index; `One` = 4-connected 1px, `Two` = two 4-connected passes, `Heavy` = 8-connected 1px) → `overlay` ops.
    - Validation collects all defects via `ErrorCollector`: empty `ops`+`overlay`, out-of-range `color`, polygon `< 3` points, invalid `patch` chars or out-of-range patch indices.
- **Done check:** `cargo test -p conjure-core` compiles and draw/expand tests pass once `lib.rs` re-exports are wired.

### T2: Implement verify_quality and 4 new DiagnosticCodes in conjure-core
- **Commit:** `feat(core): add verify_quality and pixel-art DiagnosticCode checks [T2]`
- **Files:** `MODIFY crates/conjure-core/src/verify.rs`
- **Depends on:** —
- **Serves:** AC-4, E-3
- **Change:**
  - Add `EmptyAsset`, `MonochromeAsset`, `DuplicateTile`, and `MissingOutline` to `DiagnosticCode` (`snake_case` serialization).
  - Keep `verify_asset`, `verify_tileset`, and `verify_request` behavior 100% unchanged.
  - Implement `pub fn verify_quality(request: &AssetRequest, assets: &[Asset]) -> ValidationReport`:
    - Starts with `verify_request(request, assets).errors`.
    - For each asset (prefixed `"tile {i}: "` for tilesets):
      - `EmptyAsset`: `!asset.pixels.is_empty() && asset.pixels.iter().all(|&p| p == 0)`.
      - `MonochromeAsset`: not empty, `asset.pixels.len() >= 16`, `palette.len() >= 3`, and count of distinct non-zero in-bounds palette indices `< 2`.
      - `MissingOutline`: sprite request, `style.outline != Outline::None`, asset has at least one opaque pixel, `style.outline_color` matches an opaque index `oid` in `palette[1..]` by RGB, and `!asset.pixels.contains(&oid)`.
    - For tilesets: `DuplicateTile` via `HashMap<&[u8], usize>` flagging `"tile {i} is identical to tile {first}"`.
  - Add unit tests in `verify.rs` covering every new `DiagnosticCode` (`docs/rules.md` §3).
- **Done check:** `cargo test -p conjure-core verify` passes with unit tests for all 8 `DiagnosticCode`s.

### T3: Wire conjure-core re-exports and replace offline generator with procedural pixel art
- **Commit:** `feat(core): re-export DrawSpec/verify_quality and add procedural offline generator [T3]`
- **Files:** `MODIFY crates/conjure-core/src/lib.rs`, `MODIFY crates/conjure-core/src/generate.rs`
- **Depends on:** T1, T2
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, E-4
- **Change:**
  - In `crates/conjure-core/src/lib.rs`: declare `pub mod draw;` and re-export `DrawCanvas`, `DrawOp` and `verify_quality`.
  - In `crates/conjure-core/src/generate.rs`: replace uniform random pixel fill in `generate(request, seed)` with deterministic procedural pixel-art synthesis built on `DrawCanvas` + `draw::rasterize_canvas`:
    - Guard `w == 0 || h == 0` (empty pixels) and `palette.len() <= 2 || w < 4 || h < 4` (small deterministic seeded pattern, zero panics).
    - For sprites (`w >= 4, h >= 4, palette.len() >= 3`): synthesize a centered horizontally symmetric (`mirror_x: true`, `auto_shade: true`, `auto_outline: true`) silhouette with transparent border margin (`>= 1px`, `>= 2px` when `>= 8×8`), multi-tone body/head/accent ops from `SplitMix64(seed)` using distinct opaque colors (non-outline when available).
    - For tilesets (`w >= 4, h >= 4, palette.len() >= 3`): synthesize `count` distinct structured tile patterns (brick, bevel, framed floor, mossy speckle, diagonal cobble) seeded per tile index, guaranteeing distinct tiles when possible via deterministic pixel variation if a collision occurs.
- **Done check:** `cargo test -p conjure-core` passes including all existing tests and `crates/conjure-core/tests/draw_spec_and_verifier.rs`.

### T4: Add DrawSpec prompting and opt-in quality repair loop in conjure-agent
- **Commit:** `feat(agent): document DrawSpec in prompts and add opt-in quality repair loop [T4]`
- **Files:** `MODIFY crates/conjure-agent/src/prompt.rs`, `MODIFY crates/conjure-agent/src/gen.rs`, `MODIFY crates/conjure-app/src/gen.rs`, `MODIFY crates/conjure-mcp/src/server.rs`, `MODIFY crates/conjure-agent/tests/card_generation.rs`, `MODIFY crates/conjure-agent/tests/exemplars_and_refinement.rs`
- **Depends on:** T3
- **Serves:** AC-6
- **Change:**
  - In `crates/conjure-agent/src/prompt.rs` (`append_schema`): keep the existing `"type":"sprite"` / `"type":"tileset"` schema line verbatim first, then append the `sprite_draw` / `tileset_draw` layered ops schema recommendation for grids `>= 12x12` listing all 8 ops (`fill`, `rect`, `ellipse`, `line`, `polygon`, `flood_fill`, `pixel`, `patch`), symmetry (`mirror_x`, `mirror_y`), `auto_shade`, `auto_outline`, and `overlay`.
  - In `crates/conjure-agent/src/gen.rs`: add `pub check_quality: bool` to `GenOpts` (default `false` in `GenOpts::default()`); in `generate_with_context`, call `conjure_core::verify_quality(request, &assets)` when `opts.check_quality` is true else `conjure_core::verify_request(request, &assets)`.
  - Update existing `GenOpts { ... }` struct literals in `crates/conjure-app/src/gen.rs`, `crates/conjure-mcp/src/server.rs`, `crates/conjure-agent/tests/card_generation.rs`, and `crates/conjure-agent/tests/exemplars_and_refinement.rs` to add `check_quality: false` (or `..GenOpts::default()`).
- **Done check:** `cargo test --workspace` passes including `crates/conjure-agent/tests/draw_spec_and_quality.rs`.

### T5: Document DrawSpec, verify_quality, and procedural offline generation
- **Commit:** `docs(architecture): document DrawSpec DSL, verify_quality, and procedural offline gen [T5]`
- **Files:** `MODIFY docs/architecture.md`
- **Depends on:** —
- **Serves:** docs (`docs/rules.md` §11)
- **Change:**
  - Update `docs/architecture.md` sections `Assets and the compact spec` and `The agent loop` to document `sprite_draw`/`tileset_draw` layered draw specs, `verify_quality` (`empty_asset`, `monochrome_asset`, `duplicate_tile`, `missing_outline`), opt-in `GenOpts.check_quality`, and procedural offline generation.
- **Done check:** `docs/architecture.md` accurately matches implemented types and behavior.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1, T2, T5 |
| 2 | T3 |
| 3 | T4 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1, T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| AC-2 | T1, T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| AC-3 | T1, T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| AC-4 | T2, T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| AC-5 | T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| AC-6 | T4 | `crates/conjure-agent/tests/draw_spec_and_quality.rs` |
| E-1 | T1, T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| E-2 | T1, T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| E-3 | T2, T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| E-4 | T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| E-5 | T1, T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |
| E-6 | T1, T3 | `crates/conjure-core/tests/draw_spec_and_verifier.rs` |

## Risks
- Adding `pub check_quality: bool` to `GenOpts` touches 4 explicit struct-literal call sites (all in-workspace, updated cleanly in `T4`); `GenOpts::default()` remains backwards-compatible (`check_quality: false`).
- Changing `conjure_core::generate` from random noise to procedural pixel art changes the exact pixel bytes returned for a given seed while preserving determinism, bounds, distinctness across seeds, and full verification pass.
- Zero new external dependencies; `cargo audit` baseline `RUSTSEC-2026-0592` (`url 2.5.8`) unchanged.

## Changelog
- r1: initial plan
