# Plan: Phase 0 reliability and bugfix pack

- **Run:** 0009-reliability-and-bugfix-pack
- **Spec:** spec.md (approved)
- **Scale:** M
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-core/src/starter.rs` — built-in starter style cards (`dungeon-16bit`, `gameboy-4color`, `cozy-pastel`)
  - `crates/conjure-core/src/compact.rs` — `CompactSpec` expansion (`expand`, `expand_rows`)
  - `crates/conjure-core/src/repair.rs` — deterministic `repair`
  - `crates/conjure-agent/src/prompt.rs` — `card_system_prompt` style card prompt builder
  - `.opencode/opencode.json` — embedded tool-less OpenCode `conjure` agent config (`include_str!` in `crates/conjure-inference/src/opencode.rs`)
  - `crates/conjure-inference/src/client.rs` — keyless local OpenAI-compatible HTTP `Client`
  - `crates/conjure-inference/src/discover.rs` — local HTTP server discovery (`discover`)
  - `crates/conjure-app/src/gen.rs` — background tokio worker handling `GenCommand::{Discover, Start, StartCard, Cancel}`
  - `crates/conjure-app/Cargo.toml` — enables `tokio` `macros` feature (already in workspace `Cargo.lock`) for `tokio::join!`
- **Conventions:** Pure `conjure-core` (`serde` only, no `unwrap`/`expect`/`panic!`), zero credentials/API keys, dedicated integration test files under `crates/<crate>/tests/*.rs`, conventional commits with `[Tn]`.
- **Reuse:** Workspace `tokio` (already enables `macros` via `conjure-inference`), `reqwest::Client` connection pooling, `std::sync::OnceLock`, `conjure_core::index_to_char` / `char_to_index`.
- **Landmines:**
  - `conjure_inference::Client` has public fields `base_url` and `model` constructed directly via struct literals in tests (`crates/conjure-agent/src/gen.rs`); keep struct fields unchanged and pool the HTTP client via a module-level `OnceLock<Result<reqwest::Client, String>>`.
  - Existing unit tests in `crates/conjure-core/src/compact.rs` assert exact single-defect error strings; single-defect expansion output must stay identical.
  - `crates/conjure-inference/tests/opencode_any_project.rs` validates `CONJURE_AGENT_CONFIG` tool-deny permissions and secret-free keys; keep all 4 `"deny"` permissions intact.
  - `cargo audit` has a pre-existing baseline advisory (`RUSTSEC-2026-0592` on `url 2.5.8`); zero new dependencies or lockfile changes are introduced.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests use Mesa Vulkan software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `cargo audit` | pre-existing `RUSTSEC-2026-0592` baseline on `url 2.5.8` only |
| skills | `N/A: .agents/, scripts/, AGENTS.md unchanged` | verified passing at preflight |
| ci | `.github/workflows/ci.yml` | runs skills, fmt, clippy, test |

## Approach
Fix each reliability defect cleanly at its owning crate layer with zero public API breaks and zero new external dependencies. In `conjure-core`, add an explicit index-0 `"transparent"` entry to `gameboy-4color`, accumulate all `CompactSpec` expansion defects via a capped `ErrorCollector` (cap 20 + summary line), and upgrade `repair()` to copy coherent 2D `(x, y)` coordinates and clamp out-of-bounds indices to `palette_len - 1`. In `conjure-agent` and `.opencode/opencode.json`, align `card_system_prompt`'s `style.outline` enum and generalize OpenCode's embedded system prompt. In `conjure-inference` and `conjure-app`, reuse pooled `reqwest::Client` instances via `OnceLock`, probe local URLs concurrently preserving input order, and execute studio discovery asynchronously via a dedicated abortable `JoinHandle` using `tokio::join!` so generation and cancellation are never blocked.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| `gameboy-4color` transparency slot | 5 entries: index `0` `"transparent"` (`#000000`) + 4 opaque Game Boy shades (`1..=4`) | Keep 4 entries (leaving only 3 opaque shades) | Approved in `spec.md` AC-3; matches `dungeon-16bit` and `cozy-pastel` |

## Interfaces
```rust
// All existing public signatures and struct fields remain 100% backwards-compatible:
// - conjure_core::starter_cards() -> Vec<StyleCard>
//     gameboy-4color palette: [transparent #000000, lightest #e0f8d0, light #88c070, dark #346856, darkest #0f380f]
// - conjure_core::expand(request: &AssetRequest, spec: &CompactSpec) -> Result<Vec<Asset>, String>
//     Single defect -> identical single-line error string.
//     Multiple defects -> newline-separated list, capped at 20 lines + "... and N more error(s)".
// - conjure_core::repair(request: &AssetRequest, assets: &[Asset]) -> Vec<Asset>
//     Coherent 2D input (width > 0 && height > 0 && pixels.len() == width * height) -> coordinate-preserving crop/pad with 0.
//     Otherwise -> flat resize with 0.
//     Out-of-bounds indices (>= palette_len, when palette_len > 0) -> clamped to (palette_len - 1).min(255) as u8.
// - conjure_inference::Client { pub base_url: String, pub model: String }
//     Unchanged public fields; internal OnceLock<Result<reqwest::Client, String>> reuses pooled HTTP client (180s timeout, zero Authorization header).
// - conjure_inference::discover(urls: &[String]) -> Vec<Server>
//     Concurrently probes all URLs with pooled 2s-timeout client; preserves input URL order.
// - .opencode/opencode.json -> agents.conjure.system
//     Schema-agnostic JSON-only instruction; all 4 deny permissions preserved.
// - conjure_agent::prompt::card_system_prompt
//     style.outline schema lists "none" | "one" | "two" | "heavy".
// - conjure_app::gen::spawn / run
//     GenCommand::Discover runs on its own rt.spawn task (aborting prior in-flight discovery) with tokio::join!(discover, list_opencode_models), never blocking GenCommand::{Start, StartCard, Cancel}.
```

## Tasks

### T1: Fix gameboy starter, collect-all expand errors, and 2D repair in conjure-core
- **Commit:** `fix(core): add gameboy transparent slot, collect-all expand errors, and 2d repair [T1]`
- **Files:** `MODIFY crates/conjure-core/src/starter.rs`, `MODIFY crates/conjure-core/src/compact.rs`, `MODIFY crates/conjure-core/src/repair.rs`
- **Depends on:** —
- **Serves:** AC-3, AC-4, AC-5, E-1, E-2, E-3, E-4
- **Change:**
  - In `crates/conjure-core/src/starter.rs` (`gameboy_4color`): prepend `color("transparent", "#000000")` at index `0` before the 4 Game Boy shades (`#e0f8d0`, `#88c070`, `#346856`, `#0f380f`), keeping `outline_color: "#0f380f"` and all other fields unchanged.
  - In `crates/conjure-core/src/compact.rs`: add `const MAX_EXPAND_ERRORS: usize = 20;` and private `ErrorCollector { shown: Vec<String>, total: usize }` (`push`, `is_empty`, `finish` appending `"... and {} more error(s)"` when `total > MAX_EXPAND_ERRORS` and joining with `"\n"`). Update `expand_rows` and `expand` so all row-count, tile-count, row-length, invalid-char, and out-of-bounds-index defects across all provided rows and tiles are collected in one pass (only pushing pixel indices while `errors.is_empty()`). Preserve exact error wording for every single-defect case; return `Err(errors.finish())` when `!errors.is_empty()`.
  - In `crates/conjure-core/src/repair.rs` (`repair`): for each target asset, if the source asset exists and has `src_w > 0 && src_h > 0 && src_w.checked_mul(src_h) == Some(src.pixels.len())` and `dst_w > 0 && dst_h > 0`, allocate `vec![0u8; expected]` and copy rows `0..src_h.min(dst_h)` columns `0..src_w.min(dst_w)` at exact `(x, y)` coordinates; otherwise clone `src.pixels` and `resize(expected, 0)`. When `palette_len > 0`, clamp any `*p as usize >= palette_len` to `palette_len.saturating_sub(1).min(u8::MAX as usize) as u8`.
- **Done check:** `cargo test -p conjure-core` passes including all existing unit tests and `crates/conjure-core/tests/reliability_pack.rs`.

### T2: Fix style card outline enum values in conjure-agent prompt
- **Commit:** `fix(agent): align style card prompt outline enum with core contract [T2]`
- **Files:** `MODIFY crates/conjure-agent/src/prompt.rs`
- **Depends on:** —
- **Serves:** AC-1
- **Change:**
  - In `crates/conjure-agent/src/prompt.rs` (`card_system_prompt`), replace `\"outline\": \"dark\" | \"none\" | \"colored\",` with `\"outline\": \"none\" | \"one\" | \"two\" | \"heavy\",`.
- **Done check:** `cargo test -p conjure-agent` passes including `crates/conjure-agent/tests/reliability_pack.rs`.

### T3: Generalize OpenCode prompt, pool HTTP client, and parallelize discovery in conjure-inference
- **Commit:** `fix(inference): generalize opencode prompt, pool http client, and parallelize discovery [T3]`
- **Files:** `MODIFY .opencode/opencode.json`, `MODIFY crates/conjure-inference/src/client.rs`, `MODIFY crates/conjure-inference/src/discover.rs`
- **Depends on:** —
- **Serves:** AC-2, AC-6, E-6
- **Change:**
  - In `.opencode/opencode.json`: set `agents.conjure.system` to `"You are a JSON generator for Conjure. Follow the instructions, constraints, and JSON schema in the prompt. Reply with ONLY the requested JSON — no markdown fences, no commentary, no questions, no tool use."` Keep all 4 `"deny"` permissions intact.
  - In `crates/conjure-inference/src/client.rs`: add a module-level `static HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();` initialized with `reqwest::Client::builder().timeout(Duration::from_secs(180)).build()` and reuse it inside `Client::chat` without modifying `Client`'s public struct fields or headers.
  - In `crates/conjure-inference/src/discover.rs`: add a module-level `static DISCOVER_CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();` with a 2-second timeout, spawn one `tokio::spawn` probe per URL in `discover(urls)`, and await handles in input order so all probes run concurrently while preserving input URL ordering.
- **Done check:** `cargo test -p conjure-inference` passes including `crates/conjure-inference/tests/reliability_pack.rs` and `opencode_any_project.rs`.

### T4: Run studio model discovery asynchronously without blocking generation
- **Commit:** `fix(app): run model discovery asynchronously without blocking generation [T4]`
- **Files:** `MODIFY crates/conjure-app/Cargo.toml`, `MODIFY crates/conjure-app/src/gen.rs`
- **Depends on:** —
- **Serves:** AC-6
- **Change:**
  - In `crates/conjure-app/Cargo.toml`: update `tokio` features from `["rt-multi-thread"]` to `["rt-multi-thread", "macros"]` (zero new crates; `tokio/macros` is already locked in `Cargo.lock`).
  - In `crates/conjure-app/src/gen.rs`: add a second handle `discovery: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>` alongside `current` in `spawn` and pass it into `run`. On `GenCommand::Discover { custom_base_url }`, abort any previous `discovery` handle, spawn a single async task on `rt.spawn(async move { ... })` that runs `tokio::join!(conjure_inference::discover(&urls), conjure_inference::list_opencode_models(&bin))` and calls `handle.update(...)` with `apply_discovery`, and store the `JoinHandle` in `discovery`. Do not abort `discovery` on `GenCommand::Cancel` or `Start`/`StartCard`, and do not block the command-receiver loop.
- **Done check:** `cargo test -p conjure-app` passes including `crates/conjure-app/tests/reliability_pack.rs`.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1, T2, T3, T4 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T2 | `crates/conjure-agent/tests/reliability_pack.rs` |
| AC-2 | T3 | `crates/conjure-inference/tests/reliability_pack.rs` |
| AC-3 | T1 | `crates/conjure-core/tests/reliability_pack.rs`, `crates/conjure-app/tests/reliability_pack.rs` |
| AC-4 | T1, T2 | `crates/conjure-core/tests/reliability_pack.rs`, `crates/conjure-agent/tests/reliability_pack.rs` |
| AC-5 | T1 | `crates/conjure-core/tests/reliability_pack.rs` |
| AC-6 | T3, T4 | `crates/conjure-inference/tests/reliability_pack.rs`, `crates/conjure-app/tests/reliability_pack.rs` |
| E-1 | T1 | `crates/conjure-core/tests/reliability_pack.rs` |
| E-2 | T1 | `crates/conjure-core/tests/reliability_pack.rs` |
| E-3 | T1 | `crates/conjure-core/tests/reliability_pack.rs` |
| E-4 | T1 | `crates/conjure-core/tests/reliability_pack.rs` |
| E-5 | T3 | N/A (`no test` in spec; covered by existing unit test) |
| E-6 | T3 | `crates/conjure-inference/tests/reliability_pack.rs` |

## Risks
- Changing `gameboy-4color` from 4 to 5 palette entries changes its computed `card_hash` for newly added starter cards; existing saved cards in user `.conjure/` stores remain unaffected because stored card JSON is immutable and self-contained.
- No new external dependencies (`tokio/macros` is already enabled in the workspace `Cargo.lock`).
- `cargo audit` pre-existing advisory `RUSTSEC-2026-0592` (`url 2.5.8`) is unchanged.

## Changelog
- r1: initial plan
