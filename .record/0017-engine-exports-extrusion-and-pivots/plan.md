# Plan: Engine-specific exports (Godot, Aseprite, Unity), 1px tile extrusion & padding, and per-asset pivots

- **Run:** 0017-engine-exports-extrusion-and-pivots
- **Spec:** spec.md (approved)
- **Scale:** L
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-core/src/lib.rs` — crate root; add `pub mod pivot;` and re-export `Pivot`, `PivotPreset`, `parse_pivot_spec`.
  - `crates/conjure-store/src/store.rs`, `crates/conjure-store/src/lib.rs` — SQLite WAL store, `Store::setup` idempotent migrations (`asset_animations` pattern at L282-307), `AssetMeta` (L66-85), `delete_asset` (L606-636), `resolve_asset` / `resolve_card` (L1085-1114).
  - `crates/conjure-export/src/lib.rs`, `manifest.rs`, `png.rs`, `error.rs` — sheet validation/composition (`validate`, `Sheet`, `MAX_SHEET_PIXELS = 1 << 26`), 8-bit indexed PNG encoding, `Manifest` (`manifest_version = 1`), `ExportOpts` (unchanged for backwards compatibility).
  - `crates/conjure-cli/src/main.rs` — manual `args: &[String]` parser, `USAGE` (L9-40), `main` dispatch (L50-93), `safe_output_stem` (L1244-1262), `run_export` (L1359-1616), mutation commands (`run_tag`/`run_untag`/`run_rename` L1618-1703).
  - `crates/conjure-mcp/src/{params.rs, results.rs, server.rs}`, `crates/conjure-mcp/tests/client.rs` — `#[tool_router]` MCP server (`MAX_MCP_PNG_BYTES = 8 * 1024 * 1024`, `results::png_size_check`, `server::success` / `server::tool_error`, `ExportOutput`, `ExportParams`).
  - `crates/conjure-app/src/{session.rs, state.rs, store_io.rs, ui.rs}` — Rune Studio app (`StudioSession`, `ExportPanel`, `AppState`, `store_io::export`, `store_io::open_project`, `ui::preview_pane`, `ui::export_panel`).
  - `docs/reference/{store,export,mcp,desktop-app}.md`, `README.md` — user docs updated in the same PR (`docs/rules.md` §11).
- **Conventions:**
  - `conjure-core` is pure (`serde` only, no I/O, no `unwrap`/`expect`/`panic!` outside tests, returns `Result<T, String>`).
  - `conjure-store` and `conjure-export` depend only on `conjure-core` (never each other); shells hold no business logic.
  - Zero new external crate dependencies (`Cargo.toml` / `Cargo.lock` untouched).
  - Existing `Store` CRUD/read methods accept exact full 64-hex asset hashes (`WHERE hash = ?1`); CLI and MCP resolve prefixes with `store.resolve_asset(prefix)`.
  - Dedicated integration test files in `crates/<crate>/tests/*.rs` for Stage 3 frozen tests (never inside production files).
- **Reuse:**
  - `conjure-store`: `Store::ensure_asset_exists`, `Store::resolve_asset`, `Store::resolve_card`, `Store::asset_summary`, `Store::animation_meta`, `Store::resolve_palette_swap`.
  - `conjure-export`: `encode_indexed_png`, `decode_indexed_png`, `validate_swap`, `MAX_SHEET_PIXELS`.
  - `conjure-cli`: `open_store`, `err`, `safe_output_stem`, `print_json`.
  - `conjure-mcp`: `results::png_size_check`, `results::png_base64`, `server::success`, `server::tool_error`, `tests/animation_parity.rs` duplex harness wrapped in `tokio::time::timeout(Duration::from_secs(10), ...)`.
  - `conjure-app`: `ui::button`, `ui::step_u32_range`, `store_io::persist_session`, `store_io::resolve_active_palette`, `tests/animation_player_and_wall.rs` headless Rune harness (`HEADLESS_LOCK`, `runtime_for`, `tap`).
- **Landmines:**
  - **No `ExportOpts` breaking changes:** 5 external sites (`cli/main.rs:1478`, `mcp/server.rs:607`, `app/store_io.rs:793,1802`, `app/tests/app.rs:510`) construct `ExportOpts { layout, scale }`. Keep `ExportOpts` and all existing `export_png*`/`export_manifest*` functions untouched and introduce `export_bundle` + `ExportBundleOpts`.
  - **Read-only SQLite open test (`store.rs:1819-1825`):** `Store::setup` must only use `CREATE TABLE IF NOT EXISTS asset_pivots (...)` — never unconditional write DML. Also delete from `asset_pivots` in `delete_asset`'s transaction.
  - **Hardcoded 14-tool MCP assertions:** Adding `conjure_set_pivot` requires updating `crates/conjure-mcp/src/server.rs` (`server_identity_and_tool_names`, `get_info`, file header, and 4 `ExportParams` test literals) and `crates/conjure-mcp/tests/client.rs` (`lists_all_fourteen_tools` -> 15 tools).
  - **No `todo!()` stubs in async MCP tools:** Panicking in an `rmcp` handler kills the spawned server task and hangs duplex clients indefinitely. Stage 3 stubs MUST return `Err(...)` / `tool_error(...)`, and all MCP tests MUST wrap `call_tool` in `tokio::time::timeout`.
  - **Content-addressed deduplication in tests:** Assets with identical `(card_id, w, h, pixels)` hash identically (`INSERT OR IGNORE`); give distinct test assets distinct pixel grids.
  - **Existing CLI assertions (`tests/cli.rs`):** Default `conjure export` must still print exactly 2 lines (`<png>\n<json>`), preserve existing error messages, and validate `safe_output_stem` BEFORE `fs::create_dir_all`.
  - **Studio unsaved preview vs saved selection:** `preview_pane` renders saved assets only when `s.r#gen.pending_preview.is_none() && s.preview.is_some()` and `s.selection.last().is_some()`. Guard pivot controls/handlers against `pending_preview`, and reset `selected_pivot` + `export` defaults on `open_project` before `apply_session`.
  - **Stage 3 pre-freeze quality gate:** Run `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` before committing frozen tests.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests use Mesa software Vulkan (`libxkbcommon-dev mesa-vulkan-drivers libvulkan1`) |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `N/A: cargo-audit not installed locally and 0 dependencies change` | zero `Cargo.toml`/`Cargo.lock` changes in 0017 |
| skills | `bash scripts/check-skills.sh` | passes locally; CI parity |
| ci | `.github/workflows/ci.yml` | runs `skills`, `fmt`, `clippy`, `test` |

## Approach
Add pure `Pivot` and `PivotPreset` types + parsing/bounds validation to `conjure-core` so every crate shares one source of truth. Store optional per-asset pivots in an idempotently migrated `asset_pivots` SQLite table in `conjure-store` (metadata only, leaving asset hashes/blobs untouched). Extend `conjure-export` with backwards-compatible `ManifestImage` fields (`extrude`, `padding`, omitted when `0`) and a unified `export_bundle` API supporting 1–4px border extrusion, 0–16px transparent cell gutters, per-frame pivots, and deterministic `conjure`, `godot`, `aseprite`, and `unity` formatters (using a tiny pure-Rust SHA-256 helper for deterministic Unity GUIDs and Godot UIDs with zero new dependencies). Wire all features into `conjure-cli`, `conjure-mcp`, `conjure-app`, and the reference docs in parallel waves.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| `Pivot` home | `conjure-core::pivot` (`Pivot`, `PivotPreset`, `parse_pivot_spec`) | Duplicating pivot structs in `conjure-store` and `conjure-export` | Honors `docs/rules.md` §1 layering (`store` and `export` depend only on `core`; shells hold no business logic) |
| `conjure-export` API evolution | Keep `ExportOpts` & existing fns intact; add `ExportBundleOpts` + `export_bundle` | Adding breaking pub fields to `ExportOpts` | Zero breakage to existing callers/tests and single-pass sheet composition |
| Unity GUID / Godot UID hashing | Pure-Rust SHA-256 helper inside `conjure-export/src/formats.rs` | Adding `blake3` or `uuid` to `conjure-export/Cargo.toml` | Zero `Cargo.toml`/`Cargo.lock` changes (`docs/rules.md` §6), 100% deterministic |

## Interfaces
```rust
// === crates/conjure-core/src/pivot.rs (re-exported in conjure_core) ===
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pivot {
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PivotPreset {
    TopLeft,
    Center,
    BottomCenter,
}

impl Pivot {
    pub const ZERO: Self = Self { x: 0, y: 0 };
    pub fn validate(&self, width: u32, height: u32) -> Result<(), String>;
}

impl PivotPreset {
    pub fn parse(s: &str) -> Option<Self>; // "top-left" | "center" | "bottom-center"
    pub fn as_str(self) -> &'static str;
    pub fn resolve(self, width: u32, height: u32) -> Pivot;
}

pub fn parse_pivot_spec(spec: &str, width: u32, height: u32) -> Result<Pivot, String>;

// === crates/conjure-store/src/store.rs ===
// SQLite migration in Store::setup:
//   CREATE TABLE IF NOT EXISTS asset_pivots (
//       asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE,
//       x INTEGER NOT NULL,
//       y INTEGER NOT NULL
//   );
// AssetMeta adds:
//   #[serde(default, skip_serializing_if = "Option::is_none")]
//   pub pivot: Option<conjure_core::Pivot>,
impl Store {
    pub fn set_pivot(&self, asset_hash: &str, pivot: conjure_core::Pivot) -> Result<(), StoreError>;
    pub fn clear_pivot(&self, asset_hash: &str) -> Result<(), StoreError>;
    pub fn get_pivot(&self, asset_hash: &str) -> Result<Option<conjure_core::Pivot>, StoreError>;
    pub fn get_pivots(
        &self,
        hashes: &[String],
    ) -> Result<std::collections::HashMap<String, conjure_core::Pivot>, StoreError>;
}

// === crates/conjure-export/src/{manifest.rs, lib.rs, formats.rs} ===
pub const MAX_EXTRUDE: u32 = 4;
pub const MAX_PADDING: u32 = 16;

// ManifestImage adds:
//   #[serde(default, skip_serializing_if = "Option::is_none")]
//   pub extrude: Option<u32>,
//   #[serde(default, skip_serializing_if = "Option::is_none")]
//   pub padding: Option<u32>,

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    #[default]
    Conjure,
    Godot,
    Aseprite,
    Unity,
}

impl ExportFormat {
    pub fn parse(s: &str) -> Result<Self, ExportError>;
    pub fn as_str(self) -> &'static str;
}

#[derive(Debug, Clone)]
pub struct ExportBundleOpts<'a> {
    pub layout: SheetLayout,
    pub scale: u32,
    pub extrude: u32,
    pub padding: u32,
    pub format: ExportFormat,
    pub swap: Option<PaletteSwapRef<'a>>,
    pub animation: Option<ManifestAnimation>,
    pub pivots: Option<&'a [conjure_core::Pivot]>,
    pub card_hash: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExportFile {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportBundle {
    pub stem: String,
    pub png_name: String,
    pub png: Vec<u8>,
    pub manifest: Manifest,
    pub format: ExportFormat,
    pub files: Vec<ExportFile>,
}

pub fn export_bundle(
    card: &StyleCard,
    assets: &[Asset],
    names: &[String],
    opts: &ExportBundleOpts<'_>,
) -> Result<ExportBundle, ExportError>;

// === crates/conjure-cli/src/main.rs ===
// conjure pivot <hash-or-prefix> (<x,y> | top-left | center | bottom-center | --clear)
// conjure export [<hash-or-prefix>...] [--tag <tag>] [--set <set-name>]
//   [--layout strip_horizontal|grid] [--columns <n>] [--scale <1-16>]
//   [--extrude <0-4>] [--padding <0-16>] [--format conjure|godot|aseprite|unity]
//   [--palette-swap <name-or-card-prefix-or-file>] --out <dir>

// === crates/conjure-mcp/src/{params.rs, results.rs, server.rs} ===
pub struct SetPivotParams {
    pub hash: String,
    #[serde(default)]
    pub pivot: Option<serde_json::Value>, // {x, y} | "top-left" | "center" | "bottom-center" | null
}
pub fn parse_pivot_param(
    value: Option<&serde_json::Value>,
    width: u32,
    height: u32,
) -> Result<Option<conjure_core::Pivot>, String>;

// ExportParams adds:
//   #[serde(default)] pub format: Option<String>,
//   #[serde(default)] pub extrude: Option<u32>,
//   #[serde(default)] pub padding: Option<u32>,

pub struct SetPivotOutput {
    pub hash: String,
    pub pivot: Option<conjure_core::Pivot>,
}
pub struct EngineExportOutput {
    pub png_base64: String,
    pub format: String,
    pub files: Vec<conjure_export::ExportFile>,
}
// Tool: conjure_set_pivot -> SetPivotOutput
// Tool: conjure_export -> ExportOutput (format omitted / "conjure") | EngineExportOutput (godot/aseprite/unity)

// === crates/conjure-app/src/{session.rs, state.rs, store_io.rs, ui.rs} ===
// StudioSession adds: export_format: String ("conjure"), export_extrude: u32 (0), export_padding: u32 (0)
// ExportPanel adds: format: ExportFormat, extrude: u32, padding: u32
// AppState adds: selected_pivot: Option<conjure_core::Pivot>
// store_io adds:
//   pub fn set_selected_pivot(state: &mut AppState, pivot: conjure_core::Pivot);
//   pub fn set_selected_pivot_preset(state: &mut AppState, preset: conjure_core::PivotPreset);
//   pub fn adjust_selected_pivot(state: &mut AppState, dx: i32, dy: i32);
// UI widget keys:
//   Inspector Pivot (saved assets only, hidden on pending_preview):
//     "pivot-value", "pivot-top-left", "pivot-center", "pivot-bottom-center",
//     "pivot-x-down", "pivot-x-value", "pivot-x-up",
//     "pivot-y-down", "pivot-y-value", "pivot-y-up"
//   Export Panel:
//     "export-format-conjure", "export-format-godot", "export-format-aseprite", "export-format-unity",
//     "export-extrude-down", "export-extrude-value", "export-extrude-up",
//     "export-padding-down", "export-padding-value", "export-padding-up"
```

## Tasks

### T1: Add pure `Pivot` and `PivotPreset` types & parsing to `conjure-core`
- **Commit:** `feat(core): add pivot types, presets, and coordinate parsing [T1]`
- **Files:** `CREATE crates/conjure-core/src/pivot.rs`, `MODIFY crates/conjure-core/src/lib.rs`
- **Depends on:** —
- **Serves:** AC-1, E-1
- **Change:**
  - Create `crates/conjure-core/src/pivot.rs` implementing `Pivot` (`x: u32, y: u32`, `ZERO`, `validate(width, height)`), `PivotPreset` (`TopLeft`, `Center`, `BottomCenter`, `parse`, `as_str`, `resolve`), and `parse_pivot_spec(spec, width, height)`.
  - `parse_pivot_spec` accepts case-insensitive presets (`top-left`, `center`, `bottom-center`) or `x,y` unsigned integers, rejects empty strings, negative coordinates (e.g. `-1,0`), non-integers, extra commas, unknown presets, and out-of-bounds `x > width || y > height` with clear `Result<Pivot, String>` errors. No `unwrap`/`expect`/`panic!` outside tests.
  - Export `pub mod pivot;` and `pub use pivot::{Pivot, PivotPreset, parse_pivot_spec};` in `crates/conjure-core/src/lib.rs`.
- **Done check:** `cargo test -p conjure-core && cargo clippy -p conjure-core --all-targets -- -D warnings`

### T2: Add per-asset pivot storage & migration to `conjure-store`
- **Commit:** `feat(store): persist per-asset pivots in asset_pivots table [T2]`
- **Files:** `MODIFY crates/conjure-store/src/store.rs`, `MODIFY crates/conjure-store/src/lib.rs`
- **Depends on:** T1
- **Serves:** AC-1, E-1, E-7
- **Change:**
  - In `Store::setup` (second `execute_batch`), add `CREATE TABLE IF NOT EXISTS asset_pivots(asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE, x INTEGER NOT NULL, y INTEGER NOT NULL);` (read-only DB safe).
  - Add `#[serde(default, skip_serializing_if = "Option::is_none")] pub pivot: Option<conjure_core::Pivot>` to `AssetMeta` and populate it in `Store::asset_meta` via `self.get_pivot(asset_hash)?`.
  - Implement `Store::set_pivot(&self, asset_hash: &str, pivot: conjure_core::Pivot)` (checks asset existence and dimensions, validates bounds via `pivot.validate(w, h)`, upserts via `ON CONFLICT(asset_hash) DO UPDATE`), `Store::clear_pivot(&self, asset_hash: &str)` (`ensure_asset_exists` + `DELETE`), `Store::get_pivot(&self, asset_hash: &str) -> Result<Option<Pivot>, StoreError>`, and `Store::get_pivots(&self, hashes: &[String]) -> Result<HashMap<String, Pivot>, StoreError>`.
  - In `Store::delete_asset`, add `DELETE FROM asset_pivots WHERE asset_hash = ?1` inside the transaction.
  - Re-export `Pivot` if helpful from `lib.rs` (keeping all existing re-exports intact).
- **Done check:** `cargo test -p conjure-store && cargo clippy -p conjure-store --all-targets -- -D warnings`

### T3: Add tile extrusion, padding, pivots, and Godot/Aseprite/Unity formatters to `conjure-export`
- **Commit:** `feat(export): add extrusion, padding, pivots, and Godot/Aseprite/Unity formats [T3]`
- **Files:** `MODIFY crates/conjure-export/src/manifest.rs`, `CREATE crates/conjure-export/src/formats.rs`, `MODIFY crates/conjure-export/src/lib.rs`
- **Depends on:** T1
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, E-2, E-3, E-4
- **Change:**
  - In `manifest.rs`: add `#[serde(default, skip_serializing_if = "Option::is_none")] pub extrude: Option<u32>` and `pub padding: Option<u32>` to `ManifestImage` (updating internal test struct literals with `None`).
  - In `lib.rs`:
    - Export `MAX_EXTRUDE = 4`, `MAX_PADDING = 16`, `ExportFormat`, `ExportBundleOpts`, `ExportFile`, `ExportBundle`, and `export_bundle`.
    - Keep `ExportOpts` and all existing `export_png*`/`export_manifest*` functions 100% backwards-compatible (`extrude = 0, padding = 0, pivots = None`).
    - Implement `compose_sheet` with checked arithmetic: validate `extrude <= 4`, `padding <= 16`, `scale 1..=16`, `pivots` length & bounds, `animation.fps > 0`, palette, verification, layout, and `png_width * png_height <= MAX_SHEET_PIXELS (1 << 26)` BEFORE buffer allocation.
    - Compose unscaled canvas initialized to `0u8` (transparent padding gutters); for each frame `(fx, fy, fw, fh)`, fill `(fx - e .. fx + fw + e) × (fy - e .. fy + fh + e)` using clamped source coordinates `src_x = dx.saturating_sub(e).min(fw - 1)`, `src_y = dy.saturating_sub(e).min(fh - 1)`; nearest-neighbor scale by `scale`; record inner unscaled `(fx, fy, fw, fh)` rects and `ManifestOrigin { x: pivot.x, y: pivot.y }`; set `image.extrude`/`image.padding` to `Some(v)` iff `v > 0`.
  - Create `crates/conjure-export/src/formats.rs`:
    - Pure-Rust deterministic SHA-256 helper (zero dependencies) for Unity 32-hex `guid` / `spriteID` / `internalID` and Godot `uid://conjure_<16-hex>`.
    - Safe string escaping/quoting for Godot strings and Unity YAML scalars (handling `"`, `\`, `:`, `#`, newlines, spaces).
    - `format_sidecars(format, stem, &manifest, &png, extrude, padding) -> Result<Vec<ExportFile>, ExportError>`:
      - `Conjure`: `[<stem>.json]` (`serde_json::to_string_pretty(&manifest)`).
      - `Godot`: `[<stem>.png.import, <stem>.tres]`:
        - `.png.import`: `CompressedTexture2D`, `source_file="res://<stem>.png"`, `compress/mode=0`, `mipmaps/generate=false`, `process/fix_alpha_border=false`, `detect_3d/compress_to=0`.
        - `.tres`: `SpriteFrames` (`format=3`, `AtlasTexture` sub-resources with scaled `Rect2`, `speed = <fps>.0`, `loop = <bool>`, `metadata/pivots`) when animation OR 2+ mixed-size sprites; `AtlasTexture` (`format=3`, scaled `Rect2`, `metadata/pivot`) when single non-animation sprite; `TileSet` + `TileSetAtlasSource` (`texture_region_size`, `margins = Vector2i(e*s, e*s)`, `separation = Vector2i((2*e+p)*s, (2*e+p)*s)`, per-tile `<col>:<row>/0 = 0` + `<col>:<row>/0/texture_origin` for custom pivots, `metadata/pivots`) when 2+ uniform-sized non-animation tiles.
      - `Aseprite`: `[<stem>.json]` in Aseprite JSON-array format (`frames` array with scaled inner `frame`, `rotated: false`, `trimmed: false`, `spriteSourceSize`, `sourceSize`, `duration` = `max(1, (1000 + fps/2) / fps)` for animations or `100` for static; `meta` with `app: "conjure"`, `version: "1"`, `image: "<stem>.png"`, `format: "I8"`, `size`, `scale: "1"`, `frameTags` with optional `"repeat": "1"` when `!looping`, and `slices` for frames with non-zero pivots).
      - `Unity`: `[<stem>.png.meta]` with `fileFormatVersion: 2`, deterministic 32-hex `guid`, `textureType: 8`, `spriteMode: 2`, `spritePixelsPerUnit: frames[0].h * scale`, `filterMode: 0`, `mipmapEnabled: 0`, `textureCompression: 0`, and `spriteSheet.sprites` with bottom-left Y-up rects (`y = png_height - (fy + fh) * scale`) and normalized custom pivots (`alignment: 9`, `pivot: {x: ox/fw, y: 1 - oy/fh}` formatted cleanly without trailing zeros or `-0`).
- **Done check:** `cargo test -p conjure-export && cargo clippy -p conjure-export --all-targets -- -D warnings`

### T4: Wire `conjure pivot` and `conjure export --format --extrude --padding` in `conjure-cli`
- **Commit:** `feat(cli): add pivot command and engine export flags [T4]`
- **Files:** `MODIFY crates/conjure-cli/src/main.rs`
- **Depends on:** T1, T2, T3
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, E-1, E-2, E-3
- **Change:**
  - Update `USAGE` and `main` dispatch with `"pivot" => run_pivot(&args[2..])`.
  - Implement `run_pivot(args: &[String]) -> ExitCode`:
    - Accepts `<hash-or-prefix> <x,y|top-left|center|bottom-center>` or `<hash-or-prefix> --clear` (in either order).
    - Resolves asset via `store.resolve_asset`; if `NotFound` and `store.resolve_card` succeeds, exits `2` with `error: <prefix> is a style card, not an asset`.
    - For `--clear`, calls `store.clear_pivot(&hash)`; otherwise fetches `store.asset_summary(&hash)`, parses via `conjure_core::parse_pivot_spec(&spec, summary.width, summary.height)` (exit `2`, zero writes on error), and calls `store.set_pivot(&hash, pivot)`.
  - Update `run_export`:
    - Parse `--format <conjure|godot|aseprite|unity>` (default `conjure`), `--extrude <0-4>` (default `0`), `--padding <0-16>` (default `0`), rejecting duplicates and invalid values with exit `2` before creating `--out`.
    - Load stored pivots via `store.get_pivots(&hashes)` in selection order (default `Pivot::ZERO`).
    - Call `conjure_export::export_bundle(&card, &assets, &names, &bundle_opts)`.
    - Validate `safe_output_stem(&bundle.png_name)` AND ensure every `file.name` has no path separators / `..` BEFORE `fs::create_dir_all(&out_dir)`.
    - Write `<out>/<png_name>` and each `<out>/<file.name>` and print each path on its own line (preserving exact 2-line output for default `conjure` format).
- **Done check:** `cargo test -p conjure-cli && cargo clippy -p conjure-cli --all-targets -- -D warnings`

### T5: Wire `conjure_set_pivot` and engine export params in `conjure-mcp`
- **Commit:** `feat(mcp): add conjure_set_pivot and engine export options [T5]`
- **Files:** `MODIFY crates/conjure-mcp/src/params.rs`, `MODIFY crates/conjure-mcp/src/results.rs`, `MODIFY crates/conjure-mcp/src/server.rs`, `MODIFY crates/conjure-mcp/tests/client.rs`
- **Depends on:** T1, T2, T3
- **Serves:** AC-6, E-1, E-5
- **Change:**
  - In `params.rs`: add `SetPivotParams`, `parse_pivot_param` (accepts `None`/JSON `null` to clear, preset string via `parse_pivot_spec`, or strict `{ "x": u32, "y": u32 }` object rejecting negative/float/missing/extra keys, validated against `(w, h)`), and add optional `format`, `extrude`, `padding` fields (`#[serde(default)]`) to `ExportParams`.
  - In `results.rs`: add `SetPivotOutput` and `EngineExportOutput` (preserving `ExportOutput` unchanged).
  - In `server.rs`:
    - Add `conjure_set_pivot` `#[tool]` handler (resolves asset, rejects style card hashes with clear `tool_error`, parses pivot, calls `set_pivot`/`clear_pivot`, returns `SetPivotOutput`).
    - Update `conjure_export` to parse `format`/`extrude`/`padding`, load stored pivots via `store.get_pivots`, call `export_bundle`, check `results::png_size_check(bundle.png.len())` (8 MiB cap), and return `ExportOutput` for `Conjure` or `EngineExportOutput` (`{ png_base64, format, files }`) for `Godot`/`Aseprite`/`Unity` with zero external disk writes.
    - Update `server.rs` doc comment, `get_info()` instructions, 4 unit-test `ExportParams` literals, `server_identity_and_tool_names`, and `crates/conjure-mcp/tests/client.rs` to reflect 15 tools including `conjure_set_pivot`.
- **Done check:** `cargo test -p conjure-mcp && cargo clippy -p conjure-mcp --all-targets -- -D warnings`

### T6: Add Inspector Pivot controls and Export Format/Extrude/Padding controls in `conjure-app`
- **Commit:** `feat(app): add Studio pivot controls and engine export options [T6]`
- **Files:** `MODIFY crates/conjure-app/src/session.rs`, `MODIFY crates/conjure-app/src/state.rs`, `MODIFY crates/conjure-app/src/store_io.rs`, `MODIFY crates/conjure-app/src/ui.rs`
- **Depends on:** T1, T2, T3
- **Serves:** AC-7, E-6
- **Change:**
  - `session.rs`: add `export_format` (`"conjure"`), `export_extrude` (`0`), `export_padding` (`0`) to `StudioSession`, `Default`, `load_session` (lenient validation: valid formats, `0..=4`, `0..=16`), `save_session`, and unit test literal.
  - `state.rs`: add `format: ExportFormat`, `extrude: u32`, `padding: u32` to `ExportPanel`; add `selected_pivot: Option<Pivot>` to `AppState`; update `init_from`, `to_session`, `apply_loaded_session`.
  - `store_io.rs`:
    - Add `set_selected_pivot`, `set_selected_pivot_preset`, `adjust_selected_pivot` (no-op if `pending_preview.is_some()` or no active saved selection; clamps `0..=w`, `0..=h`; calls `store.clear_pivot` when `Pivot::ZERO` else `store.set_pivot`; updates `state.selected_pivot`).
    - Populate `state.selected_pivot` on `select`/`toggle_select`/`select_all_visible`; reset `state.selected_pivot = None` on `select_card`/`clear_selection`/`delete_asset`/`open_project`; reset `state.export` to defaults in `open_project` before `apply_session` so switching projects never bleeds export settings.
    - Update `store_io::export` to load stored pivots + animation metadata (matching CLI/MCP parity), call `conjure_export::export_bundle`, validate `safe_output_stem` before `create_dir_all`, write PNG + all sidecar files, and report newline-joined paths in `state.export.message`.
  - `ui.rs`:
    - In `preview_pane` (only when `s.r#gen.pending_preview.is_none() && s.preview.is_some()` and `s.selection.last().is_some()`): add Pivot bar with `"pivot-value"`, `"pivot-top-left"`, `"pivot-center"`, `"pivot-bottom-center"`, `"pivot-x-down"`, `"pivot-x-value"`, `"pivot-x-up"`, `"pivot-y-down"`, `"pivot-y-value"`, `"pivot-y-up"`.
    - In `export_panel`: add Format selector (`"export-format-conjure"`, `"export-format-godot"`, `"export-format-aseprite"`, `"export-format-unity"`), Extrude stepper (`"export-extrude-down"`, `"export-extrude-value"`, `"export-extrude-up"`, `0..=4`), and Padding stepper (`"export-padding-down"`, `"export-padding-value"`, `"export-padding-up"`, `0..=16`), persisting session on change.
- **Done check:** `cargo test -p conjure-app && cargo clippy -p conjure-app --all-targets -- -D warnings`

### T7: Update reference documentation and `README.md`
- **Commit:** `docs: document pivots, extrusion, and engine export formats [T7]`
- **Files:** `MODIFY docs/reference/store.md`, `MODIFY docs/reference/export.md`, `MODIFY docs/reference/mcp.md`, `MODIFY docs/reference/desktop-app.md`, `MODIFY README.md`
- **Depends on:** T4, T5, T6
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, AC-7
- **Change:**
  - `docs/reference/store.md`: add `asset_pivots` schema, `conjure pivot` command, and `pivot` field in `conjure show --meta`.
  - `docs/reference/export.md`: document `--format conjure|godot|aseprite|unity`, `--extrude <0-4>`, `--padding <0-16>`, `image.extrude`/`image.padding`, per-asset `origin` pivots, and each engine's generated sidecar files.
  - `docs/reference/mcp.md`: document `conjure_set_pivot` and `conjure_export` `format`/`extrude`/`padding` inputs and outputs.
  - `docs/reference/desktop-app.md`: document Inspector Pivot controls, Export Format/Extrude/Padding controls, and session persistence.
  - `README.md`: update MCP tool count to 15, move Godot/Aseprite/Unity exporters out of "Planned", and add `conjure pivot` + new `conjure export` flags to Commands.
- **Done check:** `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |
| 2 | T2, T3 |
| 3 | T4, T5, T6 |
| 4 | T7 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1, T2, T3, T4, T7 | `crates/conjure-core/tests/pivot_spec.rs`, `crates/conjure-store/tests/pivot_store.rs`, `crates/conjure-cli/tests/engine_exports_and_pivots.rs` |
| AC-2 | T3, T4, T7 | `crates/conjure-export/tests/engine_exports_and_extrusion.rs`, `crates/conjure-cli/tests/engine_exports_and_pivots.rs` |
| AC-3 | T3, T4, T7 | `crates/conjure-export/tests/engine_exports_and_extrusion.rs`, `crates/conjure-cli/tests/engine_exports_and_pivots.rs` |
| AC-4 | T3, T4, T7 | `crates/conjure-export/tests/engine_exports_and_extrusion.rs`, `crates/conjure-cli/tests/engine_exports_and_pivots.rs` |
| AC-5 | T3, T4, T7 | `crates/conjure-export/tests/engine_exports_and_extrusion.rs`, `crates/conjure-cli/tests/engine_exports_and_pivots.rs` |
| AC-6 | T2, T3, T5, T7 | `crates/conjure-mcp/tests/engine_exports_and_pivots.rs` |
| AC-7 | T2, T3, T6, T7 | `crates/conjure-app/tests/studio_pivots_and_exports.rs` |
| E-1 | T1, T2, T4, T5 | `crates/conjure-core/tests/pivot_spec.rs`, `crates/conjure-store/tests/pivot_store.rs`, `crates/conjure-cli/tests/engine_exports_and_pivots.rs`, `crates/conjure-mcp/tests/engine_exports_and_pivots.rs` |
| E-2 | T3, T4 | `crates/conjure-export/tests/engine_exports_and_extrusion.rs`, `crates/conjure-cli/tests/engine_exports_and_pivots.rs` |
| E-3 | T3, T4 | `crates/conjure-export/tests/engine_exports_and_extrusion.rs`, `crates/conjure-cli/tests/engine_exports_and_pivots.rs` |
| E-4 | T3 | `crates/conjure-export/tests/engine_exports_and_extrusion.rs` |
| E-5 | T5 | `crates/conjure-mcp/tests/engine_exports_and_pivots.rs` |
| E-6 | T6 | `crates/conjure-app/tests/studio_pivots_and_exports.rs` |
| E-7 | T2 | `crates/conjure-store/tests/pivot_store.rs` |

## Risks
- **SQLite schema migration:** Adding `asset_pivots` via `CREATE TABLE IF NOT EXISTS` must stay read-only safe (`store.rs:1819-1825`) and preserve all pre-0017 tables and exact content hashes (verified by `E-7`).
- **Backwards compatibility of `manifest.json` and `conjure_export`:** `extrude`/`padding` on `ManifestImage` must omit when `0` and default on deserialize; `conjure_export` with omitted/`"conjure"` format must return the exact `{ png_base64, manifest }` JSON object.
- **No new dependencies:** Zero external crates added (`Cargo.toml` and `Cargo.lock` untouched).
- **MCP tool count lockstep:** Adding `conjure_set_pivot` updates the MCP tool list from 14 to 15 tools across `server.rs`, `tests/client.rs`, `docs/reference/mcp.md`, and `README.md`.

## Changelog
- r1: initial plan
