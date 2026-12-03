# Plan: Local HTTP structured outputs, grid self-critique, and `conjure bench`

- **Run:** 0011-structured-gen-critique-and-bench
- **Spec:** spec.md (approved)
- **Scale:** M
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-inference/src/client.rs` — `Client`, pooled `reqwest::Client`, `chat` / new `chat_with_opts`, `ResponseFormat`, `ChatOpts`
  - `crates/conjure-inference/src/lib.rs` — `Backend::chat_with_opts` and public re-exports (`ChatOpts`, `ResponseFormat`)
  - `crates/conjure-agent/src/gen.rs` — `GenOpts`, `GenEvent`, `generate_with_context` (wire `ChatOpts` + opt-in 1-turn self-critique)
  - `crates/conjure-agent/src/card.rs` — `generate_card` (wire `ChatOpts` with `response_format: json_object`, `temperature`, `seed`)
  - `crates/conjure-agent/src/prompt.rs` — `critique_user_prompt` (compact ASCII grid + palette legend)
  - `crates/conjure-agent/src/bench.rs` — NEW: built-in 4-case benchmark suite and `run_bench` runner/metrics
  - `crates/conjure-agent/src/lib.rs` — re-export `bench` types and `run_bench`
  - `crates/conjure-app/src/gen.rs`, `crates/conjure-mcp/src/server.rs`, `crates/conjure-agent/tests/card_generation.rs`, `crates/conjure-agent/tests/exemplars_and_refinement.rs` — update existing `GenOpts` struct literals (`..GenOpts::default()`) and `GenEvent` match in `conjure-app`
  - `crates/conjure-cli/src/main.rs` — add `--check-quality`, `--critique`, `--temperature`, `--seed` to `agent`; add `bench` subcommand
  - `README.md`, `docs/architecture.md` — document structured outputs, self-critique, new `agent` flags, and `bench`
- **Conventions:** Crate layering (`conjure-core` pure, `conjure-inference` standalone, `conjure-agent` holds business logic, `conjure-cli` is a thin shell); zero credentials / zero `Authorization` headers; zero new external crate dependencies; frozen tests in dedicated `crates/<crate>/tests/*.rs` files.
- **Reuse:** `conjure_core::{asset_to_rows, starter_card, verify_quality, verify_request, expand}`, `conjure_agent::gen::{emit, parse_json}`, pooled `HTTP_CLIENT` in `conjure-inference/src/client.rs`, `httpmock` / in-process `TcpListener` mocks in tests.
- **Landmines:**
  - `GenOpts` is constructed as explicit struct literals in `conjure-app/src/gen.rs` (2 places), `conjure-mcp/src/server.rs` (2 places), `crates/conjure-agent/tests/card_generation.rs`, and `crates/conjure-agent/tests/exemplars_and_refinement.rs`; convert them to `..GenOpts::default()` in T2.
  - `conjure-app/src/gen.rs::event_line` exhaustively matches `GenEvent`; add arms for the new critique variants in T2.
  - `conjure-cli/src/main.rs::run_agent` uses a hand-rolled `i += 2` loop that currently rejects boolean flags; switch to a `while i < args.len()` loop that advances `i += 1` for boolean flags and `i += 2` for value flags.
  - `serde_json` rejects non-finite `f32` (`NaN`/`inf`); validate `temperature.is_finite()` both in `Client::chat_with_opts` and in CLI flag parsing.
  - `cargo-audit` is not installed in this environment (zero new dependencies are added in this run; CI runs `skills`, `fmt`, `clippy`, `test`).

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests use Mesa Vulkan software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `N/A: zero new dependencies; cargo-audit not installed in this environment` | installable via `cargo install cargo-audit` if desired |
| skills | `N/A: .agents/, scripts/, AGENTS.md unchanged` | |
| ci | `.github/workflows/ci.yml` | runs skills, fmt, clippy, test |

## Approach
Extend `conjure-inference` with backwards-compatible `ChatOpts` (`response_format`, `temperature`, `seed`) and `chat_with_opts` on `Client` and `Backend`, automatically retrying once without `response_format` on HTTP `400`/`422` while OpenCode ignores HTTP-only options. In `conjure-agent`, wire `ChatOpts` (defaulting to `json_object`) into `generate_with_context` and `generate_card`, add an opt-in 1-turn ASCII-grid self-critique pass that never regresses an already-verified asset, and implement the deterministic 4-case benchmark runner in `conjure-agent::bench`. Finally, expose the new generation flags on `conjure agent` and the `conjure bench` subcommand in `conjure-cli`, and update `README.md` and `docs/architecture.md`.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| HTTP `response_format` compatibility | Default `json_object`; auto-retry once without `response_format` on HTTP `400`/`422` | Hard-fail on `400`/`422`, or omit `response_format` by default | Accepted in spec clarification: maximizes JSON reliability without breaking minimal/older local servers |
| Self-critique mechanism | Opt-in (`critique: false` default), 1 turn using ASCII grid + palette legend, keep initial asset on invalid/failing revision | Always-on critique, multi-turn loop, or multimodal PNG upload | Accepted in spec clarification: works on text-only local models and never regresses passing assets |
| `conjure bench` suite & output | Built-in 4 starter-card cases (`dungeon-sprite`, `dungeon-tiles`, `gameboy-sprite`, `cozy-sprite`), table default + `--json` | External suite file required | Accepted in spec clarification: zero-config reproducible benchmark across all starter cards and both asset kinds |

## Interfaces
```rust
// crates/conjure-inference/src/client.rs (re-exported from crates/conjure-inference/src/lib.rs)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseFormat {
    JsonObject,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatOpts {
    pub response_format: Option<ResponseFormat>,
    pub temperature: Option<f32>,
    pub seed: Option<u64>,
}

impl Client {
    pub async fn chat(&self, messages: &[Message]) -> Result<String, String>;
    pub async fn chat_with_opts(
        &self,
        messages: &[Message],
        opts: &ChatOpts,
    ) -> Result<String, String>;
}

// crates/conjure-inference/src/lib.rs
impl Backend {
    pub async fn chat(&self, messages: &[Message]) -> Result<String, String>;
    pub async fn chat_with_opts(
        &self,
        messages: &[Message],
        opts: &ChatOpts,
    ) -> Result<String, String>;
}

// crates/conjure-agent/src/gen.rs (re-exported from crates/conjure-agent/src/lib.rs)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenEvent {
    ModelCall,
    SpecParsed,
    VerifyFailed { errors: usize },
    RepairTurn { turn: u32 },
    CritiqueTurn,
    CritiqueApproved,
    CritiqueRevised,
    CritiqueKept,
    FallbackEngaged,
    Passed,
}

pub struct GenOpts {
    pub max_repairs: u32,
    pub check_quality: bool,
    pub critique: bool,
    pub temperature: Option<f32>,
    pub seed: Option<u64>,
    pub json_mode: bool,
    pub on_event: Option<GenObserver>,
}
// GenOpts::default() => max_repairs: 3, check_quality: false, critique: false,
//                       temperature: None, seed: None, json_mode: true, on_event: None

// crates/conjure-agent/src/prompt.rs
pub(crate) fn critique_user_prompt(request: &AssetRequest, assets: &[Asset]) -> String;

// crates/conjure-agent/src/bench.rs (re-exported from crates/conjure-agent/src/lib.rs)
#[derive(Debug, Clone)]
pub struct BenchCase {
    pub name: String,
    pub request: AssetRequest,
}

#[derive(Debug, Clone)]
pub struct BenchOpts {
    pub runs: u32,
    pub gen: GenOpts,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchCaseReport {
    pub name: String,
    pub total_runs: u32,
    pub first_try_passes: u32,
    pub non_fallback_passes: u32,
    pub quality_passes: u32,
    pub fallback_count: u32,
    pub avg_repairs: f64,
    pub avg_latency_ms: f64,
    pub total_latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchReport {
    pub cases: Vec<BenchCaseReport>,
    pub total_runs: u32,
    pub first_try_passes: u32,
    pub non_fallback_passes: u32,
    pub quality_passes: u32,
    pub fallback_count: u32,
    pub avg_repairs: f64,
    pub avg_latency_ms: f64,
    pub total_latency_ms: u64,
}

pub fn default_bench_cases() -> Vec<BenchCase>;
pub async fn run_bench(
    backend: &Backend,
    cases: &[BenchCase],
    opts: &BenchOpts,
) -> Result<BenchReport, String>;
```

## Tasks

### T1: Add structured HTTP chat options and 400/422 fallback
- **Commit:** `feat(inference): add structured chat options and json_object fallback [T1]`
- **Files:** `MODIFY crates/conjure-inference/src/client.rs`, `MODIFY crates/conjure-inference/src/lib.rs`
- **Depends on:** —
- **Serves:** AC-1, AC-2, E-2, E-5
- **Change:**
  - In `client.rs`, define `ResponseFormat::JsonObject` and `ChatOpts { response_format, temperature, seed }` (default all `None`).
  - Add `Client::chat_with_opts(&self, messages: &[Message], opts: &ChatOpts) -> Result<String, String>`; delegate `Client::chat` to `chat_with_opts(messages, &ChatOpts::default())`.
  - Reject non-finite `temperature` (`Some(t)` where `!t.is_finite()`) with `Err("temperature must be a finite number".into())` before sending any HTTP request.
  - Serialize `response_format` as `{"type": "json_object"}` when `Some(ResponseFormat::JsonObject)`, and `temperature`/`seed` when `Some`, omitting `None` fields (`#[serde(skip_serializing_if = "Option::is_none")]`). Never send an `Authorization` header.
  - When `opts.response_format.is_some()` and the server returns HTTP `400` or `422`, retry the request once with `response_format: None` (preserving `temperature` and `seed`). On any other error status (e.g. `500`), or if the retry itself fails, return the error without further retries.
  - In `lib.rs`, re-export `ChatOpts` and `ResponseFormat`, and add `Backend::chat_with_opts` (forwarding to `Client::chat_with_opts` for `Http` and `OpenCodeCli::chat` for `OpenCode`).
- **Done check:** `cargo test -p conjure-inference` passes (including `structured_chat.rs`).

### T2: Add self-critique pass, chat opts forwarding, and bench runner in `conjure-agent`
- **Commit:** `feat(agent): add grid self-critique, chat opts, and bench runner [T2]`
- **Files:** `MODIFY crates/conjure-agent/src/gen.rs`, `MODIFY crates/conjure-agent/src/card.rs`, `MODIFY crates/conjure-agent/src/prompt.rs`, `CREATE crates/conjure-agent/src/bench.rs`, `MODIFY crates/conjure-agent/src/lib.rs`, `MODIFY crates/conjure-app/src/gen.rs`, `MODIFY crates/conjure-mcp/src/server.rs`, `MODIFY crates/conjure-agent/tests/card_generation.rs`, `MODIFY crates/conjure-agent/tests/exemplars_and_refinement.rs`
- **Depends on:** T1
- **Serves:** AC-1, AC-3, AC-4, AC-5, E-3, E-4
- **Change:**
  - Extend `GenOpts` with `critique: bool` (`false`), `temperature: Option<f32>` (`None`), `seed: Option<u64>` (`None`), `json_mode: bool` (`true`). Add `GenEvent::{CritiqueTurn, CritiqueApproved, CritiqueRevised, CritiqueKept}`.
  - Helper `chat_opts(opts: &GenOpts) -> ChatOpts` builds `ChatOpts { response_format: opts.json_mode.then_some(ResponseFormat::JsonObject), temperature: opts.temperature, seed: opts.seed }`. Use `backend.chat_with_opts(&messages, &chat_opts)` in both `gen.rs` and `card.rs`.
  - In `prompt.rs`, add `pub(crate) fn critique_user_prompt(request: &AssetRequest, assets: &[Asset]) -> String` rendering the palette legend (`<char> = <name> (<hex>)`) and each asset's expanded rows via `conjure_core::asset_to_rows` (labeled `Tile <i>:` for tilesets, `Sprite:` for sprites), instructing the model to reply either `{"approved": true}` or a revised `CompactSpec` JSON.
  - In `gen.rs::generate_with_context`, after a non-fallback attempt passes verification and before emitting `GenEvent::Passed`: if `opts.critique`, emit `CritiqueTurn`, append assistant's passing reply + `critique_user_prompt(request, &assets)`, call `backend.chat_with_opts`, and inspect the reply:
    - If `parse_json::<serde_json::Value>` has `val.get("approved").and_then(|v| v.as_bool()) == Some(true)`, emit `CritiqueApproved` and keep `assets`.
    - Else attempt `parse_json::<CompactSpec>` → `conjure_core::expand` → verify (`verify_quality` if `opts.check_quality` else `verify_request`). If `report.passed`, adopt revised assets and emit `CritiqueRevised`; otherwise keep initial `assets` and emit `CritiqueKept`.
    - Never run critique when deterministic fallback was engaged.
  - Create `bench.rs` with `BenchCase`, `BenchOpts`, `BenchCaseReport`, `BenchReport`, `default_bench_cases()` (`dungeon-sprite` 16×16 on `dungeon-16bit`, `dungeon-tiles` 3× 8×8 on `dungeon-16bit`, `gameboy-sprite` 16×16 on `gameboy-4color`, `cozy-sprite` 16×16 on `cozy-pastel`), and `run_bench(backend, cases, opts)` validating `opts.runs >= 1`, measuring per-run latency via `std::time::Instant`, checking `verify_quality` on returned assets for `quality_passes`, and aggregating per-case and total stats.
  - Re-export `bench` types/functions from `conjure-agent/src/lib.rs`.
  - Update `GenOpts` struct literals in `conjure-app/src/gen.rs`, `conjure-mcp/src/server.rs`, `crates/conjure-agent/tests/card_generation.rs`, and `crates/conjure-agent/tests/exemplars_and_refinement.rs` to use `..GenOpts::default()`, and add the 4 new `GenEvent` arms to `conjure-app/src/gen.rs::event_line`.
- **Done check:** `cargo test -p conjure-agent` and `cargo build --workspace` pass.

### T3: Wire CLI flags on `conjure agent` and add `conjure bench` subcommand
- **Commit:** `feat(cli): add agent generation flags and bench subcommand [T3]`
- **Files:** `MODIFY crates/conjure-cli/src/main.rs`
- **Depends on:** T2
- **Serves:** AC-5, AC-6, E-1, E-6
- **Change:**
  - Update `run_agent` flag parsing to support boolean flags (`--check-quality`, `--critique`) and value flags (`--temperature <f32>`, `--seed <u64>`) alongside existing flags, validating finite `f32` temperature and valid `u64` seed (exit `2` on invalid values), and forwarding them into `GenOpts`.
  - Add `bench` subcommand (`run_bench_cmd`) accepting `--model <id>`, `--provider <http|opencode>`, `--base-url <url>`, `--runs <n>` (default `1`, must be `>= 1`), `--check-quality`, `--critique`, `--temperature <f32>`, `--seed <u64>`, and `--json`.
  - Use the same backend resolution rules as `agent`, call `conjure_agent::run_bench(&backend, &default_bench_cases(), &bench_opts)`, and print either `serde_json::to_string_pretty(&report)` (with `--json`) or a formatted human-readable table showing each case's name and metrics plus a `TOTAL` summary row. Exit `0` on completion, `2` on invalid args or backend error.
  - Update top-level `USAGE` and `AGENT_USAGE` help text to list the new flags and `conjure bench`.
- **Done check:** `cargo test -p conjure-cli` passes (including `bench_and_agent_flags.rs`).

### T4: Update `README.md` and `docs/architecture.md`
- **Commit:** `docs: document structured outputs, self-critique, and conjure bench [T4]`
- **Files:** `MODIFY README.md`, `MODIFY docs/architecture.md`
- **Depends on:** T2
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6
- **Change:**
  - Update `README.md` `Commands` section with the new `conjure agent` flags (`--check-quality`, `--critique`, `--temperature`, `--seed`) and `conjure bench`.
  - Update `docs/architecture.md` `Model backends` and `The agent loop` sections to document `ChatOpts` (`response_format: json_object` with 400/422 retry, `temperature`, `seed`), opt-in ASCII-grid self-critique, and `conjure-agent::bench` / `conjure bench`.
- **Done check:** `cargo fmt --all -- --check` and `cargo test --workspace` pass.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |
| 2 | T2 |
| 3 | T3, T4 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1, T2 | `crates/conjure-inference/tests/structured_chat.rs`, `crates/conjure-agent/tests/critique_and_bench.rs` |
| AC-2 | T1 | `crates/conjure-inference/tests/structured_chat.rs` |
| AC-3 | T2 | `crates/conjure-agent/tests/critique_and_bench.rs` |
| AC-4 | T2 | `crates/conjure-agent/tests/critique_and_bench.rs` |
| AC-5 | T2, T3 | `crates/conjure-cli/tests/bench_and_agent_flags.rs` |
| AC-6 | T2, T3 | `crates/conjure-cli/tests/bench_and_agent_flags.rs` |
| E-1 | T3 | `crates/conjure-cli/tests/bench_and_agent_flags.rs` |
| E-2 | T1 | `crates/conjure-inference/tests/structured_chat.rs` |
| E-3 | T2 | `crates/conjure-agent/tests/critique_and_bench.rs` |
| E-4 | T2 | `crates/conjure-agent/tests/critique_and_bench.rs` |
| E-5 | T1 | `crates/conjure-inference/tests/structured_chat.rs` |
| E-6 | T3 | `crates/conjure-cli/tests/bench_and_agent_flags.rs` |

## Risks
- Adding fields to `GenOpts` and variants to `GenEvent` affects callers using explicit struct literals or exhaustive matches (`conjure-app`, `conjure-mcp`, 2 older agent test files); all are updated in T2.
- Zero new external dependencies.
- `cargo-audit` is not installed in this environment (noted in Commands).

## Changelog
- r1: initial plan
