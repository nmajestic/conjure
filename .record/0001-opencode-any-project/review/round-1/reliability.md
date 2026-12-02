## reliability-1: Spawn error drops working directory context and misattributes failure to binary path

- **Where:** `crates/conjure-inference/src/opencode.rs:41-57`, `crates/conjure-inference/src/opencode.rs:124-130`, `crates/conjure-inference/src/opencode.rs:154-195`
- **Problem:** `OpenCodeCli::chat` and `list_opencode_models_in_dir` now apply `cmd.current_dir(dir)` inside the closure passed to `spawn_opencode`, but `spawn_opencode` formats all `cmd.spawn()` failures as `"cannot run opencode at {bin}: {err}"` without mentioning `working_dir`.
- **Fails when:** A caller supplies a `working_dir` that does not exist, was removed, is not a directory, or lacks traverse permission (`ENOENT`, `ENOTDIR`, `EACCES`). On Unix `Command::spawn` returns the bare OS error (e.g. `No such file or directory (os error 2)`), so Conjure drops the `working_dir` path and reports `"cannot run opencode at opencode: No such file or directory (os error 2)"`, misattributing the failure to the `opencode` binary.
- **Fix:** Pass `working_dir: Option<&Path>` into `spawn_opencode`, apply `cmd.current_dir(dir)` there, and include the working directory in the error message when present (e.g. `"cannot run opencode at {bin} in {}: {err}"` with `dir.display()`).
- **Severity:** minor
- **Confidence:** high
