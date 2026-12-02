# Plan: OpenCode backend works from any project directory

- **Run:** 0001-opencode-any-project
- **Spec:** spec.md (approved)
- **Scale:** S
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-inference/src/opencode.rs` — `OpenCodeCli`, `list_opencode_models*`, `spawn_opencode`
  - `crates/conjure-inference/src/lib.rs` — crate public re-exports
  - `.opencode/opencode.json` — canonical tool-less `conjure` agent definition
  - `docs/architecture.md` — Model backends section (currently documents repo-only OpenCode caveat)
  - `README.md` — Quick start line mentioning "(run from this repo)"
- **Conventions:**
  - `conjure-inference` depends on no Conjure crates (`docs/rules.md` §1) and returns `Result<T, String>` (§7).
  - Zero credentials/API keys handled or injected (`docs/rules.md` §4).
  - All tests use deterministic local stub binaries (`docs/rules.md` §9); dedicated integration tests live in `crates/conjure-inference/tests/*.rs`.
- **Reuse:**
  - `spawn_opencode()` in `crates/conjure-inference/src/opencode.rs` (`Stdio::null`, piped stdout/stderr, `kill_on_drop(true)`, 4× `ExecutableFileBusy` retry).
  - `.opencode/opencode.json` as the single source of truth via `include_str!("../../../.opencode/opencode.json")`.
- **Landmines:**
  - `stdin` must stay `Stdio::null()` or OpenCode hangs waiting for EOF.
  - Existing unit test `chat_passes_expected_argv` asserts substrings `--format json --archived --model` and `--agent conjure`; `--standalone` must be placed after `--agent conjure` (before `<prompt>`).
  - Parallel tests must use unique isolated temp directories per stub to avoid `ETXTBSY` and must not mutate process-global `cwd`.
  - Baseline `cargo-audit` (`~/.cargo/bin/cargo-audit audit --no-fetch`) reports 1 pre-existing transitive vulnerability (`RUSTSEC-2026-0592` in `url 2.5.8`) and 4 pre-existing unmaintained warnings (`chrono`, `zbus_names`, `zvariant`, `zvariant_derive`).

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests need Vulkan / Mesa software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `~/.cargo/bin/cargo-audit audit --no-fetch` | baseline: 1 pre-existing vuln (`RUSTSEC-2026-0592` in `url 2.5.8`) + 4 unmaintained warnings; no `Cargo.lock` changes in this run |
| skills | `N/A: no changes under .agents/, scripts/, or AGENTS.md` | |
| ci | `.github/workflows/ci.yml` | parity reference |

## Approach
Embed `.opencode/opencode.json` at compile time as `CONJURE_AGENT_CONFIG` in `conjure-inference` and pass it to every `opencode run` subprocess via the `OPENCODE_CONFIG_CONTENT` environment variable together with `--standalone`. OpenCode v2 merges `OPENCODE_CONFIG_CONTENT` at higher runtime precedence than project `.opencode/opencode.json` without writing any files to disk, and `--standalone` ensures a running OpenCode background service cannot bypass the inline config. Add optional `working_dir` support on `OpenCodeCli` and `list_opencode_models_in_dir` (defaulting to inherited cwd) so callers and parallel tests can target arbitrary external/read-only directories safely, and remove the repo-only caveat from `docs/architecture.md` and `README.md`.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Config delivery to OpenCode | Option A: Inline `OPENCODE_CONFIG_CONTENT` env var embedding `.opencode/opencode.json` | Option B: Temp file + `OPENCODE_CONFIG` env var | Zero disk I/O (works in read-only dirs, nothing to clean up on crash/timeout) and highest precedence over user `.opencode/opencode.json`. |
| Background daemon isolation | Option A: Pass `--standalone` on `opencode run` | Option B: Omit `--standalone` | Guarantees `OPENCODE_CONFIG_CONTENT` is loaded in a private server even when OpenCode's background service is already running. |
| Audit tooling | Install `cargo-audit` and run against baseline | Mark `audit` N/A | User requested installing `cargo-audit`; baseline advisories recorded above. |

## Interfaces
```rust
// crates/conjure-inference/src/opencode.rs
pub const CONJURE_AGENT_CONFIG: &str = include_str!("../../../.opencode/opencode.json");

pub struct OpenCodeCli {
    pub bin: String,
    pub model: String,
    pub timeout_secs: u64,
    pub working_dir: Option<std::path::PathBuf>,
}

impl OpenCodeCli {
    pub fn new(bin: impl Into<String>, model: impl Into<String>) -> Self;
    pub fn with_working_dir(mut self, dir: impl Into<std::path::PathBuf>) -> Self;
    pub async fn chat(&self, messages: &[Message]) -> Result<String, String>;
}

pub async fn list_opencode_models(bin: &str) -> Result<Vec<String>, String>;
pub async fn list_opencode_models_with_timeout(
    bin: &str,
    timeout_secs: u64,
) -> Result<Vec<String>, String>;
pub async fn list_opencode_models_in_dir(
    bin: &str,
    working_dir: Option<&std::path::Path>,
    timeout_secs: u64,
) -> Result<Vec<String>, String>;

// crates/conjure-inference/src/lib.rs
pub use opencode::{
    CONJURE_AGENT_CONFIG, OpenCodeCli, list_opencode_models, list_opencode_models_in_dir,
    opencode_bin,
};
```

## Tasks

### T1: Inject inline agent config and standalone flag in OpenCode backend and update docs
- **Commit:** `feat(inference): inject inline conjure agent config for opencode [T1]`
- **Files:**
  - `MODIFY crates/conjure-inference/src/opencode.rs`
  - `MODIFY crates/conjure-inference/src/lib.rs`
  - `MODIFY docs/architecture.md`
  - `MODIFY README.md`
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, AC-4, E-1, E-2
- **Change:**
  1. In `crates/conjure-inference/src/opencode.rs`:
     - Add `pub const CONJURE_AGENT_CONFIG: &str = include_str!("../../../.opencode/opencode.json");`.
     - Add `pub working_dir: Option<std::path::PathBuf>` to `OpenCodeCli`, initialized to `None` in `OpenCodeCli::new`, plus `pub fn with_working_dir(mut self, dir: impl Into<std::path::PathBuf>) -> Self`.
     - In `OpenCodeCli::chat`, pass `.arg("--standalone")` right after `.arg("conjure")` (before `.arg(&prompt)`), pass `.env("OPENCODE_CONFIG_CONTENT", CONJURE_AGENT_CONFIG)`, and if `let Some(dir) = &self.working_dir`, pass `.current_dir(dir)`. Do not set or modify any other environment variables.
     - Add `pub async fn list_opencode_models_in_dir(bin: &str, working_dir: Option<&std::path::Path>, timeout_secs: u64) -> Result<Vec<String>, String>` that passes `.current_dir(dir)` when `working_dir` is `Some(dir)` and shares the existing `list_opencode_models_with_timeout` implementation (have `list_opencode_models_with_timeout` delegate to `list_opencode_models_in_dir(bin, None, timeout_secs)`).
     - Update the `spawn_opencode` doc comment to explain that `OPENCODE_CONFIG_CONTENT` supplies the tool-less `conjure` agent config without writing project files or injecting credentials.
  2. In `crates/conjure-inference/src/lib.rs`:
     - Re-export `CONJURE_AGENT_CONFIG` and `list_opencode_models_in_dir` alongside existing `opencode` re-exports.
  3. In `docs/architecture.md`:
     - Update the OpenCode backend bullet and paragraph (lines 101–110) to document `--standalone` and inline `OPENCODE_CONFIG_CONTENT` embedding `.opencode/opencode.json`, removing the statement that OpenCode only works from inside this repository.
  4. In `README.md`:
     - Update line 53 to remove `(run from this repo)` so it states OpenCode works from any directory.
- **Done check:** `cargo test --workspace --offline && cargo clippy --workspace --all-targets --offline -- -D warnings && cargo fmt --all -- --check`

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1 | `crates/conjure-inference/tests/opencode_any_project.rs` |
| AC-2 | T1 | `crates/conjure-inference/tests/opencode_any_project.rs` |
| AC-3 | T1 | `crates/conjure-inference/tests/opencode_any_project.rs` |
| AC-4 | T1 | `crates/conjure-inference/tests/opencode_any_project.rs` |
| E-1 | T1 | `crates/conjure-inference/tests/opencode_any_project.rs` |
| E-2 | T1 | `crates/conjure-inference/tests/opencode_any_project.rs` |

## Risks
- Adding `pub working_dir: Option<PathBuf>` to `OpenCodeCli` changes its struct literal shape; verified all workspace callers use `OpenCodeCli::new`.
- Passing `--standalone` requires OpenCode v2 CLI (`v2.4.3` verified locally); older OpenCode v1 CLIs without `--standalone` would reject the flag.
- No new dependencies; `Cargo.lock` is untouched.

## Changelog
- r1: initial plan
