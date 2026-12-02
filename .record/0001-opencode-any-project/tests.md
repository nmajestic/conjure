# Tests: OpenCode backend works from any project directory

- **Run:** 0001-opencode-any-project
- **Frozen test commit:** 43d99fc
- **Frozen test files:** crates/conjure-inference/tests/opencode_any_project.rs
- **Budget:** 6 / 6
- **Baseline:** existing suite PASS (35 existing tests in `conjure-inference`)

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `ac1_chat_from_empty_external_dir_uses_toolless_conjure_config_without_modifying_dir` | `crates/conjure-inference/tests/opencode_any_project.rs` | Fails to inject tool-less conjure config, ignores working_dir, or writes files into empty external dir | Assertion: `CONJURE_AGENT_CONFIG` empty |
| AC-2 | `ac2_chat_preserves_unrelated_user_opencode_config_and_enforces_conjure_agent` | `crates/conjure-inference/tests/opencode_any_project.rs` | Overwrites/modifies user `.opencode/opencode.json` or omits conjure agent config override | Assertion: subprocess PWD did not match external working directory |
| AC-3 | `ac3_list_opencode_models_in_external_dir_returns_models_without_modifying_dir` | `crates/conjure-inference/tests/opencode_any_project.rs` | Model discovery ignores working_dir, drops models, or leaves files in external dir | Stub: `not yet implemented` |
| AC-4 | `ac4_chat_injects_only_non_secret_conjure_config_and_no_credentials` | `crates/conjure-inference/tests/opencode_any_project.rs` | Injects credential/secret env vars or secret keys in config JSON, or omits non-secret conjure config | Assertion: `CONJURE_AGENT_CONFIG` empty |
| E-1 | `e1_chat_nonzero_exit_and_timeout_from_external_dir_leave_no_stray_files` | `crates/conjure-inference/tests/opencode_any_project.rs` | Drops exit/timeout error details, ignores working_dir, or leaks files/temp config on failure or timeout | Assertion: subprocess PWD did not match external working directory |
| E-2 | `e2_chat_succeeds_from_read_only_working_dir` | `crates/conjure-inference/tests/opencode_any_project.rs` | Fails with `EACCES` by attempting to write config or temp files into read-only working_dir | Assertion: subprocess PWD did not match external working directory |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-inference/src/opencode.rs` | `CONJURE_AGENT_CONFIG`, `OpenCodeCli.working_dir`, `OpenCodeCli::with_working_dir`, `list_opencode_models_in_dir` |
| `crates/conjure-inference/src/lib.rs` | Re-export of `CONJURE_AGENT_CONFIG` and `list_opencode_models_in_dir` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-02 | `assert_toolless_conjure_config` (`crates/conjure-inference/tests/opencode_any_project.rs`) | Validate `agents.conjure.permissions` as an array of `{action, resource, effect}` deny rules instead of a map | OpenCode v2 and `.opencode/opencode.json` use an array of permission rule objects; approved by user | `efcf29a` |
