## test-skeptic-1: `--standalone` flag is never asserted by any test
- **Where:** `crates/conjure-inference/tests/opencode_any_project.rs:262-277` (`assert_argv_has_conjure_agent`, called by `ac1`, `ac2`, `e2`)
- **Problem:** `assert_argv_has_conjure_agent` only checks that `--agent conjure` appears in the subprocess argv, and no test in `opencode_any_project.rs` (nor `chat_passes_expected_argv` in `crates/conjure-inference/src/opencode.rs`) asserts that `--standalone` is passed before the prompt argument.
- **Fails when:** `.arg("--standalone")` is accidentally deleted from `OpenCodeCli::chat` or placed after `.arg(&prompt)`. Every test in the workspace still passes, yet when OpenCode's background service is already running, OpenCode v2 delegates to the daemon and ignores `OPENCODE_CONFIG_CONTENT`, breaking AC-1 and AC-2 in real usage (the exact failure mode `plan.md` Decision 2 requires `--standalone` to prevent).
- **Fix:** In `crates/conjure-inference/tests/opencode_any_project.rs:262-277`, extend `assert_argv_has_conjure_agent` to assert that `"--standalone"` appears in `args` before the trailing prompt argument:
  ```rust
  let flags = &args[..args.len().saturating_sub(1)];
  assert!(
      flags.iter().any(|arg| arg == "--standalone"),
      "expected `--standalone` before prompt in argv, got: {args:?}"
  );
  ```
- **Severity:** Medium
- **Confidence:** High

## test-skeptic-2: Default inherited-cwd path (`working_dir: None`) is never tested for config or flag injection
- **Where:** `crates/conjure-inference/tests/opencode_any_project.rs:401-404, 434-437, 503-506, 586-589, 623-626, 683-686`
- **Problem:** Every `OpenCodeCli` test in `opencode_any_project.rs` calls `.with_working_dir(...)` (`working_dir: Some(...)`), and none of the existing unit tests in `crates/conjure-inference/src/opencode.rs` verify `OPENCODE_CONFIG_CONTENT` or `--standalone`. All production callers (`conjure-cli`, `conjure-mcp`, `conjure-app`) instantiate `OpenCodeCli::new(bin, model)` with `working_dir: None` and rely on the process's inherited working directory.
- **Fails when:** A refactor or bug places `.env("OPENCODE_CONFIG_CONTENT", CONJURE_AGENT_CONFIG)` or `.arg("--standalone")` inside `if let Some(dir) = &self.working_dir { ... }` so it is only applied when `working_dir` is explicitly set. All 6 integration tests in `opencode_any_project.rs` and all 35 existing unit tests in `conjure-inference` still pass, while real CLI/MCP/desktop runs from an external project directory fail AC-1 and AC-2.
- **Fix:** In `crates/conjure-inference/tests/opencode_any_project.rs`, inside `ac4_chat_injects_only_non_secret_conjure_config_and_no_credentials` (staying within the 6-test budget and without mutating process cwd), add a second stubbed call using `OpenCodeCli::new(default_cwd_stub.bin(), "test-model")` (without `.with_working_dir(...)`) and assert that it still passes `--agent conjure` and `--standalone` (via `assert_argv_has_conjure_agent`), delivers a valid tool-less `conjure` config, and injects no unexpected or credential-like environment variables.
- **Severity:** Medium
- **Confidence:** High
