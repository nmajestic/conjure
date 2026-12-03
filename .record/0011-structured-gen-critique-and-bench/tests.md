# Tests: Local HTTP structured outputs, grid self-critique, and `conjure bench`

- **Run:** 0011-structured-gen-critique-and-bench
- **Frozen test commit:** 381413f
- **Frozen test files:** `crates/conjure-inference/tests/structured_chat.rs`, `crates/conjure-agent/tests/critique_and_bench.rs`, `crates/conjure-cli/tests/bench_and_agent_flags.rs`
- **Budget:** 12 / 12 (6 ACs + 6 test edge cases)
- **Baseline:** existing suite PASS (231 tests)

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `ac1_chat_with_opts_serializes_fields_omits_none_and_sends_no_auth_header` | `crates/conjure-inference/tests/structured_chat.rs` | Missing/malformed `response_format`/`temperature`/`seed`, serializing `null` for `None`, or leaking `Authorization` | stub `todo!()` in `client.rs` |
| AC-2 | `ac2_chat_with_opts_retries_once_without_response_format_on_400_and_422_not_500` | `crates/conjure-inference/tests/structured_chat.rs` | Failing to retry without `response_format` on 400/422, dropping `temperature`/`seed`, or retrying on 500 | stub `todo!()` in `client.rs` |
| E-2 | `e2_double_400_makes_exactly_two_requests_and_returns_err` | `crates/conjure-inference/tests/structured_chat.rs` | Infinite retry loop when server rejects both initial and fallback requests with 400 | stub `todo!()` in `client.rs` |
| E-5 | `e5_opencode_backend_chat_with_opts_ignores_http_options_and_succeeds` | `crates/conjure-inference/tests/structured_chat.rs` | OpenCode backend erroring or passing unsupported HTTP options when called via `chat_with_opts` | stub `todo!()` in `lib.rs` |
| AC-1, AC-3 | `ac1_and_ac3_structured_opts_and_critique_revision` | `crates/conjure-agent/tests/critique_and_bench.rs` | Agent failing to forward `ChatOpts`, omitting ASCII grid/palette legend in critique prompt, or ignoring valid revision | 0 critique requests sent |
| AC-4 | `ac4_critique_approved_invalid_kept_and_skipped_on_fallback` | `crates/conjure-agent/tests/critique_and_bench.rs` | Critique regressing on invalid/failing reply, failing on `{"approved": true}`, or running after fallback | 0 critique requests sent |
| E-3 | `e3_critique_multitile_tileset_renders_both_grids_and_accepts_revision_and_approval` | `crates/conjure-agent/tests/critique_and_bench.rs` | Tileset critique omitting tile indices/grids or rejecting revised tileset specs | 0 critique requests sent |
| E-4 | `e4_critique_with_check_quality_rejects_all_transparent_revision` | `crates/conjure-agent/tests/critique_and_bench.rs` | Critique adopting a structurally valid revision that fails `verify_quality` when `check_quality: true` | 0 critique requests sent |
| AC-5 | `ac5_bench_json_and_table_reports_metrics` | `crates/conjure-cli/tests/bench_and_agent_flags.rs` | Missing `bench` subcommand, wrong case set, or inaccurate pass/repair/latency aggregation in JSON/table output | unknown command `bench` |
| AC-6 | `ac6_cli_agent_flags_quality_critique_temperature_seed` | `crates/conjure-cli/tests/bench_and_agent_flags.rs` | `conjure agent` rejecting boolean flags or failing to forward `--check-quality`/`--critique`/`--temperature`/`--seed` | unknown flag `--check-quality` |
| E-1 | `e1_bench_invalid_args_exit_2_without_http` | `crates/conjure-cli/tests/bench_and_agent_flags.rs` | Accepting `--runs 0`, missing `--model`, or non-finite `--temperature` or making HTTP calls before validation | unknown command `bench` |
| E-6 | `e6_bench_backend_http_500_exits_2` | `crates/conjure-cli/tests/bench_and_agent_flags.rs` | Swallowing backend HTTP 500 errors or exiting 0 instead of 2 | unknown command `bench` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-inference/src/client.rs` | `ResponseFormat`, `ChatOpts`, `Client::chat_with_opts` |
| `crates/conjure-inference/src/lib.rs` | `Backend::chat_with_opts`, re-exports `ChatOpts`, `ResponseFormat` |
| `crates/conjure-agent/src/gen.rs` | `GenOpts` fields (`critique`, `temperature`, `seed`, `json_mode`), `GenEvent` critique variants |
| `crates/conjure-agent/src/prompt.rs` | `critique_user_prompt` |
| `crates/conjure-agent/src/bench.rs` | `BenchCase`, `BenchOpts`, `BenchCaseReport`, `BenchReport`, `default_bench_cases`, `run_bench` |
| `crates/conjure-agent/src/lib.rs` | `bench` re-exports |
| `crates/conjure-app/src/gen.rs`, `crates/conjure-mcp/src/server.rs`, `crates/conjure-agent/tests/{card_generation,exemplars_and_refinement}.rs` | `GenOpts` struct literals (`..GenOpts::default()`) and `GenEvent` arms in `event_line` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-03 | `crates/conjure-cli/tests/bench_and_agent_flags.rs` (`ac5`, `ac6`) | Replace invalid `'.'` transparent char with `'0'`, prepend transparent index 0 to `write_8x8_request_json` palette, and use valid opaque indices `'1'`..`'4'` | Raw-row `sprite` specs only accept `'0'`–`'9'`/`'a'`–`'v'` (`'0'` = transparent); `'.'` is only valid in `patch` ops | `9581a64` |
| 2026-12-03 | `crates/conjure-agent/tests/critique_and_bench.rs` (`ac1_and_ac3`, `ac4`, `e3`, `e4`) | Inspect only final `messages[]` entry (`role == "user"`) in `extract_prompt_text` and match turn 2 via `messages.len() >= 4` (`is_critique_turn`) | Review R1 F3: prevent false pass from system/assistant turns containing palette hexes or row strings | `06fe4bc` |
| 2026-12-03 | `crates/conjure-cli/tests/bench_and_agent_flags.rs` (`ac5`) | Add all-transparent 16x16 sprite on `idx == 8` (`cozy-sprite` run 2) and assert per-case `first_try_passes`, `avg_repairs`, and `quality_passes` | Review R1 F6: verify per-case attribution and `quality_passes < non_fallback_passes` | `c3c5418` |
| 2026-12-03 | `crates/conjure-inference/tests/structured_chat.rs` (`e2`, `e5`) | Add HTTP 400 subcase when `response_format` is `None` (1 request, no retry) and reject HTTP-only flags in `opencode-stub.sh` | Review R1 F4, F5: verify `response_format.is_some()` guard and OpenCode CLI arg isolation | `07966e5` |
