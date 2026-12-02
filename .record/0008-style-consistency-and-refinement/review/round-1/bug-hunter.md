## bug-hunter-1: `run_refine` prioritizes `s.preview` over `s.r#gen.pending`, breaking chained refinement after refining a saved asset
- **Where:** `crates/conjure-app/src/ui.rs:1707`
- **Problem:** `preview_pane` renders `s.r#gen.pending` whenever it is `Some`, falling back to `s.preview` only when `pending` is `None`. However, `run_refine` checks `if s.preview.is_some() && let Some((asset_hash, asset_name)) = s.selection.last().cloned()` *before* checking `else if let Some(pending) = s.r#gen.pending.as_ref()`.
- **Fails when:** A user selects a saved asset (`s.preview` is `Some`, `s.selection` is non-empty), submits a refine prompt (which stages `s.r#gen.pending = Some(...)` without clearing `s.preview`), and then submits a second refine prompt on the pending preview. `run_refine` re-encodes the original saved asset from `.conjure/` instead of chaining onto `s.r#gen.pending`.
- **Fix:** Check `if let Some(pending) = s.r#gen.pending.as_ref()` first in `run_refine`, and `else if s.preview.is_some() && let Some((asset_hash, asset_name)) = s.selection.last().cloned()` second, matching `preview_pane`'s precedence.
- **Severity (proposed):** should-fix
- **Confidence:** high
