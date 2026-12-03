## maintainer-1: Duplicated `AgentSpec` provider resolution in `conjure-cli`

- **Where:** `crates/conjure-cli/src/main.rs:400-432` (`run_agent`) and `crates/conjure-cli/src/main.rs:612-644` (`run_bench_cmd`)
- **Problem:** `run_bench_cmd` copy-pastes the exact 33-line `resolved_provider` + `AgentSpec` construction block from `run_agent`, differing only in the usage string (`BENCH_USAGE` vs `AGENT_USAGE`).
- **Fails when:** Provider resolution rules change (for example adding a provider or adjusting `--provider`/`--base-url`/`--model` validation) and only one of the two blocks is updated, causing `conjure agent` and `conjure bench` to diverge.
- **Fix:** Extract a shared helper on `AgentSpec` (e.g. `AgentSpec::resolve(provider, base_url, model, usage) -> Result<AgentSpec<'a>, ExitCode>`) and call it from both `run_agent` and `run_bench_cmd`.
- **Severity:** low
- **Confidence:** high
