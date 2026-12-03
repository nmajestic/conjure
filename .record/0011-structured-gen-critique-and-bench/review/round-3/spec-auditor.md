# Review: spec-auditor (Round 3)

Status: **CLEAR**

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-inference/src/client.rs:55-68`, `135-177`; `crates/conjure-agent/src/gen.rs:69-75`, `174`; `ac1_chat_with_opts_serializes_fields_omits_none_and_sends_no_auth_header` (`crates/conjure-inference/tests/structured_chat.rs`), `ac1_and_ac3_structured_opts_and_critique_revision` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| AC-2 | Yes | `crates/conjure-inference/src/client.rs:144-160`; `ac2_chat_with_opts_retries_once_without_response_format_on_400_and_422_not_500` (`crates/conjure-inference/tests/structured_chat.rs`) |
| AC-3 | Yes | `crates/conjure-agent/src/gen.rs:206-237`; `crates/conjure-agent/src/prompt.rs:94-138`; `ac1_and_ac3_structured_opts_and_critique_revision` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| AC-4 | Yes | `crates/conjure-agent/src/gen.rs:206-248` (approved, invalid/failing kept, skipped on fallback); `ac4_critique_approved_invalid_kept_and_skipped_on_fallback` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| AC-5 | Yes | `crates/conjure-agent/src/bench.rs:81-226`; `crates/conjure-cli/src/main.rs:537-715`; `ac5_bench_json_and_table_reports_metrics` (`crates/conjure-cli/tests/bench_and_agent_flags.rs`) |
| AC-6 | Yes | `crates/conjure-cli/src/main.rs:322-518`; `ac6_cli_agent_flags_quality_critique_temperature_seed` (`crates/conjure-cli/tests/bench_and_agent_flags.rs`) |
| E-1 | Yes | `crates/conjure-cli/src/main.rs:241-278`, `292-308`, `604-644`; `e1_bench_invalid_args_exit_2_without_http` (`crates/conjure-cli/tests/bench_and_agent_flags.rs`) |
| E-2 | Yes | `crates/conjure-inference/src/client.rs:144-160`; `e2_double_400_makes_exactly_two_requests_and_returns_err` (`crates/conjure-inference/tests/structured_chat.rs`) |
| E-3 | Yes | `crates/conjure-agent/src/prompt.rs:123-130`; `e3_critique_multitile_tileset_renders_both_grids_and_accepts_revision_and_approval` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| E-4 | Yes | `crates/conjure-agent/src/gen.rs:223-228`; `e4_critique_with_check_quality_rejects_all_transparent_revision` (`crates/conjure-agent/tests/critique_and_bench.rs`) |
| E-5 | Yes | `crates/conjure-inference/src/lib.rs:25-34`; `e5_opencode_backend_chat_with_opts_ignores_http_options_and_succeeds` (`crates/conjure-inference/tests/structured_chat.rs`) |
| E-6 | Yes | `crates/conjure-agent/src/bench.rs:163`; `crates/conjure-cli/src/main.rs:668-671`; `e6_bench_backend_http_500_exits_2` (`crates/conjure-cli/tests/bench_and_agent_flags.rs`) |
