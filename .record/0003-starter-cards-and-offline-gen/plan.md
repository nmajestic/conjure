# Plan: Starter style cards, editable HTTP endpoint, auto-discovery, and offline placeholder generation

- **Run:** 0003-starter-cards-and-offline-gen
- **Spec:** spec.md (approved)
- **Scale:** M
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-core/src/lib.rs`, `crates/conjure-core/src/style.rs`, `crates/conjure-core/src/generate.rs` — pure domain types, `StyleCard::validate()`, deterministic `generate(&AssetRequest, u64)`.
  - `crates/conjure-store/src/store.rs` — `Store::save_card(&StyleCard)` (validates + `INSERT OR IGNORE`, idempotent by content hash).
  - `crates/conjure-inference/src/discover.rs` — `local_urls()` and `discover(&[String]) -> Vec<Server>`.
  - `crates/conjure-app/src/state.rs` — `AppState`, `GenPanel`, `RunState`.
  - `crates/conjure-app/src/gen.rs` — `GenCommand`, `provider_rule`, background tokio worker `spawn`/`run`.
  - `crates/conjure-app/src/store_io.rs` — `refresh`, `select_card`, `open_project`, `save_generated`.
  - `crates/conjure-app/src/ui.rs` — `library_panel`, `gen_cockpit`, `run_generate`.
  - `crates/conjure-app/src/main.rs` — startup `GenCommand::Discover`.
  - `crates/conjure-app/tests/app.rs` & `crates/conjure-app/tests/studio_shell.rs` — existing headless UI & gen tests.
  - `docs/reference/desktop-app.md` — desktop app reference documentation.
- **Conventions:** `conjure-core` is pure/`serde`-only with no I/O or panics (`docs/rules.md` §1–2); Conjure never handles API keys or sends `Authorization` headers (`docs/rules.md` §4); Rune interactive inputs require `.label(...)` and sync via `.on_edit` + `.on_input_change`; frozen tests live in dedicated integration test files (`crates/<crate>/tests/*.rs`).
- **Reuse:** `Store::save_card` (idempotent `INSERT OR IGNORE`), `store_io::{refresh, select_card}`, `conjure_core::{generate, verify_request}`, `conjure_inference::{discover, local_urls}`, `ui::{button, srgb}`.
- **Landmines:**
  - `tests/app.rs::no_model_state_disables_run` asserts `gen-note == "no model available"` (when `base_url` is cleared and no models found), inert `gen-run`, and `r#gen.note == Some("no local model servers and no opencode models found")` after empty discovery. Keep setup guidance in a separate keyed element (`gen-setup-help`) so `gen-note` stays intact.
  - `gen::tests::provider_rules_match_the_tool_error_texts` asserts exact CLI/MCP error strings for `provider_rule("http"|"opencode"|"weird", ...)`. Preserve those exact strings.
  - `StyleCard::validate` rejects duplicate hexes case-insensitively; palette index `0` (transparent background) must have a unique hex distinct from `outline`.
  - `rune::TextEdit` (`base_url_edit`) must stay synced whenever `base_url` is mutated programmatically (`GenPanel::set_base_url`).
  - `cargo-audit` has pre-existing unrelated baseline advisories (`RUSTSEC-2026-0592` `url 2.5.8` + 4 unmaintained warnings: `chrono`, `zbus_names`, `zvariant`, `zvariant_derive`). No dependency changes in this run.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace --offline` | headless UI tests use Mesa software Vulkan (`libxkbcommon`, `libvulkan1`) |
| lint | `cargo clippy --workspace --all-targets --offline -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | covered by clippy and build |
| build | `cargo build --workspace --offline` | |
| audit | `/home/nmajestic/.cargo/bin/cargo-audit audit --no-fetch` | baseline: `RUSTSEC-2026-0592` + 4 unmaintained warnings; zero new deps |
| skills | `bash scripts/check-skills.sh` | repo skill integrity check |
| ci | `.github/workflows/ci.yml` | runs `skills`, `fmt`, `clippy`, `test` |

## Approach
Add a pure `starter` module to `conjure-core` exporting 3 validated starter style cards (`dungeon-16bit`, `gameboy-4color`, `cozy-pastel`), and wire one-click starter card buttons in `conjure-app`'s Library sidebar via `store_io::add_starter_card` (idempotent via `Store::save_card`, auto-selecting and syncing to Generate). Replace `GenPanel`'s stringly-typed `provider` with a typed `Provider` enum (`Http`, `OpenCode`, `Offline`), make the HTTP server URL an editable `rune::TextEdit` preserved across provider switches, extend `GenCommand::Discover` to probe any valid non-credential custom HTTP URL first and auto-select the first discovered model when none is selected (without hijacking `Offline`), show a dedicated `gen-setup-help` callout when 0 models exist on HTTP/OpenCode, and execute `Provider::Offline` synchronously via deterministic FNV-1a seeding into `conjure_core::generate` + `verify_request`.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Starter cards home | Pure module in `conjure-core::starter` | Hardcoded in `conjure-app` | Follows `docs/rules.md` §1–2 (core owns domain data; reusable later by CLI/MCP) |
| Provider state representation | Typed `Provider` enum (`Http`/`OpenCode`/`Offline`) + `provider_name(&self) -> &str`; never erase `base_url` on switch | Stringly-typed `String` + `saved_http_base_url` shadow field | Eliminates invalid states and URL-clobbering bug cleanly; senior-engineer default |
| Offline generation execution | Synchronous `r#gen::run_offline` with deterministic FNV-1a seed from `AssetRequest` | Async worker channel round-trip or fixed seed `0` | Instant with zero thread races; same request always gives identical assets while distinct names/sizes get distinct patterns |
| Setup guidance placement | Dedicated `gen-setup-help` element when 0 models found on HTTP/OpenCode | Overwriting single-line `gen-note` | Clearer multi-option UX and preserves `gen-note` contract tested by `no_model_state_disables_run` |

## Interfaces
```rust
// crates/conjure-core/src/starter.rs (re-exported in crates/conjure-core/src/lib.rs)
pub fn starter_cards() -> Vec<StyleCard>;
pub fn starter_card(id: &str) -> Option<StyleCard>;
// Built-in IDs: "dungeon-16bit" ("Dungeon 16-bit"), "gameboy-4color" ("Game Boy 4-color"), "cozy-pastel" ("Cozy Pastel")

// crates/conjure-app/src/state.rs
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Provider {
    Http,
    OpenCode,
    Offline,
}
impl Provider {
    pub fn as_str(self) -> &'static str; // "http" | "opencode" | "offline"
}
// On GenPanel:
//   pub provider: Provider,          // default Provider::Http
//   pub base_url: String,            // default "http://localhost:11434/v1"
//   pub base_url_edit: rune::TextEdit,
//   pub fn provider_name(&self) -> &str;
//   pub fn set_base_url(&mut self, url: impl Into<String>); // updates both base_url and base_url_edit

// crates/conjure-app/src/store_io.rs
pub fn add_starter_card(state: &mut AppState, starter_id: &str);

// crates/conjure-app/src/gen.rs
pub enum GenCommand {
    Discover { custom_base_url: Option<String> },
    Start {
        run_id: u64,
        provider: Provider,
        model: String,
        base_url: String,
        request: AssetRequest,
    },
    Cancel,
}
pub fn discovery_urls(custom_base_url: Option<&str>) -> Vec<String>;
pub fn apply_discovery(
    panel: &mut GenPanel,
    models: Vec<(String, String)>,
    opencode_models: Vec<String>,
);
pub fn offline_seed(request: &AssetRequest) -> u64;
pub fn run_offline(state: &mut AppState, request: AssetRequest);

// Rune UI element keys in crates/conjure-app/src/ui.rs:
// - "starter-card-dungeon-16bit", "starter-card-gameboy-4color", "starter-card-cozy-pastel"
// - "gen-provider-http", "gen-provider-opencode", "gen-provider-offline"
// - "gen-baseurl" (editable text_input with label "Server URL" when Provider::Http)
// - "gen-setup-help" (shown when models.is_empty() && opencode_models.is_empty() && provider != Offline)
```

## Tasks

### T1: Add built-in starter style cards catalog to `conjure-core`
- **Commit:** `feat(core): add built-in starter style cards catalog [T1]`
- **Files:** `CREATE crates/conjure-core/src/starter.rs`, `MODIFY crates/conjure-core/src/lib.rs`
- **Depends on:** —
- **Serves:** AC-1
- **Change:**
  - Create `crates/conjure-core/src/starter.rs` implementing `pub fn starter_cards() -> Vec<StyleCard>` and `pub fn starter_card(id: &str) -> Option<StyleCard>` with 3 pure, validated starter cards:
    - `dungeon-16bit` ("Dungeon 16-bit", 8 unique colors with transparent index `0` `#08080a` and outline `#141013`, 16×16 grid, `Outline::One`, `Shading::TwoTone`, `era: "16-bit"`, `theme: "dungeon"`).
    - `gameboy-4color` ("Game Boy 4-color", 4 unique DMG-01 colors with index `0` `#e0f8d0` and darkest `#0f380f`, 8×8 grid, `Outline::One`, `Shading::Dither`, `era: "8-bit"`, `theme: "handheld"`).
    - `cozy-pastel` ("Cozy Pastel", 8 unique pastel colors with index `0` `#1d1720` and outline `#3d2f3a`, 16×16 grid, `Outline::One`, `Shading::TwoTone`, `era: "32-bit"`, `theme: "cozy"`).
  - Re-export `pub mod starter;` and `pub use starter::{starter_card, starter_cards};` in `crates/conjure-core/src/lib.rs`.
- **Done check:** `cargo test -p conjure-core --offline && cargo clippy -p conjure-core --all-targets --offline -- -D warnings`

### T2: Add starter card UI, typed Provider, editable HTTP URL, auto-discovery, setup guidance, and Offline generation to `conjure-app`
- **Commit:** `feat(app): add starter cards UI, editable HTTP URL, auto-discovery, and offline generation [T2]`
- **Files:** `MODIFY crates/conjure-app/src/state.rs`, `MODIFY crates/conjure-app/src/store_io.rs`, `MODIFY crates/conjure-app/src/gen.rs`, `MODIFY crates/conjure-app/src/ui.rs`, `MODIFY crates/conjure-app/src/main.rs`, `MODIFY crates/conjure-app/tests/app.rs`
- **Depends on:** T1
- **Serves:** AC-2, AC-3, AC-4, AC-5, AC-6, AC-7, E-1, E-2
- **Change:**
  - `state.rs`: add `pub enum Provider { Http, OpenCode, Offline }` with `as_str(self) -> &'static str`; change `GenPanel.provider` to `Provider` (default `Provider::Http`), add `pub base_url_edit: rune::TextEdit` initialized to `"http://localhost:11434/v1"`, add `GenPanel::provider_name(&self) -> &str` and `GenPanel::set_base_url(&mut self, url: impl Into<String>)`. Update unit test `defaults_match_the_panel_contract`.
  - `store_io.rs`: implement `pub fn add_starter_card(state: &mut AppState, starter_id: &str)` that resolves `conjure_core::starter_card(starter_id)`, opens the store, saves via `store.save_card(&card)` (idempotent), clears `state.notice`, calls `refresh(state)`, and calls `select_card(state, &hash)`. On error, sets `state.notice = Some(format!("error: {e}"))`.
  - `gen.rs`:
    - Update `GenCommand::Discover { custom_base_url: Option<String> }` and `GenCommand::Start { provider: Provider, .. }`.
    - Implement `pub fn discovery_urls(custom_base_url: Option<&str>) -> Vec<String>`: prepend trimmed `custom_base_url` if non-empty, starts with `http://` or `https://`, and has no `@` userinfo before the path (zero-credentials guard), then append deduplicated `conjure_inference::local_urls()`.
    - Implement `pub fn apply_discovery(panel: &mut GenPanel, models: Vec<(String, String)>, opencode_models: Vec<String>)`: update `models`/`opencode_models`; if both empty set `note = Some("no local model servers and no opencode models found")`; else clear that stale empty-discovery note and, if `panel.provider != Provider::Offline && panel.model.is_empty()`, auto-select first HTTP model matching `panel.base_url` (or first HTTP model overall, updating `provider = Provider::Http`, `set_base_url`, `model`), else first OpenCode model (`provider = Provider::OpenCode`, preserving `base_url`, setting `model`).
    - Implement `pub fn offline_seed(request: &AssetRequest) -> u64` (pure FNV-1a over card id, request name, and kind/dimensions) and `pub fn run_offline(state: &mut AppState, request: AssetRequest)`: bump `run_id`, cancel any active run via `gen_tx`, run `conjure_core::generate(&request, offline_seed(&request))`, verify via `conjure_core::verify_request(&request, &assets)`, and populate `RunState::Passed`, `events = vec!["offline placeholder".into(), "passed".into()]`, `used_fallback = true`, `note = Some("offline mode: assets are deterministic placeholders".into())`, `pending = Some(Generated { request, assets, used_fallback: true })` (or `RunState::Failed` with first diagnostic if verification fails).
    - Keep `provider_rule(&str, &str)` exact error strings intact for existing unit test; handle `Provider::Http` / `Provider::OpenCode` / `Provider::Offline` cleanly in `run`.
  - `ui.rs`:
    - In `library_panel`: render a `"Starter cards"` section with buttons keyed `starter-card-<id>` (`+ <name>` plus mini palette swatches) calling `store_io::add_starter_card(s, id)`.
    - In `gen_cockpit`: render provider buttons `gen-provider-http`, `gen-provider-opencode`, `gen-provider-offline` without clearing `base_url` on provider switches; put `gen-refresh-models` on a clean control row passing `GenCommand::Discover { custom_base_url: Some(s.r#gen.base_url.clone()) }`; render `gen-baseurl` as a single-line `text_input(&g.base_url_edit, type_::MONO_CAPTION).key("gen-baseurl").label("Server URL")` synced to `s.r#gen.base_url` when `g.provider == Provider::Http`; update model row click handlers to use `Provider::Http` + `set_base_url` or `Provider::OpenCode` without clearing `base_url`; render `gen-setup-help` when `g.models.is_empty() && g.opencode_models.is_empty() && g.provider != Provider::Offline` explaining Ollama (`http://localhost:11434/v1`), LM Studio (`http://localhost:1234/v1`), `refresh models`, OpenCode, and Offline mode; compute `no_model` per `Provider` (`Offline => false`, `Http => base_url.trim().is_empty() && models.is_empty() && opencode_models.is_empty()`, `OpenCode => model.is_empty() && opencode_models.is_empty()`).
    - In `run_generate`: if `s.r#gen.provider == Provider::Offline`, call `crate::r#gen::run_offline(s, request)` directly; otherwise send `GenCommand::Start` passing `base_url: if s.r#gen.provider == Provider::Http { s.r#gen.base_url.trim().to_string() } else { String::new() }`.
  - `main.rs`: send `GenCommand::Discover { custom_base_url: None }`.
  - `tests/app.rs`: update `cancel_aborts_a_slow_model` to use `Provider::OpenCode` and `no_model_state_disables_run` to use `GenCommand::Discover { custom_base_url: None }`.
- **Done check:** `cargo test -p conjure-app --offline && cargo clippy -p conjure-app --all-targets --offline -- -D warnings`

### T3: Update desktop app reference documentation
- **Commit:** `docs(app): document starter style cards, editable HTTP endpoint, and offline mode [T3]`
- **Files:** `MODIFY docs/reference/desktop-app.md`
- **Depends on:** T1
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, AC-7 (`docs/rules.md` §11)
- **Change:** Update `docs/reference/desktop-app.md` to document one-click built-in starter style cards in the Library sidebar, the three generation providers (`http`, `opencode`, `offline`), the editable HTTP server URL probed on refresh with automatic model selection, actionable setup guidance when no models are discovered, and deterministic offline placeholder generation. Keep "Not in v1" accurate (custom style card authoring/editing remains out of v1).
- **Done check:** Verify markdown links and factual accuracy against implemented UI keys/behavior.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |
| 2 | T2, T3 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1 | `crates/conjure-core/tests/starter_cards.rs` |
| AC-2 | T1, T2 | `crates/conjure-app/tests/starter_and_offline.rs` |
| AC-3 | T2 | `crates/conjure-app/tests/starter_and_offline.rs` |
| AC-4 | T2 | `crates/conjure-app/tests/starter_and_offline.rs` |
| AC-5 | T2 | `crates/conjure-app/tests/starter_and_offline.rs` |
| AC-6 | T2 | `crates/conjure-app/tests/starter_and_offline.rs` |
| AC-7 | T2 | `crates/conjure-app/tests/starter_and_offline.rs` |
| E-1 | T1, T2 | `crates/conjure-app/tests/starter_and_offline.rs` |
| E-2 | T2 | `crates/conjure-app/tests/starter_and_offline.rs` |

## Risks
- **Breaking internal struct field type:** Changing `GenPanel.provider` from `String` to `Provider` and `GenCommand::Discover` to a struct variant affects internal `conjure-app` tests (`tests/app.rs`); Stage 3 frozen tests use additive `GenPanel::provider_name(&self) -> &str`, `GenPanel::set_base_url(...)`, UI taps, and `r#gen::{discovery_urls, apply_discovery, offline_seed}` so frozen tests compile before and after `T2` without modification.
- **Zero-credentials invariant:** Editable HTTP URL could be fed `http://user:pass@host/v1`; `discovery_urls` rejects URLs containing `@` in the authority (and `conjure-inference::Client` never sends `Authorization`).
- **New dependencies:** None.

## Changelog
- r1: initial plan
