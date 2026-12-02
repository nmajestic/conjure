# Plan: Style-card reference exemplars and conversational asset refinement

- **Run:** 0008-style-consistency-and-refinement
- **Spec:** spec.md (approved)
- **Scale:** L
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-core/src/{compact.rs,lib.rs}` — `CompactSpec`, `expand`, `index_to_char`, `char_to_index` (pure `serde`-only core).
  - `crates/conjure-agent/src/{lib.rs,gen.rs,prompt.rs}` — `generate`, `GenOpts`, `GenResult`, `system_prompt`, `user_prompt`.
  - `crates/conjure-cli/src/main.rs` — manual flag loop in `run_agent`.
  - `crates/conjure-mcp/src/{params.rs,server.rs}` — `GenerateParams`, `conjure_generate`, `Store::{resolve_asset,asset_summary,load_asset}`.
  - `crates/conjure-app/src/{state.rs,gen.rs,store_io.rs,ui.rs}` — `GenPanel`, `GenCommand`, `offline_seed`, `stage_pending_assets`, `preview_pane`, `gen_cockpit`.
  - `docs/reference/{desktop-app.md,mcp.md}`, `README.md` — Studio, MCP, and CLI docs.
- **Conventions:**
  - Pure `conjure-core` (`serde` only, no I/O, no `unwrap`/`expect`/`panic!` outside tests); thin shells.
  - Keep existing `GenOpts` and `generate(...)` backwards-compatible by introducing `GenContext`, `Refinement`, and `generate_with_context(...)`.
  - Frozen tests live in dedicated `crates/<crate>/tests/*.rs` files never owned by implementation tasks.
- **Reuse:**
  - `conjure_core::{index_to_char, expand, Asset::dimensions}`; `conjure_store::Store::{resolve_asset, asset_summary, load_asset}`; `conjure_app::r#gen::{offline_seed, stage_pending_assets}`; `conjure_app::ui::{button, no_model}`.
- **Landmines:**
  - `conjure_generate` currently works without `.conjure/` in existing MCP tests (`server.rs:1044,1453,1503`) — open `self.store()` ONLY when `reference_hashes` is non-empty!
  - 5 `GenerateParams { ... }` struct literals exist in `crates/conjure-mcp/src/server.rs` tests and must be updated with `reference_hashes: None, refine_from: None, refine_instruction: None`.
  - `crates/conjure-agent/src/gen.rs::tests::system_prompt_lists_palette_schema_and_constraints` asserts exact section ordering `role < palette < transparent < schema < allowed < style < hard` — insert the reference-exemplars section between composition guidance and `hard requirement:` (only when exemplars are non-empty).
  - `crates/conjure-app/tests/app.rs::cancel_aborts_a_slow_model` asserts `last.state == RunState::Idle`, `last.events.contains("model call")`, and `last.pending.is_none()` after `gen-cancel` — keep `events` intact on cancel while clearing `refine_prompt`, `pending`, and `pending_preview`.
  - `cargo audit` has pre-existing baseline advisory `RUSTSEC-2026-0592` (`url 2.5.8`) already on `main`.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests use Mesa Vulkan software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `cargo audit` | pre-existing baseline `RUSTSEC-2026-0592` (`url 2.5.8`); fail only on new advisories |
| skills | `N/A: no .agents/, scripts/, or AGENTS.md changes` | |
| ci | `.github/workflows/ci.yml` | parity reference |

## Approach
Add pure lossless `Asset -> CompactSpec` and compact (`<= 32x32`) `ReferenceExemplar` encoders in `conjure-core`, then add backwards-compatible `GenContext`, `Refinement`, and `generate_with_context` in `conjure-agent` to inject up to 2 exemplars into the system prompt and append conversational assistant/user refinement turns over a previous `CompactSpec`. Expose optional `--reference`, `--from-assets`, and `--refine` flags in `conjure agent` CLI and optional `reference_hashes`, `refine_from`, and `refine_instruction` parameters in MCP `conjure_generate`. In `conjure-app`, add the `use style examples` toggle (default on, selecting up to 2 compact saved assets from the active card) and a shared center-canvas `Refine` bar for both unsaved pending previews and selected saved assets (opening refined results as unsaved previews without overwriting `.conjure/` until Save).

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Desktop Studio exemplar selection | Auto-select up to 2 compact (`<= 32x32`) saved assets from active card with on/off toggle | Manual per-asset picker | User selected recommended option in Stage 1 |
| Desktop Studio refinement entry points | Both unsaved pending preview AND selected saved asset (opens unsaved preview) | Pending preview only | User selected recommended option in Stage 1 |
| CLI & MCP exposure | Expose exemplars + refinement on `conjure agent` CLI and MCP `conjure_generate` | Engine + Desktop only | User selected recommended option in Stage 1 |

## Interfaces
```rust
// crates/conjure-core/src/compact.rs (re-exported in crates/conjure-core/src/lib.rs)
pub const MAX_EXEMPLAR_DIM: u32 = 32;
pub const MAX_EXEMPLARS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceExemplar {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rows: Vec<String>,
}

pub fn asset_to_rows(asset: &Asset) -> Result<Vec<String>, String>;
pub fn compact_from_assets(kind: AssetKind, assets: &[Asset]) -> Result<CompactSpec, String>;
pub fn exemplar_from_asset(name: &str, asset: &Asset) -> Result<ReferenceExemplar, String>;

// crates/conjure-agent/src/gen.rs (re-exported in crates/conjure-agent/src/lib.rs)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refinement {
    pub previous: conjure_core::CompactSpec,
    pub instruction: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GenContext {
    pub exemplars: Vec<conjure_core::ReferenceExemplar>,
    pub refinement: Option<Refinement>,
}

pub async fn generate_with_context(
    backend: &conjure_inference::Backend,
    request: &AssetRequest,
    context: &GenContext,
    opts: &GenOpts,
) -> Result<GenResult, String>;

// crates/conjure-cli/src/main.rs
// conjure agent <request.json> --base-url <url> --model <id> [--prompt <text>]
//   [--reference <assets.json>]... [--from-assets <assets.json> --refine <instruction>]
// conjure agent <request.json> --provider opencode --model <id> [--prompt <text>]
//   [--reference <assets.json>]... [--from-assets <assets.json> --refine <instruction>]

// crates/conjure-mcp/src/params.rs
pub struct GenerateParams {
    // existing fields plus:
    #[serde(default)]
    pub reference_hashes: Option<Vec<String>>,
    #[serde(default)]
    pub refine_from: Option<serde_json::Value>,
    #[serde(default)]
    pub refine_instruction: Option<String>,
}

// crates/conjure-app/src/state.rs
pub struct GenPanel {
    // existing fields plus:
    pub use_exemplars: bool, // default: true
    pub refine_prompt: String,
    pub refine_prompt_edit: rune::TextEdit,
}
impl GenPanel {
    pub fn set_refine_prompt(&mut self, prompt: impl Into<String>);
}

// crates/conjure-app/src/gen.rs
// GenCommand::Start gains `context: conjure_agent::GenContext`
pub fn offline_refine_seed(
    request: &AssetRequest,
    previous: &conjure_core::CompactSpec,
    instruction: &str,
) -> u64;
pub fn run_offline_refine(
    state: &mut AppState,
    request: AssetRequest,
    previous: conjure_core::CompactSpec,
    instruction: &str,
);

// crates/conjure-app/src/store_io.rs
pub fn eligible_exemplars<'a>(state: &'a AppState, card_hash: &str) -> Vec<&'a AssetRow>;
pub fn load_exemplars(state: &AppState, card_hash: &str) -> Vec<conjure_core::ReferenceExemplar>;

// crates/conjure-app/src/ui.rs — new widget keys:
// Generate panel (asset mode):
//   "gen-use-exemplars"  toggle button labeled "use style examples ({N})"
// Center preview pane (both saved asset preview AND unsaved pending preview):
//   "refine-bar"         container row/col
//   "refine-prompt"      TextEdit bound to r#gen.refine_prompt / refine_prompt_edit
//   "refine-run"         button labeled "refine" (inert while Running or no_model)
```

## Tasks

### T1: Add lossless CompactSpec and compact ReferenceExemplar encoders in conjure-core
- **Commit:** `feat(core): add CompactSpec and compact ReferenceExemplar encoders [T1]`
- **Files:**
  - `MODIFY crates/conjure-core/src/compact.rs`
  - `MODIFY crates/conjure-core/src/lib.rs`
- **Depends on:** —
- **Serves:** AC-1
- **Change:** Define `MAX_EXEMPLAR_DIM = 32`, `MAX_EXEMPLARS = 2`, `ReferenceExemplar`, `asset_to_rows`, `compact_from_assets`, and `exemplar_from_asset` in `crates/conjure-core/src/compact.rs` (pure, checked arithmetic, zero `unwrap`/`expect`/`panic!`, checking non-zero dims, pixel length, index `< 32`, non-empty trimmed name, and `<= 32x32` cap for exemplars). Re-export them in `crates/conjure-core/src/lib.rs`.
- **Done check:** `cargo fmt --all && cargo test -p conjure-core` passes.

### T2: Add reference exemplars and conversational refinement to conjure-agent
- **Commit:** `feat(agent): support reference exemplars and conversational refinement [T2]`
- **Files:**
  - `MODIFY crates/conjure-agent/src/prompt.rs`
  - `MODIFY crates/conjure-agent/src/gen.rs`
  - `MODIFY crates/conjure-agent/src/lib.rs`
- **Depends on:** T1
- **Serves:** AC-2, AC-3, E-1
- **Change:**
  - `prompt.rs`: Add `system_prompt_with_exemplars(request, exemplars)` (preserving exact ordering `role < palette < transparent < schema < allowed < style < hard`, inserting `"reference exemplars (match this visual style, proportions, and palette usage):\n"` + each exemplar's `- {name} ({w}x{h}):\n{rows}` between composition guidance and `hard requirement:` ONLY when `!exemplars.is_empty()`), keep `system_prompt(request)` delegating with `&[]`, and add `refine_user_prompt(instruction: &str) -> String`.
  - `gen.rs`: Define `Refinement`, `GenContext`, and `generate_with_context(backend, request, context, opts)`. Before any model call: validate `style_card`, enforce `exemplars.len() <= MAX_EXEMPLARS` and compact valid exemplar dims/rows, and if `refinement` is `Some`, reject blank/whitespace-only `instruction` (`"refine instruction must not be empty"`) and validate `expand(request, &previous)`. Seed conversation with `system_prompt_with_exemplars`, `user_prompt`, and (when refining) `Message::assistant(prev_json)` + `Message::user(refine_user_prompt(trimmed))`, then run the existing `0..=opts.max_repairs` verify/repair/fallback loop. Delegate `generate` to `generate_with_context` with `GenContext::default()`.
  - `lib.rs`: Re-export `GenContext`, `Refinement`, `generate_with_context`.
- **Done check:** `cargo fmt --all && cargo test -p conjure-agent` passes.

### T3: Add --reference, --from-assets, and --refine flags to conjure agent CLI
- **Commit:** `feat(cli): add --reference, --from-assets, and --refine flags to conjure agent [T3]`
- **Files:** `MODIFY crates/conjure-cli/src/main.rs`
- **Depends on:** T1, T2
- **Serves:** AC-4, E-1, E-2, E-3
- **Change:** Update `USAGE` and `AGENT_USAGE`. Extend `run_agent`'s flag loop to accept repeatable `--reference <assets.json>` (max 2), `--from-assets <assets.json>`, and `--refine <instruction>`. Validate before any model call: reject blank `--refine`, reject unpaired `--from-assets`/`--refine`, reject `> 2` `--reference` flags, load and validate each reference file (non-empty `Vec<Asset>`, `assets[0].style_card_id == request.style_card.id`, `exemplar_from_asset` enforcing `<= 32x32`), and convert `--from-assets` via `compact_from_assets(request.kind, &prev_assets)`. Call `conjure_agent::generate_with_context`.
- **Done check:** `cargo fmt --all && cargo test -p conjure-cli` passes.

### T4: Add reference_hashes and refine_from/refine_instruction to MCP conjure_generate
- **Commit:** `feat(mcp): add reference_hashes and refinement parameters to conjure_generate [T4]`
- **Files:**
  - `MODIFY crates/conjure-mcp/src/params.rs`
  - `MODIFY crates/conjure-mcp/src/server.rs`
- **Depends on:** T1, T2
- **Serves:** AC-5, E-1, E-2, E-3
- **Change:**
  - `params.rs`: Add optional `#[serde(default)]` `reference_hashes: Option<Vec<String>>`, `refine_from: Option<serde_json::Value>`, and `refine_instruction: Option<String>` to `GenerateParams`.
  - `server.rs`: Update the 5 `GenerateParams` unit-test literals. In `conjure_generate`, validate before any model call: when `reference_hashes` is non-empty, enforce `<= 2`, open `self.store()` (ONLY when non-empty), resolve each prefix via `store.resolve_asset`, check `asset.style_card_id == request.style_card.id`, and build `exemplar_from_asset(&summary.name, &asset)`; when either `refine_from` or `refine_instruction` is present, require both, reject blank `refine_instruction`, parse `CompactSpec`, and validate via `expand(&request, &previous)`. Call `conjure_agent::generate_with_context`.
- **Done check:** `cargo fmt --all && cargo test -p conjure-mcp` passes.

### T5: Add Studio style-examples toggle and conversational Refine bar in conjure-app
- **Commit:** `feat(app): add style examples toggle and conversational refine bar [T5]`
- **Files:**
  - `MODIFY crates/conjure-app/src/state.rs`
  - `MODIFY crates/conjure-app/src/gen.rs`
  - `MODIFY crates/conjure-app/src/store_io.rs`
  - `MODIFY crates/conjure-app/src/ui.rs`
- **Depends on:** T1, T2
- **Serves:** AC-6, AC-7, E-1, E-4, E-5
- **Change:**
  - `state.rs`: Add `use_exemplars: bool` (default `true`), `refine_prompt: String`, `refine_prompt_edit: rune::TextEdit` and `set_refine_prompt` on `GenPanel`.
  - `store_io.rs`: Implement `eligible_exemplars` (up to 2 distinct-hash rows matching `card_hash` with `w <= 32 && h <= 32`) and `load_exemplars` (empty when `!use_exemplars`). Clear `refine_prompt` in `open_project`.
  - `gen.rs`: Add `context: conjure_agent::GenContext` to `GenCommand::Start`; implement `offline_refine_seed` and `run_offline_refine`; dispatch `generate_with_context` in `GenCommand::Start` (routing `Offline` + `refinement` to `run_offline_refine`).
  - `ui.rs`:
    - In `gen_cockpit` (Asset mode): add `"gen-use-exemplars"` toggle button (`use style examples ({N})`); wire `gen-cancel` to also reset `state = RunState::Idle`, clear `pending`/`pending_preview`/`pending_tile`, and clear `refine_prompt` (preserving `events`).
    - In `run_generate`: load exemplars via `store_io::load_exemplars` and pass in `GenContext`.
    - In `preview_pane`: render `refine_bar` (`refine-bar`, `refine-prompt`, `refine-run`) on BOTH saved asset preview and unsaved pending asset preview. Implement `run_refine`: reject blank refine prompt with notice `"refine prompt is required"` and 0 calls; encode either selected saved asset or current pending assets via `compact_from_assets`, attach `load_exemplars`, and run `run_offline_refine` or `GenCommand::Start` (leaving `.conjure/` untouched until Save).
- **Done check:** `cargo fmt --all && cargo test -p conjure-app` passes.

### T6: Update desktop, MCP, and README reference documentation
- **Commit:** `docs: document reference exemplars and conversational refinement [T6]`
- **Files:**
  - `MODIFY docs/reference/desktop-app.md`
  - `MODIFY docs/reference/mcp.md`
  - `MODIFY README.md`
- **Depends on:** T1, T2
- **Serves:** AC-2, AC-3, AC-4, AC-5, AC-6, AC-7
- **Change:** Document `use style examples` toggle and center-pane Refine bar (pending + saved previews) in `docs/reference/desktop-app.md`, `reference_hashes` / `refine_from` / `refine_instruction` in `docs/reference/mcp.md`, and `--reference` / `--from-assets` / `--refine` on `conjure agent` in `README.md`.
- **Done check:** Docs match implemented flags, MCP params, and Studio UI controls.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |
| 2 | T2 |
| 3 | T3, T4, T5, T6 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1 | `crates/conjure-core/tests/compact_exemplars.rs` |
| AC-2 | T2, T6 | `crates/conjure-agent/tests/exemplars_and_refinement.rs` |
| AC-3 | T2, T6 | `crates/conjure-agent/tests/exemplars_and_refinement.rs` |
| AC-4 | T3, T6 | `crates/conjure-cli/tests/agent_refine_refs.rs` |
| AC-5 | T4, T6 | `crates/conjure-mcp/tests/generate_refine_refs.rs` |
| AC-6 | T5, T6 | `crates/conjure-app/tests/consistency_and_refinement.rs` |
| AC-7 | T5, T6 | `crates/conjure-app/tests/consistency_and_refinement.rs` |
| E-1 | T2, T3, T4, T5 | `crates/conjure-agent/tests/exemplars_and_refinement.rs`, `crates/conjure-cli/tests/agent_refine_refs.rs`, `crates/conjure-mcp/tests/generate_refine_refs.rs`, `crates/conjure-app/tests/consistency_and_refinement.rs` |
| E-2 | T3, T4 | `crates/conjure-cli/tests/agent_refine_refs.rs`, `crates/conjure-mcp/tests/generate_refine_refs.rs` |
| E-3 | T3, T4 | `crates/conjure-cli/tests/agent_refine_refs.rs`, `crates/conjure-mcp/tests/generate_refine_refs.rs` |
| E-4 | T5 | `crates/conjure-app/tests/consistency_and_refinement.rs` |
| E-5 | T5 | `crates/conjure-app/tests/consistency_and_refinement.rs` |

## Risks
- **New dependencies:** None.
- **Backwards compatibility:** `conjure_agent::generate` and `GenOpts` remain completely unchanged; `GenerateParams` new fields use `#[serde(default)]` and `.conjure/` is only opened when `reference_hashes` is non-empty.
- **Pre-existing advisory:** `cargo audit` reports baseline `RUSTSEC-2026-0592` (`url 2.5.8`) on `main`; no manifest changes are introduced by this run.

## Changelog
- r1: initial plan
