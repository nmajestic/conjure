# Spec Auditor — Round 1

**Status:** CLEAR

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-app/src/ui.rs:482-486`, `ac1_upscaled_sprite_preview_has_crisp_nearest_edges` (`crates/conjure-app/tests/nearest_preview.rs:222`) |
| AC-2 | Yes | `Cargo.toml:22-30`, `crates/conjure-app/Cargo.toml:12`, `ac2_workspace_pins_target_rune_revision` (`crates/conjure-app/tests/nearest_preview.rs:243`) |
| AC-3 | Yes | `crates/conjure-app/src/ui.rs:482-486`, `ac3_transparent_and_opaque_preview_crisp_across_zoom_levels` (`crates/conjure-app/tests/nearest_preview.rs:288`) |
| E-1 | Yes | `crates/conjure-app/src/ui.rs:483-486`, `e1_non_square_sprite_preserves_aspect_and_crisp_edges` (`crates/conjure-app/tests/nearest_preview.rs:382`) |

## Scope & Interfaces
- No non-goals or untraced scope crept in.
- `Cargo.toml` (`[patch.crates-io]`), `crates/conjure-app/Cargo.toml`, and `crates/conjure-app/src/ui.rs` (`preview_pane`) match `plan.md` `Interfaces`.
