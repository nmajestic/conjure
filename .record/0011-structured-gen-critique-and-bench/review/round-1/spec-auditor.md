CLEAR

| AC | Met? | Evidence (file:line, test) |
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
