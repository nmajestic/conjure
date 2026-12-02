# Tests: Prompt-driven asset generation and live preview-before-save canvas

- **Run:** 0007-prompt-asset-gen-and-preview
- **Frozen test commit:** 0e998e5
- **Frozen test files:** `crates/conjure-core/tests/asset_prompt.rs`, `crates/conjure-agent/tests/asset_prompting.rs`, `crates/conjure-cli/tests/agent_prompt.rs`, `crates/conjure-mcp/tests/asset_prompt_tool.rs`, `crates/conjure-app/tests/prompt_asset_preview.rs`
- **Budget:** 12 / 12 (7 ACs + 5 `test`-tagged edge cases)
- **Baseline:** existing suite PASS

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1, E-4 | `ac1_and_e4_asset_request_prompt_compat_and_blank_normalization` | `crates/conjure-core/tests/asset_prompt.rs` | `prompt` key leaked on serialize or blank prompt not normalized | Assertion: `prompt: null` serialized when absent |
| E-2 | `e2_slugify_asset_name_handles_punctuation_and_long_prompts` | `crates/conjure-core/tests/asset_prompt.rs` | Unsafe filename chars, empty slug on punctuation, or >40-char slug | `todo!("stub")` in `slugify_asset_name` |
| AC-1 | `ac1_model_prompt_includes_asset_prompt_style_notes_and_composition_guidance` | `crates/conjure-agent/tests/asset_prompting.rs` | Model prompt omits `AssetRequest.prompt` or sprite/tileset composition guidance | Assertion: request body missing `"brass mechanical owl with glowing amber eyes"` |
| E-4 | `e4_blank_asset_prompt_omits_subject_prompt_directive` | `crates/conjure-agent/tests/asset_prompting.rs` | Blank `"prompt"` injects empty `"subject prompt:"` directive | Negative invariant (passes now; guards against regression) |
| AC-2 | `ac2_cli_agent_prompt_flag_overrides_request_prompt` | `crates/conjure-cli/tests/agent_prompt.rs` | `conjure agent --prompt` rejected or fails to override JSON `prompt` | Exit code 2 (`AGENT_USAGE` rejects `--prompt`) |
| E-3 | `e3_cli_agent_rejects_blank_prompt_flag_before_model_call` | `crates/conjure-cli/tests/agent_prompt.rs` | Blank `--prompt` hits model or doesn't emit `error:` | Assertion: stderr was `AGENT_USAGE` instead of `error:` |
| AC-2 | `ac2_mcp_conjure_generate_passes_request_prompt_to_model` | `crates/conjure-mcp/tests/asset_prompt_tool.rs` | `conjure_generate` drops `request.prompt` before calling model | HTTP mock `body_includes("crystal lantern")` 404 |
| AC-3 | `ac3_sprite_default_and_card_grid_sync` | `crates/conjure-app/tests/prompt_asset_preview.rs` | `GenPanel` defaults to tileset or fails to sync `W × H` on card switch | Assertion: `fresh AppState must default to Sprite mode` |
| AC-4, E-2 | `ac4_and_e2_prompt_auto_slugifies_export_safe_name_and_respects_custom_name` | `crates/conjure-app/tests/prompt_asset_preview.rs` | Prompt fails to auto-slugify export-safe Name or overwrites custom Name | `todo!("stub")` in `set_prompt` |
| AC-5 | `ac5_live_unsaved_preview_for_sprite_and_multitile_tileset` | `crates/conjure-app/tests/prompt_asset_preview.rs` | Pending asset not previewed before save or multi-tile switcher missing | `todo!("stub")` in `stage_pending_assets` |
| AC-6, E-5 | `ac6_and_e5_save_discard_regenerate_and_project_switch_isolation` | `crates/conjure-app/tests/prompt_asset_preview.rs` | Save/discard/regenerate/project-switch leaks pending assets | `todo!("stub")` in `discard_generated` |
| AC-7, E-1 | `ac7_and_e1_offline_prompt_determinism_and_blank_input_guard` | `crates/conjure-app/tests/prompt_asset_preview.rs` | Blank prompt+name not guarded or offline pixels ignore prompt | `todo!("stub")` in `set_name` / `run_offline` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-core/src/spec.rs` | `AssetRequest.prompt: Option<String>`, `AssetRequest::effective_prompt`, `normalize_prompt`, `slugify_asset_name` |
| `crates/conjure-core/src/lib.rs` | Re-export `normalize_prompt`, `slugify_asset_name` |
| `crates/conjure-app/src/state.rs` | `GenPanel.{prompt, prompt_edit, name_custom, pending_tile, pending_preview}`, `set_prompt`, `set_name`, `sync_dims_from_card` |
| `crates/conjure-app/src/gen.rs` | `stage_pending_assets` |
| `crates/conjure-app/src/store_io.rs` | `select_gen_card`, `select_pending_tile`, `discard_generated` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-02 | ac2_cli_agent_prompt_flag_overrides_request_prompt | Return valid 2x2 CompactSpec JSON instead of Vec<Asset> from mock HTTP server | Mock returned Vec<Asset> causing repair turn after 1-shot socket closed | e5eecef |
| 2026-12-02 | ac2_mcp_conjure_generate_passes_request_prompt_to_model | Return valid 4x4 CompactSpec JSON and verify via used_fallback == false + verify_request | Mock used non-existent schema and test checked non-existent Asset.verified field | e5eecef |
| 2026-12-02 | agent_prompt.rs helpers | Use &Path in write_request_json and MockServerHandle type alias in spawn_mock_http | Satisfy clippy -D warnings (ptr_arg, type_complexity) with zero assertion changes | 6632390 |
