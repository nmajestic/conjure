# Plan: Prompt-driven asset generation and live preview-before-save canvas

- **Run:** 0007-prompt-asset-gen-and-preview
- **Spec:** spec.md (approved)
- **Scale:** L
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-core/src/{spec.rs,lib.rs}` — `AssetRequest`, `AssetKind`, pure validation/slug helpers (`serde` only).
  - `crates/conjure-agent/src/{prompt.rs,gen.rs}` — `system_prompt`, `user_prompt`, model-backed asset generation loop.
  - `crates/conjure-cli/src/main.rs` — manual `env::args` CLI dispatch, `run_agent`, `run_card_generate`.
  - `crates/conjure-mcp/src/{params.rs,server.rs}` — `GenerateParams` / `parse_request` deserializing `AssetRequest` from JSON `Value`.
  - `crates/conjure-app/src/{state.rs,gen.rs,store_io.rs,pixels.rs,ui.rs}` — desktop Studio state, background runner, store/preview actions, Rune UI.
  - `docs/reference/{desktop-app.md,mcp.md}`, `README.md` — CLI, MCP, and Studio reference docs.
- **Conventions:**
  - Pure `conjure-core` (`serde` only, no I/O, no `unwrap`/`expect`/`panic!`); thin shells (`conjure-cli`, `conjure-mcp`, `conjure-app`).
  - CLI uses manual flag loops (`run_card_generate` idiom), `err(msg)` -> `error: {msg}` on stderr + exit `2`.
  - Rune UI uses `rune::tok`, `TextEdit` paired with `String` fields, unique widget keys across the entire view tree, headless test `tap()` settling 30 frames.
  - Frozen tests live in dedicated `crates/<crate>/tests/*.rs` files never owned by implementation tasks.
- **Reuse:**
  - `crates/conjure-core/src/style.rs` `#[serde(default, skip_serializing_if = ...)]` pattern for backwards-compatible optional fields.
  - `crates/conjure-cli/src/main.rs::run_card_generate` `while i < args.len()` flag loop.
  - `crates/conjure-app/src/pixels.rs::compose` (`ImageFilter::Nearest`, `MAX_PREVIEW_PIXELS`, `palette_rgba`) and `store_io::ZOOM_STEPS` (`[1, 2, 4, 8]`).
- **Landmines:**
  - 37 existing `AssetRequest { ... }` struct literals across 15 files must be updated with `prompt: None`.
  - `crates/conjure-agent/src/gen.rs::tests::system_prompt_lists_palette_schema_and_constraints` asserts exact substrings and strict ordering `role < palette < transparent < schema < allowed < style < hard`.
  - `crates/conjure-app/tests/app.rs::gen_runs_repair_loop_and_saves_assets` implicitly relies on `is_sprite == false` (must explicitly set `is_sprite = false` per E-7) and asserts `last.events == expected` and `last.notice == Some("saved 3 assets")` after `gen-save` (so `save_generated` must NOT clear `r#gen.events` and must keep `"gen-save"` key working).
  - Rune keys must be unique across the whole tree: keep `"gen-save"` in `gen-result` and use `"pending-asset-save"` / `"pending-asset-discard"` in the center pending preview header.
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
Add a backwards-compatible `prompt: Option<String>` field (whitespace-normalized on deserialize and skipped on serialize when absent/blank) plus a pure `slugify_asset_name` helper to `conjure-core`, then update `conjure-agent` prompt builders to incorporate `effective_prompt()` and sprite/tileset composition guidance while preserving existing section ordering. Upgrade `conjure agent` CLI flag parsing to accept optional `--prompt <text>` (MCP `conjure_generate` automatically inherits `AssetRequest.prompt` via `parse_request`). In `conjure-app`, default asset mode to Sprite synced to the selected card's `grid.tile_size`, add the Prompt box with auto-slugified export-safe Name and prompt-sensitive `offline_seed`, and stage completed asset runs directly into a live nearest-neighbor center preview canvas with interactive zoom, multi-tile switcher (`#1`, `#2`, …), and Save/Discard controls.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Multi-tile pending preview UX | Tile switcher (`#1`, `#2`, …) with zoomed active tile preview | Combined contact sheet | User selected recommended option in Stage 1 |
| Card selection dimension sync | Always sync Sprite & Tile `W × H` to newly selected card's `grid.tile_size` (editable afterward) | Preserve manual edits across card switches | User selected recommended option in Stage 1 |
| CLI prompt flag | Add optional `--prompt <text>` on `conjure agent` in addition to `AssetRequest` JSON | JSON-only `prompt` | User selected recommended option in Stage 1 |

## Interfaces
```rust
// crates/conjure-core/src/spec.rs (re-exported from crates/conjure-core/src/lib.rs)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetRequest {
    pub name: String,
    pub kind: AssetKind,
    pub style_card: StyleCard,
    #[serde(
        default,
        deserialize_with = "deserialize_optional_prompt",
        skip_serializing_if = "is_blank_prompt"
    )]
    pub prompt: Option<String>,
}

impl AssetRequest {
    pub fn effective_prompt(&self) -> Option<&str>;
}

pub fn normalize_prompt(raw: Option<String>) -> Option<String>;
pub fn slugify_asset_name(prompt: &str) -> String;
// Rules for slugify_asset_name: lowercase ASCII alphanumerics + single '-' separators,
// trim leading/trailing '-', truncate to <= 40 bytes and re-trim trailing '-',
// fallback "asset" if empty.

// crates/conjure-cli/src/main.rs
// conjure agent <request.json> --base-url <url> --model <id> [--prompt <text>]
// conjure agent <request.json> --provider opencode --model <id> [--prompt <text>]
// Blank/whitespace-only --prompt -> stderr "error: prompt must not be empty", exit code 2.

// crates/conjure-app/src/state.rs
pub struct GenPanel {
    // existing fields (with `is_sprite` default changed from `false` to `true`), plus:
    pub prompt: String,
    pub prompt_edit: rune::TextEdit,
    pub name_custom: bool,
    pub pending_tile: usize,
    pub pending_preview: Option<Preview>,
}

impl GenPanel {
    pub fn set_prompt(&mut self, prompt: impl Into<String>);
    pub fn set_name(&mut self, name: impl Into<String>);
    pub fn sync_dims_from_card(&mut self, card: &conjure_core::StyleCard);
}

// crates/conjure-app/src/gen.rs
pub fn stage_pending_assets(state: &mut AppState, generated: Generated);

// crates/conjure-app/src/store_io.rs
pub fn select_gen_card(state: &mut AppState, card_hash: &str);
pub fn select_pending_tile(state: &mut AppState, index: usize);
pub fn discard_generated(state: &mut AppState);

// crates/conjure-app/src/ui.rs — new widget keys:
// Generate panel (asset mode):
//   "gen-prompt"             multiline TextEdit above "gen-name"
// Center preview pane (unsaved pending asset):
//   "pending-asset-preview"  container column
//   "pending-asset-name"     asset name text
//   "pending-asset-status"   "unsaved preview" text
//   "pending-asset-fallback" "placeholder fallback" text (rendered when pending.used_fallback)
//   "pending-asset-save"     button -> store_io::save_generated
//   "pending-asset-discard"  button -> store_io::discard_generated
//   "pending-tiles"          row (rendered when pending.assets.len() > 1)
//   "pending-tile-{i}"       button labeled "#{i+1}" -> store_io::select_pending_tile(s, i)
//   (reuses mutually exclusive "preview", "swatches", "palette-{i}", "zoom-out", "zoom-in")
```

## Tasks

### T1: Add optional prompt and slugifier to conjure-core and update struct literals
- **Commit:** `feat(core): add optional prompt and asset name slugifier to AssetRequest [T1]`
- **Files:**
  - `MODIFY crates/conjure-core/src/spec.rs`
  - `MODIFY crates/conjure-core/src/lib.rs`
  - `MODIFY crates/conjure-core/src/generate.rs`
  - `MODIFY crates/conjure-core/src/compact.rs`
  - `MODIFY crates/conjure-core/src/repair.rs`
  - `MODIFY crates/conjure-core/src/verify.rs`
  - `MODIFY crates/conjure-store/src/store.rs`
  - `MODIFY crates/conjure-mcp/src/server.rs`
  - `MODIFY crates/conjure-agent/src/gen.rs`
  - `MODIFY crates/conjure-agent/tests/card_generation.rs`
  - `MODIFY crates/conjure-app/src/store_io.rs`
  - `MODIFY crates/conjure-app/src/ui.rs`
  - `MODIFY crates/conjure-app/tests/app.rs`
  - `MODIFY crates/conjure-app/tests/nearest_preview.rs`
  - `MODIFY crates/conjure-app/tests/studio_shell.rs`
  - `MODIFY crates/conjure-app/tests/style_card_creator.rs`
- **Depends on:** —
- **Serves:** AC-1, AC-4, E-2, E-4
- **Change:** Implement `AssetRequest.prompt` with `deserialize_optional_prompt`, `is_blank_prompt`, `AssetRequest::effective_prompt`, `normalize_prompt`, and `slugify_asset_name` in `crates/conjure-core/src/spec.rs` (pure, no panics) and re-export `normalize_prompt` and `slugify_asset_name` in `crates/conjure-core/src/lib.rs`. Populate `prompt: None` in all 37 existing `AssetRequest { ... }` literals across the workspace so every crate builds cleanly.
- **Done check:** `cargo test -p conjure-core --test asset_prompt && cargo check --workspace --all-targets` passes.

### T2: Upgrade style-aware asset prompt instructions in conjure-agent
- **Commit:** `feat(agent): include asset prompt and composition guidance in asset prompts [T2]`
- **Files:** `MODIFY crates/conjure-agent/src/prompt.rs`
- **Depends on:** T1
- **Serves:** AC-1, AC-2, E-4
- **Change:** In `system_prompt`, add kind-specific pixel-art composition guidance between the `style`/`theme` section and `hard requirement:` (for `Sprite`: centered subject within `{w}x{h}` grid, readable silhouette against transparent `'0'` background, honoring palette, outline, shading, proportions, era, theme, and style notes; for `Tileset`: `{count}` cohesive, distinct `{w}x{h}` tiles sharing the palette, outline, shading, era, theme, and style notes), preserving the exact existing ordering `role < palette < transparent < schema < allowed < style < hard`. In `user_prompt`, when `request.effective_prompt()` returns `Some(desc)`, include `subject prompt: {desc}.` before the JSON-only directive; when `None`, keep existing wording without blank prompt text.
- **Done check:** `cargo test -p conjure-agent` and `cargo test -p conjure-mcp --test asset_prompt_tool` pass.

### T3: Add optional --prompt flag to conjure agent CLI
- **Commit:** `feat(cli): add optional --prompt flag to conjure agent [T3]`
- **Files:** `MODIFY crates/conjure-cli/src/main.rs`
- **Depends on:** T1
- **Serves:** AC-2, E-3
- **Change:** Update `USAGE` and `AGENT_USAGE` with `[--prompt <text>]`. Refactor `run_agent` to receive `&args[1..]` and parse flags via a `while i < args.len()` loop (mirroring `run_card_generate`) supporting `--base-url <url>`, `--provider <http|opencode>`, `--model <id>`, and optional `--prompt <text>`. Reject duplicate flags, missing flag values, unknown flags, and invalid provider/base-url/model combinations with exit code `2`. If `--prompt` is provided, trim it and reject empty/whitespace-only values with `err("prompt must not be empty")` (exit code `2`) before reading/calling any model; otherwise set `request.prompt = Some(trimmed)`.
- **Done check:** `cargo test -p conjure-cli` passes.

### T4: Add asset prompt state, card-grid sync, and pending preview lifecycle in conjure-app
- **Commit:** `feat(app): add asset prompt state, grid sync, and pending preview lifecycle [T4]`
- **Files:**
  - `MODIFY crates/conjure-app/src/state.rs`
  - `MODIFY crates/conjure-app/src/gen.rs`
  - `MODIFY crates/conjure-app/src/store_io.rs`
- **Depends on:** T1
- **Serves:** AC-3, AC-4, AC-5, AC-6, AC-7, E-1, E-2, E-5
- **Change:**
  - `state.rs`: Add `prompt`, `prompt_edit`, `name_custom`, `pending_tile`, `pending_preview` to `GenPanel`, change `is_sprite` default to `true`, and implement `set_prompt` (auto-updating `name`/`name_edit` via `slugify_asset_name` when `!name_custom`, or clearing `name` when prompt is blank), `set_name` (syncing `name_edit` and setting `name_custom = !name.trim().is_empty()`), and `sync_dims_from_card` (clamping `tile_size.w`/`h` to `1..=128` for both `sprite_w/h` and `tile_w/h`).
  - `gen.rs`: Feed `request.effective_prompt()` bytes into `offline_seed` when present. Implement `stage_pending_assets` (clears `selection`, `preview`, `pending_card`; sets `pending`, `pending_tile = 0`, composes `pending_preview` via `pixels::compose` at `state.zoom`, setting `state.notice` if `compose` returns `None`). Call `stage_pending_assets` in `run_offline` and `GenCommand::Start` success; clear `pending`, `pending_preview`, `pending_tile` on `Start` launch and on `StartCard`/`run_offline_card` completion.
  - `store_io.rs`: Implement `select_gen_card`, `select_pending_tile`, `discard_generated`. Update `select_card` to sync dims from the card and clear `pending_preview = None`. Update `select` to sync dims when switching to a different card. Update `zoom` to recompose `pending_preview` for `pending_tile` when `selection` is empty and `pending` + `pending_preview` are `Some`. Update `save_generated` to clear `pending_preview` and `pending_tile`, transition `Passed -> Idle`, call `refresh(state)`, select the first saved asset (`request.name` for Sprite, `format!("{}#0", request.name)` for Tileset), preserve `r#gen.events`, and keep `state.notice = Some(format!("saved {} assets", pending.assets.len()))`. Update `open_project` to clear `pending_preview` and reset `pending_tile = 0`.
- **Done check:** `cargo check -p conjure-app --all-targets` passes.

### T5: Update desktop, MCP, and README reference documentation
- **Commit:** `docs: document asset prompts, --prompt flag, and preview-before-save canvas [T5]`
- **Files:**
  - `MODIFY docs/reference/desktop-app.md`
  - `MODIFY docs/reference/mcp.md`
  - `MODIFY README.md`
- **Depends on:** T1
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6
- **Change:** Update `docs/reference/desktop-app.md` (Generate panel Prompt input, auto-slugified export-safe Name, Sprite default synced to card grid size, live preview-before-save canvas with zoom, tile switcher, Save/Discard), `docs/reference/mcp.md` (optional `prompt` field on `AssetRequest` accepted by `conjure_generate` / `conjure_generate_seeded`), and `README.md` (`conjure agent <request.json> ... [--prompt <text>]`).
- **Done check:** Links and command examples match implemented CLI/MCP/UI contracts.

### T6: Wire Generate prompt input, card-grid sync, and live pending asset preview UI
- **Commit:** `feat(app): wire asset prompt box, card-grid sync, and live pending preview canvas [T6]`
- **Files:**
  - `MODIFY crates/conjure-app/src/ui.rs`
  - `MODIFY crates/conjure-app/tests/app.rs`
- **Depends on:** T4
- **Serves:** AC-3, AC-4, AC-5, AC-6, AC-7, E-1, E-2, E-5, E-7
- **Change:**
  - `ui.rs`:
    - In `gen_cockpit` (Asset mode): wire `gen-card-{hash8}` to `store_io::select_gen_card(s, &card_hash)`. Add multiline **Asset prompt** input (`gen-prompt`) above **Asset name** (`gen-name`); on `gen-prompt` change, sync `s.r#gen.prompt` and auto-fill `s.r#gen.name` + `name_edit` when `!s.r#gen.name_custom`; on `gen-name` change, sync `s.r#gen.name` and set `s.r#gen.name_custom = !s.r#gen.name.trim().is_empty()`.
    - In `run_generate`: compute `prompt = conjure_core::normalize_prompt(Some(s.r#gen.prompt.clone()))` and trimmed `name`; if both are empty, set `s.notice = Some("asset prompt or name is required".to_string())` and return; if `name` is empty and `prompt` is `Some`, derive `name = conjure_core::slugify_asset_name(p)` and sync `name`/`name_edit`; pass `prompt` on `AssetRequest`.
    - In `preview_pane`: after `s.preview` (saved asset), if `s.r#gen.pending` and `s.r#gen.pending_preview` are both `Some`, render `pending-asset-preview` with header (`pending-asset-name`, `"unsaved preview"` `pending-asset-status`, conditional `"placeholder fallback"` `pending-asset-fallback`, `"save"` `pending-asset-save`, `"discard"` `pending-asset-discard`), optional `pending-tiles` row (`pending-tile-{i}` labeled `#{i+1}` when `pending.assets.len() > 1`), nearest-neighbor `preview`, `"{w}x{h} at zoom ×{zoom}"` caption, `swatches` / `palette-{i}`, and `zoom-out` / `zoom-in` buttons.
  - `crates/conjure-app/tests/app.rs`: in `gen_runs_repair_loop_and_saves_assets`, explicitly set `s.r#gen.is_sprite = false;` since that test mocks a 3-tile tileset (`TILESET_SPEC`) and previously assumed tileset was the default (Spec E-7).
- **Done check:** `cargo test --workspace` passes.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |
| 2 | T2, T3, T4, T5 |
| 3 | T6 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1, T2, T5 | `crates/conjure-core/tests/asset_prompt.rs`, `crates/conjure-agent/tests/asset_prompting.rs` |
| AC-2 | T2, T3, T5 | `crates/conjure-cli/tests/agent_prompt.rs`, `crates/conjure-mcp/tests/asset_prompt_tool.rs` |
| AC-3 | T4, T5, T6 | `crates/conjure-app/tests/prompt_asset_preview.rs` |
| AC-4 | T1, T4, T5, T6 | `crates/conjure-app/tests/prompt_asset_preview.rs` |
| AC-5 | T4, T5, T6 | `crates/conjure-app/tests/prompt_asset_preview.rs` |
| AC-6 | T4, T5, T6 | `crates/conjure-app/tests/prompt_asset_preview.rs` |
| AC-7 | T4, T6 | `crates/conjure-app/tests/prompt_asset_preview.rs` |
| E-1 | T4, T6 | `crates/conjure-app/tests/prompt_asset_preview.rs` |
| E-2 | T1, T4, T6 | `crates/conjure-core/tests/asset_prompt.rs`, `crates/conjure-app/tests/prompt_asset_preview.rs` |
| E-3 | T3 | `crates/conjure-cli/tests/agent_prompt.rs` |
| E-4 | T1, T2 | `crates/conjure-core/tests/asset_prompt.rs`, `crates/conjure-agent/tests/asset_prompting.rs` |
| E-5 | T4, T6 | `crates/conjure-app/tests/prompt_asset_preview.rs` |

## Risks
- **New dependencies:** None.
- **Breaking changes (Rust API only):** Adding `pub prompt: Option<String>` to `conjure_core::AssetRequest` requires updating struct literal sites across the workspace (handled in T1); JSON serialization remains 100% backwards-compatible.
- **Default UI mode change:** `GenPanel::is_sprite` changes from `false` to `true` per AC-3; existing tileset headless test in `crates/conjure-app/tests/app.rs` is updated in T6 to explicitly set `is_sprite = false` (per E-7).
- **Pre-existing advisory:** `cargo audit` reports baseline `RUSTSEC-2026-0592` (`url 2.5.8`) on `main`; no manifest changes are introduced by this run.

## Changelog
- r1: initial plan
