## consumer-1: Misleading spawn error when `working_dir` is missing or not a directory

- **Where:** `crates/conjure-inference/src/opencode.rs:41-57`, `crates/conjure-inference/src/opencode.rs:119-130`, `crates/conjure-inference/src/opencode.rs:154-195`
- **Problem:** The new public APIs `OpenCodeCli::with_working_dir` and `list_opencode_models_in_dir` pass `cmd.current_dir(dir)` inside `spawn_opencode`, but `spawn_opencode` still formats every `Command::spawn` failure as `cannot run opencode at {bin}: {err}` without naming `working_dir` or distinguishing a bad working directory from a missing `opencode` binary.
- **Fails when:** A caller invokes `OpenCodeCli::new("/usr/bin/opencode", "model").with_working_dir("/nonexistent/project").chat(&msgs)` or `list_opencode_models_in_dir("/usr/bin/opencode", Some(Path::new("/nonexistent/project")), 30)`. On Unix, `chdir` fails with `ENOENT`, producing `cannot run opencode at /usr/bin/opencode: No such file or directory (os error 2)` — misleading the user into debugging the `opencode` binary / `CONJURE_OPENCODE_BIN` instead of checking that the working directory exists and is accessible.
- **Fix:** Pass `working_dir: Option<&Path>` into `spawn_opencode` (or check `working_dir` up front) so an invalid working directory reports what failed and what to fix (e.g., `cannot run opencode in working directory <path>: <err>` or explicit missing/not-a-directory message), while preserving `cannot run opencode at {bin}: {err}` when `working_dir` is `None`.
- **Severity:** low
- **Confidence:** high
