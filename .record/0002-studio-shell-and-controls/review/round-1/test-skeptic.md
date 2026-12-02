# Review: test-skeptic (Round 1)

## Findings

### [F1] `ac3_switch_project_cancels_running_generation_and_clears_pending` does not assert `GenCommand::Cancel`
- **File:** `crates/conjure-app/tests/studio_shell.rs:1410-1413`
- **Issue:** `rx.try_recv().is_ok()` only checks that *some* `GenCommand` was sent on `gen_tx`. If `open_project` sent `GenCommand::Discover` (or any other `GenCommand`) without sending `GenCommand::Cancel`, the test would still pass.
- **Plausible bug missed:** `open_project` triggers model discovery on project switch without cancelling the active generation.
- **Proposed test change:** Match the received command explicitly:
  ```rust
  assert!(
      matches!(rx.try_recv(), Ok(conjure_app::gen::GenCommand::Cancel)),
      "switching projects must send GenCommand::Cancel to active generation"
  );
  ```
