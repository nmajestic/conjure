# feat(inference,agent,cli): add structured chat opts, self-critique, and bench

## Summary
- Extended `conjure-inference` (`Client::chat_with_opts` and `Backend::chat_with_opts`) with `ChatOpts` (`response_format: json_object`, `temperature`, `seed`) and automatic single-retry fallback without `response_format` on HTTP `400`/`422`, while OpenCode ignores HTTP-only options.
- Wired `ChatOpts` into `conjure-agent` (`generate_with_context`, `generate_card`), added an opt-in 1-turn ASCII-grid self-critique loop (`GenOpts.critique`, `GenEvent::Critique*`) that never regresses verified assets, and added `conjure_agent::bench` (`run_bench`, `default_bench_cases`).
- Exposed `--check-quality`, `--critique`, `--temperature`, and `--seed` on `conjure agent`, added the `conjure bench` subcommand (table and `--json` output), and updated `README.md` and `docs/architecture.md`.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | `ChatOpts` serialization (`response_format`, `temperature`, `seed`), `None` omission, zero `Authorization` header | `ac1_chat_with_opts_serializes_fields_omits_none_and_sends_no_auth_header`, `ac1_and_ac3_structured_opts_and_critique_revision` | pass |
| AC-2 | Automatic single retry without `response_format` on HTTP `400`/`422` (not `500`) | `ac2_chat_with_opts_retries_once_without_response_format_on_400_and_422_not_500` | pass |
| AC-3 | Opt-in ASCII-grid + palette-legend critique turn accepts valid revision | `ac1_and_ac3_structured_opts_and_critique_revision` | pass |
| AC-4 | Critique `{"approved": true}` / invalid revision kept; skipped on fallback | `ac4_critique_approved_invalid_kept_and_skipped_on_fallback` | pass |
| AC-5 | `conjure bench` runs 4 starter-card cases and reports JSON/table metrics | `ac5_bench_json_and_table_reports_metrics` | pass |
| AC-6 | `conjure agent` forwards `--check-quality`, `--critique`, `--temperature`, `--seed` | `ac6_cli_agent_flags_quality_critique_temperature_seed` | pass |

## Checks
All automated checks passed on `3cdad4e` (Round 2): tests (`cargo test --workspace`), lint (`cargo clippy --workspace --all-targets -- -D warnings`), format (`cargo fmt --all -- --check`), type-check (covered by lint and build), build (`cargo build --workspace`), skills (`bash scripts/check-skills.sh`), and Specflow rule checks. `cargo audit` was skipped (zero new dependencies; `cargo-audit` not installed in environment).

## Review
3 rounds across applicable personas (Full → Fix → Final Full). Fixed before PR: 0 blocking, 3 should-fix (`F1`, `F3`, `F4`), 3 nits (`F2`, `F5`, `F6`). Round 3 Final approved with `CLEAR` across all 8 personas.

## Follow-ups
- Part 4 of 9 (`0012-provenance-and-library-ergonomics`) after this PR merges.

## Record
`.record/0011-structured-gen-critique-and-bench/`
