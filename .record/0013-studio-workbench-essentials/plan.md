# Plan: Studio workbench essentials (multi-select export, thumbnails, search/tag/delete, preview modes, session persistence, and live diagnostics)

- **Run:** 0013-studio-workbench-essentials
- **Spec:** spec.md (approved)
- **Scale:** L
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-agent/src/gen.rs`, `crates/conjure-agent/src/card.rs` — `GenEvent` enum and verification/repair event emission for asset and style card generation.
  - `crates/conjure-app/src/pixels.rs` — nearest-neighbor RGBA preview compositor, checkerboard constants, and `MAX_PREVIEW_PIXELS = 1 << 24` buffer cap.
  - `crates/conjure-app/src/session.rs` (new) — per-project non-secret JSON persistence for `<project>/.conjure/studio-session.json` using existing `serde_json` dependency.
  - `crates/conjure-app/src/lib.rs`, `crates/conjure-app/src/state.rs` — `AppState`, `AssetRow`, `GenPanel`, `ExportPanel`, `Generated`, and Library filter/tag helpers.
  - `crates/conjure-app/src/store_io.rs` — store I/O, thumbnails, multi-select, preview recomposition, tag/untag/delete, batch export, session apply/persist, and provenance saving.
  - `crates/conjure-app/src/gen.rs` — background generation worker, `GenCommand`, `event_line`, elapsed timing tracking, quality/critique forwarding, and provenance capture.
  - `crates/conjure-app/src/ui.rs` — Rune 3-pane Studio UI (Library, Asset Preview / Style Card Inspector / Export, Generate cockpit).
  - `docs/reference/desktop-app.md`, `README.md` — desktop app reference and workspace overview.
- **Conventions:**
  - Zero new external crate dependencies (`conjure-app` already depends on `serde_json`, `conjure-store`, `conjure-agent`, `conjure-core`, `conjure-export`, `conjure-inference`, `rune`, `tokio`).
  - Headless UI tests use `rune::Runtime` for synchronous UI interactions and `rune::tooling::headless` with `httpmock::MockServer` for background generation streaming, serialized with a `Mutex<()>` lock and running under Mesa software Vulkan.
  - Existing UI keys (`browse-asset-<hash8>`, `zoom-in`, `zoom-out`, `export-run`, `gen-run`, `gen-save`, `pending-asset-save`, `card-inspector-*`, etc.) must stay intact for backwards compatibility.
- **Reuse:**
  - `conjure_store::Store::{save_assets_with_provenance, tag, untag, delete_asset, delete_card, asset_meta, gc, gc_with_grace}` and `conjure_store::{Provenance, natural_cmp}` (all implemented in Run `0012`).
  - `conjure_agent::GenOpts::{check_quality, critique}` and `conjure_agent::GenResult::{repairs_used, used_fallback, spec_json}` (implemented in Runs `0010`–`0012`).
  - `store_io::export` already batch-exports all `(hash, name)` entries in `AppState.selection` and returns the exact mixed-card refusal text `"export requires assets from one style card"`.
- **Landmines:**
  - `crates/conjure-agent/tests/draw_spec_and_quality.rs:216` matches `GenEvent::VerifyFailed { errors: 1 }` without `..`; adding a field to `VerifyFailed` would break compilation. Keep `VerifyFailed { errors: usize }` unchanged and add a new variant `GenEvent::VerifyDiagnostic { message: String }` emitted right after `VerifyFailed` (only on verification failures, never on JSON parse errors, so exact event-list tests in `gen.rs`, `card_generation.rs`, and `app.rs` stay green).
  - `crates/conjure-app/tests/studio_shell.rs:211` and `crates/conjure-app/tests/consistency_and_refinement.rs:239` construct `Generated { request, assets, used_fallback }` directly; keep `Generated` unchanged and store provenance in `GenPanel.pending_provenance: Option<conjure_store::Provenance>`.
  - `crates/conjure-app/tests/reliability_pack.rs:122` constructs `GenCommand::Start { run_id, provider, model, base_url, request, context }` directly; keep `GenCommand::Start` unchanged and add `GenCommand::StartWithOpts`.
  - `crates/conjure-app/tests/app.rs:587-597,656,672` asserts exact string equality on `s.r#gen.events` (`["model call", "repair turn 1", "model call", "spec parsed", "passed"]`); keep `s.r#gen.events` holding exact canonical event lines (plus `"diagnostic: <msg>"` only on verification failures) and store per-event timings in `GenPanel.event_timings_ms: Vec<u64>` + `GenPanel.last_elapsed_ms: Option<u64>`, formatting elapsed markers (`+42ms` / `+1.2s`) when rendering `gen-event-{i}` and `gen-events-elapsed` in `ui.rs`.
  - `crates/conjure-app/tests/app.rs` and `studio_shell.rs` tap `browse-asset-<hash8>` expecting single-select; place the multi-select checkbox (`browse-asset-check-<suffix>`) as a sibling BEFORE the clickable row body (`browse-asset-<suffix>`) inside a non-pressable outer `row()` so center-tapping `browse-asset-<suffix>` never hits the checkbox.
  - `crates/conjure-app/tests/app.rs` (`1100x760`) taps `zoom-in`/`zoom-out` expecting `[1, 2, 4, 8]` stepping and taps `export-run` and `gen-save` within the `760px` viewport; keep `ZOOM_STEPS = [1, 2, 4, 8]` for `zoom(s, delta)` (while `set_zoom` and session restore accept any `1..=8`), and keep new toolbar/toggle rows compact so `browse-asset-*`, `export-run`, and `gen-save` stay visible inside `1100x760`.
  - `store_io::open_project` must reset session preferences to defaults and apply the target project's `studio-session.json` WITHOUT calling `persist_session`, so Project A's settings never leak into Project B.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests use Mesa software Vulkan (`libvulkan1`, `mesa-vulkan-drivers`) |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `N/A: zero new dependencies; cargo-audit not installed in this environment` | zero `Cargo.toml` / `Cargo.lock` changes |
| skills | `N/A: .agents/, scripts/, and AGENTS.md unchanged` | |
| ci | `.github/workflows/ci.yml` | parity reference |

## Approach
Extend `conjure-agent` minimally with a backwards-compatible `GenEvent::VerifyDiagnostic { message }` variant emitted after `VerifyFailed`, and build all Studio workbench upgrades cleanly inside `conjure-app` across four layered modules: `pixels.rs` (backdrops, 1px grid at zoom ≥ 4×, capped 3×3 repeat, and ≤32×32 thumbnails), new `session.rs` (lenient per-field `serde_json` persistence for `.conjure/studio-session.json` with zero new dependencies and userinfo URL rejection), `state.rs` + `store_io.rs` (multi-select, library filtering, tag/untag/delete, preview controls, session load/save, provenance saving via `save_assets_with_provenance`), and `gen.rs` + `ui.rs` (quality/critique toggles, timed live event rendering, and non-conflicting UI controls). Every existing public struct/enum contract used by frozen tests remains backwards-compatible.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Verification diagnostic event representation | Add `GenEvent::VerifyDiagnostic { message: String }` emitted after `VerifyFailed { errors }` | Add field to `VerifyFailed` | Preserves backwards compatibility with frozen `draw_spec_and_quality.rs` and `gen.rs` tests while streaming exact diagnostics (spec Constraints). |
| Session persistence format & parser | Per-project `.conjure/studio-session.json` parsed field-by-field with existing `serde_json::Value` | Adding `serde` derive dep or global `~/.config` file | User chose per-project `.conjure/studio-session.json`; per-field `serde_json::Value` keeps zero manifest changes and silently defaults individual invalid fields (AC-5, E-2). |
| Event timing storage vs `app.rs` compatibility | Parallel `event_timings_ms: Vec<u64>` + `last_elapsed_ms: Option<u64>`, formatted in UI `gen-event-{i}` | Mutating `GenPanel.events` strings directly | Preserves exact `assert_eq!(last.events, ...)` in frozen `app.rs` while displaying elapsed timing on every live event row and header (AC-6, Constraints). |
| Multi-select UX | Per-row sibling checkbox + `select all` / `clear`, keeping row click as single-select | Shift/Ctrl-only selection or toggling on row click | User selected per-row checkbox + Select all visible / Clear selection; sibling layout preserves every existing `browse-asset-<hash8>` tap test (AC-1). |

## Interfaces
```rust
// --- crates/conjure-agent/src/gen.rs ---
pub enum GenEvent {
    ModelCall,
    SpecParsed,
    VerifyFailed { errors: usize },
    VerifyDiagnostic { message: String }, // NEW: emitted right after VerifyFailed for each error
    RepairTurn { turn: u32 },
    CritiqueTurn,
    CritiqueApproved,
    CritiqueRevised,
    CritiqueKept,
    FallbackEngaged,
    Passed,
}

// --- crates/conjure-app/src/pixels.rs ---
pub const BACKDROP_DARK: [u8; 4] = [24, 24, 30, 255];
pub const BACKDROP_LIGHT: [u8; 4] = [228, 228, 234, 255];
pub const BACKDROP_MAGENTA: [u8; 4] = [255, 0, 255, 255];
pub const GRID_LINE: [u8; 4] = [128, 128, 140, 255];
pub const GRID_MIN_ZOOM: u32 = 4;
pub const THUMB_MAX_DIM: u32 = 32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PreviewBackdrop {
    #[default]
    Checker,
    Dark,
    Light,
    Magenta,
}
impl PreviewBackdrop {
    pub fn as_str(self) -> &'static str; // "checker" | "dark" | "light" | "magenta"
    pub fn parse(s: &str) -> Option<Self>;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PreviewOpts {
    pub backdrop: PreviewBackdrop,
    pub pixel_grid: bool,
    pub tile_3x3: bool,
}

pub struct Thumbnail {
    pub pixels: rune::Pixels,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

// Existing compose / compose_rgba stay unchanged and delegate to *_with_opts(PreviewOpts::default()).
// Returns (w, h, effective_zoom, rgba). When tile_3x3 == true, clamps effective_zoom down to fit MAX_PREVIEW_PIXELS.
pub fn compose_rgba_with_opts(
    asset: &Asset,
    card: &StyleCard,
    zoom: u32,
    opts: PreviewOpts,
) -> Option<(u32, u32, u32, Vec<u8>)>;
pub fn compose_with_opts(
    asset: &Asset,
    card: &StyleCard,
    zoom: u32,
    opts: PreviewOpts,
) -> Option<Preview>;
pub fn compose_thumbnail_rgba(asset: &Asset, card: &StyleCard) -> Option<(u32, u32, Vec<u8>)>;
pub fn compose_thumbnail(asset: &Asset, card: &StyleCard) -> Option<Thumbnail>;

// --- crates/conjure-app/src/session.rs (NEW) ---
pub const SESSION_FILE: &str = "studio-session.json";
pub const DEFAULT_BASE_URL: &str = "http://localhost:11434/v1";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StudioSession {
    pub provider: String,             // "http" | "opencode" | "offline" (default "http")
    pub base_url: String,             // sanitized (no '@' userinfo), default DEFAULT_BASE_URL
    pub model: String,                // default ""
    pub selected_card: Option<String>,// default None
    pub zoom: u32,                    // 1..=8, default 1
    pub backdrop: String,             // "checker"|"dark"|"light"|"magenta", default "checker"
    pub pixel_grid: bool,             // default false
    pub tile_3x3: bool,               // default false
    pub export_grid: bool,            // default false
    pub export_columns: u32,          // 1..=64, default 4
    pub export_scale: u32,            // 1..=16, default 1
    pub check_quality: bool,          // default false
    pub critique: bool,               // default false
}
impl Default for StudioSession { ... }
pub fn session_path(project_root: &Path) -> PathBuf; // project_root.join(".conjure").join(SESSION_FILE)
pub fn load_session(project_root: &Path) -> StudioSession;
pub fn save_session(project_root: &Path, session: &StudioSession);
pub fn is_safe_base_url(url: &str) -> bool; // rejects userinfo '@' in authority

// --- crates/conjure-app/src/state.rs ---
// AssetRow gains: pub thumbnail: Option<crate::pixels::Thumbnail>
// GenPanel gains:
//   pub check_quality: bool,
//   pub critique: bool,
//   pub event_timings_ms: Vec<u64>,
//   pub last_elapsed_ms: Option<u64>,
//   pub pending_provenance: Option<conjure_store::Provenance>,
// Generated remains UNCHANGED: { request, assets, used_fallback }
// AppState gains:
//   pub backdrop: crate::pixels::PreviewBackdrop,
//   pub pixel_grid: bool,
//   pub tile_3x3: bool,
//   pub search_query: String,
//   pub search_edit: rune::TextEdit,
//   pub tag_filter: Option<String>,
//   pub new_tag: String,
//   pub new_tag_edit: rune::TextEdit,
impl AppState {
    pub fn preview_opts(&self) -> crate::pixels::PreviewOpts;
    pub fn set_search_query(&mut self, query: impl Into<String>);
    pub fn set_new_tag(&mut self, tag: impl Into<String>);
    pub fn visible_assets(&self) -> Vec<&AssetRow>;
    pub fn all_tags(&self) -> Vec<String>;
    pub fn to_session(&self) -> crate::session::StudioSession;
    pub fn apply_loaded_session(&mut self, session: crate::session::StudioSession);
}

// --- crates/conjure-app/src/store_io.rs ---
pub fn toggle_select(state: &mut AppState, hash: &str, name: &str);
pub fn select_all_visible(state: &mut AppState);
pub fn clear_selection(state: &mut AppState);
pub fn recompose_preview(state: &mut AppState);
pub fn set_zoom(state: &mut AppState, zoom: u32);
pub fn set_backdrop(state: &mut AppState, backdrop: crate::pixels::PreviewBackdrop);
pub fn toggle_pixel_grid(state: &mut AppState);
pub fn toggle_tile_3x3(state: &mut AppState);
pub fn set_tag_filter(state: &mut AppState, tag: Option<String>);
pub fn add_tag_to_selected(state: &mut AppState, raw_tag: &str);
pub fn remove_tag_from_selected(state: &mut AppState, tag: &str);
pub fn delete_asset(state: &mut AppState, hash: &str);
pub fn delete_card(state: &mut AppState, card_hash: &str);
pub fn persist_session(state: &AppState);
pub fn apply_session(state: &mut AppState);

// --- crates/conjure-app/src/gen.rs ---
// Existing GenCommand::Start stays UNCHANGED; add:
pub enum GenCommand {
    ...,
    StartWithOpts {
        run_id: u64,
        provider: Provider,
        model: String,
        base_url: String,
        request: AssetRequest,
        context: conjure_agent::GenContext,
        check_quality: bool,
        critique: bool,
        parent_hash: Option<String>,
    },
}
pub fn format_elapsed_ms(ms: u64) -> String; // "<1000 => +{ms}ms", ">=1000 => +{s:.1}s"
pub fn format_event_with_timing(event: &str, elapsed_ms: Option<u64>) -> String;
pub fn run_offline_refine_with_parent(
    state: &mut AppState,
    request: AssetRequest,
    previous: conjure_core::CompactSpec,
    instruction: &str,
    parent_hash: Option<String>,
);

// --- crates/conjure-app/src/ui.rs Element Keys (NEW; all existing keys preserved) ---
// Library:
//   "library-search"                  (text_input: search assets by name/tag)
//   "library-tag-filters"             (row: tag filter chips, when any tags exist or filter active)
//   "library-tag-filter-all"          (button: clear tag filter)
//   "library-tag-filter-<tag>"        (button: filter by <tag>)
//   "library-select-bar"              (row: multi-select controls)
//   "library-select-all"              (button: select all visible assets)
//   "library-clear-selection"         (button: clear selection)
//   "browse-asset-check-<suffix>"     (button: sibling checkbox before browse-asset-<suffix>)
//   "browse-asset-thumb-<suffix>"     (el: 24x24 nearest-neighbor thumbnail inside row body, omitted if unreadable)
// Preview toolbar (both saved asset preview and unsaved pending preview):
//   "preview-backdrop-checker" | "preview-backdrop-dark" | "preview-backdrop-light" | "preview-backdrop-magenta"
//   "preview-grid-toggle"             (button: toggle 1px grid overlay, rendered at zoom >= 4x)
//   "preview-tile-3x3"                (button: toggle 3x3 seamless tile repeat)
// Saved Asset controls (when s.preview.is_some()):
//   "asset-tags-bar"                  (col/row: tag chips + add tag controls)
//   "asset-tag-remove-<tag>"          (button: remove <tag> from active asset)
//   "asset-tag-input"                 (text_input: new tag text)
//   "asset-tag-add"                   (button: add tag to active asset)
//   "asset-delete"                    (button: delete active saved asset)
// Style Card Inspector (when saved_hash.is_some()):
//   "card-inspector-delete"           (button: delete inspected saved style card)
// Export panel:
//   "export-count"                    (text: "<N> selected")
// Generate panel (asset mode + events header):
//   "gen-check-quality"               (button: toggle check_quality)
//   "gen-critique"                    (button: toggle critique)
//   "gen-events-elapsed"              (text: total elapsed timing of last run when present)
```

## Tasks

### T1: Emit verification diagnostic messages from agent generation loops
- **Commit:** `feat(agent): emit verification diagnostic events on failure [T1]`
- **Files:** `MODIFY crates/conjure-agent/src/gen.rs`, `MODIFY crates/conjure-agent/src/card.rs`, `MODIFY crates/conjure-app/src/gen.rs`
- **Depends on:** —
- **Serves:** AC-6
- **Change:**
  - In `crates/conjure-agent/src/gen.rs`, add `VerifyDiagnostic { message: String }` to `GenEvent` (keeping `VerifyFailed { errors: usize }` unchanged). Immediately after `emit(opts, GenEvent::VerifyFailed { errors: report.errors.len() })`, iterate `&report.errors` and emit `GenEvent::VerifyDiagnostic { message: diagnostic.message.clone() }`. Do NOT emit `VerifyDiagnostic` on JSON parse or `expand` errors.
  - In `crates/conjure-agent/src/card.rs`, immediately after `emit(opts, GenEvent::VerifyFailed { errors: 1 })`, emit `GenEvent::VerifyDiagnostic { message: err.clone() }`.
  - In `crates/conjure-app/src/gen.rs`, add the `conjure_agent::GenEvent::VerifyDiagnostic { message } => format!("diagnostic: {message}")` arm to `event_line` so the workspace continues compiling cleanly after Wave 1.
- **Done check:** `cargo test -p conjure-agent && cargo check --workspace` passes.

### T2: Add preview backdrops, 1px pixel grid, capped 3×3 tile repeat, and pixel thumbnails
- **Commit:** `feat(app): add preview modes and library thumbnails to pixel compositor [T2]`
- **Files:** `MODIFY crates/conjure-app/src/pixels.rs`
- **Depends on:** —
- **Serves:** AC-2, AC-4, E-5, E-6
- **Change:**
  - Add constants `BACKDROP_DARK`, `BACKDROP_LIGHT`, `BACKDROP_MAGENTA`, `GRID_LINE`, `GRID_MIN_ZOOM = 4`, `THUMB_MAX_DIM = 32`.
  - Add `PreviewBackdrop` (`Checker` default, `Dark`, `Light`, `Magenta`) with `as_str` / `parse`, `PreviewOpts { backdrop, pixel_grid, tile_3x3 }`, and `Thumbnail { pixels, w, h, rgba }`.
  - Implement `compose_rgba_with_opts(asset, card, zoom, opts) -> Option<(u32, u32, u32, Vec<u8>)>` and `compose_with_opts(asset, card, zoom, opts) -> Option<Preview>`:
    - Reject `zoom == 0`, `asset.width == 0`, `asset.height == 0`, or truncated `asset.pixels` (`len < w * h`).
    - When `opts.tile_3x3` is false, compute `w = asset.width * zoom`, `h = asset.height * zoom`, and return `None` if `w * h > MAX_PREVIEW_PIXELS`.
    - When `opts.tile_3x3` is true, tile `3×3` (`base_w = asset.width * 3`, `base_h = asset.height * 3`) and pick the largest `eff_zoom` in `(1..=zoom).rev()` where `(base_w * eff_zoom) * (base_h * eff_zoom) <= MAX_PREVIEW_PIXELS` (returning `None` only if even `1` exceeds the cap).
    - Sample source texel `(tx, ty) = ((px / eff_zoom) % asset.width, (py / eff_zoom) % asset.height)`. Composite index `0` (`alpha == 0`) with the selected backdrop (`Checker`, `Dark`, `Light`, `Magenta`) while preserving non-zero palette colors verbatim.
    - When `opts.pixel_grid && eff_zoom >= GRID_MIN_ZOOM`, draw `GRID_LINE` on pixels where `(px > 0 && px % eff_zoom == 0) || (py > 0 && py % eff_zoom == 0)`. When `eff_zoom < GRID_MIN_ZOOM` or `!opts.pixel_grid`, draw zero grid pixels.
    - Keep existing `compose` and `compose_rgba` delegating to `compose_with_opts` / `compose_rgba_with_opts` with `PreviewOpts::default()`.
  - Implement `compose_thumbnail_rgba(asset, card)` and `compose_thumbnail(asset, card)`:
    - Keep exact `1:1` dimensions when `asset.width <= THUMB_MAX_DIM && asset.height <= THUMB_MAX_DIM`; otherwise nearest-neighbor downsample preserving aspect ratio so `max(tw, th) == THUMB_MAX_DIM` and `tw >= 1, th >= 1`.
    - Composite index `0` over `CHECKER_LIGHT`/`CHECKER_DARK` checkerboard, upload into `rune::Pixels`, and return `Thumbnail`.
- **Done check:** `cargo test -p conjure-app --lib pixels` passes.

### T3: Add per-project non-secret studio session persistence module
- **Commit:** `feat(app): add per-project non-secret studio session persistence [T3]`
- **Files:** `CREATE crates/conjure-app/src/session.rs`, `MODIFY crates/conjure-app/src/lib.rs`
- **Depends on:** —
- **Serves:** AC-5, E-2, E-3
- **Change:**
  - Export `pub mod session;` in `crates/conjure-app/src/lib.rs`.
  - Create `crates/conjure-app/src/session.rs` with `SESSION_FILE = "studio-session.json"`, `DEFAULT_BASE_URL = "http://localhost:11434/v1"`, `StudioSession` + `Default`, `session_path(project_root)`, `is_safe_base_url(url)` (rejecting `@` in URL authority so no credentials are ever stored or restored), `load_session(project_root)`, and `save_session(project_root, session)`.
  - `load_session` parses `.conjure/studio-session.json` with `serde_json::Value` leniently field-by-field: missing/unreadable/malformed files silently return `StudioSession::default()`, and any individual invalid enum/type/out-of-range field (`zoom` outside `1..=8`, `export_columns` outside `1..=64`, `export_scale` outside `1..=16`, unknown `provider`/`backdrop`, credentialed `base_url`) falls back to that field's default without discarding other valid fields.
  - `save_session` writes ONLY the 13 non-secret JSON keys (never API keys, tokens, or auth headers) atomically via a temporary file inside `.conjure/` + rename (only when `.conjure/` exists as a directory; silently ignoring I/O errors).
- **Done check:** `cargo test -p conjure-app --lib session` passes.

### T4: Wire workbench state, thumbnails, multi-select, preview modes, library mutations, session I/O, and provenance saving
- **Commit:** `feat(app): add workbench state, library mutations, session I/O, and provenance saving [T4]`
- **Files:** `MODIFY crates/conjure-app/src/state.rs`, `MODIFY crates/conjure-app/src/store_io.rs`
- **Depends on:** T2, T3
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, E-1, E-2, E-3, E-4, E-5, E-6, E-7
- **Change:**
  - In `crates/conjure-app/src/state.rs`:
    - Add `pub thumbnail: Option<crate::pixels::Thumbnail>` to `AssetRow`.
    - Add `backdrop`, `pixel_grid`, `tile_3x3`, `search_query`, `search_edit`, `tag_filter`, `new_tag`, `new_tag_edit` to `AppState` (all defaulting to `Checker`, `false`, `false`, `""`, `None`, `""`).
    - Add `check_quality: false`, `critique: false`, `event_timings_ms: Vec::new()`, `last_elapsed_ms: Option<u64>`, `pending_provenance: Option<conjure_store::Provenance>` to `GenPanel` (keeping `Generated` untouched).
    - Implement `preview_opts()`, `set_search_query()`, `set_new_tag()`, `visible_assets()` (applying `selected_card`, `tag_filter`, and case-insensitive substring `search_query` on name or tags while preserving natural order), `all_tags()` (unique tags sorted with `conjure_store::natural_cmp`), `to_session()`, and `apply_loaded_session()` (restoring valid `selected_card` only if present in `self.cards` and syncing card dims).
    - In `AppState::init_from(root)`, after `store_io::refresh(&mut state)` when a store exists, call `store_io::apply_session(&mut state)`.
  - In `crates/conjure-app/src/store_io.rs`:
    - Populate `AssetRow.thumbnail` in `load_library` using `pixels::compose_thumbnail`, catching missing/corrupt blob load errors per asset so unreadable assets still render with `thumbnail: None`.
    - Add `toggle_select`, `select_all_visible`, `clear_selection`. Ensure `toggle_select` does not force `selected_card` (allowing multi-select across cards for E-1) and updates `state.preview` to the last selected asset (or `None` when empty).
    - Add `recompose_preview`, `set_zoom`, `set_backdrop`, `toggle_pixel_grid`, `toggle_tile_3x3`, using `pixels::compose_with_opts(..., state.preview_opts())` for both saved and pending previews and calling `persist_session(state)`. Update `select`, `select_pending_tile`, and `zoom` to use `compose_with_opts` and persist session on zoom/card changes. Keep `ZOOM_STEPS = [1, 2, 4, 8]` for `zoom(s, delta)` (stepping cleanly from intermediate values like `3` or `6` to the next/previous step).
    - Add `set_tag_filter`, `add_tag_to_selected` (rejecting empty/whitespace tags with `"tag must not be empty"` notice and zero store writes), `remove_tag_from_selected` (`store.untag`, clearing stale `tag_filter`), `delete_asset` (`store.delete_asset`, pruning `state.selection`, updating/clearing preview, refreshing library, leaving blobs for `gc`), and `delete_card` (`store.delete_card`, showing actionable `error: ...` notice when referenced, clearing selected/gen card and persisting session on success).
    - Add `persist_session` and `apply_session` (locating `.conjure/` root via `conjure_store::locate`). Update `open_project` to clear search/tag/new_tag/timing/provenance state and call `apply_session(state)` (NEVER calling `persist_session` during project switch).
    - Update `save_generated` to save via `store.save_assets_with_provenance(&pending.request, &pending.assets, &prov)` using `state.r#gen.pending_provenance` (filling `prompt`/`provider` fallback defaults and forcing `spec_json = None` whenever `pending.used_fallback` is true; restoring `pending_provenance` on save error).
- **Done check:** `cargo test -p conjure-app --lib` passes.

### T5: Wire quality/critique options, elapsed timings, and provenance capture in generation worker
- **Commit:** `feat(app): stream event timings, forward quality/critique opts, and capture provenance [T5]`
- **Files:** `MODIFY crates/conjure-app/src/gen.rs`
- **Depends on:** T1, T2, T4
- **Serves:** AC-4, AC-6, E-7
- **Change:**
  - Add `GenCommand::StartWithOpts { run_id, provider, model, base_url, request, context, check_quality, critique, parent_hash }` while keeping `GenCommand::Start` unchanged (delegating to the same handler with `check_quality: false, critique: false, parent_hash: None`).
  - Add `format_elapsed_ms(ms: u64) -> String` (`+<ms>ms` under 1000ms, `+<s:.1>s` at/above 1000ms) and `format_event_with_timing(event: &str, elapsed_ms: Option<u64>) -> String`.
  - Add `run_offline_refine_with_parent(state, request, previous, instruction, parent_hash)` (keeping `run_offline_refine` delegating with `None`).
  - Track `Instant::now()` on every asset and card generation run (both model-backed and offline); push matching `elapsed_ms` into `s.r#gen.event_timings_ms` alongside every `s.r#gen.events.push(...)` and set `s.r#gen.last_elapsed_ms` on completion.
  - Pass `check_quality` and `critique` into `conjure_agent::GenOpts` on model-backed asset generation.
  - Capture `s.r#gen.pending_provenance = Some(conjure_store::Provenance { prompt, model, provider, repairs_used, parent_hash, spec_json })` on both model-backed success (using `result.repairs_used` and `result.spec_json`, with `spec_json: None` when `result.used_fallback`) and offline generation/refinement (`provider: Some("offline")`, `model: None`, `repairs_used: Some(0)`, `parent_hash`, `spec_json: None`). For refinements where `request.prompt` is `None`, populate `provenance.prompt` from the refine instruction.
  - Update `stage_pending_assets` to compose via `pixels::compose_with_opts(asset, &generated.request.style_card, state.zoom, state.preview_opts())`.
- **Done check:** `cargo test -p conjure-app --lib` passes.

### T6: Build Studio workbench UI controls (multi-select, thumbnails, search/tag/delete, preview toolbar, toggles, timed events)
- **Commit:** `feat(app): add studio workbench controls, thumbnails, preview toolbar, and live diagnostics UI [T6]`
- **Files:** `MODIFY crates/conjure-app/src/ui.rs`
- **Depends on:** T2, T4, T5
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, E-1, E-2, E-3, E-4, E-5, E-6, E-7
- **Change:**
  - **Library (`library_panel`):**
    - Add `library-search` text input, `library-tag-filters` chip row (`library-tag-filter-all` + `library-tag-filter-<tag>` when tags exist or filter active), and `library-select-bar` (`library-select-all`, `library-clear-selection`).
    - Iterate `s.visible_assets()`. For each row, render an outer non-pressable `row()` containing: (1) sibling checkbox `browse-asset-check-<suffix>` calling `store_io::toggle_select`, and (2) clickable row body `browse-asset-<suffix>` (`role("row")`, `.grow(1.0)`) calling `store_io::select` and containing optional `24×24` `browse-asset-thumb-<suffix>` (`pixels_fit(..., SurfaceFit::Fit).image_filter(ImageFilter::Nearest)`) + metadata + tags.
  - **Preview (`preview_pane`):**
    - Add shared `preview_toolbar(s, t)` rendered on BOTH saved asset previews and unsaved pending previews with compact rows: Row 1 (`zoom-out`, `zoom-in`, `preview-grid-toggle`, `preview-tile-3x3`) and Row 2 (`preview-backdrop-checker`, `preview-backdrop-dark`, `preview-backdrop-light`, `preview-backdrop-magenta`).
    - For saved asset previews, put dims + active asset hash (`s.selection.last()`) on a compact row to keep `export-run` inside `1100×760`, and add `asset-tags-bar` (removable tag chips `asset-tag-remove-<tag>`, `asset-tag-input`, `asset-tag-add`) and `asset-delete` button.
  - **Style Card Inspector (`card_inspector`):**
    - When `saved_hash` is `Some(hash)`, render `card-inspector-delete` (`"delete card"`) calling `store_io::delete_card`.
  - **Export (`export_panel`):**
    - Render `export-count` text showing `format!("{} selected", s.selection.len())` alongside `"Export"`.
    - Call `store_io::persist_session(s)` on `export-strip`, `export-grid`, `export-cols-down`, `export-cols-up`, and `export-scale`.
  - **Generate cockpit (`gen_cockpit`, `run_generate`, `run_refine`):**
    - Call `store_io::persist_session(s)` when changing provider (`gen-provider-*`), HTTP URL (`gen-baseurl`), or selecting a model (`gen-model-*`).
    - In `asset` mode, add a compact single row below `gen-use-exemplars` with `gen-check-quality` (`"quality check"`) and `gen-critique` (`"self-critique"`), toggling state and calling `store_io::persist_session(s)`.
    - Dispatch `GenCommand::StartWithOpts` from `run_generate` (`parent_hash: None`) and `run_refine` (`parent_hash: Some(asset_hash)` when refining a saved asset, or preserving `pending_provenance.parent_hash` when refining a pending preview; calling `run_offline_refine_with_parent` for offline refinement).
    - Render live event lines in BOTH `asset` and `style card` modes using `crate::r#gen::format_event_with_timing(event, g.event_timings_ms.get(i).copied())` and render `gen-events-elapsed` next to `"Events"` when `g.last_elapsed_ms` is `Some(ms)`.
- **Done check:** `cargo test --workspace` passes (including all frozen tests and all existing `conjure-app` headless UI tests).

### T7: Document Studio workbench essentials in desktop reference and README
- **Commit:** `docs(app): document studio workbench controls, session persistence, and diagnostics [T7]`
- **Files:** `MODIFY docs/reference/desktop-app.md`, `MODIFY README.md`
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6
- **Change:**
  - Update `docs/reference/desktop-app.md` to document: Library multi-select checkboxes + **select all** / **clear** + Export selected count & batch export; Library nearest-neighbor pixel thumbnails (and safe fallback for unreadable blobs); Library search input, tag filter chips, add/remove (`untag`) tags on selected assets, and delete asset / delete card actions; Asset Preview backdrop switcher (`checker`, `dark`, `light`, `magenta`), 1px pixel grid overlay (at zoom ≥ `4×`), and 3×3 tile repeat (within the 16,777,216-pixel cap); per-project non-secret `<project>/.conjure/studio-session.json` persistence (restored on open, isolated across project switches, untouched by `conjure gc`, never storing credentials); Generate **quality check** and **self-critique** toggles, detailed verification failure diagnostics and elapsed timing in live events, and full provenance persistence on **save** (`conjure show --meta`).
  - Update the Milestone 4 line in `README.md` concisely to mention the new Studio workbench capabilities.
- **Done check:** `git diff docs/reference/desktop-app.md README.md` accurately reflects every new Studio control and matches all implemented labels and behaviors verbatim.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1, T2, T3 |
| 2 | T4 |
| 3 | T5 |
| 4 | T6, T7 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T4, T6, T7 | `crates/conjure-app/tests/studio_workbench.rs` |
| AC-2 | T2, T4, T6, T7 | `crates/conjure-app/tests/studio_workbench.rs` |
| AC-3 | T4, T6, T7 | `crates/conjure-app/tests/studio_workbench.rs` |
| AC-4 | T2, T4, T5, T6, T7 | `crates/conjure-app/tests/studio_workbench.rs` |
| AC-5 | T3, T4, T6, T7 | `crates/conjure-app/tests/studio_workbench.rs` |
| AC-6 | T1, T4, T5, T6, T7 | `crates/conjure-agent/tests/verify_diagnostic_events.rs`, `crates/conjure-app/tests/studio_workbench.rs` |
| E-1 | T4, T6 | `crates/conjure-app/tests/studio_workbench.rs` |
| E-2 | T3, T4, T6 | `crates/conjure-app/tests/studio_workbench.rs` |
| E-3 | T3, T4, T6 | `crates/conjure-app/tests/studio_workbench.rs` |
| E-4 | T4, T6 | `crates/conjure-app/tests/studio_workbench.rs` |
| E-5 | T2, T4, T6 | `crates/conjure-app/tests/studio_workbench.rs` |
| E-6 | T2, T4, T6 | `crates/conjure-app/tests/studio_workbench.rs` |
| E-7 | T4, T5, T6 | `crates/conjure-app/tests/studio_workbench.rs` |

## Risks
- **No new external dependencies.** Zero `Cargo.toml` or `Cargo.lock` modifications; `serde_json` is already in `crates/conjure-app/Cargo.toml`.
- **No breaking changes.** `GenEvent::VerifyFailed`, `Generated`, `GenCommand::Start`, `pixels::compose`, `pixels::compose_rgba`, `ZOOM_STEPS`, `GenPanel.events`, and all existing UI element keys remain backwards-compatible.
- **Viewport fit in `1100×760` headless tests:** Adding controls to `library_panel`, `preview_pane`, and `gen_cockpit` must stay compact so existing tests tapping `browse-asset-*`, `export-run`, and `gen-save` at `(1100.0, 760.0)` never lose elements below the fold. Verified by `cargo test -p conjure-app`.
- **Session persistence across repeated opens in existing tests:** `open_project` must never persist the prior project's state into the newly opened project; `nearest_preview.rs` reopens the same temp root after tapping `zoom-in`, which remains valid because `nearest_preview.rs` validates palette crispness across zoomed views.

## Changelog
- r1: initial plan
