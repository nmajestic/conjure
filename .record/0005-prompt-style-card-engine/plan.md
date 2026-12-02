# Plan: Prompt-to-style-card generation, optional style notes, and CLI/MCP card tools

- **Run:** 0005-prompt-style-card-engine
- **Spec:** spec.md (approved)
- **Scale:** L
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-core/src/style.rs` — `StyleCard`, `Style`, `PaletteColor`, `Grid`, `Dimensions`, `validate()`
  - `crates/conjure-core/src/lib.rs` — core public re-exports
  - `crates/conjure-core/src/card_gen.rs` (new) — pure deterministic offline style card generator
  - `crates/conjure-agent/src/gen.rs` — lenient JSON extraction (`strip_code_fence`, `balanced_json`), `GenEvent`, `GenOpts`, `emit`, `generate()`
  - `crates/conjure-agent/src/prompt.rs` — asset system/user prompts and new card system/user prompts
  - `crates/conjure-agent/src/card.rs` (new) — `CardGenResult` and model-backed `generate_card` repair loop
  - `crates/conjure-cli/src/main.rs` — `USAGE`, command dispatch, `card-generate` and `save-card` handlers
  - `crates/conjure-mcp/src/{params.rs,results.rs,server.rs}` — MCP tool params, result payloads, `#[tool_router]` handlers, `get_info()`
  - `crates/conjure-mcp/tests/client.rs` — existing tool-list integration test (`lists_all_twelve_tools`)
  - `.gitignore` — root repository ignore list
  - `README.md`, `docs/architecture.md`, `docs/reference/mcp.md`, `docs/reference/store.md` — affected docs
- **Conventions:**
  - Crate layering (`docs/rules.md` §1): `conjure-core` (`serde` only, pure, no `unwrap`/`expect`/`panic!`) ← libraries (`conjure-agent`, `conjure-store`) ← thin shells (`conjure-cli`, `conjure-mcp`).
  - JSON serialization (`docs/rules.md` §8): `serde` derives, `snake_case`, `#[serde(default, skip_serializing_if = "Option::is_none")]` for backwards-compatible optional fields.
  - CLI exit codes: `0` success, `1` asset verification failure (`validate`/`save`), `2` all other errors (`error: ...` on stderr).
  - MCP errors: contract rejections (`conjure_validate_card`, `conjure_save_card` validation failure) return `success(&OkCard { ok: false, error })` (`is_error: Some(false)`); malformed inputs, missing store, invalid provider flags, and exhausted generation repairs return `tool_error(...)` (`is_error: Some(true)`).
  - Dedicated frozen integration test files in `crates/<crate>/tests/*.rs`, never inline `#[cfg(test)]` in files owned by implementation tasks.
- **Reuse:**
  - `PaletteColor::rgb()` hex parsing logic (extracted to `parse_hex_rgb` in `style.rs` and reused for `style.outline_color`).
  - `strip_code_fence` and `balanced_json` in `conjure-agent/src/gen.rs` generalized to `parse_json<T>`.
  - `GenEvent`, `GenObserver`, `GenOpts`, and `emit` in `conjure-agent/src/gen.rs`.
  - `Store::save_card`, `find_or_create_store`, `read_json`, `print_json`, `err`, `AgentSpec` patterns in `conjure-cli/src/main.rs`.
  - `ConjureMcp::store()`, `success()`, `tool_error()`, `params::parse_style_card`, `results::OkCard` in `conjure-mcp`.
- **Landmines:**
  - Adding `notes: Option<String>` to `Style` requires adding `notes: None` to 21 existing `Style { ... }` struct literals across 17 workspace files (`T1` updates all of them in Wave 1 so Wave 2/3 compile cleanly).
  - `conjure-store`'s `card_hash` hashes compact JSON of `StyleCard`: `#[serde(default, skip_serializing_if = "Option::is_none")]` guarantees byte-identical hashes for all cards with `notes: None`.
  - `crates/conjure-mcp/src/server.rs` (`get_info()` + `server_identity_and_tool_names`) and `crates/conjure-mcp/tests/client.rs` (`lists_all_twelve_tools`) hardcode exact 12 tool names; `T5` updates them to 14 tools.
  - `crates/conjure-cli/Cargo.toml` has no dev-dependencies; `crates/conjure-cli/tests/card_commands.rs` uses a stdlib `std::net::TcpListener` HTTP mock (zero new crate dependencies).
  - `crates/conjure-cli/tests/cli.rs` runs workspace `clippy -D warnings` and `cargo fmt --all -- --check` inside tests.
  - Pre-existing `cargo audit` baseline on `main`: 1 vulnerability (`RUSTSEC-2026-0592` in `url 2.5.8`, patched in `>=2.5.9`) plus 5 unmaintained warnings (`chrono`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`). This run adds zero dependencies.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests need Mesa Vulkan software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `cargo audit` | baseline on `main` has pre-existing `RUSTSEC-2026-0592` (`url 2.5.8`) + 5 unmaintained warnings |
| skills | `N/A: .agents/, scripts/, and AGENTS.md untouched` | |
| ci | `.github/workflows/ci.yml` | parity reference |

## Approach
Extend `conjure-core` with backwards-compatible `Style.notes`, stricter `StyleCard::validate()`, a validated `StyleCardRequest`, and a pure deterministic `generate_card(&StyleCardRequest)` for `offline` mode. In `conjure-agent`, append non-empty `style.notes` to asset prompts, generalize lenient JSON parsing, and add a model-backed `generate_card` repair loop that emits `GenEvent`s and returns an actionable error (no dummy fallback) if all repair turns fail. Expose the same engine through `conjure-cli` (`card-generate`, `save-card`) and `conjure-mcp` (`conjure_generate_card`, `conjure_save_card`), add `/.conjure/` to `.gitignore`, and update affected docs.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Image generation architecture | Stay on provider-based (`http`, `opencode`, `offline`) indexed pixel-art pipeline | Separate raster image backend | User chose to continue with the provider-based system |
| Richer style guidance on cards | Add optional `Style.notes: Option<String>` (`skip_serializing_if = "Option::is_none"`) | Keep 6 fixed `Style` fields only | User confirmed optional detail is a plus while preserving existing hashes |
| Model card generation failure & offline mode | Fail with actionable error when repairs exhaust (no dummy fallback); support deterministic `offline` card generation | Silent placeholder fallback on model failure / no offline card gen | User chose the recommended behavior for both |

## Interfaces
```rust
// --- conjure-core (crates/conjure-core/src/style.rs) ---
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Style {
    pub outline: Outline,
    pub outline_color: String,
    pub shading: Shading,
    pub proportions: String,
    pub era: String,
    pub theme: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleCardRequest {
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette_size: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile_size: Option<Dimensions>,
}

impl StyleCardRequest {
    // Rejects blank prompt, palette_size outside 2..=32, or tile_size with w == 0 || h == 0.
    pub fn validate(&self) -> Result<(), String>;
}

// StyleCard::validate(&self) -> Result<(), String> enforces:
// 1. non-empty trimmed id ("style card id must not be empty")
// 2. non-empty trimmed name ("style card name must not be empty")
// 3. grid.tile_size.w > 0 && grid.tile_size.h > 0 ("grid tile_size must be positive, found WxH")
// 4. grid.unit_scale > 0 ("grid unit_scale must be positive, found 0")
// 5. valid hex style.outline_color ("invalid outline_color hex <hex>")
// 6. palette len in 2..=32 (existing messages)
// 7. every palette color has non-empty trimmed name ("palette color at index {i} must have a non-empty name"),
//    valid hex rgb(), and unique case-insensitive hex without '#' ("duplicate palette color <hex>")

// --- conjure-core (crates/conjure-core/src/card_gen.rs, re-exported in lib.rs) ---
// Pure deterministic offline style card generator (default palette_size=8, tile_size=16x16, unit_scale=1).
// Calls request.validate()? first; sets style.notes = Some(request.prompt.trim().to_string()).
pub fn generate_card(request: &StyleCardRequest) -> Result<StyleCard, String>;

// --- conjure-agent (crates/conjure-agent/src/card.rs, re-exported in lib.rs) ---
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardGenResult {
    pub style_card: StyleCard,
    pub repairs_used: u32,
}

// Validates request BEFORE any model call. Loops 0..=opts.max_repairs emitting GenEvent
// (ModelCall, SpecParsed, VerifyFailed{errors:1}, RepairTurn{turn}, Passed).
// Also checks requested palette_size and tile_size if Some(...).
// On exhaustion returns Err("style card generation failed after {n} repair turn(s): {last_err}") with NO fallback.
pub async fn generate_card(
    backend: &conjure_inference::Backend,
    request: &StyleCardRequest,
    opts: &GenOpts,
) -> Result<CardGenResult, String>;

// --- conjure-cli (crates/conjure-cli/src/main.rs) ---
// conjure card-generate <prompt> --base-url <url> --model <id> [--palette-size <2-32>] [--tile-size <WxH>]
// conjure card-generate <prompt> --provider opencode --model <id> [--palette-size <2-32>] [--tile-size <WxH>]
// conjure card-generate <prompt> --provider offline [--palette-size <2-32>] [--tile-size <WxH>]
//   stdout: pretty StyleCard JSON; stderr: optional repair note; exit 0 ok, exit 2 error
// conjure save-card <card.json>
//   validates card, opens or creates .conjure/, saves card;
//   stdout: {"card_hash": "<64-char hex>"}; exit 0 ok, exit 2 error (writes nothing on invalid card)

// --- conjure-mcp (crates/conjure-mcp/src/{params.rs,results.rs,server.rs}) ---
// Tool: conjure_generate_card
//   input: { prompt: string, provider: "http"|"opencode"|"offline", model?: string, base_url?: string,
//            palette_size?: usize, tile_size?: { w: u32, h: u32 }, max_repairs?: u32 }
//   output (ok): { style_card: StyleCard, repairs_used: u32 }
//   errors (isError: true): invalid request/dimensions, invalid provider/flag combo, model error, exhausted repairs
// Tool: conjure_save_card
//   input: { style_card: StyleCard JSON }
//   output (ok): { card_hash: "<64-char hex>" }
//   output (validation failure, isError: false): { ok: false, error: "<reason>" }
//   errors (isError: true): malformed JSON, missing .conjure/ store (never auto-creates), store error
```

## Tasks

### T1: Add `Style.notes`, tightened card validation, `StyleCardRequest`, and deterministic offline `generate_card`
- **Commit:** `feat(core): add style notes, card validation, and offline card generation [T1]`
- **Files:**
  - `CREATE crates/conjure-core/src/card_gen.rs`
  - `MODIFY crates/conjure-core/src/style.rs`
  - `MODIFY crates/conjure-core/src/lib.rs`
  - `MODIFY crates/conjure-core/src/compact.rs`
  - `MODIFY crates/conjure-core/src/generate.rs`
  - `MODIFY crates/conjure-core/src/repair.rs`
  - `MODIFY crates/conjure-core/src/spec.rs`
  - `MODIFY crates/conjure-core/src/starter.rs`
  - `MODIFY crates/conjure-core/src/verify.rs`
  - `MODIFY crates/conjure-agent/src/gen.rs`
  - `MODIFY crates/conjure-app/src/pixels.rs`
  - `MODIFY crates/conjure-app/src/store_io.rs`
  - `MODIFY crates/conjure-app/tests/app.rs`
  - `MODIFY crates/conjure-app/tests/nearest_preview.rs`
  - `MODIFY crates/conjure-app/tests/studio_shell.rs`
  - `MODIFY crates/conjure-export/src/lib.rs`
  - `MODIFY crates/conjure-mcp/src/server.rs`
  - `MODIFY crates/conjure-store/src/hash.rs`
  - `MODIFY crates/conjure-store/src/store.rs`
- **Depends on:** —
- **Serves:** AC-1 (core), AC-2, AC-5, E-1 (core), E-2 (core), E-7, E-8
- **Change:**
  - In `crates/conjure-core/src/style.rs`: add `#[serde(default, skip_serializing_if = "Option::is_none")] pub notes: Option<String>` to `Style`; add `StyleCardRequest` + `StyleCardRequest::validate()`; extract `parse_hex_rgb(hex: &str) -> Result<[u8; 3], String>` used by `PaletteColor::rgb()` and `StyleCard::validate()`; tighten `StyleCard::validate()` per Interfaces.
  - Create `crates/conjure-core/src/card_gen.rs` implementing pure deterministic `pub fn generate_card(request: &StyleCardRequest) -> Result<StyleCard, String>` (FNV-1a 64-bit + SplitMix64 seeded from trimmed prompt + palette_size + tile_size; slug-safe non-empty `id` with fallback `"style-<hex8>"` for symbol-only prompts like `"!!!"`; non-empty `name`; default `palette_size = 8`, `tile_size = 16x16`, `unit_scale = 1`; index `0` `"transparent"`, index `1` `"outline"` matching `style.outline_color`, unique valid `#RRGGBB` palette colors; `style.notes = Some(request.prompt.trim().to_string())`; validates before returning).
  - Export `pub mod card_gen;`, `pub use card_gen::generate_card;`, and `StyleCardRequest` from `crates/conjure-core/src/lib.rs`.
  - Add `notes: None` to all 21 existing `Style { ... }` struct literals listed above so the entire workspace compiles cleanly.
- **Done check:** `cargo test -p conjure-core --test style_card_gen && cargo test -p conjure-core --lib && cargo check --workspace --all-targets`

### T2: Forward `style.notes` into asset prompts and implement model-backed `conjure_agent::generate_card`
- **Commit:** `feat(agent): add style notes to asset prompt and model card generation loop [T2]`
- **Files:**
  - `CREATE crates/conjure-agent/src/card.rs`
  - `MODIFY crates/conjure-agent/src/gen.rs`
  - `MODIFY crates/conjure-agent/src/prompt.rs`
  - `MODIFY crates/conjure-agent/src/lib.rs`
- **Depends on:** T1
- **Serves:** AC-1 (agent), AC-3, AC-4, E-1 (agent), E-2 (agent), E-4
- **Change:**
  - In `crates/conjure-agent/src/prompt.rs`: in `system_prompt`, immediately after `style tokens: ...`, append `style notes: {notes}\n` when `style.notes` is `Some` and non-empty after trimming. Add `pub(crate) fn card_system_prompt(request: &StyleCardRequest) -> String` and `pub(crate) fn card_user_prompt(request: &StyleCardRequest) -> String` describing the exact `StyleCard` JSON schema, index `0` transparent convention, enum values, requested palette/tile sizes, and `notes`.
  - In `crates/conjure-agent/src/gen.rs`: expose `pub(crate) fn emit(opts: &GenOpts, event: GenEvent)` and generalize `parse_spec` onto `pub(crate) fn parse_json<T: serde::de::DeserializeOwned>(reply: &str) -> Result<T, String>` reusing `strip_code_fence` and `balanced_json`.
  - Create `crates/conjure-agent/src/card.rs` implementing `CardGenResult` and `pub async fn generate_card(backend: &conjure_inference::Backend, request: &StyleCardRequest, opts: &GenOpts) -> Result<CardGenResult, String>` per Interfaces (validating `request` before calling `backend.chat`, checking `card.validate()` plus requested `palette_size` / `tile_size`, emitting `GenEvent`s, feeding exact parse/validation errors into repair turns, and returning an actionable `Err` with no fallback on exhaustion).
  - Re-export `CardGenResult` and `generate_card` in `crates/conjure-agent/src/lib.rs`.
- **Done check:** `cargo test -p conjure-agent`

### T3: Ignore root `.conjure/` directory in repository `.gitignore`
- **Commit:** `chore(repo): ignore root .conjure library directory [T3]`
- **Files:**
  - `MODIFY .gitignore`
- **Depends on:** —
- **Serves:** AC-8
- **Change:** Append `# Local Conjure library` and `/.conjure/` to `.gitignore`.
- **Done check:** `git check-ignore .conjure/` exits `0`.

### T4: Add `card-generate` and `save-card` CLI commands
- **Commit:** `feat(cli): add card-generate and save-card commands [T4]`
- **Files:**
  - `MODIFY crates/conjure-cli/src/main.rs`
- **Depends on:** T1, T2
- **Serves:** AC-6, E-1 (CLI), E-2 (CLI), E-3 (CLI), E-5 (CLI), E-6 (CLI)
- **Change:**
  - Update `USAGE` and `main()` dispatch with `card-generate` and `save-card`.
  - Implement `run_card_generate(args: &[String]) -> ExitCode`: requires `<prompt>` first, parses flags in any order (`--provider <http|opencode|offline>`, `--base-url <url>`, `--model <id>`, `--palette-size <n>`, `--tile-size <WxH>`), enforces provider/flag rules (matching Conjure's error messages), validates `StyleCardRequest` before model calls, runs `conjure_core::generate_card` for `offline` or `conjure_agent::generate_card` for `http`/`opencode`, prints pretty `StyleCard` JSON to stdout and repair note to stderr (`repairs_used > 0`), exits `0` or `2`.
  - Implement `run_save_card(args: &[String]) -> ExitCode`: expects `<card.json>`, parses `StyleCard`, runs `card.validate()` (exit `2` with `error: invalid style card: {e}` without touching store on failure), calls `find_or_create_store()` + `store.save_card(&card)`, prints `{"card_hash": "<hash>"}` JSON to stdout, exits `0` or `2`.
- **Done check:** `cargo test -p conjure-cli --test card_commands`

### T5: Add `conjure_generate_card` and `conjure_save_card` MCP tools
- **Commit:** `feat(mcp): add conjure_generate_card and conjure_save_card tools [T5]`
- **Files:**
  - `MODIFY crates/conjure-mcp/src/params.rs`
  - `MODIFY crates/conjure-mcp/src/results.rs`
  - `MODIFY crates/conjure-mcp/src/server.rs`
  - `MODIFY crates/conjure-mcp/tests/client.rs`
- **Depends on:** T1, T2
- **Serves:** AC-7, E-1 (MCP), E-2 (MCP), E-3 (MCP), E-5 (MCP), E-6 (MCP)
- **Change:**
  - In `params.rs`: add `GenerateCardParams`, `SaveCardParams`, and `parse_dimensions`.
  - In `results.rs`: add `GenCardOutput` and `SaveCardOutput`.
  - In `server.rs`: add `#[tool]` handlers `conjure_generate_card` and `conjure_save_card` per Interfaces; update module doc comment, `get_info()` instructions, and `server::tests::server_identity_and_tool_names` for all 14 tools.
  - In `crates/conjure-mcp/tests/client.rs`: update `lists_all_twelve_tools` (renaming/updating expected list to 14 tools including `conjure_generate_card` and `conjure_save_card`).
- **Done check:** `cargo test -p conjure-mcp`

### T6: Update documentation for style card generation and CLI/MCP card tools
- **Commit:** `docs: document prompt style card generation and CLI/MCP card tools [T6]`
- **Files:**
  - `MODIFY README.md`
  - `MODIFY docs/architecture.md`
  - `MODIFY docs/reference/mcp.md`
  - `MODIFY docs/reference/store.md`
- **Depends on:** T1, T2
- **Serves:** Constraints (`docs/rules.md` §11)
- **Change:**
  - `README.md`: update MCP count (12 → 14) and add `conjure card-generate` and `conjure save-card` to `## Commands`.
  - `docs/architecture.md`: note `Style.notes`, `StyleCardRequest`, deterministic offline card generation in `conjure-core`, and model-backed card generation in `conjure-agent`.
  - `docs/reference/mcp.md`: document `conjure_generate_card` and `conjure_save_card` (inputs, outputs, error vs contract rules).
  - `docs/reference/store.md`: add `conjure save-card <card.json>` to `## Commands`.
- **Done check:** All docs accurately match the 14 MCP tools and CLI commands; no broken markdown links.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |
| 2 | T2, T3 |
| 3 | T4, T5, T6 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1, T2 | `crates/conjure-core/tests/style_card_gen.rs`, `crates/conjure-agent/tests/card_generation.rs` |
| AC-2 | T1 | `crates/conjure-core/tests/style_card_gen.rs` |
| AC-3 | T2 | `crates/conjure-agent/tests/card_generation.rs` |
| AC-4 | T2 | `crates/conjure-agent/tests/card_generation.rs` |
| AC-5 | T1 | `crates/conjure-core/tests/style_card_gen.rs` |
| AC-6 | T4 | `crates/conjure-cli/tests/card_commands.rs` |
| AC-7 | T5 | `crates/conjure-mcp/tests/card_tools.rs` |
| AC-8 | T3 | `crates/conjure-cli/tests/card_commands.rs` |
| E-1 | T1, T2, T4, T5 | `crates/conjure-core/tests/style_card_gen.rs`, `crates/conjure-agent/tests/card_generation.rs`, `crates/conjure-cli/tests/card_commands.rs`, `crates/conjure-mcp/tests/card_tools.rs` |
| E-2 | T1, T2, T4, T5 | `crates/conjure-core/tests/style_card_gen.rs`, `crates/conjure-agent/tests/card_generation.rs`, `crates/conjure-cli/tests/card_commands.rs`, `crates/conjure-mcp/tests/card_tools.rs` |
| E-3 | T4, T5 | `crates/conjure-cli/tests/card_commands.rs`, `crates/conjure-mcp/tests/card_tools.rs` |
| E-4 | T2 | `crates/conjure-agent/tests/card_generation.rs` |
| E-5 | T4, T5 | `crates/conjure-cli/tests/card_commands.rs`, `crates/conjure-mcp/tests/card_tools.rs` |
| E-6 | T4, T5 | `crates/conjure-cli/tests/card_commands.rs`, `crates/conjure-mcp/tests/card_tools.rs` |
| E-7 | T1 | `crates/conjure-core/tests/style_card_gen.rs` |
| E-8 | T1 | existing workspace test suite (`no test`) |

## Risks
- **Workspace struct-literal touch surface:** Adding `notes: Option<String>` to `Style` touches 21 existing struct literals across 17 files (mechanical `notes: None` additions handled in Wave 1 `T1`). JSON wire format and `card_hash` remain 100% backwards-compatible when `notes` is `None`.
- **Existing MCP tool-count tests:** `server_identity_and_tool_names` and `lists_all_twelve_tools` hardcode 12 tools; `T5` updates them to 14 tools.
- **No new dependencies:** Uses stdlib and existing workspace crates only (CLI HTTP mock uses `std::net::TcpListener`).
- **Pre-existing `cargo audit` baseline:** `RUSTSEC-2026-0592` (`url 2.5.8`) and 5 unmaintained warnings pre-exist on `main`; this run introduces no new dependencies or advisories.

## Changelog
- r1: initial plan
