# Spec: Engine-specific exports (Godot, Aseprite, Unity), 1px tile extrusion & padding, and per-asset pivots

- **Run:** 0017-engine-exports-extrusion-and-pivots
- **Type:** feat
- **Scale:** L
- **Issue:** none
- **Status:** approved

## Problem
Conjure currently exports only its own PNG + `manifest.json` with hard-coded `{ x: 0, y: 0 }` origins and tightly packed frames, leaving three workflow gaps when moving pixel art into real game engines:
1. **No per-asset pivots:** Characters, props, and weapons cannot store custom `(x, y)` anchor origins (such as `bottom-center` feet or `center`), forcing manual pivot re-entry in every engine after every re-export.
2. **No tile extrusion or padding:** Tightly packed tilesets and spritesheets suffer from sub-pixel GPU texture bleeding along adjacent tile seams in game engines because borders are not extruded and optional inter-cell gutters are unavailable.
3. **No engine-native export formats:** Importing into Godot 4, Aseprite/Phaser/PixiJS pipelines, or Unity requires manually recreating `.tres` resources, `.png.import` nearest-filter settings, Aseprite JSON frame tags/slices, or Unity `.png.meta` sprite slices and pivots.

## Scope & Behavior
1. **Per-asset pivots (`origin`):**
   - Store an optional per-asset `(x, y)` pivot in `.conjure/` metadata via an idempotent schema migration, preserving all pre-0017 stores, cards, assets, animations, tags, sets, provenance, and exact content hashes (changing a pivot never alters pixel blobs or asset hashes).
   - Valid pivot coordinates satisfy `0 <= x <= width` and `0 <= y <= height` in unscaled asset pixels, supporting both interior anchors and bottom/right edge anchors (e.g. `bottom-center = (width / 2, height)`).
   - Provide named presets: `top-left` `(0, 0)`, `center` `(width / 2, height / 2)`, and `bottom-center` `(width / 2, height)`.
   - Default to `{ x: 0, y: 0 }` when unset; `conjure show <hash-or-prefix> --meta` includes optional `pivot: { x, y }` when set and omits it when unset.
   - Add CLI command `conjure pivot <hash-or-prefix> <x,y|top-left|center|bottom-center>` and `conjure pivot <hash-or-prefix> --clear`.
   - Exported Conjure `manifest.json` populates each frame's `origin` with the asset's stored pivot (or `{ x: 0, y: 0 }` when unset).

2. **Tile extrusion & cell padding:**
   - Support optional `extrude` (`0..=4`, default `0`) and `padding` (`0..=16`, default `0`) unscaled pixels on export (`--extrude <0-4>`, `--padding <0-16>`).
   - Each frame of unscaled size `(w, h)` is surrounded on all 4 sides by `extrude` pixels duplicating its nearest edge pixels (top/bottom rows, left/right columns, and all 4 corner pixels), giving an extruded cell size of `(w + 2*extrude) × (h + 2*extrude)`.
   - Adjacent cells in `strip_horizontal` and `grid` layouts are separated by `padding` transparent (index `0`) gutter pixels (no extra outer padding outside the sheet perimeter).
   - `scale` (`1..=16`) applies uniformly to the composed sheet (including extruded borders and padding gutters), and the `2²⁶` (67,108,864) total PNG pixel cap is enforced before buffer allocation or file writes.
   - Exported frame rects `(x, y, w, h)` always refer to each frame's inner, un-extruded content rectangle.
   - In Conjure `manifest.json`, `image.extrude` and `image.padding` are included when non-zero and omitted when `0`, so `extrude = 0, padding = 0` exports remain byte-for-byte identical to pre-0017 exports.

3. **Engine-specific export formats (`--format`):**
   - Extend `conjure export` with `--format <conjure|godot|aseprite|unity>` (default `conjure`). All formats share the exact same verified indexed PNG sheet (honoring `layout`, `columns`, `scale`, `extrude`, `padding`, and `palette_swap`), refuse unsafe output stems, and produce byte-for-byte deterministic output for identical inputs.
   - **`conjure` (default):** `<stem>.png` + `<stem>.json` (`manifest_version: 1`).
   - **`godot` (Godot 4):** writes `<stem>.png`, `<stem>.png.import` (lossless nearest-filter `CompressedTexture2D` with `compress/mode=0` and `mipmaps/generate=false`), and `<stem>.tres` referencing `res://<stem>.png`:
     - Exporting an animation produces a `SpriteFrames` resource (`format=3`) with ordered `AtlasTexture` sub-resources (`region = Rect2(...)` in scaled PNG pixels), animation name `<stem>`, `speed = <fps>.0`, `loop = <true|false>`, and `metadata/pivots` with scaled `Vector2` pivots.
     - Exporting a single non-animation sprite produces an `AtlasTexture` resource (`format=3`) with `region = Rect2(...)` and `metadata/pivot = Vector2(...)`.
     - Exporting 2+ uniform-sized non-animation tiles produces a `TileSet` resource (`format=3`) with a `TileSetAtlasSource` carrying `texture_region_size`, `margins = Vector2i(extrude * scale, extrude * scale)`, `separation = Vector2i((2 * extrude + padding) * scale, (2 * extrude + padding) * scale)`, per-tile coordinates, and per-tile `texture_origin` offsets for custom pivots.
     - Exporting 2+ mixed-size non-animation sprites in `strip_horizontal` layout produces a `SpriteFrames` resource with per-frame `AtlasTexture` `Rect2` regions and `metadata/pivots` (avoiding invalid uniform tile grids).
   - **`aseprite` (Aseprite JSON-array):** writes `<stem>.png` and `<stem>.json` with ordered `frames` array (`filename`, scaled inner `frame`, `rotated: false`, `trimmed: false`, `spriteSourceSize`, `sourceSize`, integer `duration` in ms = `max(1, round(1000 / fps))` for animations or `100` for static assets) and `meta` (`app: "conjure"`, `version: "1"`, `image: "<stem>.png"`, `format: "I8"`, `size`, `scale: "1"`, `frameTags` for animations including `"repeat": "1"` when non-looping, and `slices` carrying scaled pivots for frames with custom pivots).
   - **`unity` (Unity `TextureImporter`):** writes `<stem>.png` and `<stem>.png.meta` with `fileFormatVersion: 2`, a deterministic 32-hex `guid`, `textureType: 8`, `spriteMode: 2`, `spritePixelsPerUnit` equal to the first frame's scaled height, `filterMode: 0` (Point), `mipmapEnabled: 0`, `textureCompression: 0` (None), and `spriteSheet.sprites` entries using Unity bottom-left Y-up rects (`y = png_height - (fy + fh) * scale`) and normalized custom pivots (`alignment: 9`, `pivot: { x: ox / fw, y: 1 - oy / fh }`).

4. **MCP parity:**
   - Add `conjure_set_pivot` taking `hash` (full or unique 8+ hex prefix) and `pivot` (`{ x, y }`, preset string `"top-left"` / `"center"` / `"bottom-center"`, or `null` to clear), updating `.conjure/` metadata and returning `{ hash, pivot }`.
   - Extend `conjure_export` with optional `format` (`"conjure"` default, `"godot"`, `"aseprite"`, `"unity"`), `extrude` (`0..=4`, default `0`), and `padding` (`0..=16`, default `0`):
     - When `format` is omitted or `"conjure"`, return `{ png_base64, manifest }` unchanged.
     - When `format` is `"godot"`, `"aseprite"`, or `"unity"`, return `{ png_base64, format, files: [{ name, content }, ...] }` inline without writing any file outside `.conjure/`, enforcing the 8 MiB PNG cap.

5. **Studio Inspector pivot controls & Export panel upgrades:**
   - When a saved asset is selected in Studio, display a **Pivot** control showing `(x, y)` with preset buttons (`Top-Left`, `Center`, `Bottom-Center`) and clamped `X` / `Y` steppers (`0..=width`, `0..=height`) that persist immediately to `.conjure/` without changing pixels or asset hash (hidden/disabled for unsaved previews).
   - In Studio's **Export** panel, add a **Format** selector (`Conjure`, `Godot`, `Aseprite`, `Unity`), **Extrude** control (`0..=4`, default `0`), and **Padding** control (`0..=16`, default `0`), writing the exact same files as `conjure export` and reporting written files (or exact CLI error text) in the export notice.

6. **Documentation:**
   - Update `docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, `docs/reference/desktop-app.md`, and `README.md` in the same PR.

## Non-goals
- Typed `schemars` MCP tool schemas, PNG `ImageContent` visual feedback, MCP resources, or cross-platform release packaging (Part 9 / Run `0018`).
- Binary `.aseprite` files, Unity `.anim`/`.controller` animation clips, Godot `.tscn` scenes, or collision/navigation polygons.
- Bin-packed / whitespace-trimmed non-uniform texture atlases.
- Multiple named sockets, hurtboxes, or hitboxes per asset beyond one `(x, y)` pivot.
- Freehand drag-to-move pivot handles on the Studio preview canvas (presets and `X`/`Y` steppers are in scope).

## Acceptance criteria
- **AC-1:** Given a saved `8×8` asset in `.conjure/`, when the user runs `conjure pivot <prefix> bottom-center` (or `4,8`), then `conjure show <prefix> --meta` reports `pivot: { x: 4, y: 8 }` while the asset hash and pixels are unchanged, default `conjure export` writes `frames[0].origin: { x: 4, y: 8 }`, and `conjure pivot <prefix> --clear` removes the pivot so `--meta` omits `pivot` and export reverts to `origin: { x: 0, y: 0 }`.
- **AC-2:** Given two `8×8` assets with distinct edge and corner pixels exported with `--extrude 1 --padding 2 --scale 1` in horizontal strip (and grid) layout, when exported, then the output PNG is `22×10` (horizontal strip), every extruded border and corner pixel equals its nearest inner edge/corner pixel, the 2px inter-cell gutter is transparent index `0`, and `manifest.json` records `image.extrude: 1`, `image.padding: 2`, and inner content rects `(x: 1, y: 1, w: 8, h: 8)` and `(x: 13, y: 1, w: 8, h: 8)` (while `extrude: 0, padding: 0` omits both fields and produces byte-identical output to pre-0017 exports).
- **AC-3:** Given a 4-frame animation (`fps: 12, looping: true` with custom pivots), a single sprite, and a uniform 4-tile grid exported with `--format godot` (including `--extrude 1 --padding 1` on the tileset), when exported, then Conjure writes `<stem>.png`, `<stem>.png.import` (lossless nearest-filter, no mipmaps), and deterministic `<stem>.tres` (`SpriteFrames` with 4 `AtlasTexture` regions, `speed = 12.0`, `loop = true`, and scaled pivots for the animation; `AtlasTexture` with `region` and scaled pivot for the single sprite; `TileSet` + `TileSetAtlasSource` with exact `texture_region_size`, `margins`, and `separation` for the uniform tileset), and repeated exports produce identical bytes.
- **AC-4:** Given an animation (`fps: 10, looping: false`, custom pivot on frame `0`) exported with `--format aseprite --scale 2 --extrude 1`, when exported, then Conjure writes `<stem>.png` and `<stem>.json` in Aseprite JSON-array format preserving frame order with scaled inner `frame` rects, `duration: 100`, `meta.image: "<stem>.png"`, `meta.size` matching PNG dimensions, `meta.frameTags` containing `{ name, from: 0, to: N-1, direction: "forward", repeat: "1" }`, and `meta.slices` carrying frame `0`'s scaled pivot.
- **AC-5:** Given two `8×8` assets exported in a 1-column grid (`--layout grid --columns 1 --scale 2 --format unity`) where asset 0 has pivot `bottom-center` `(4, 8)` and asset 1 has default pivot `(0, 0)`, when exported, then Conjure writes `<stem>.png` and a deterministic `<stem>.png.meta` with a deterministic 32-hex `guid`, `textureType: 8`, `spriteMode: 2`, `filterMode: 0`, `mipmapEnabled: 0`, `textureCompression: 0`, bottom-left Y-up sprite rects (`y: 16` for top frame, `y: 0` for bottom frame), and normalized pivots (`{x: 0.5, y: 0}` and `{x: 0, y: 1}`).
- **AC-6:** Given an initialized `.conjure/` store accessed over MCP, when `conjure_set_pivot` sets and clears a pivot on a saved asset and `conjure_export` is called with `format` (`"godot"`, `"aseprite"`, `"unity"`), `extrude`, and `padding`, then `conjure_set_pivot` persists the pivot and returns `{ hash, pivot }`, `conjure_export` returns `{ png_base64, format, files: [{ name, content }, ...] }` inline without writing files outside `.conjure/`, and omitting `format` or passing `"conjure"` preserves the exact `{ png_base64, manifest }` response.
- **AC-7:** Given a saved asset selected in Studio, when the user sets its pivot via presets (`Top-Left`, `Center`, `Bottom-Center`) or `X`/`Y` steppers and exports using Studio's **Format** (`Conjure`/`Godot`/`Aseprite`/`Unity`), **Extrude**, and **Padding** controls, then the pivot persists in `.conjure/` across project reload without changing pixels or hash, and Studio writes the exact same output files as `conjure export`.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Out-of-bounds or negative pivot (`x > width`, `y > height`, `-1,0`), unknown preset, or `conjure pivot` / `conjure_set_pivot` targeting a style card hash | Rejected with actionable error (CLI exit `2`, MCP `isError: true`); zero store writes | test |
| E-2 | Out-of-range `extrude > 4`, `padding > 16`, unknown `format`, or extruded+padded+scaled sheet exceeding `2²⁶` pixels | Rejected with actionable error before allocating buffers or writing any file | test |
| E-3 | Engine export (`godot`, `aseprite`, `unity`) with an unsafe output stem (e.g. `../escape`, `.hidden`) or special characters in asset names | Unsafe stem refused by CLI (exit `2`, zero files written); frame names safely escaped/quoted in `.tres`, JSON, and `.meta` | test |
| E-4 | Godot export of 2+ mixed-width non-animation sprites in `strip_horizontal` layout | Emits a valid `SpriteFrames` `.tres` with per-frame `AtlasTexture` `Rect2` regions rather than an invalid uniform `TileSetAtlasSource` | test |
| E-5 | MCP `conjure_export` where extruded/scaled PNG exceeds the 8 MiB inline cap | Returns `isError: true` with oversize error and writes nothing | test |
| E-6 | Studio pivot controls on an unsaved pending preview, and switching projects via **open folder** | Pivot controls hidden/disabled on unsaved previews with zero store writes; switching projects clears selection/export state cleanly without cross-project bleed | test |
| E-7 | Opening a pre-0017 `.conjure/` SQLite store | Migrates idempotently, preserving all existing cards, assets, animations, tags, sets, provenance, and exact hashes, with pre-existing assets defaulting to pivot `(0, 0)` | test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): `conjure-core` stays pure (`serde` only, no I/O, no `unwrap`/`expect`/`panic!` outside tests); `conjure-export` and `conjure-store` depend only on `conjure-core`; shells hold no business logic.
- Zero new external crate dependencies (`docs/rules.md` §6).
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4).
- Preserve backwards compatibility of all pre-0017 stores, style cards, assets, and manifests (`docs/rules.md` §8).
- All tests remain 100% deterministic, offline, and runnable headlessly (`docs/rules.md` §9).
- Update `docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, `docs/reference/desktop-app.md`, and `README.md` in the same PR (`docs/rules.md` §11).

## Split
Part 8 of 9 of the 10× Conjure roadmap (Parts 1–7 merged in PRs #11–#18; this spec covers **Part 8 / Run `0017` only**; Part 9 follows in `0018`).

## Open questions
None.
