# Plan: First-class animations, autotile seam verification, cohesive pack generation, and Studio animation player & Consistency Wall

- **Run:** 0016-animations-autotiles-and-consistency-wall
- **Spec:** spec.md (approved)
- **Scale:** L
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-core/src/{spec,compact,verify,generate,repair,lib}.rs` — pure types, compact spec expansion, verifier, deterministic fallback
  - `crates/conjure-store/src/{store,lib}.rs` — SQLite + blob store
  - `crates/conjure-agent/src/{gen,prompt,bench,lib}.rs` — agent generation loop & pack runner
  - `crates/conjure-export/src/{manifest,lib}.rs` — indexed PNG + manifest export
  - `crates/conjure-cli/src/main.rs` — CLI commands
  - `crates/conjure-mcp/src/{params,server}.rs` — MCP server tools
  - `crates/conjure-app/src/{lib,state,pixels,gen,store_io,ui}.rs` — Rune desktop Studio UI
- **Conventions:** `conjure-core` is pure (`serde` only, no I/O, no `unwrap`/`expect`/`panic!` outside tests). `conjure-agent` depends only on `conjure-core` and `conjure-inference` (never `conjure-store`). Zero new external dependencies.
- **Reuse:** `verify_asset`, `verify_request`, `exemplar_from_asset`, `compact_from_assets`, `compose_with_palette`, `resolve_active_palette`, `AppSpec.poll`.
- **Landmines:** 39 `AssetKind::Tileset` literals/matches across the workspace; `GenPanel.is_sprite` must stay synced with `GenPanel.asset_kind`; `conjure-app` headless GPU tests must be serialized with `HEADLESS_LOCK`.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests need Vulkan / Mesa software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `N/A: cargo-audit not installed locally; zero new dependencies added` | |
| skills | `bash scripts/check-skills.sh` | |
| ci | `.github/workflows/ci.yml` | parity reference |

## Approach
Add `AssetKind::Animation` and `AutotileLayout` (`Seamless` / `Grid3x3`) to `conjure-core` with `DiagnosticCode::SeamMismatch` and multi-frame `CompactSpec` support. Persist animation `fps`/`looping` in a new `asset_animations` SQLite table in `conjure-store`, export optional `animation` metadata in `conjure-export`, and implement frame-0-anchored sequential animation generation plus `run_pack` in `conjure-agent`. Wire `conjure pack`, `conjure expand`, and animation parity into `conjure-cli` and `conjure-mcp`, then add the Rune `dt`-driven inline Animation Player and Consistency Wall view to `conjure-app` and update docs.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Animation model | `AssetKind::Animation { size, frames, fps, looping }` + frame-0 anchor | Tileset reuse | First-class metadata & coherent frames |
| Autotile layout | Optional `AutotileLayout` (`Seamless` / `Grid3x3`) | Always-on or 47-tile blob | Backwards-compatible & focused |
| Pack runner | Sequential `run_pack` chaining up to 2 exemplars | Parallel independent | Cross-asset visual cohesion |
| Studio UI | Inline Animation Player + Consistency Wall toggle | Separate window | Unified workbench |

## Interfaces
```rust
// --- conjure-core (crates/conjure-core/src/{spec,compact,verify,generate,repair,lib}.rs) ---
pub const MAX_ANIMATION_FRAMES: usize = 64;
pub const GRID_3X3_ROLES: [&str; 9] = ["nw", "n", "ne", "w", "center", "e", "sw", "s", "se"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutotileLayout {
    Seamless,
    Grid3x3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AssetKind {
    Sprite {
        size: Dimensions,
    },
    Tileset {
        tile_size: Dimensions,
        count: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        autotile: Option<AutotileLayout>,
    },
    Animation {
        size: Dimensions,
        frames: usize,
        fps: u32,
        #[serde(default = "default_looping")]
        looping: bool,
    },
}
impl AssetKind {
    pub fn validate(&self) -> Result<(), String>;
}
impl AssetRequest {
    pub fn validate(&self) -> Result<(), String>;
}

// CompactSpec additions:
pub enum CompactSpec {
    Sprite { rows: Vec<String> },
    Tileset { tiles: Vec<Vec<String>> },
    SpriteDraw { #[serde(flatten)] canvas: DrawCanvas },
    TilesetDraw { tiles: Vec<DrawCanvas> },
    Animation { frames: Vec<Vec<String>> },
    AnimationDraw { frames: Vec<DrawCanvas> },
}

// DiagnosticCode addition:
pub enum DiagnosticCode {
    DimensionsMismatch,
    PixelCountMismatch,
    PaletteIndexOutOfBounds,
    CountMismatch,
    EmptyAsset,
    MonochromeAsset,
    DuplicateTile,
    MissingOutline,
    SeamMismatch,
}
pub fn verify_animation(card: &StyleCard, size: Dimensions, frames: usize, assets: &[Asset]) -> ValidationReport;
// Re-export from conjure_core: AutotileLayout, GRID_3X3_ROLES, MAX_ANIMATION_FRAMES, verify_animation.

// --- conjure-store (crates/conjure-store/src/{store,lib}.rs) ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AnimationMeta {
    pub fps: u32,
    pub looping: bool,
}
// SQLite migration (CREATE TABLE IF NOT EXISTS):
// asset_animations(asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE, fps INTEGER NOT NULL, looping INTEGER NOT NULL)
// AssetMeta gets:
// #[serde(default, skip_serializing_if = "Option::is_none")]
// pub animation: Option<AnimationMeta>,
// Store methods:
pub fn animation_meta(&self, hash: &str) -> Result<Option<AnimationMeta>, StoreError>;
// Re-export AnimationMeta from conjure_store.

// --- conjure-export (crates/conjure-export/src/{manifest,lib}.rs) ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ManifestAnimation {
    pub fps: u32,
    pub looping: bool,
}
// Manifest gets:
// #[serde(default, skip_serializing_if = "Option::is_none")]
// pub animation: Option<ManifestAnimation>,
// Existing export_png / export_manifest / export_png_with_palette / export_manifest_with_palette stay unchanged.
pub fn export_manifest_with_options(
    card: &StyleCard,
    assets: &[Asset],
    names: &[String],
    opts: &ExportOpts,
    swap: Option<PaletteSwapRef<'_>>,
    animation: Option<ManifestAnimation>,
) -> Result<Manifest, ExportError>;
// Re-export ManifestAnimation from conjure_export.

// --- conjure-agent (crates/conjure-agent/src/{pack,gen,prompt,bench,lib}.rs) ---
// NOTE: conjure-agent depends ONLY on conjure-core + conjure-inference (NEVER conjure-store).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PackItem {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    pub kind: conjure_core::AssetKind,
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PackSpec {
    pub style_card: conjure_core::StyleCard,
    pub items: Vec<PackItem>,
}
impl PackSpec {
    pub fn validate(&self) -> Result<(), String>;
}
#[derive(Debug, Clone, Default)]
pub struct PackOpts {
    pub r#gen: GenOpts,
    pub keep_going: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackItemOutcome {
    Ok {
        request: conjure_core::AssetRequest,
        assets: Vec<conjure_core::Asset>,
        repairs_used: u32,
        used_fallback: bool,
        spec_json: Option<String>,
    },
    Err {
        error: String,
    },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackItemResult {
    pub name: String,
    pub outcome: PackItemOutcome,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackResult {
    pub items: Vec<PackItemResult>,
    pub completed: usize,
    pub failed: usize,
}
pub async fn run_pack(
    backend: &conjure_inference::Backend,
    pack: &PackSpec,
    opts: &PackOpts,
) -> Result<PackResult, String>;
// Re-export PackItem, PackItemOutcome, PackItemResult, PackOpts, PackResult, PackSpec, run_pack from conjure_agent.

// --- conjure-cli (crates/conjure-cli/src/main.rs) ---
// New commands:
//   conjure expand <request.json> <spec.json>
//   conjure pack <pack.json> --base-url <url> --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
//   conjure pack <pack.json> --provider opencode --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
// Pack JSON stdout summary: { card_hash?, set?, completed, failed, items: [{ name, status: "ok"|"error", asset_hashes?, repairs_used?, used_fallback?, error? }] }
// Exit 2 (zero store writes) on empty/invalid pack; exit 1 on failed items; exit 0 when failed == 0.
// `conjure export` attaches ManifestAnimation when all exported assets have kind == "animation" with matching AnimationMeta.

// --- conjure-mcp (crates/conjure-mcp/src/{params,server}.rs) ---
// conjure_validate, conjure_expand, conjure_save, conjure_generate, conjure_export support AssetKind::Animation and AutotileLayout with manifest.animation parity.

// --- conjure-app (crates/conjure-app/src/{lib,state,pixels,gen,store_io,ui}.rs) ---
pub const ANIM_FPS_PRESETS: [u32; 5] = [4, 8, 12, 16, 24];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PlaybackMode {
    #[default]
    Loop,
    PingPong,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GenAssetKind {
    #[default]
    Sprite,
    Tileset,
    Animation,
}

#[derive(Clone, Debug)]
pub struct AnimPlayer {
    pub frames: Vec<conjure_core::Asset>,
    pub frame_names: Vec<String>,
    pub frame_index: usize,
    pub playing: bool,
    pub fps: u32,
    pub mode: PlaybackMode,
    pub direction_forward: bool,
    pub onion_skin: bool,
    pub accum_secs: f64,
    pub last_clock: Option<f64>,
}
impl AnimPlayer {
    pub fn can_play(&self) -> bool;
    pub fn prev_frame_index(&self) -> Option<usize>;
    pub fn step_next(&mut self);
    pub fn step_prev(&mut self);
    pub fn tick(&mut self, dt: f64) -> bool;
    pub fn reset_playback(&mut self);
    pub fn clear(&mut self);
}

pub struct WallTile {
    pub hash: String,
    pub name: String,
    pub kind: String,
    pub w: u32,
    pub h: u32,
    pub zoom: u32,
    pub pixels: rune::Pixels,
    pub rgba: Vec<u8>,
}

// GenPanel keeps `pub is_sprite: bool` synced with `pub asset_kind: GenAssetKind`,
// plus `pub anim_w: u32`, `pub anim_h: u32`, `pub anim_frames: u32`, `pub anim_fps: u32`, `pub anim_looping: bool`,
// and methods `set_asset_kind(&mut self, kind: GenAssetKind)` and `effective_asset_kind(&self) -> GenAssetKind`.
// AppState adds: `pub player: AnimPlayer`, `pub preview_rgba: Option<Vec<u8>>`, `pub wall_mode: bool`, `pub wall_tiles: Vec<WallTile>`.
// pixels.rs adds:
pub fn compose_rgba_with_onion_skin(
    asset: &Asset,
    prev_frame: Option<&Asset>,
    palette: &[conjure_core::PaletteColor],
    zoom: u32,
    backdrop: PreviewBackdrop,
    pixel_grid: bool,
    tile_3x3: bool,
) -> Option<(u32, u32, u32, Vec<u8>)>;
pub fn compose_with_onion_skin(
    asset: &Asset,
    prev_frame: Option<&Asset>,
    palette: &[conjure_core::PaletteColor],
    zoom: u32,
    backdrop: PreviewBackdrop,
    pixel_grid: bool,
    tile_3x3: bool,
) -> Option<Preview>;
// store_io.rs adds:
pub fn toggle_anim_play(state: &mut AppState);
pub fn step_anim_prev(state: &mut AppState);
pub fn step_anim_next(state: &mut AppState);
pub fn set_anim_fps(state: &mut AppState, fps: u32);
pub fn toggle_anim_mode(state: &mut AppState);
pub fn toggle_anim_onion_skin(state: &mut AppState);
pub fn tick_animation(state: &mut AppState, dt: f64) -> bool;
pub fn toggle_wall_mode(state: &mut AppState);
pub fn set_wall_mode(state: &mut AppState, on: bool);
pub fn rebuild_wall_tiles(state: &mut AppState);
pub fn select_from_wall(state: &mut AppState, hash: &str, name: &str);
// ui.rs adds:
pub fn poll(s: &mut AppState, now: f64, tx: &mut rune::Tx) -> bool;
// lib.rs: `spec()` sets `spec.poll = Some(ui::poll);`.
```

## Tasks

### T1: Add animation kind, autotile seam verification and multi-frame compact specs
- **Commit:** `feat(core): add animation kind, autotile seam verification and multi-frame compact specs [T1]`
- **Files:** `MODIFY crates/conjure-core/src/spec.rs`, `MODIFY crates/conjure-core/src/compact.rs`, `MODIFY crates/conjure-core/src/verify.rs`, `MODIFY crates/conjure-core/src/generate.rs`, `MODIFY crates/conjure-core/src/repair.rs`, `MODIFY crates/conjure-core/src/lib.rs`
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, AC-7, E-1, E-2, E-3
- **Change:** Add `AutotileLayout`, `AssetKind::Animation`, `AssetKind::validate()`, `AssetRequest::validate()`, `CompactSpec::Animation`/`AnimationDraw`, `DiagnosticCode::SeamMismatch`, `verify_animation`, opposite-edge seam checks (`>= 75%` match on non-empty edges), and deterministic animation/autotile fallback generation & repair.
- **Done check:** `cargo test -p conjure-core` passes.

### T2: Persist animation kind and playback metadata with idempotent migration
- **Commit:** `feat(store): persist animation kind and playback metadata with idempotent migration [T2]`
- **Files:** `MODIFY crates/conjure-store/src/store.rs`, `MODIFY crates/conjure-store/src/lib.rs`
- **Depends on:** T1
- **Serves:** AC-1, AC-4, AC-5, AC-7, E-1, E-7
- **Change:** Add `AnimationMeta`, `asset_animations` table (`CREATE TABLE IF NOT EXISTS`), `"animation"` kind label, `<name>#0..N-1` naming, `Store::animation_meta`, and `AssetMeta.animation`.
- **Done check:** `cargo test -p conjure-store` passes.

### T3: Add frame-0-anchored animation generation, autotile prompts and cohesive pack runner
- **Commit:** `feat(agent): add frame-0-anchored animation generation, autotile prompts and cohesive pack runner [T3]`
- **Files:** `CREATE crates/conjure-agent/src/pack.rs`, `MODIFY crates/conjure-agent/src/gen.rs`, `MODIFY crates/conjure-agent/src/prompt.rs`, `MODIFY crates/conjure-agent/src/bench.rs`, `MODIFY crates/conjure-agent/src/lib.rs`
- **Depends on:** T1
- **Serves:** AC-2, AC-4, E-4
- **Change:** Add animation & autotile prompts, sequential frame-0-anchored animation generation with per-frame repair/fallback, and `run_pack` chaining up to 2 exemplars.
- **Done check:** `cargo test -p conjure-agent` passes.

### T4: Add optional animation metadata to export manifests
- **Commit:** `feat(export): add optional animation metadata to export manifests [T4]`
- **Files:** `MODIFY crates/conjure-export/src/manifest.rs`, `MODIFY crates/conjure-export/src/lib.rs`
- **Depends on:** T1
- **Serves:** AC-1, AC-7
- **Change:** Add `ManifestAnimation`, `Manifest.animation`, and `export_manifest_with_options` while keeping existing export signatures unchanged.
- **Done check:** `cargo test -p conjure-export` passes.

### T5: Add conjure pack, conjure expand and animation parity across cli and mcp
- **Commit:** `feat(cli,mcp): add conjure pack, conjure expand and animation parity across cli and mcp [T5]`
- **Files:** `MODIFY crates/conjure-cli/src/main.rs`, `MODIFY crates/conjure-mcp/src/params.rs`, `MODIFY crates/conjure-mcp/src/server.rs`
- **Depends on:** T2, T3, T4
- **Serves:** AC-1, AC-4, AC-7, E-4
- **Change:** Add `conjure expand` and `conjure pack`, attach `ManifestAnimation` in CLI/MCP export for animations, and validate `AssetKind` in MCP `conjure_generate`.
- **Done check:** `cargo test -p conjure-cli -p conjure-mcp` passes.

### T6: Add studio inline animation player and animation generate mode
- **Commit:** `feat(app): add studio inline animation player and animation generate mode [T6]`
- **Files:** `MODIFY crates/conjure-app/src/lib.rs`, `MODIFY crates/conjure-app/src/state.rs`, `MODIFY crates/conjure-app/src/pixels.rs`, `MODIFY crates/conjure-app/src/gen.rs`, `MODIFY crates/conjure-app/src/store_io.rs`, `MODIFY crates/conjure-app/src/ui.rs`
- **Depends on:** T2, T4
- **Serves:** AC-5, AC-7, E-5
- **Change:** Add `AnimPlayer`, onion-skin composition, `ui::poll` `dt` playback, inline player controls, and `animation` mode in Generate cockpit.
- **Done check:** `cargo test -p conjure-app` passes.

### T7: Add studio consistency wall view
- **Commit:** `feat(app): add studio consistency wall view [T7]`
- **Files:** `MODIFY crates/conjure-app/src/store_io.rs`, `MODIFY crates/conjure-app/src/ui.rs`
- **Depends on:** T6
- **Serves:** AC-6, E-5, E-6
- **Change:** Add Consistency Wall toggle, `rebuild_wall_tiles` sharing zoom/backdrop/grid/swap, click-to-select, and `open_project` reset.
- **Done check:** `cargo test -p conjure-app` passes.

### T8: Document animations, autotiles, packs, studio player and consistency wall
- **Commit:** `docs: document animations, autotiles, packs, studio player and consistency wall [T8]`
- **Files:** `MODIFY docs/reference/store.md`, `MODIFY docs/reference/export.md`, `MODIFY docs/reference/mcp.md`, `MODIFY docs/reference/desktop-app.md`, `MODIFY README.md`
- **Depends on:** T5, T7
- **Serves:** Scope §7
- **Change:** Update reference docs and `README.md` for all Part 7 features.
- **Done check:** `bash scripts/check-skills.sh` passes.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |
| 2 | T2, T3, T4 |
| 3 | T5, T6 |
| 4 | T7, T8 |

## Coverage
| AC / Edge | Tasks | Dedicated test file | Test function |
|---|---|---|---|
| AC-1 | T1, T2, T4, T5 | `crates/conjure-cli/tests/pack_and_animation.rs` | `cli_animation_expand_validate_save_and_export_manifest_parity` |
| AC-2 | T1, T3 | `crates/conjure-agent/tests/animation_and_pack.rs` | `animation_generation_anchors_frame_zero_repairs_and_falls_back` |
| AC-3 | T1 | `crates/conjure-core/tests/animation_and_autotile.rs` | `autotile_seamless_and_grid3x3_verify_seams_and_skip_plain_tilesets` |
| AC-4 | T2, T3, T5 | `crates/conjure-cli/tests/pack_and_animation.rs` | `cli_pack_generates_chains_exemplars_saves_to_set_and_prints_summary` |
| AC-5 | T2, T6 | `crates/conjure-app/tests/animation_player_and_wall.rs` | `studio_animation_player_controls_dt_playback_onion_skin_and_swap` |
| AC-6 | T7 | `crates/conjure-app/tests/animation_player_and_wall.rs` | `studio_consistency_wall_renders_shared_settings_and_selects_tile` |
| AC-7 | T1, T2, T4, T5, T6 | `crates/conjure-mcp/tests/animation_parity.rs` | `mcp_validate_expand_save_and_export_support_animations_with_manifest_parity` |
| E-1 | T1, T2 | `crates/conjure-store/tests/animation_store.rs` | `invalid_animation_request_and_frame_mismatch_rejected_with_zero_writes` |
| E-2 | T1 | `crates/conjure-core/tests/animation_and_autotile.rs` | `grid3x3_autotile_with_non_nine_count_rejected` |
| E-3 | T1 | `crates/conjure-core/tests/animation_and_autotile.rs` | `seam_mismatch_flags_seamless_wrap_and_grid3x3_inner_pairs` |
| E-4 | T3, T5 | `crates/conjure-cli/tests/pack_and_animation.rs` | `cli_pack_empty_invalid_and_mid_pack_failure_stop_vs_keep_going` |
| E-5 | T6, T7 | `crates/conjure-app/tests/animation_player_and_wall.rs` | `studio_player_guards_single_frame_mismatched_select_gen_preview_and_open_folder_reset` |
| E-6 | T7 | `crates/conjure-app/tests/animation_player_and_wall.rs` | `studio_consistency_wall_respects_search_tag_filter_empty_state_and_swap` |
| E-7 | T2 | `crates/conjure-store/tests/animation_store.rs` | `pre_0016_store_migrates_idempotently_preserving_records_and_hashes` |

## Risks
- Updating all 39 `AssetKind::Tileset` literals/matches across the workspace in Stage 3 stubs; mitigated by mechanical `autotile: None` / `..` updates and running `cargo test --workspace` immediately.
- Keeping `conjure-app` headless GPU tests fast and deterministic; mitigated by reusing `HEADLESS_LOCK` and Mesa/Vulkan software rendering.

## Changelog
- r1: initial approved plan
