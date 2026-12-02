# Plan: Desktop studio style card creator and inspector

- **Run:** 0006-studio-style-card-creator
- **Spec:** spec.md (approved)
- **Scale:** M
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-app/src/state.rs` — `AppState`, `CardRow`, `GenPanel`, `Provider`, `RunState`
  - `crates/conjure-app/src/gen.rs` — `GenCommand`, background tokio runner (`spawn`/`run`), `run_offline`, `provider_rule`, `event_line`
  - `crates/conjure-app/src/store_io.rs` — `load_library`, `refresh`, `open_project`, `select`, `select_card`, `add_starter_card`, `save_generated`
  - `crates/conjure-app/src/ui.rs` — `library_panel`, `preview_pane`, `gen_cockpit`, `button`, `srgb`, `step_u32`
  - `docs/reference/desktop-app.md` — desktop app reference documentation
- **Conventions:**
  - `conjure-app` is a thin Rune shell over `conjure-core`, `conjure-agent`, and `conjure-store` (`docs/rules.md` §1, §4).
  - Headless UI tests live in dedicated `crates/conjure-app/tests/*.rs` using `rune::Runtime` (sync controls) and `rune::tooling::headless` + `httpmock` (async streaming), serializing `headless()` / env-mutating tests with a `Mutex`.
  - Every UI control has a stable `.key(...)`, accessible `.label(...)`, and `.focusable(true)`.
  - Async UI updates are guarded by `s.r#gen.run_id == run_id` so cancel / project switch / re-run never deliver stale results.
- **Reuse:**
  - `conjure_core::{StyleCard, StyleCardRequest, generate_card}` and `conjure_agent::{generate_card, GenEvent, GenObserver, GenOpts}` from Run `0005`.
  - `Store::save_card` and `store_io::{open_store, refresh, select_card}`.
  - `ui::{button, hash8, srgb, step_u32}`, `gen::{provider_rule, event_line}`, and the existing `no_model` availability check.
- **Landmines:**
  - `CardRow` currently drops the full `StyleCard` after extracting `palette_rgba`; storing `pub card: conjure_core::StyleCard` on `CardRow` avoids re-querying SQLite on every Rune view frame.
  - Existing tests assert `state.preview.is_none()` after `select_card`; the Style Card Inspector must render directly from `pending_card` or the selected `CardRow.card` when `state.preview` is `None`.
  - `GenPanel` default mode must stay `GenMode::Asset` so all existing asset-generation tests (`app.rs`, `studio_shell.rs`, `starter_and_offline.rs`) keep their exact initial DOM keys and behavior.
  - Rune `tap()` tests require ~30 settle frames after clicks; flex scrolling panes need `min_w(0.0)` / `min_h(0.0)`.
  - Pre-existing `cargo audit` baseline on `main`: `RUSTSEC-2026-0592` (`url 2.5.8`) + 5 unmaintained warnings + 1 yanked warning (`pin-project-lite`). Zero new dependencies in this run.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless Rune UI tests use Mesa Vulkan software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `cargo audit` | baseline on `main` has pre-existing `RUSTSEC-2026-0592` (`url 2.5.8`) + allowed warnings |
| skills | `N/A: .agents/, scripts/, and AGENTS.md untouched` | |
| ci | `.github/workflows/ci.yml` | parity reference |

## Approach
Add `GenMode::{Asset, StyleCard}`, card-creator form fields, `pending_card: Option<StyleCard>`, and `CardRow.card` to `conjure-app`'s state; wire `GenCommand::StartCard` and `run_offline_card` to Run `0005`'s `conjure_agent::generate_card` / `conjure_core::generate_card`; add `save_pending_card` and `discard_pending_card` in `store_io.rs`; and render the mode toggle, `+ new card` sidebar button, Style Card creator controls, and center-pane Style Card Inspector (for both pending and saved cards) in `ui.rs`, updating `docs/reference/desktop-app.md`.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Card creator provider system | Reuse existing shared `Provider` (`Http`/`OpenCode`/`Offline`), URL, and model controls in Generate panel | Separate card-only provider config | User chose the provider-based system across the workflow |
| Failure & offline card creation | Show actionable error on exhausted repairs (no dummy fallback); support deterministic `Offline` card creation | Fallback placeholder on model failure | Follows Run `0005` approved contract |

## Interfaces
```rust
// --- crates/conjure-app/src/state.rs ---
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GenMode {
    Asset,
    StyleCard,
}

pub struct CardRow {
    pub hash: String,
    pub id: String,
    pub name: String,
    pub palette: Vec<[u8; 4]>,
    pub card: conjure_core::StyleCard,
}

// Added fields on GenPanel (existing defaults unchanged):
//   pub mode: GenMode,                                  // GenMode::Asset
//   pub card_prompt: String,                            // ""
//   pub card_prompt_edit: rune::TextEdit,               // TextEdit::new("")
//   pub card_palette_size: u32,                         // 8 (clamped 2..=32)
//   pub card_tile_w: u32,                               // 16 (clamped 1..=128)
//   pub card_tile_h: u32,                               // 16 (clamped 1..=128)
//   pub pending_card: Option<conjure_core::StyleCard>,  // None
impl GenPanel {
    pub fn set_card_prompt(&mut self, prompt: impl Into<String>);
}

// --- crates/conjure-app/src/gen.rs ---
pub enum GenCommand {
    Discover { custom_base_url: Option<String> },
    Start { run_id: u64, provider: Provider, model: String, base_url: String, request: AssetRequest },
    StartCard {
        run_id: u64,
        provider: Provider,
        model: String,
        base_url: String,
        request: conjure_core::StyleCardRequest,
    },
    Cancel,
}
pub fn run_offline_card(state: &mut AppState, request: conjure_core::StyleCardRequest);

// --- crates/conjure-app/src/store_io.rs ---
pub fn save_pending_card(state: &mut AppState);
pub fn discard_pending_card(state: &mut AppState);

// --- crates/conjure-app/src/ui.rs element keys ---
// Sidebar:
//   "library-new-card"          ("+ new card" -> switches mode to GenMode::StyleCard)
// Generate panel mode toggle:
//   "gen-mode-asset"            ("asset")
//   "gen-mode-card"             ("style card")
// Style card mode controls (when GenMode::StyleCard):
//   "card-prompt"               (TextEdit labeled "Style prompt")
//   "card-palette-controls", "card-palette-minus", "card-palette-value", "card-palette-plus" (clamped 2..=32)
//   "card-preset-8", "card-preset-16", "card-preset-32"
//   "card-dims", "card-w-minus", "card-w-value", "card-w-plus", "card-h-minus", "card-h-value", "card-h-plus" (clamped 1..=128)
//   "card-gen-run"              ("generate card"; inert when no_model(g) is true)
//   "gen-cancel"                (shared cancel control when RunState::Running)
//   "gen-note", "gen-events", "gen-event-{i}" (shared)
// Center canvas Style Card Inspector (when preview is None and pending_card or selected_card is Some):
//   "card-inspector"
//   "card-inspector-name"       (card.name)
//   "card-inspector-id"         (card.id)
//   "card-inspector-status"     ("unsaved preview" or "saved · <hash8>")
//   "card-inspector-save"       ("save card", shown when pending_card is Some)
//   "card-inspector-discard"    ("discard", shown when pending_card is Some)
//   "card-inspector-palette", "card-inspector-color-{i}" (swatch + index + name + hex; index 0 includes "transparent")
//   "card-inspector-grid"       ("<w>×<h> · scale <unit_scale>")
//   "card-inspector-style"      (outline, outline_color, shading, proportions, era, theme)
//   "card-inspector-notes"      (shown when card.style.notes is non-empty)
```

## Tasks

### T1: Add style card creator state, async/offline card runner, and store save/discard helpers
- **Commit:** `feat(app): add style card creator state, runner, and store actions [T1]`
- **Files:**
  - `MODIFY crates/conjure-app/src/state.rs`
  - `MODIFY crates/conjure-app/src/gen.rs`
  - `MODIFY crates/conjure-app/src/store_io.rs`
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, E-4
- **Change:**
  - In `state.rs`: add `GenMode::{Asset, StyleCard}`, `CardRow.card: conjure_core::StyleCard`, and `GenPanel` fields (`mode`, `card_prompt`, `card_prompt_edit`, `card_palette_size: 8`, `card_tile_w: 16`, `card_tile_h: 16`, `pending_card: None`) + `set_card_prompt`.
  - In `gen.rs`: add `GenCommand::StartCard`, `run_offline_card` (bumping `run_id`, cancelling in-flight tasks, clearing `selection`/`preview`, calling `conjure_core::generate_card`, setting `events`, `state`, `note`, `pending_card`), and `StartCard` handling in `run(...)` (reusing `provider_rule`, `Backend::Http`/`OpenCode`, `GenObserver`, calling `conjure_agent::generate_card`, clearing `selection`/`preview` on `Ok` so the inspector displays immediately, setting `Failed` + actionable `note` with `pending_card = None` on `Err`).
  - In `store_io.rs`: populate `CardRow.card` in `load_library` (propagating load errors or using `load_card`); implement `save_pending_card` (validates/saves via `store.save_card`, refreshes, selects saved card, syncs `r#gen.card_hash`, switches `r#gen.mode = GenMode::Asset`, resets `state = RunState::Idle`, sets notice `"saved style card <name>"`; restores `pending_card` + sets `r#gen.note` on error); implement `discard_pending_card`; clear `r#gen.pending_card = None` in `open_project`.
- **Done check:** `cargo test -p conjure-app --lib && cargo clippy -p conjure-app --all-targets -- -D warnings`

### T2: Render mode toggle, style card creator controls, and center-pane Style Card Inspector
- **Commit:** `feat(app): add studio style card creator controls and card inspector UI [T2]`
- **Files:**
  - `MODIFY crates/conjure-app/src/ui.rs`
- **Depends on:** T1
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, E-1, E-2, E-3, E-4
- **Change:**
  - In `library_panel`: add `"library-new-card"` (`"+ new card"`) button in the Cards section switching `s.r#gen.mode = GenMode::StyleCard`.
  - Extract `no_model(g: &GenPanel) -> bool` helper matching existing `Http`/`OpenCode`/`Offline` logic and reuse it for both asset and style card modes.
  - In `gen_cockpit`: add `"gen-mode-asset"` and `"gen-mode-card"` mode toggle buttons below setup guidance. When `GenMode::StyleCard`, render `"card-prompt"`, `"card-palette-controls"` (`2..=32` clamped via `step_u32_range`), `"card-preset-{8,16,32}"`, `"card-dims"` (`1..=128` clamped), and `"card-gen-run"` (inert when `no_model(g)` else invoking `run_generate_card`) / `"gen-cancel"` when `RunState::Running`, sharing `"gen-note"` and `"gen-events"`. In `run_generate_card`, validate non-empty trimmed prompt (else set `s.notice = Some("style prompt is required".to_string())`), then call `run_offline_card` for `Offline` or send `GenCommand::StartCard`.
  - In `preview_pane`: when `s.preview` is `None`, render `card_inspector(...)` for `s.r#gen.pending_card` (with `"unsaved preview"`, `"card-inspector-save"`, `"card-inspector-discard"`) or else for the selected saved `CardRow.card` (with `"saved · <hash8>"`), displaying all named palette entries with swatches and index `0` marked `transparent`, grid, style tokens, and non-empty `notes`. When `s.preview` is `Some`, preserve existing pixel-exact asset preview unchanged.
- **Done check:** `cargo test -p conjure-app && cargo clippy -p conjure-app --all-targets -- -D warnings`

### T3: Update desktop app reference documentation
- **Commit:** `docs(app): document style card creator and inspector in desktop-app reference [T3]`
- **Files:**
  - `MODIFY docs/reference/desktop-app.md`
- **Depends on:** T1
- **Serves:** Constraints (`docs/rules.md` §11)
- **Change:** Update `docs/reference/desktop-app.md` to document `+ new card`, the `asset` / `style card` mode toggle, prompt-to-style-card generation (`http`, `opencode`, `offline`), the center-pane Style Card Inspector (pending & saved), and revise the `Not in v1` list (replacing "Custom style card authoring or editing" with "Manual per-color/field style card editing").
- **Done check:** `docs/reference/desktop-app.md` accurately describes all Run `0006` studio features.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |
| 2 | T2, T3 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1, T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| AC-2 | T1, T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| AC-3 | T1, T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| AC-4 | T1, T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| AC-5 | T1, T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| AC-6 | T1, T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| E-1 | T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| E-2 | T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| E-3 | T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| E-4 | T1, T2 | `crates/conjure-app/tests/style_card_creator.rs` |
| E-5 | T1, T2 | existing `conjure-app` test suite (`no test`) |

## Risks
- **No new dependencies:** Uses only existing workspace crates (`conjure-core`, `conjure-agent`, `conjure-store`, `rune`, `httpmock` dev-dep).
- **Existing UI test compatibility:** `GenMode` defaults to `Asset` and `preview_pane` renders asset previews first whenever `state.preview` is `Some`, keeping all existing `app.rs`, `studio_shell.rs`, `starter_and_offline.rs`, and `nearest_preview.rs` assertions intact.
- **Pre-existing `cargo audit` baseline:** Same baseline `RUSTSEC-2026-0592` (`url 2.5.8`) + allowed warnings as `main`.

## Changelog
- r1: initial plan
