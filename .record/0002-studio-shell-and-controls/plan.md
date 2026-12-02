# Plan: Usable studio shell, project switcher, and fixed desktop controls

- **Run:** 0002-studio-shell-and-controls
- **Spec:** spec.md (approved)
- **Scale:** M
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-app/src/state.rs` — `AppState`, `CardRow`, `GenPanel`, `RunState`, `Screen`
  - `crates/conjure-app/src/pixels.rs` — `Preview`, `compose`, RGBA buffer composition
  - `crates/conjure-app/src/store_io.rs` — `refresh`, `initialize`, `select`, `select_card`, `zoom`, `save_generated`, `export`
  - `crates/conjure-app/src/gen.rs` — `GenCommand`, `spawn`, async generation worker
  - `crates/conjure-app/src/ui.rs` — `view`, `no_library`, `browse`, `library_panel`, `preview_pane`, `export_panel`, `gen_cockpit`
  - `crates/conjure-app/tests/app.rs` — existing headless Rune acceptance tests
  - `docs/reference/desktop-app.md` — desktop app reference documentation
- **Conventions:**
  - `conjure-app` is a shell crate (`docs/rules.md` §1) calling `conjure-core`, `conjure-inference`, `conjure-agent`, `conjure-store`, `conjure-export` in-process.
  - Zero credentials/API keys (`docs/rules.md` §4).
  - Deterministic offline headless Rune tests (`docs/rules.md` §9); dedicated frozen test file at `crates/conjure-app/tests/studio_shell.rs`.
- **Reuse:**
  - `conjure_store::{Store, ListFilter}`
  - `pixels::palette_rgba`
  - Rune `on_press_tx` + `tx.open_folder`, `tok::theme(true)`, `tok::radius`, `tok::type_`, `border_sides`
- **Landmines:**
  - `conjure_store::locate(dir)` walks parent directories; `open_project(state, dir)` must check `dir.join(".conjure").exists()` directly and open/create + load rows BEFORE mutating `state` so errors (E-1) leave the current project untouched.
  - Switching projects mid-generation can race with queued `handle.update` callbacks unless guarded by monotonic `GenPanel.run_id` checked on every worker callback in `gen.rs`.
  - `rune::Pixels` has no RGBA read-back getter; expose `pixels::compose_rgba(asset, card, zoom) -> Option<Vec<u8>>`, `pixels::CHECKER_LIGHT`, `pixels::CHECKER_DARK`, and `pixels::palette_rgba` so tests inspect the exact composed bytes uploaded to `rune::Pixels`.
  - Existing `tests/app.rs` expects `browse`, `gen`, `gen-run`, `preview`, `export-run`, and `"browse-asset-{hash8}"` for unique hashes. The 3-pane layout keeps all three panes simultaneously mounted and uses `"browse-asset-{hash8}"` for the first occurrence and `"browse-asset-{hash8}-{k}"` for duplicate-hash aliases (E-2).
  - Existing tests `store_io::tests::zoom_cycles_the_sequence_and_recomposes_the_preview`, `tests/app.rs::zoom_cycles_composition`, and `pixels::tests::{exact_rgba_for_a_3x2_grid,index_zero_is_transparent,zoom_two_repeats_each_pixel_as_a_block}` test the old wrap-around zoom / transparent-black preview buffer and are updated in T1/T2 to match AC-6.
  - Baseline `cargo-audit` (`/home/nmajestic/.cargo/bin/cargo-audit audit --no-fetch`) has 1 pre-existing transitive vulnerability (`RUSTSEC-2026-0592` in `url 2.5.8`) + 4 unmaintained warnings (`chrono`, `zbus_names`, `zvariant`, `zvariant_derive`); zero `Cargo.lock` changes in this run.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests need Vulkan / Mesa software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `/home/nmajestic/.cargo/bin/cargo-audit audit --no-fetch` | pre-existing baseline advisories only; no `Cargo.lock` changes |
| skills | `N/A: no changes under .agents/, scripts/, or AGENTS.md` | |
| ci | `.github/workflows/ci.yml` | parity reference |

## Approach
Replace the single-column `ui.rs` layout with a 3-pane desktop studio (`250px` left library sidebar | `grow(1)` center preview/export canvas | `340px` right Generate panel) under a `studio-header` bar and an always-visible `app-notice` banner. Add `store_io::open_project(state, dir)` to open an existing `.conjure/` library directly or silently create one via `Store::create(dir)` before mutating state, cancelling any active generation guarded by a monotonic `GenPanel.run_id`. Compose a two-tone checkerboard backdrop into `pixels::compose_rgba` for transparent pixels, clamp zoom to `[1, 2, 4, 8]`, filter sidebar assets by selected card (syncing `r#gen.card_hash`), deduplicate aliased asset keys, and replace the coupled dimension stepper with independent `W`, `H`, and `Count` steppers plus `8×8`/`16×16`/`32×32` presets.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Studio layout | 3-pane studio (`studio-header` + `library` \| `workbench` \| `gen`) | Single-column scroll or separate tabs hiding `gen` | Keeps library, preview/export, and Generate simultaneously visible with independent scrolling and preserves existing `tests/app.rs` expectations. |
| Project folder detection | Check `dir.join(".conjure").exists()` directly (open or `Store::create(dir)`) | Walk ancestors via `conjure_store::locate(dir)` | Explicitly picked folder always opens or silently initializes `.conjure/` right where the user chose. |
| Transparency backdrop | Composite `CHECKER_LIGHT` / `CHECKER_DARK` in `pixels::compose_rgba` when `color[3] == 0` | Leave `[0, 0, 0, 0]` transparent against dark bg | Makes sprite silhouettes and transparency immediately readable while keeping `palette_rgba` index `0` as `[0, 0, 0, 0]`. |

## Interfaces
```rust
// crates/conjure-app/src/state.rs
pub struct CardRow {
    pub hash: String,
    pub id: String,
    pub name: String,
    pub palette: Vec<[u8; 4]>,
}

pub struct GenPanel {
    // existing fields unchanged, plus:
    pub run_id: u64, // initialized to 0
}

// crates/conjure-app/src/pixels.rs
pub const CHECKER_LIGHT: [u8; 4] = [68, 68, 76, 255];
pub const CHECKER_DARK: [u8; 4] = [44, 44, 50, 255];
pub fn palette_rgba(card: &StyleCard) -> Vec<[u8; 4]>;
pub fn compose_rgba(asset: &Asset, card: &StyleCard, zoom: u32) -> Option<Vec<u8>>;
pub fn compose(asset: &Asset, card: &StyleCard, zoom: u32) -> Option<Preview>;

// crates/conjure-app/src/store_io.rs
pub fn open_project(state: &mut AppState, dir: &std::path::Path);
// select_card and select sync state.r#gen.card_hash; zoom clamps to ZOOM_STEPS [1, 2, 4, 8].

// crates/conjure-app/src/gen.rs
pub enum GenCommand {
    Discover,
    Start {
        run_id: u64,
        provider: String,
        model: String,
        base_url: String,
        request: AssetRequest,
    },
    Cancel,
}

// crates/conjure-app/src/ui.rs element keys
// Header & notice: studio-header, project-path, open-project, app-notice (on text(notice)), app-notice-dismiss
// Library: library, browse-card-{hash8}, browse-asset-{hash8} (and browse-asset-{hash8}-{k} for k >= 1 aliases)
// Workbench: workbench, viewer, preview, swatches, zoom-out, zoom-in, export, export-run, export-result
// Generate: gen, gen-preset-8, gen-preset-16, gen-preset-32, gen-w-minus, gen-w-value, gen-w-plus,
//   gen-h-minus, gen-h-value, gen-h-plus, gen-count-minus, gen-count-value, gen-count-plus
//   (preserving gen-provider-http, gen-provider-opencode, gen-refresh-models, gen-baseurl,
//   gen-models, gen-model-{i}, gen-cards, gen-card-{hash8}, gen-name, gen-kind, gen-dims,
//   gen-run, gen-cancel, gen-note, gen-result, gen-save, gen-events, gen-event-{i})
```

## Tasks

### T1: Add project switching, checkerboard preview, clamped zoom, and run guard
- **Commit:** `feat(app): add project switching, checkerboard preview, clamped zoom, and run guard [T1]`
- **Files:**
  - `MODIFY crates/conjure-app/src/state.rs`
  - `MODIFY crates/conjure-app/src/pixels.rs`
  - `MODIFY crates/conjure-app/src/store_io.rs`
  - `MODIFY crates/conjure-app/src/gen.rs`
  - `MODIFY crates/conjure-app/src/ui.rs` (only the 1-line `run_id: s.r#gen.run_id` argument in `run_generate` so Wave 1 compiles cleanly)
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, AC-5, AC-6, E-1
- **Change:**
  1. `crates/conjure-app/src/state.rs`: add `pub palette: Vec<[u8; 4]>` to `CardRow` and `pub run_id: u64` (default `0`) to `GenPanel`.
  2. `crates/conjure-app/src/pixels.rs`: export `CHECKER_LIGHT`, `CHECKER_DARK`, `palette_rgba`, and `compose_rgba(asset, card, zoom) -> Option<Vec<u8>>` (compositing `CHECKER_LIGHT` on `(x + y) % 2 == 0` and `CHECKER_DARK` otherwise when `color[3] == 0`); have `compose` delegate to `compose_rgba`; update `pixels::tests::{exact_rgba_for_a_3x2_grid, index_zero_is_transparent, zoom_two_repeats_each_pixel_as_a_block}` for checkerboard output.
  3. `crates/conjure-app/src/store_io.rs`: populate `CardRow.palette` in `refresh`; implement `open_project(state, dir)` checking `dir.join(".conjure").exists()` directly, loading cards/assets before mutating `state`, incrementing `run_id`, cancelling any active run, and resetting transient state; sync `state.r#gen.card_hash` in `select_card` and `select`; clamp `zoom` at `[1, 2, 4, 8]` bounds and update `zoom_cycles_the_sequence_and_recomposes_the_preview`.
  4. `crates/conjure-app/src/gen.rs`: add `run_id: u64` to `GenCommand::Start`, abort any existing `JoinHandle` on new start, and guard all `handle.update` callbacks with `if s.r#gen.run_id != run_id { return; }`.
- **Done check:** `cargo test -p conjure-app --lib --offline && cargo clippy -p conjure-app --all-targets --offline -- -D warnings`

### T2: Redesign 3-pane studio layout, global banner, card filter, and independent dims
- **Commit:** `feat(app): redesign 3-pane studio layout, global banner, card filter, and independent dims [T2]`
- **Files:**
  - `MODIFY crates/conjure-app/src/ui.rs`
  - `MODIFY crates/conjure-app/tests/app.rs`
- **Depends on:** T1
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, AC-7, E-1, E-2
- **Change:**
  1. `crates/conjure-app/src/ui.rs`:
     - Add `project-path` and `open-project` folder picker on `no_library` and in `studio-header` on `browse`.
     - Render global `app-notice` banner (key `"app-notice"` directly on `text(notice)`) + `"app-notice-dismiss"` below `studio-header` whenever `s.notice` is `Some`.
     - Lay out `browse` as `studio-header` + optional notice banner + 3-column row (`library` `250px` | `workbench` `grow(1.0)` | `gen` `340px`), each with independent scroll and bordered card containers.
     - Render style cards with name + mini palette dots; filter `s.assets` by `s.selected_card`; assign `"browse-asset-{hash8}"` for the first occurrence and `"browse-asset-{hash8}-{k}"` for duplicate-hash aliases.
     - Replace coupled `step_kind` with labeled `gen-name`, `gen-preset-8`/`16`/`32`, and independent `gen-w-*`, `gen-h-*`, `gen-count-*` steppers; pass `run_id` in `run_generate` and increment `run_id` on `gen-cancel`.
  2. `crates/conjure-app/tests/app.rs`: update `zoom_cycles_composition` to assert clamping at `8×` and `1×` instead of wrapping.
- **Done check:** `cargo test --workspace --offline && cargo clippy --workspace --all-targets --offline -- -D warnings && cargo fmt --all -- --check`

### T3: Update desktop app documentation
- **Commit:** `docs(app): update desktop app docs for 3-pane studio and project switching [T3]`
- **Files:**
  - `MODIFY docs/reference/desktop-app.md`
- **Depends on:** T1
- **Serves:** AC-1, AC-2, AC-4, AC-5, AC-6, AC-7 (`docs/rules.md` §11)
- **Change:** Update `docs/reference/desktop-app.md` to document the 3-pane studio layout, project folder switcher (with silent `.conjure/` initialization), global notice banner, card-filtered asset list, checkerboard transparency preview, clamped zoom (`1×`–`8×`), and independent W/H/count controls + size presets.
- **Done check:** `cargo fmt --all -- --check`

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |
| 2 | T2, T3 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1, T2 | `crates/conjure-app/tests/studio_shell.rs` |
| AC-2 | T1, T2 | `crates/conjure-app/tests/studio_shell.rs` |
| AC-3 | T1, T2 | `crates/conjure-app/tests/studio_shell.rs` |
| AC-4 | T2 | `crates/conjure-app/tests/studio_shell.rs` |
| AC-5 | T1, T2 | `crates/conjure-app/tests/studio_shell.rs` |
| AC-6 | T1, T2 | `crates/conjure-app/tests/studio_shell.rs` |
| AC-7 | T2 | `crates/conjure-app/tests/studio_shell.rs` |
| E-1 | T1, T2 | `crates/conjure-app/tests/studio_shell.rs` |
| E-2 | T2 | `crates/conjure-app/tests/studio_shell.rs` |

## Risks
- `CardRow.palette`, `GenPanel.run_id`, and `GenCommand::Start.run_id` are internal `conjure-app` additions.
- Existing wrap-around zoom tests and raw transparent preview buffer tests are updated to match AC-6.
- Zero new dependencies; `Cargo.lock` is untouched.

## Changelog
- r1: initial plan
