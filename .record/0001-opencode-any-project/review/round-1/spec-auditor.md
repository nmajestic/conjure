# Spec Auditor — Round 1

CLEAR

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-inference/src/opencode.rs:10`, `crates/conjure-inference/src/opencode.rs:41-56`, `crates/conjure-inference/src/opencode.rs:77-100`, `.opencode/opencode.json:1-16`; `ac1_chat_from_empty_external_dir_uses_toolless_conjure_config_without_modifying_dir` (`crates/conjure-inference/tests/opencode_any_project.rs:271`) |
| AC-2 | Yes | `crates/conjure-inference/src/opencode.rs:41-56` (inline `OPENCODE_CONFIG_CONTENT` + `--standalone`, no writes to working dir); `ac2_chat_preserves_unrelated_user_opencode_config_and_enforces_conjure_agent` (`crates/conjure-inference/tests/opencode_any_project.rs:298`) |
| AC-3 | Yes | `crates/conjure-inference/src/opencode.rs:108-152`, `crates/conjure-inference/src/lib.rs:7-10`; `ac3_list_opencode_models_in_external_dir_returns_models_without_modifying_dir` (`crates/conjure-inference/tests/opencode_any_project.rs:341`) |
| AC-4 | Yes | `crates/conjure-inference/src/opencode.rs:10`, `crates/conjure-inference/src/opencode.rs:41-56`, `crates/conjure-inference/src/opencode.rs:154-195`, `.opencode/opencode.json:1-16`; `ac4_chat_injects_only_non_secret_conjure_config_and_no_credentials` (`crates/conjure-inference/tests/opencode_any_project.rs:371`) |
| E-1 | Yes | `crates/conjure-inference/src/opencode.rs:59-75`, `crates/conjure-inference/src/opencode.rs:177` (existing timeout/exit errors, `kill_on_drop(true)`, no temporary files created); `e1_chat_nonzero_exit_and_timeout_from_external_dir_leave_no_stray_files` (`crates/conjure-inference/tests/opencode_any_project.rs:441`) |
| E-2 | Yes | `crates/conjure-inference/src/opencode.rs:41-56` (inline config via env var, zero writes to working dir); `e2_chat_succeeds_from_read_only_working_dir` (`crates/conjure-inference/tests/opencode_any_project.rs:537`) |

## Scope, Docs & Interfaces Check
- **Interfaces:** `CONJURE_AGENT_CONFIG`, `OpenCodeCli` (`working_dir`, `with_working_dir`, `new`, `chat`), `list_opencode_models`, `list_opencode_models_with_timeout`, `list_opencode_models_in_dir` (`crates/conjure-inference/src/opencode.rs:10-152`) and re-exports (`crates/conjure-inference/src/lib.rs:7-10`) match `plan.md` (`Interfaces`) verbatim.
- **Docs (Scope #5):** `README.md:53` and `docs/architecture.md:101-111` updated to reflect that OpenCode works from any directory via inline `OPENCODE_CONFIG_CONTENT` and `--standalone`; no remaining stale repo-only statements found in `docs/`.
- **Non-goals / Untraced scope:** None detected.
