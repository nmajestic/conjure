# Test Skeptic Review — Round 1

## test-skeptic-1: `extract_prompt_text` concatenates all messages, masking missing grid/palette in critique prompt
- **Where:** `crates/conjure-agent/tests/critique_and_bench.rs:65-74`, `crates/conjure-agent/tests/critique_and_bench.rs:230-237`, `crates/conjure-agent/tests/critique_and_bench.rs:579-594`
- **Problem:** `extract_prompt_text` joins `content` across every entry in `messages[]` (system + initial user + assistant + critique user). On the critique turn, `messages[0]` (system prompt) already contains the palette color names and hex codes, and `messages[2]` (assistant reply) already contains the raw `CompactSpec` JSON with every row of `INITIAL_SPRITE_ROWS` / `tile0_initial` / `tile1_initial`. Consequently, in `ac1_and_ac3_structured_opts_and_critique_revision`, every row check and `assert_palette_legend_present` pass even if `critique_user_prompt` returns `""`. In `e3_critique_multitile_tileset_renders_both_grids_and_accepts_revision_and_approval`, both tile-grid checks and `assert_palette_legend_present` similarly pass even if `critique_user_prompt` omits both rendered grids and the palette legend.
- **Fails when:** `critique_user_prompt` omits the rendered ASCII grid (e.g., `asset_to_rows` fails silently via `.unwrap_or_default()`) or omits the palette legend; AC-3 and E-3 still pass without detecting the regression.
- **Fix:** (Requires user approval to edit frozen test `crates/conjure-agent/tests/critique_and_bench.rs`.) Change `extract_prompt_text` to inspect only the final message in `messages[]`, assert its `role` is `"user"`, and return only its `content` string. Also distinguish turn 1 vs. critique turn in the `httpmock` matchers by checking `messages.len() >= 4` (or the last `user` message) rather than scanning the entire raw body for a row string that also appears in the assistant turn.
- **Severity:** High
- **Confidence:** High

## test-skeptic-2: OpenCode stub in E-5 ignores CLI arguments, missing leaked HTTP options
- **Where:** `crates/conjure-inference/tests/structured_chat.rs:399-405`
- **Problem:** In `e5_opencode_backend_chat_with_opts_ignores_http_options_and_succeeds`, `opencode-stub.sh` only checks `[ "$1" = "run" ]` and ignores `$2..$N`. If `Backend::OpenCode::chat_with_opts` forwarded `--temperature`, `--seed`, or `--response-format` / `json_object` to the `opencode` subprocess, the stub would still print `opencode-structured-ok` and exit `0`.
- **Fails when:** A regression forwards HTTP-only `ChatOpts` fields onto the `opencode run` command line; the test passes while real `opencode` invocations fail on unknown flags.
- **Fix:** (Requires user approval to edit frozen test `crates/conjure-inference/tests/structured_chat.rs`.) Update `opencode-stub.sh` to iterate over `"$@"` and exit non-zero (writing an error to stderr) if any argument matches `*temperature*`, `*seed*`, `*response*format*`, or `*json_object*`.
- **Severity:** Medium
- **Confidence:** High

## test-skeptic-3: AC-2 / E-2 never test HTTP 400 when `response_format` is `None`
- **Where:** `crates/conjure-inference/tests/structured_chat.rs:227-368`
- **Problem:** Both `ac2_chat_with_opts_retries_once_without_response_format_on_400_and_422_not_500` and `e2_double_400_makes_exactly_two_requests_and_returns_err` only send `response_format: Some(ResponseFormat::JsonObject)` when testing HTTP `400`/`422`. Neither tests `response_format: None` receiving HTTP `400`.
- **Fails when:** The `opts.response_format.is_some()` guard is removed or broken, causing `Client::chat_with_opts` (and `Client::chat`) to issue a redundant duplicate HTTP request on every `400`/`422` error even when `response_format` was never sent.
- **Fix:** (Requires user approval to edit frozen test `crates/conjure-inference/tests/structured_chat.rs`.) Add a subcase in `e2_double_400_makes_exactly_two_requests_and_returns_err` calling `chat_with_opts` with `ChatOpts::default()` (`response_format: None`) against a `400` server and asserting `Err` after exactly `1` captured request.
- **Severity:** Low
- **Confidence:** High

## test-skeptic-4: AC-5 omits per-case repair/first-try assertions and never distinguishes `quality_passes` from `non_fallback_passes`
- **Where:** `crates/conjure-cli/tests/bench_and_agent_flags.rs:373-380`
- **Problem:** In `ac5_bench_json_and_table_reports_metrics`, the per-case loop asserts `total_runs == 2`, `non_fallback_passes == 2`, and `fallback_count == 0`, but never checks per-case `first_try_passes`, `quality_passes`, or `avg_repairs` (e.g., `dungeon-sprite` having `first_try_passes == 1` and `avg_repairs == 0.5`, and the other 3 cases having `first_try_passes == 2` and `avg_repairs == 0.0`). In addition, because all 8 runs pass `verify_quality` with `0` fallbacks, a bug that sets `quality_passes = non_fallback_passes` without calling `verify_quality` passes undetected.
- **Fails when:** Per-case `first_try_passes` or `avg_repairs` is misattributed or miscomputed while aggregate totals still sum to `7` / `0.125`, or `run_bench` skips `verify_quality` and mirrors `non_fallback_passes`.
- **Fix:** (Requires user approval to edit frozen test `crates/conjure-cli/tests/bench_and_agent_flags.rs`.) Assert per-case `first_try_passes` (`1` for `dungeon-sprite`, `2` for the other 3), `avg_repairs` (`0.5` for `dungeon-sprite`, `0.0` for the other 3), and `quality_passes == 2`; optionally return a structurally valid all-transparent 16×16 sprite on one run (without `--check-quality`) so `quality_passes` (`7`) is strictly less than `non_fallback_passes` (`8`).
- **Severity:** Low
- **Confidence:** High
