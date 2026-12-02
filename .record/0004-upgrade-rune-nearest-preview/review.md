# Review: Upgrade Rune revision and enable crisp pixel-art preview scaling

- **Run:** 0004-upgrade-rune-nearest-preview
- **Reviewed commit:** b97d7ba (code SHA `a60f2a6`)
- **Verdict:** approved
- **Findings:** 0
- **ATTENTION:** 0

## Round 1 — Full — `6bfbdbf..b97d7ba`

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| attacker | CLEAR |
| performance | CLEAR |
| reliability | CLEAR |
| maintainer | CLEAR |
| test-skeptic | CLEAR |
| consumer | CLEAR |

Verifier: skipped (all 8 personas `CLEAR`).

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | Yes | `crates/conjure-app/src/ui.rs:482-486`, `ac1_upscaled_sprite_preview_has_crisp_nearest_edges` (`crates/conjure-app/tests/nearest_preview.rs:222`) |
| AC-2 | Yes | `Cargo.toml:22-30`, `crates/conjure-app/Cargo.toml:12`, `ac2_workspace_pins_target_rune_revision` (`crates/conjure-app/tests/nearest_preview.rs:243`) |
| AC-3 | Yes | `crates/conjure-app/src/ui.rs:482-486`, `ac3_transparent_and_opaque_preview_crisp_across_zoom_levels` (`crates/conjure-app/tests/nearest_preview.rs:288`) |
| E-1 | Yes | `crates/conjure-app/src/ui.rs:483-486`, `e1_non_square_sprite_preserves_aspect_and_crisp_edges` (`crates/conjure-app/tests/nearest_preview.rs:382`) |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

### Previous findings (Fix rounds)
| ID | Fixed? |
|---|---|

**Result:** CLEAR
