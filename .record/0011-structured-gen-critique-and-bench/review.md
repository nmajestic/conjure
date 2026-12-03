# Review: Local HTTP structured outputs, grid self-critique, and `conjure bench`

- **Run:** 0011-structured-gen-critique-and-bench
- **Verdict:** approved

## Round 1 — Full — `ff0f2c1..2eb0426`

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| attacker | CLEAR |
| performance | CLEAR |
| reliability | FINDINGS 1 |
| maintainer | FINDINGS 1 |
| test-skeptic | FINDINGS 4 |
| consumer | CLEAR |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | Yes | `crates/conjure-inference/src/client.rs:47-98,121-190`, `crates/conjure-agent/src/gen.rs:66-72,166,174`, `crates/conjure-agent/src/card.rs:24,32`; `crates/conjure-inference/tests/structured_chat.rs::ac1_chat_with_opts_serializes_fields_omits_none_and_sends_no_auth_header`, `crates/conjure-agent/tests/critique_and_bench.rs::ac1_and_ac3_structured_opts_and_critique_revision` |
| AC-2 | Yes | `crates/conjure-inference/src/client.rs:146-162`; `crates/conjure-inference/tests/structured_chat.rs::ac2_chat_with_opts_retries_once_without_response_format_on_400_and_422_not_500` |
| AC-3 | Yes | `crates/conjure-agent/src/prompt.rs:93-134`, `crates/conjure-agent/src/gen.rs:206-236`; `crates/conjure-agent/tests/critique_and_bench.rs::ac1_and_ac3_structured_opts_and_critique_revision` |
| AC-4 | Yes | `crates/conjure-agent/src/gen.rs:206-236`; `crates/conjure-agent/tests/critique_and_bench.rs::ac4_critique_approved_invalid_kept_and_skipped_on_fallback` |
| AC-5 | Yes | `crates/conjure-agent/src/bench.rs:47-192`, `crates/conjure-cli/src/main.rs:524-707`; `crates/conjure-cli/tests/bench_and_agent_flags.rs::ac5_bench_json_and_table_reports_metrics` |
| AC-6 | Yes | `crates/conjure-cli/src/main.rs:250-523`; `crates/conjure-cli/tests/bench_and_agent_flags.rs::ac6_cli_agent_flags_quality_critique_temperature_seed` |
| E-1 | Yes | `crates/conjure-cli/src/main.rs:250-265,572-644`; `crates/conjure-cli/tests/bench_and_agent_flags.rs::e1_bench_invalid_args_exit_2_without_http` |
| E-2 | Yes | `crates/conjure-inference/src/client.rs:146-162`; `crates/conjure-inference/tests/structured_chat.rs::e2_double_400_makes_exactly_two_requests_and_returns_err` |
| E-3 | Yes | `crates/conjure-agent/src/prompt.rs:119-126`, `crates/conjure-agent/src/gen.rs:212-235`; `crates/conjure-agent/tests/critique_and_bench.rs::e3_critique_multitile_tileset_renders_both_grids_and_accepts_revision_and_approval` |
| E-4 | Yes | `crates/conjure-agent/src/gen.rs:221-228`; `crates/conjure-agent/tests/critique_and_bench.rs::e4_critique_with_check_quality_rejects_all_transparent_revision` |
| E-5 | Yes | `crates/conjure-inference/src/lib.rs:25-33`; `crates/conjure-inference/tests/structured_chat.rs::e5_opencode_backend_chat_with_opts_ignores_http_options_and_succeeds` |
| E-6 | Yes | `crates/conjure-agent/src/bench.rs:129`, `crates/conjure-cli/src/main.rs:663-666`; `crates/conjure-cli/tests/bench_and_agent_flags.rs::e6_bench_backend_http_500_exits_2` |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| F1 | should-fix | `crates/conjure-agent/src/prompt.rs:113,121`, `crates/conjure-agent/src/gen.rs:210` | `critique_user_prompt` calls `conjure_core::asset_to_rows(asset).unwrap_or_default()`, silently swallowing `Err` in library code (violating `docs/rules.md` §7) and sending a blank grid to the critique turn. | `critique: true` runs on a custom `StyleCard` with > 32 palette colors and a valid `sprite_draw`/`tileset_draw` spec referencing palette index `>= 32`: `verify_request` passes (checks `< palette.len()`), `asset_to_rows` returns `Err`, and `.unwrap_or_default()` sends an empty `Sprite:\n\n` / `Tile N:\n\n` grid. | Change `pub(crate) fn critique_user_prompt` to return `Result<String, String>` using `conjure_core::asset_to_rows(asset)?`, and handle the `Result` in `generate_with_context` (propagate with `?`, or emit `GenEvent::CritiqueKept` and skip the critique call without sending a blank grid). | reliability-1 |
| F2 | nit | `crates/conjure-cli/src/main.rs:400-432,621-653` | `run_bench_cmd` duplicates the exact 33-line `resolved_provider` + `AgentSpec` construction block from `run_agent`, differing only in `BENCH_USAGE` vs `AGENT_USAGE`. | Provider resolution or `--provider`/`--base-url`/`--model` validation changes in one command and diverges in the other. | Extract a shared helper (e.g. `AgentSpec::resolve(provider, base_url, model, usage) -> Result<AgentSpec<'a>, ExitCode>`) and call it from both `run_agent` and `run_bench_cmd`. | maintainer-1 |
| F3 | should-fix | `[frozen-test]` `crates/conjure-agent/tests/critique_and_bench.rs:65-74,230-237,579-594` | `extract_prompt_text` joins `content` across all entries in `messages[]` (system + user + assistant + critique user). Because `messages[0]` already contains the palette hexes and `messages[2]` contains the initial `CompactSpec` JSON rows, AC-3 and E-3 grid/palette assertions pass even if `critique_user_prompt` omits the rendered grids and palette legend. | `critique_user_prompt` omits the rendered ASCII grid (e.g. via silent `asset_to_rows` error) or omits the palette legend; AC-3 and E-3 still pass without catching the regression. | (Requires user approval to edit frozen test.) Change `extract_prompt_text` to inspect only the final `messages[]` entry, assert `role == "user"`, and return its `content`; match turn 2 in `httpmock` via `messages.len() >= 4` rather than scanning the full body for a row string also present in the assistant turn. | test-skeptic-1 |
| F4 | should-fix | `[frozen-test]` `crates/conjure-inference/tests/structured_chat.rs:399-405` | `opencode-stub.sh` in E-5 only checks `[ "$1" = "run" ]` and ignores `$2..$N`, so forwarded HTTP-only flags would not fail the test. | A regression forwards `--temperature`, `--seed`, or `--response-format` / `json_object` onto the `opencode run` CLI args; E-5 still passes while real `opencode` fails on unknown flags. | (Requires user approval to edit frozen test.) Update `opencode-stub.sh` to iterate over `"$@"` and exit non-zero if any argument matches `*temperature*`, `*seed*`, `*response*format*`, or `*json_object*`. | test-skeptic-2 |
| F5 | nit | `[frozen-test]` `crates/conjure-inference/tests/structured_chat.rs:227-368` | Neither AC-2 nor E-2 tests HTTP `400` when `response_format` is `None`. | The `opts.response_format.is_some()` guard is removed or broken, causing redundant duplicate HTTP requests on `400`/`422` when `response_format` was never sent. | (Requires user approval to edit frozen test.) Add a subcase in `e2_double_400_makes_exactly_two_requests_and_returns_err` calling `chat_with_opts` with `ChatOpts::default()` against a `400` server and asserting `Err` after exactly `1` request. | test-skeptic-3 |
| F6 | nit | `[frozen-test]` `crates/conjure-cli/tests/bench_and_agent_flags.rs:373-380` | The AC-5 per-case loop omits assertions on `first_try_passes`, `avg_repairs`, and `quality_passes`, and all 8 runs pass quality so `quality_passes == non_fallback_passes`. | Per-case `first_try_passes`/`avg_repairs` is misattributed while totals still match, or `run_bench` skips `verify_quality` and mirrors `non_fallback_passes`. | (Requires user approval to edit frozen test.) Assert per-case `first_try_passes` (`1` for `dungeon-sprite`, `2` for others), `avg_repairs` (`0.5` / `0.0`), and `quality_passes`; optionally return a structurally valid all-transparent 16×16 sprite on one run so `quality_passes < non_fallback_passes`. | test-skeptic-4 |

### Dropped
| Persona finding | Why disproved |
|---|---|
| None | — |

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|
| None | — | — | — |

**Result:** FINDINGS 6

## Round 2 — Fix — `2eb0426..969dcf8`

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| reliability | CLEAR |
| maintainer | CLEAR |
| test-skeptic | CLEAR |

### Previous findings
| ID | Status | Evidence |
|---|---|---|
| F1 | fixed | `06fe4bc` (`crates/conjure-agent/src/prompt.rs`, `crates/conjure-agent/src/gen.rs`) |
| F2 | fixed | `c3c5418` (`crates/conjure-cli/src/main.rs`) |
| F3 | fixed | `06fe4bc` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| F4 | fixed | `07966e5` (`crates/conjure-inference/tests/structured_chat.rs`) |
| F5 | fixed | `07966e5` (`crates/conjure-inference/tests/structured_chat.rs`) |
| F6 | fixed | `c3c5418` (`crates/conjure-cli/tests/bench_and_agent_flags.rs`) |

**Result:** CLEAR (proceeding to Final Full round)

## Round 3 — Final — `ff0f2c1..b64f5a6`

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| attacker | CLEAR |
| performance | CLEAR |
| reliability | CLEAR |
| maintainer | CLEAR |
| test-skeptic | CLEAR |
| consumer | CLEAR |

### AC check (Final)
| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-inference/src/client.rs:55-68`, `135-177`; `crates/conjure-agent/src/gen.rs:69-75`, `174`; `ac1_chat_with_opts_serializes_fields_omits_none_and_sends_no_auth_header` (`crates/conjure-inference/tests/structured_chat.rs`), `ac1_and_ac3_structured_opts_and_critique_revision` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| AC-2 | Yes | `crates/conjure-inference/src/client.rs:144-160`; `ac2_chat_with_opts_retries_once_without_response_format_on_400_and_422_not_500` (`crates/conjure-inference/tests/structured_chat.rs`) |
| AC-3 | Yes | `crates/conjure-agent/src/gen.rs:206-237`; `crates/conjure-agent/src/prompt.rs:94-138`; `ac1_and_ac3_structured_opts_and_critique_revision` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| AC-4 | Yes | `crates/conjure-agent/src/gen.rs:206-248`; `ac4_critique_approved_invalid_kept_and_skipped_on_fallback` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| AC-5 | Yes | `crates/conjure-agent/src/bench.rs:81-226`; `crates/conjure-cli/src/main.rs:537-715`; `ac5_bench_json_and_table_reports_metrics` (`crates/conjure-cli/tests/bench_and_agent_flags.rs`) |
| AC-6 | Yes | `crates/conjure-cli/src/main.rs:322-518`; `ac6_cli_agent_flags_quality_critique_temperature_seed` (`crates/conjure-cli/tests/bench_and_agent_flags.rs`) |
| E-1 | Yes | `crates/conjure-cli/src/main.rs:241-278`, `292-308`, `604-644`; `e1_bench_invalid_args_exit_2_without_http` (`crates/conjure-cli/tests/bench_and_agent_flags.rs`) |
| E-2 | Yes | `crates/conjure-inference/src/client.rs:144-160`; `e2_double_400_makes_exactly_two_requests_and_returns_err` (`crates/conjure-inference/tests/structured_chat.rs`) |
| E-3 | Yes | `crates/conjure-agent/src/prompt.rs:123-130`; `e3_critique_multitile_tileset_renders_both_grids_and_accepts_revision_and_approval` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| E-4 | Yes | `crates/conjure-agent/src/gen.rs:223-228`; `e4_critique_with_check_quality_rejects_all_transparent_revision` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| E-5 | Yes | `crates/conjure-inference/src/lib.rs:25-34`; `e5_opencode_backend_chat_with_opts_ignores_http_options_and_succeeds` (`crates/conjure-inference/tests/structured_chat.rs`) |
| E-6 | Yes | `crates/conjure-agent/src/bench.rs:163`; `crates/conjure-cli/src/main.rs:668-671`; `e6_bench_backend_http_500_exits_2` (`crates/conjure-cli/tests/bench_and_agent_flags.rs`) |

**Result:** CLEAR (approved)
