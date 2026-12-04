# Reference: export

`conjure-export` turns verified assets into one indexed-color PNG sheet plus a
JSON manifest describing it. The same inputs always produce the same bytes.

## Rules

- **All assets come from one style card.** Each must pass verification against
  it, and the palette must have 1 to 256 colors with valid hex values.
- **Layouts:**
  - `strip_horizontal` (default): assets side by side. All must be the same
    height.
  - `grid` with `columns ≥ 1`: filled row by row. All assets must be the same
    size.
- **Scale** 1 to 16 (default 1). Each pixel becomes a scale × scale block, with
  no smoothing.
- **Extrude** 0 to 4 (default 0). Repeats each frame's edge pixels outward by
  `extrude` unscaled pixels to prevent texture-bleed artifacts.
- **Padding** 0 to 16 (default 0). Adds `padding` unscaled transparent pixels
  between adjacent frames in the sheet.
- **Size cap:** a sheet over 2²⁶ pixels (67,108,864) after scaling is refused.
  Nothing is written when any rule fails.

## The PNG

- Indexed color, 8-bit, even for small palettes.
- `PLTE` holds the palette in order. `tRNS` makes index 0 fully transparent;
  every other index is fully opaque.
- Decoding the PNG gives back the exact index grid, not just the same colors.

## The manifest

Written next to the PNG. `manifest_version` is 1.

```json
{
  "manifest_version": 1,
  "style_card": {
    "id": "demo-palette",
    "hash": "<card hash>",
    "palette": [
      { "index": 0, "name": "background", "hex": "#101010", "transparent": true },
      { "index": 1, "name": "outline", "hex": "#000000", "transparent": false }
    ]
  },
  "image": {
    "file": "demo.png",
    "layout": "grid",
    "columns": 2,
    "scale": 4,
    "png_width": 64,
    "png_height": 64
  },
  "frames": [
    { "name": "demo#0", "index": 0, "x": 0, "y": 0, "w": 8, "h": 8, "origin": { "x": 0, "y": 0 } }
  ]
}
```

- `style_card.hash` is the card's store hash when the card came from the store,
  and `null` otherwise.
- `palette_swap` (optional string) appears at the top level of the manifest when
  a palette swap was applied, and is omitted when no swap is used.
- `animation` (optional `{ "fps": <u32>, "looping": <bool> }`) appears at the
  top level of the manifest when exporting an `animation` asset (via
  `export_manifest_with_options` or `conjure export` / `conjure_export`), and
  is omitted otherwise.
- `image.columns` appears only for `grid`.
- `image.extrude` and `image.padding` appear when non-zero and are omitted when `0`.
- `image.file` is the first asset's name up to any `#`, plus `.png`.
- **Frame positions and sizes are in unscaled pixels.** Multiply by `scale` to
  get PNG coordinates.
- Frame `name` matches the store: the request name for a sprite, `<name>#<i>`
  for a tile or animation frame (`<name>#0..N-1`).
- `origin` is the asset's per-asset pivot (`{ "x": <i32>, "y": <i32> }`),
  defaulting to `{ "x": 0, "y": 0 }` when no pivot is set.

## Engine formats

`--format` selects the exported sidecar files written alongside `<file>.png`:

- `conjure` (default): writes `<file>.json` (the Conjure manifest above).
- `godot`: writes `<file>.png.import` (Godot 4 `CompressedTexture2D` import
  file with nearest-neighbor filtering) and `<file>.tres` (`SpriteFrames`
  resource referencing the sheet).
- `aseprite`: writes `<file>.json` in Aseprite JSON-array format (`frames` array
  with `filename`, `frame`, `sourceSize`, `spriteSourceSize`, and `duration`,
  plus `meta` with `size`, `scale`, and `frameTags`).
- `unity`: writes `<file>.png.meta` (Unity `TextureImporter` sprite-sheet
  metadata with `filterMode: 0` point filtering and per-frame `SpriteMetaData`
  rects and normalized pivots).

## Commands

```
conjure export [<hash-or-prefix>...] [--tag <tag>] [--set <set-name>] [--layout strip_horizontal|grid] [--columns <n>] [--scale <1-16>] [--extrude <0-4>] [--padding <0-16>] [--format conjure|godot|aseprite|unity] [--palette-swap <name-or-card-prefix-or-file>] --out <dir>
```

Exports saved assets (defaults: horizontal strip, scale 1, extrude 0, padding 0,
format `conjure`), creates `<dir>` if needed, writes `<file>.png` and the
format's sidecar file(s), and prints their paths. Flags can appear in any order
relative to positional hashes.

- **Palette swaps:** `--palette-swap <name-or-card-prefix-or-file>` swaps the
  exported `PLTE` colors using a named swap on the asset's `StyleCard`, another
  stored card's prefix, or a `.hex`/`.gpl`/`.pal` file, without modifying
  stored pixel indices.

- **Selectors:** pass explicit `<hash-or-prefix>` arguments (preserving caller
  order), `--tag <tag>`, or `--set <set-name>` (mutually exclusive: never mix
  positional hashes with `--tag`/`--set` or combine `--tag` and `--set`).
  `--tag` selects unique assets sorted in natural numeric order (e.g. `tile#2`
  before `tile#10`), while `--set` exports unique assets in the set's stored
  order.
- **Safety:** the CLI refuses a file name that could escape `<dir>`: it must be
  ASCII letters, digits, `-`, `_` and `.`, must not start with `.`, and must
  not contain `..`.
