# Review: Prompt-driven asset generation and live preview-before-save canvas

- **Run:** 0007-prompt-asset-gen-and-preview
- **Verdict:** approved

## Round 1 — Full — e9e1add..e91b2d8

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

### AC check
| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | yes | `crates/conjure-core/src/spec.rs:15-20`, `crates/conjure-agent/src/prompt.rs:45-77`; `ac1_and_e4_asset_request_prompt_compat_and_blank_normalization`, `ac1_model_prompt_includes_asset_prompt_style_notes_and_composition_guidance` |
| AC-2 | yes | `crates/conjure-cli/src/main.rs:246-330`, `crates/conjure-mcp/src/server.rs`; `ac2_cli_agent_prompt_flag_overrides_request_prompt`, `ac2_mcp_conjure_generate_passes_request_prompt_to_model` |
| AC-3 | yes | `crates/conjure-app/src/state.rs:76-140`, `crates/conjure-app/src/store_io.rs:176-208`; `ac3_sprite_default_and_card_grid_sync` |
| AC-4 | yes | `crates/conjure-core/src/spec.rs`, `crates/conjure-app/src/state.rs:108-138`; `ac4_and_e2_prompt_auto_slugifies_export_safe_name_and_respects_custom_name` |
| AC-5 | yes | `crates/conjure-app/src/gen.rs:145-182`, `crates/conjure-app/src/ui.rs:524-620`; `ac5_live_unsaved_preview_for_sprite_and_multitile_tileset` |
| AC-6 | yes | `crates/conjure-app/src/store_io.rs:128-135`, `crates/conjure-app/src/store_io.rs:240-248`, `crates/conjure-app/src/store_io.rs:374-392`; `ac6_and_e5_save_discard_regenerate_and_project_switch_isolation` |
| AC-7 | yes | `crates/conjure-app/src/gen.rs:126-128`, `crates/conjure-app/src/ui.rs:540-547`; `ac7_and_e1_offline_prompt_determinism_and_blank_input_guard` |
| E-1 | yes | `crates/conjure-app/src/ui.rs`; `ac7_and_e1_offline_prompt_determinism_and_blank_input_guard` |
| E-2 | yes | `crates/conjure-core/src/spec.rs`; `e2_slugify_asset_name_handles_punctuation_and_long_prompts`, `ac4_and_e2_prompt_auto_slugifies_export_safe_name_and_respects_custom_name` |
| E-3 | yes | `crates/conjure-cli/src/main.rs`; `e3_cli_agent_rejects_blank_prompt_flag_before_model_call` |
| E-4 | yes | `crates/conjure-core/src/spec.rs:15-20`, `crates/conjure-agent/src/prompt.rs:64-67`; `ac1_and_e4_asset_request_prompt_compat_and_blank_normalization`, `e4_blank_asset_prompt_omits_subject_prompt_directive` |
| E-5 | yes | `crates/conjure-app/src/gen.rs:145-160`, `crates/conjure-app/src/gen.rs:312-313`; `ac6_and_e5_save_discard_regenerate_and_project_switch_isolation` |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

**Result:** CLEAR
