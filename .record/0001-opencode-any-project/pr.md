# feat(inference): make opencode backend work from any project directory

## Summary
The OpenCode model provider previously relied on OpenCode discovering `.opencode/opencode.json` by walking upward from the working directory, which failed whenever Conjure ran in a user's own project directory outside this repository. `conjure-inference` now embeds `.opencode/opencode.json` as `CONJURE_AGENT_CONFIG` and passes it inline to `opencode run` via `OPENCODE_CONFIG_CONTENT` alongside `--standalone`, without writing any files to the user's working directory or handling credentials. `OpenCodeCli` and `list_opencode_models_in_dir` also accept an optional working directory with working-directory context in spawn errors, and `docs/architecture.md` and `README.md` are updated to remove the repo-only caveat.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | Empty external working directory runs OpenCode with tool-less `conjure` config, returns generated text, and leaves 0 files created/modified | `ac1_chat_from_empty_external_dir_uses_toolless_conjure_config_without_modifying_dir` | pass |
| AC-2 | External working directory with an unrelated `.opencode/opencode.json` still runs with Conjure's tool-less `conjure` agent and leaves the user's file byte-for-byte unchanged | `ac2_chat_preserves_unrelated_user_opencode_config_and_enforces_conjure_agent` | pass |
| AC-3 | OpenCode model discovery from an external directory returns all CLI models and leaves 0 files created/modified | `ac3_list_opencode_models_in_external_dir_returns_models_without_modifying_dir` | pass |
| AC-4 | OpenCode subprocess receives only the non-secret `conjure` agent config and no injected API-key or credential variables | `ac4_chat_injects_only_non_secret_conjure_config_and_no_credentials` | pass |
| E-1 | Non-zero exit and timeout from an external directory return existing error messages and leave 0 stray files | `e1_chat_nonzero_exit_and_timeout_from_external_dir_leave_no_stray_files` | pass |
| E-2 | Read-only external working directory succeeds without attempting writes | `e2_chat_succeeds_from_read_only_working_dir` | pass |

## Checks
All automated checks passed on `9f7943d` (verify round 2): tests (`cargo test --workspace`), lint (`cargo clippy --workspace --all-targets -- -D warnings`), format (`cargo fmt --all -- --check`), build (`cargo build --workspace`), audit (`cargo-audit --no-fetch`: pre-existing baseline advisories only with no `Cargo.lock` changes), skills (`bash scripts/check-skills.sh`), and Specflow rule checks (`clean-tree`, `frozen-tests`, `deps`, `hygiene`, `secrets`). `type-check` is N/A in plan (covered by clippy and build).

## Review
2 rounds across applicable personas (Round 1 Full: all 8 personas + adversarial verifier; Round 2 Fix: `reliability`, `consumer`, `test-skeptic`, `bug-hunter` — all CLEAR). Fixed before PR: 0 blocking, 3 should-fix (`R1-F1`: include `working_dir` in `spawn_opencode` errors; `R1-F2`: assert `--standalone` argv ordering; `R1-F3`: assert `OPENCODE_CONFIG_CONTENT` on default-cwd `OpenCodeCli::new`), 0 nits. No `ATTENTION` items.

## Follow-ups
- Milestone 5, Part 2 (`0002-project-picker-and-model-setup`): project folder picker, editable HTTP base URL, clear model setup state, and offline placeholder mode in `conjure-app`.
- Milestone 5, Part 3 (`0003-style-card-creation`): starter style card presets, in-app style card creator/import, and `save_card` CLI/MCP parity.

## Record
`.record/0001-opencode-any-project/`
