# Review: OpenCode backend works from any project directory

- **Run:** 0001-opencode-any-project
- **Verdict:** approved

## Round 1 — Full — a877240..8a433f3

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| attacker | CLEAR |
| performance | CLEAR |
| reliability | FINDINGS 1 |
| maintainer | CLEAR |
| test-skeptic | FINDINGS 2 |
| consumer | FINDINGS 1 |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | Yes | `crates/conjure-inference/src/opencode.rs:10`, `crates/conjure-inference/src/opencode.rs:41-56`, `crates/conjure-inference/src/opencode.rs:77-100`, `.opencode/opencode.json:1-16`; `ac1_chat_from_empty_external_dir_uses_toolless_conjure_config_without_modifying_dir` (`crates/conjure-inference/tests/opencode_any_project.rs:271`) |
| AC-2 | Yes | `crates/conjure-inference/src/opencode.rs:41-56` (inline `OPENCODE_CONFIG_CONTENT` + `--standalone`, no writes to working dir); `ac2_chat_preserves_unrelated_user_opencode_config_and_enforces_conjure_agent` (`crates/conjure-inference/tests/opencode_any_project.rs:298`) |
| AC-3 | Yes | `crates/conjure-inference/src/opencode.rs:108-152`, `crates/conjure-inference/src/lib.rs:7-10`; `ac3_list_opencode_models_in_external_dir_returns_models_without_modifying_dir` (`crates/conjure-inference/tests/opencode_any_project.rs:341`) |
| AC-4 | Yes | `crates/conjure-inference/src/opencode.rs:10`, `crates/conjure-inference/src/opencode.rs:41-56`, `crates/conjure-inference/src/opencode.rs:154-195`, `.opencode/opencode.json:1-16`; `ac4_chat_injects_only_non_secret_conjure_config_and_no_credentials` (`crates/conjure-inference/tests/opencode_any_project.rs:371`) |
| E-1 | Yes | `crates/conjure-inference/src/opencode.rs:59-75`, `crates/conjure-inference/src/opencode.rs:177` (existing timeout/exit errors, `kill_on_drop(true)`, no temporary files created); `e1_chat_nonzero_exit_and_timeout_from_external_dir_leave_no_stray_files` (`crates/conjure-inference/tests/opencode_any_project.rs:441`) |
| E-2 | Yes | `crates/conjure-inference/src/opencode.rs:41-56` (inline config via env var, zero writes to working dir); `e2_chat_succeeds_from_read_only_working_dir` (`crates/conjure-inference/tests/opencode_any_project.rs:537`) |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| F1 | should-fix | `crates/conjure-inference/src/opencode.rs:41-57,119-130,154-195` | `OpenCodeCli::chat` and `list_opencode_models_in_dir` apply `cmd.current_dir(dir)` inside the closure passed to `spawn_opencode`, but `spawn_opencode` formats every `Command::spawn` failure as `cannot run opencode at {bin}: {err}` without mentioning `working_dir`. | A caller passes a missing, non-directory, or untraversable `working_dir` (e.g. `OpenCodeCli::new("/usr/bin/opencode", "m").with_working_dir("/nonexistent/project").chat(&msgs)` or `list_opencode_models_in_dir("/usr/bin/opencode", Some(Path::new("/nonexistent/project")), 30)`). Unix `chdir` fails with `ENOENT`/`ENOTDIR`/`EACCES`, returning `cannot run opencode at /usr/bin/opencode: No such file or directory (os error 2)` and misattributing the failure to the `opencode` binary. | Pass `working_dir: Option<&Path>` into `spawn_opencode`, call `cmd.current_dir(dir)` there, and include `dir.display()` in the error when `working_dir` is `Some(dir)` (e.g. `cannot run opencode at {bin} in {}: {err}`), keeping `cannot run opencode at {bin}: {err}` when `working_dir` is `None`. | `reliability-1`, `consumer-1` |
| F2 | should-fix | `crates/conjure-inference/src/opencode.rs:394-412,968-1002`; `crates/conjure-inference/tests/opencode_any_project.rs:140-155` | No test asserts that `--standalone` is passed to `opencode run` before the prompt argument (`chat_passes_expected_argv` checks `--format json --archived --model`, `test-model`, and `--agent conjure`; `assert_argv_has_conjure_agent` checks only `--agent conjure`). | `.arg("--standalone")` is accidentally deleted from `OpenCodeCli::chat` or placed after `.arg(&prompt)`. Every test in the workspace still passes, yet OpenCode v2 delegates to an already-running background daemon and ignores `OPENCODE_CONFIG_CONTENT`, breaking AC-1 and AC-2 in real usage (the failure mode `plan.md` Decision 2 requires `--standalone` to prevent). | Assert in `crates/conjure-inference/src/opencode.rs` unit tests (`chat_passes_expected_argv` and/or `chat_passes_nasty_model_and_prompt_as_single_argv_elements`) that `--standalone` appears after `--agent conjure` and before the trailing prompt argument. | `test-skeptic-1` |
| F3 | should-fix | `crates/conjure-inference/src/opencode.rs:905-964`; `crates/conjure-inference/tests/opencode_any_project.rs:279-562` | Every `OpenCodeCli` test in `opencode_any_project.rs` sets `.with_working_dir(...)` (`working_dir: Some(...)`), while no `working_dir: None` unit test in `opencode.rs` verifies `OPENCODE_CONFIG_CONTENT` delivery—even though all production callers (`conjure-cli`, `conjure-mcp`, `conjure-app`) use `OpenCodeCli::new` with `working_dir: None`. | A refactor moves `.env("OPENCODE_CONFIG_CONTENT", CONJURE_AGENT_CONFIG)` inside `if let Some(dir) = &self.working_dir { ... }`. All 6 integration tests in `opencode_any_project.rs` and all 35 unit tests in `opencode.rs` still pass, while every real CLI/MCP/desktop run from an external directory fails AC-1 and AC-2. | In `crates/conjure-inference/src/opencode.rs` (`chat_inherits_cwd_and_env_without_injecting_secrets`, which uses `OpenCodeCli::new` with `working_dir: None`), capture `OPENCODE_CONFIG_CONTENT` from the child process and assert it equals `CONJURE_AGENT_CONFIG`. | `test-skeptic-2` |

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

**Result:** FINDINGS 3

## Round 2 — Fix — 8a433f3..bff919f

| Persona | Result |
|---|---|
| spec-auditor | SKIPPED (Fix round: no prior findings, no AC/interface change) |
| bug-hunter | CLEAR |
| attacker | SKIPPED (Fix round: no prior findings) |
| performance | SKIPPED (Fix round: no prior findings) |
| reliability | CLEAR |
| maintainer | SKIPPED (Fix round: no prior findings) |
| test-skeptic | CLEAR |
| consumer | CLEAR |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

### Previous findings (Fix rounds)
| ID | Fixed? |
|---|---|
| F1 | Yes (`6b8ad90`) |
| F2 | Yes (`6b8ad90`) |
| F3 | Yes (`6b8ad90`) |

**Result:** CLEAR
