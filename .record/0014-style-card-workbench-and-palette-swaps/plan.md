# Plan: Style card workbench, palette file import, and zero-cost palette swaps

- **Run:** 0014-style-card-workbench-and-palette-swaps
- **Spec:** spec.md (approved)
- **Scale:** L
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-core/src/style.rs` — `StyleCard`, `PaletteColor`, `StyleCard::validate`, `parse_hex_rgb`.
  - `crates/conjure-core/src/palette.rs` (`CREATE`) — pure `.hex`/`.gpl`/`.pal` parser, format detector, index-`0` transparent slot chooser, and palette/asset swap validators.
  - `crates/conjure-core/src/lib.rs` — core re-exports.
  - `crates/conjure-store/src/hash.rs` — `card_hash` hashes `serde_json::to_string(card)` with `CARD_MAGIC`, so `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub swaps` preserves pre-0014 JSON and hashes byte-for-byte when empty.
  - `crates/conjure-store/src/palette.rs` (`CREATE`) — bounded file reader (`MAX_PALETTE_FILE_BYTES = 64 KiB`) and `Store::resolve_palette_swap` shared by CLI and MCP.
  - `crates/conjure-export/src/manifest.rs`, `crates/conjure-export/src/lib.rs` — `Manifest.palette_swap` (omitted when `None`), `PaletteSwapRef`, `export_png_with_palette`, `export_manifest_with_palette`.
  - `crates/conjure-cli/src/main.rs` — `conjure palette import` subcommand and `conjure export --palette-swap`.
  - `crates/conjure-mcp/src/params.rs`, `crates/conjure-mcp/src/server.rs` — `ExportParams.palette_swap` and `conjure_export` swap wiring.
  - `crates/conjure-app/src/{card_editor,lib,pixels,state,store_io,ui}.rs` — Studio inline Style Card editor, fork/clone, and zero-cost palette swap preview/export.
- **Conventions:**
  - `conjure-core` is pure (`serde` only, no I/O, no `unwrap`/`expect`/`panic!` outside tests, returns `Result<T, String>`).
  - Shells (`conjure-cli`, `conjure-mcp`, `conjure-app`) hold no business logic; palette parsing lives in `conjure-core`, swap resolution and bounded file reading live in `conjure-store`, PNG/manifest encoding lives in `conjure-export`.
  - Zero new external crate dependencies.
  - Dedicated integration tests in `crates/<crate>/tests/*.rs`; headless Rune UI tests run via `rune::Runtime` with `AppState::init_from(&root)` and `conjure_app::ui::view`.
- **Reuse:**
  - `PaletteColor::rgb()`, `StyleCard::MIN_PALETTE` (2), `StyleCard::MAX_PALETTE` (32), `Store::resolve_card`, `Store::load_card`, `Store::save_card`, `conjure_export::decode_indexed_png`, `rune::Tx::open_file` + `FileDialogOptions::new().filter("Palettes", &["hex", "gpl", "pal"])`.
- **Landmines:**
  - **31 existing `StyleCard { ... }` struct literals** across 28 files in `conjure-core`, `conjure-agent`, `conjure-store`, `conjure-export`, `conjure-cli`, `conjure-mcp`, and `conjure-app` require `swaps: Default::default()` once `StyleCard.swaps` is added. Stage 3 stubs must add `StyleCard.swaps` and update all 31 struct literals so the workspace compiles and all existing tests stay green during Stage 3.
  - **4 `params::ExportParams { ... }` struct literals** inside `crates/conjure-mcp/src/server.rs` unit tests require `palette_swap: None`.
  - **Existing `ExportOpts`, `export_png`, `export_manifest`, `compose`, `compose_with_opts`, `compose_rgba`, `compose_rgba_with_opts`, `palette_rgba`** keep exact signatures and behavior to avoid breaking existing callers/tests.
  - **CLI vs MCP `manifest.palette_swap` parity (AC-3 vs AC-4):** for file swaps (`ice.hex` vs `/abs/path/to/ice.hex`), set `ResolvedPaletteSwap.name` to the file basename (`"ice.hex"`) so CLI and MCP produce identical manifests without leaking absolute host paths.
  - **Local MCP security:** `Store::resolve_palette_swap` only reads files whose extension is `.hex`, `.gpl`, or `.pal` (case-insensitive) and caps reads at `64 KiB` via `Read::take(MAX_PALETTE_FILE_BYTES + 1)` to prevent arbitrary file disclosure or memory exhaustion.
  - **`.hex` comments vs malformed hex:** treat `//...`, bare `#`, and `#<whitespace>...` as comments, while `#<non-whitespace>` (e.g. `#zzzzzz`, `#12345`) is parsed as hex so malformed hex lines fail instead of being silently ignored.
  - **`cargo-audit` is not installed** in this environment; verify step runs with `--skip audit` (zero new dependencies).

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests need Vulkan / Mesa software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `cargo audit` | tool not installed in local env; skip in verify with justification since zero dependencies are added |
| skills | `bash scripts/check-skills.sh` | |
| ci | `.github/workflows/ci.yml` | parity reference |

## Approach
Add pure `.hex`/`.gpl`/`.pal` palette parsing, non-colliding index-`0` transparent slot synthesis, and swap validation to `conjure-core`, while extending `StyleCard` with `swaps: BTreeMap<String, Vec<PaletteColor>>` (`skip_serializing_if = "BTreeMap::is_empty"`). Add shared bounded palette file reading and swap resolution (`Store::resolve_palette_swap`) in `conjure-store`, and backwards-compatible `export_png_with_palette` / `export_manifest_with_palette` + `Manifest.palette_swap` in `conjure-export`. Wire `conjure palette import` and `conjure export --palette-swap` in `conjure-cli`, `ExportParams.palette_swap` in `conjure-mcp`, and the inline `CardEditorState` + `ActivePaletteSwap` preview/export flow in `conjure-app`.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Studio editor scope | Full inline editor + fork card | Palette-only editor; raw JSON editor | User selected full inline editor + fork card in Stage 1 |
| Palette import index-`0` & cap | Auto-prepend non-colliding index-`0` transparent slot, dedup, max 31 opaque | Raw slot-0 hijack | User selected auto-prepend + dedup + 31 opaque cap in Stage 1 |
| Palette swap model | Named `StyleCard` swaps + ad-hoc name/card/file overrides | Named-only; ad-hoc-only | User selected both named swaps and ad-hoc overrides in Stage 1 |
| Swap length validation | Exact `card.palette.len()` for stored named swaps; `2..=32` covering max used pixel index for ad-hoc overrides | Strict-only; lenient-stored | User selected strict stored / flexible ad-hoc in Stage 1 |
| `StyleCard.swaps` representation | `BTreeMap<String, Vec<PaletteColor>>` with `skip_serializing_if = "BTreeMap::is_empty"` | `HashMap` or separate SQLite table | Deterministic key ordering for canonical JSON & exact hash preservation when empty |
| `conjure-export` API compatibility | Add `PaletteSwapRef` + `export_*_with_palette` + `Manifest.palette_swap` | Mutating `ExportOpts` / `export_png` / `export_manifest` | Zero-breakage for existing callers and frozen tests |

## Interfaces
```rust
// 1. crates/conjure-core/src/palette.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteFormat {
    Hex,
    Gpl,
    Pal,
}

pub fn detect_palette_format(filename: Option<&str>, content: &str) -> PaletteFormat;
pub fn parse_palette(text: &str, format: Option<PaletteFormat>) -> Result<Vec<PaletteColor>, String>;
pub fn parse_palette_with_filename(text: &str, filename: Option<&str>) -> Result<Vec<PaletteColor>, String>;
pub fn validate_palette_entries(palette: &[PaletteColor]) -> Result<(), String>;
pub fn validate_palette_for_assets(palette: &[PaletteColor], assets: &[Asset]) -> Result<(), String>;
pub fn max_palette_index(assets: &[Asset]) -> Option<u8>;

// 2. crates/conjure-core/src/style.rs & crates/conjure-core/src/lib.rs
// Added field on StyleCard:
#[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
pub swaps: std::collections::BTreeMap<String, Vec<PaletteColor>>,

impl StyleCard {
    pub fn with_palette(&self, palette: Vec<PaletteColor>) -> StyleCard;
    pub fn fork_copy(&self) -> StyleCard;
}
// Re-exports in conjure_core: PaletteFormat, detect_palette_format, max_palette_index,
// parse_palette, parse_palette_with_filename, validate_palette_entries, validate_palette_for_assets.

// 3. crates/conjure-store/src/palette.rs & crates/conjure-store/src/lib.rs
pub const MAX_PALETTE_FILE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPaletteSwap {
    pub name: String,
    pub palette: Vec<conjure_core::PaletteColor>,
}

pub fn read_palette_file(path: &std::path::Path) -> Result<Vec<conjure_core::PaletteColor>, StoreError>;

impl Store {
    pub fn resolve_palette_swap(
        &self,
        card: &conjure_core::StyleCard,
        spec: &str,
        base_dir: &std::path::Path,
    ) -> Result<ResolvedPaletteSwap, StoreError>;
}
// Re-exports in conjure_store: MAX_PALETTE_FILE_BYTES, ResolvedPaletteSwap, read_palette_file.

// 4. crates/conjure-export/src/manifest.rs & crates/conjure-export/src/lib.rs
// Added field on Manifest:
#[serde(default, skip_serializing_if = "Option::is_none")]
pub palette_swap: Option<String>,

#[derive(Debug, Clone, Copy)]
pub struct PaletteSwapRef<'a> {
    pub name: &'a str,
    pub palette: &'a [conjure_core::PaletteColor],
}

pub fn export_png_with_palette(
    card: &StyleCard,
    assets: &[Asset],
    opts: &ExportOpts,
    swap: Option<PaletteSwapRef<'_>>,
) -> Result<Vec<u8>, ExportError>;

pub fn export_manifest_with_palette(
    card: &StyleCard,
    assets: &[Asset],
    names: &[String],
    opts: &ExportOpts,
    swap: Option<PaletteSwapRef<'_>>,
) -> Result<Manifest, ExportError>;

// 5. crates/conjure-cli/src/main.rs
// conjure palette import <file> [--card <hash-or-prefix>] [--as-swap <swap-name>]
// conjure export (<hash-or-prefix>... | --tag <tag> | --set <set-name>) --out <dir> [--layout <strip_horizontal|grid>] [--columns <n>] [--scale <n>] [--palette-swap <swap-or-card-or-file>]

// 6. crates/conjure-mcp/src/params.rs
// Added field on ExportParams:
#[serde(default)]
#[schemars(description = "optional palette swap: named swap on card, saved card hash/prefix, or .hex/.gpl/.pal path")]
pub palette_swap: Option<String>,

// 7. crates/conjure-app/src/{card_editor,pixels,state,store_io,ui,lib}.rs
// crates/conjure-app/src/pixels.rs
pub fn palette_entries_rgba(palette: &[conjure_core::PaletteColor]) -> Vec<[u8; 4]>;
pub fn compose_rgba_with_palette(
    asset: &conjure_core::Asset,
    palette: &[conjure_core::PaletteColor],
    zoom: u32,
    opts: PreviewOpts,
) -> Option<(u32, u32, u32, Vec<u8>)>;
pub fn compose_with_palette(
    asset: &conjure_core::Asset,
    palette: &[conjure_core::PaletteColor],
    zoom: u32,
    opts: PreviewOpts,
) -> Option<Preview>;

// crates/conjure-app/src/state.rs
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ActivePaletteSwap {
    CardSwap { card_hash: String, swap_name: String },
    OtherCard { card_hash: String, card_name: String },
}
// Added fields on AppState:
pub card_editor: Option<crate::card_editor::CardEditorState>,
pub active_swap: Option<ActivePaletteSwap>,
pub preview_max_index: Option<u8>,

// crates/conjure-app/src/card_editor.rs
pub struct PaletteSlotDraft {
    pub name: String,
    pub name_edit: rune::TextEdit,
    pub hex: String,
    pub hex_edit: rune::TextEdit,
}
pub struct SwapDraft {
    pub name: String,
    pub palette: Vec<PaletteSlotDraft>,
}
pub struct CardEditorState {
    pub source_hash: Option<String>,
    pub from_pending: bool,
    pub is_fork: bool,
    pub name: String,
    pub name_edit: rune::TextEdit,
    pub id: String,
    pub id_edit: rune::TextEdit,
    pub tile_w: String,
    pub tile_w_edit: rune::TextEdit,
    pub tile_h: String,
    pub tile_h_edit: rune::TextEdit,
    pub unit_scale: String,
    pub unit_scale_edit: rune::TextEdit,
    pub outline: conjure_core::Outline,
    pub outline_color: String,
    pub outline_color_edit: rune::TextEdit,
    pub shading: conjure_core::Shading,
    pub proportions: String,
    pub proportions_edit: rune::TextEdit,
    pub era: String,
    pub era_edit: rune::TextEdit,
    pub theme: String,
    pub theme_edit: rune::TextEdit,
    pub notes: String,
    pub notes_edit: rune::TextEdit,
    pub palette: Vec<PaletteSlotDraft>,
    pub swaps: Vec<SwapDraft>,
    pub new_swap_name: String,
    pub new_swap_name_edit: rune::TextEdit,
}
impl CardEditorState {
    pub fn from_card(card: &conjure_core::StyleCard, source_hash: Option<String>, from_pending: bool) -> Self;
    pub fn from_fork(card: &conjure_core::StyleCard) -> Self;
    pub fn set_name(&mut self, value: impl Into<String>);
    pub fn set_id(&mut self, value: impl Into<String>);
    pub fn set_tile_w(&mut self, value: impl Into<String>);
    pub fn set_tile_h(&mut self, value: impl Into<String>);
    pub fn set_unit_scale(&mut self, value: impl Into<String>);
    pub fn set_outline_color(&mut self, value: impl Into<String>);
    pub fn set_proportions(&mut self, value: impl Into<String>);
    pub fn set_era(&mut self, value: impl Into<String>);
    pub fn set_theme(&mut self, value: impl Into<String>);
    pub fn set_notes(&mut self, value: impl Into<String>);
    pub fn set_slot_name(&mut self, index: usize, value: impl Into<String>);
    pub fn set_slot_hex(&mut self, index: usize, value: impl Into<String>);
    pub fn add_color(&mut self) -> Result<(), String>;
    pub fn remove_color(&mut self, index: usize) -> Result<(), String>;
    pub fn move_color_up(&mut self, index: usize) -> Result<(), String>;
    pub fn move_color_down(&mut self, index: usize) -> Result<(), String>;
    pub fn replace_palette(&mut self, palette: Vec<conjure_core::PaletteColor>);
    pub fn set_new_swap_name(&mut self, value: impl Into<String>);
    pub fn add_swap(&mut self) -> Result<(), String>;
    pub fn remove_swap(&mut self, name: &str);
    pub fn upsert_swap(&mut self, name: String, palette: Vec<conjure_core::PaletteColor>) -> Result<(), String>;
    pub fn set_swap_slot_hex(&mut self, swap_name: &str, index: usize, value: impl Into<String>);
    pub fn to_style_card(&self) -> Result<conjure_core::StyleCard, String>;
}

// crates/conjure-app/src/store_io.rs
pub fn start_edit_card(state: &mut AppState);
pub fn start_fork_card(state: &mut AppState);
pub fn cancel_edit_card(state: &mut AppState);
pub fn save_edited_card(state: &mut AppState);
pub fn import_palette_into_editor(state: &mut AppState, path: &std::path::Path);
pub fn import_swap_into_editor(state: &mut AppState, path: &std::path::Path);
pub fn set_active_swap(state: &mut AppState, swap: Option<crate::state::ActivePaletteSwap>);
pub fn compatible_swap_cards<'a>(
    state: &'a AppState,
    asset_card_hash: &str,
    max_index: Option<u8>,
) -> Vec<&'a crate::state::CardRow>;
```
UI element keys (deterministic for Rune headless testing):
- Inspector buttons: `card-inspector-edit`, `card-inspector-fork`, `card-inspector-swaps`.
- Editor container & actions: `card-editor`, `card-edit-name`, `card-edit-id`, `card-edit-tile-w`, `card-edit-tile-h`, `card-edit-unit-scale`, `card-edit-outline-{none|one|two|heavy}`, `card-edit-outline-color`, `card-edit-shading-{flat|two_tone|dither}`, `card-edit-proportions`, `card-edit-era`, `card-edit-theme`, `card-edit-notes`, `card-edit-slot-{i}-name`, `card-edit-slot-{i}-hex`, `card-edit-slot-{i}-up`, `card-edit-slot-{i}-down`, `card-edit-slot-{i}-remove`, `card-edit-add-color`, `card-edit-import-palette`, `card-edit-swap-new-name`, `card-edit-swap-add`, `card-edit-swap-import`, `card-edit-swap-{name}-remove`, `card-edit-swap-{name}-slot-{i}-hex`, `card-edit-save`, `card-edit-cancel`.
- Asset preview swap selector & export indicator: `preview-palette-swap`, `preview-swap-base`, `preview-swap-named-{name}`, `preview-swap-card-{hash8}`, `export-swap-badge`.

## Tasks

### T1: Implement pure palette parsing, index-0 synthesis, and StyleCard swaps in `conjure-core`
- **Commit:** `feat(core): add palette file parsing and style card swaps [T1]`
- **Files:** `CREATE crates/conjure-core/src/palette.rs`, `MODIFY crates/conjure-core/src/style.rs`, `MODIFY crates/conjure-core/src/lib.rs`
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, E-1, E-2, E-3, E-4, E-5
- **Change:** Implement `PaletteFormat`, `detect_palette_format`, `parse_palette`, `parse_palette_with_filename`, `validate_palette_entries`, `validate_palette_for_assets`, and `max_palette_index` in `palette.rs` (auto-prepending non-colliding index-`0` transparent slot, deduplicating hexes in first-seen order, rejecting empty/malformed/out-of-range/`>31` unique colors). Add `swaps: BTreeMap<String, Vec<PaletteColor>>` (`skip_serializing_if = "BTreeMap::is_empty"`), `with_palette`, `fork_copy`, and swap validation in `style.rs`, and re-export from `lib.rs`.
- **Done check:** `cargo test -p conjure-core`

### T2: Implement bounded palette file reading and swap resolution in `conjure-store`
- **Commit:** `feat(store): add bounded palette reader and swap resolution [T2]`
- **Files:** `CREATE crates/conjure-store/src/palette.rs`, `MODIFY crates/conjure-store/src/lib.rs`
- **Depends on:** T1
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, E-1, E-4
- **Change:** Implement `MAX_PALETTE_FILE_BYTES` (64 KiB), `ResolvedPaletteSwap`, `read_palette_file` (enforcing `Read::take(MAX_PALETTE_FILE_BYTES + 1)` and parsing via `conjure_core::parse_palette_with_filename`, allowing extensionless content-header detection for `conjure palette import`), and `Store::resolve_palette_swap` (named swap on card → saved card hash/prefix → palette file enforcing `.hex`/`.gpl`/`.pal` extension case-insensitively, with basename as `name`). Re-export from `lib.rs`.
- **Done check:** `cargo test -p conjure-store`

### T3: Implement palette-swapped PNG and manifest export in `conjure-export`
- **Commit:** `feat(export): support zero-cost palette swaps in PNG and manifest [T3]`
- **Files:** `MODIFY crates/conjure-export/src/manifest.rs`, `MODIFY crates/conjure-export/src/lib.rs`
- **Depends on:** T1
- **Serves:** AC-3, AC-4, AC-6, E-4, E-5
- **Change:** Add `#[serde(default, skip_serializing_if = "Option::is_none")] pub palette_swap: Option<String>` to `Manifest`, add `PaletteSwapRef`, `export_png_with_palette`, and `export_manifest_with_palette` validating the swap palette against exported assets (`validate_palette_for_assets`) while keeping `ExportOpts`, `export_png`, and `export_manifest` unchanged.
- **Done check:** `cargo test -p conjure-export`

### T4: Add `conjure palette import` and `conjure export --palette-swap` in `conjure-cli`
- **Commit:** `feat(cli): add palette import command and export --palette-swap [T4]`
- **Files:** `MODIFY crates/conjure-cli/src/main.rs`
- **Depends on:** T1, T2, T3
- **Serves:** AC-1, AC-2, AC-3, E-1, E-2, E-3, E-4, E-5
- **Change:** Add `conjure palette import <file> [--card <hash-or-prefix>] [--as-swap <swap-name>]` and `--palette-swap <swap-or-card-or-file>` to `conjure export` in any flag position, wiring `conjure_store::read_palette_file`, `Store::resolve_palette_swap`, and `conjure_export::export_*_with_palette`.
- **Done check:** `cargo test -p conjure-cli`

### T5: Add `palette_swap` support to `conjure_export` in `conjure-mcp`
- **Commit:** `feat(mcp): add palette_swap option to conjure_export [T5]`
- **Files:** `MODIFY crates/conjure-mcp/src/params.rs`, `MODIFY crates/conjure-mcp/src/server.rs`
- **Depends on:** T1, T2, T3
- **Serves:** AC-4, E-4, E-5
- **Change:** Add `palette_swap: Option<String>` to `ExportParams` and resolve/apply it in `conjure_export` via `Store::resolve_palette_swap` and `conjure_export::export_*_with_palette`.
- **Done check:** `cargo test -p conjure-mcp`

### T6: Implement Studio inline Style Card editor, fork/clone, and palette swap preview/export in `conjure-app`
- **Commit:** `feat(app): add style card editor, fork, and palette swap preview [T6]`
- **Files:** `CREATE crates/conjure-app/src/card_editor.rs`, `MODIFY crates/conjure-app/src/lib.rs`, `MODIFY crates/conjure-app/src/pixels.rs`, `MODIFY crates/conjure-app/src/state.rs`, `MODIFY crates/conjure-app/src/store_io.rs`, `MODIFY crates/conjure-app/src/ui.rs`
- **Depends on:** T1, T2, T3
- **Serves:** AC-5, AC-6, E-3, E-6, E-7
- **Change:** Add `CardEditorState`, `ActivePaletteSwap`, `palette_entries_rgba`, `compose_*_with_palette`, `store_io` editor/fork/import/swap handlers, and `ui.rs` inline Style Card editor, fork button, and Asset Preview **Palette swap** selector + swapped **Export**.
- **Done check:** `cargo test -p conjure-app`

### T7: Update reference docs and README
- **Commit:** `docs(reference): document palette import, style card editor, and palette swaps [T7]`
- **Files:** `MODIFY docs/reference/store.md`, `MODIFY docs/reference/export.md`, `MODIFY docs/reference/mcp.md`, `MODIFY docs/reference/desktop-app.md`, `MODIFY README.md`
- **Depends on:** T4, T5, T6
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6
- **Change:** Document `.hex`/`.gpl`/`.pal` palette import (`conjure palette import`), named Style Card swaps, `--palette-swap` / `palette_swap` export, and Studio's Style Card editor, fork/clone, and palette swap preview/export.
- **Done check:** `cargo fmt --all -- --check && bash scripts/check-skills.sh`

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
| AC-1 | T1, T2, T4 | `crates/conjure-core/tests/palette_and_swaps.rs`, `crates/conjure-cli/tests/palette_and_swaps.rs` |
| AC-2 | T1, T2, T4 | `crates/conjure-core/tests/palette_and_swaps.rs`, `crates/conjure-cli/tests/palette_and_swaps.rs` |
| AC-3 | T1, T2, T3, T4 | `crates/conjure-export/tests/palette_swap_export.rs`, `crates/conjure-cli/tests/palette_and_swaps.rs` |
| AC-4 | T1, T2, T3, T5 | `crates/conjure-mcp/tests/palette_swap_export.rs` |
| AC-5 | T1, T2, T6 | `crates/conjure-app/tests/card_workbench_and_swaps.rs` |
| AC-6 | T1, T3, T6 | `crates/conjure-app/tests/card_workbench_and_swaps.rs` |
| E-1 | T1, T2, T4 | `crates/conjure-core/tests/palette_and_swaps.rs`, `crates/conjure-cli/tests/palette_and_swaps.rs` |
| E-2 | T1, T4 | `crates/conjure-core/tests/palette_and_swaps.rs` |
| E-3 | T1, T4, T6 | `crates/conjure-core/tests/palette_and_swaps.rs`, `crates/conjure-cli/tests/palette_and_swaps.rs`, `crates/conjure-app/tests/card_workbench_and_swaps.rs` |
| E-4 | T1, T2, T3, T4, T5 | `crates/conjure-export/tests/palette_swap_export.rs`, `crates/conjure-cli/tests/palette_and_swaps.rs`, `crates/conjure-mcp/tests/palette_swap_export.rs` |
| E-5 | T1, T3, T4, T5 | `crates/conjure-export/tests/palette_swap_export.rs`, `crates/conjure-mcp/tests/palette_swap_export.rs` |
| E-6 | T6 | `crates/conjure-app/tests/card_workbench_and_swaps.rs` |
| E-7 | T6 | `crates/conjure-app/tests/card_workbench_and_swaps.rs` |

## Risks
- Adding `pub swaps: BTreeMap<String, Vec<PaletteColor>>` to `StyleCard` is a Rust struct-literal breaking change inside the workspace (31 literals across 28 files, updated mechanically to `swaps: Default::default()` in Stage 3 stubs). JSON wire format and `card_hash` remain 100% backwards-compatible when `swaps` is empty (`skip_serializing_if = "BTreeMap::is_empty"`).
- Adding `pub palette_swap: Option<String>` to `Manifest` and `ExportParams` is backwards-compatible on JSON (`default`, `skip_serializing_if = "Option::is_none"` on `Manifest`).
- Zero new external dependencies.
- `cargo-audit` is not installed locally; CI does not run `cargo-audit`.

## Changelog
- r1: initial plan
