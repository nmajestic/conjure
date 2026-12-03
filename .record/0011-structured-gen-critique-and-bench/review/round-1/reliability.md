## reliability-1: Swallowed `asset_to_rows` error in `critique_user_prompt`

- **Where:** `crates/conjure-agent/src/prompt.rs:113`, `crates/conjure-agent/src/prompt.rs:121` (called from `crates/conjure-agent/src/gen.rs:210`)
- **Problem:** `critique_user_prompt` calls `conjure_core::asset_to_rows(asset).unwrap_or_default()`, silently discarding any `Err` from `asset_to_rows` and substituting an empty row list. This violates `docs/rules.md` §7 ("Never swallow an error in library code") and causes the critique turn to send a blank grid (`Sprite:\n\n` or `Tile N:\n\n`) to the model.
- **Fails when:** `critique: true` is used with a custom `StyleCard` containing more than 32 palette colors and the model returns a valid `sprite_draw` or `tileset_draw` spec referencing a palette index `>= 32`. `draw::validate_canvas` and `verify_request` allow indices `< palette.len()`, so the asset passes verification, then `asset_to_rows` returns `Err("pixel at (c, r) has index ..., must be < 32")`, which `.unwrap_or_default()` silently drops and sends an empty grid for critique.
- **Fix:** Change `critique_user_prompt` to return `Result<String, String>` using `conjure_core::asset_to_rows(asset)?`, and handle the `Result` in `generate_with_context` (either propagate with `?` or emit `GenEvent::CritiqueKept` and skip the critique call without sending a corrupt empty grid).
- **Severity:** Medium
- **Confidence:** High
