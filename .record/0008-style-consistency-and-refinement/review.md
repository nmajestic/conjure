# Review: Style consistency and refinement

- **Run:** 0008-style-consistency-and-refinement
- **Verdict:** approved

## Round 1 — Full

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | FINDINGS 1 |
| attacker | CLEAR |
| performance | CLEAR |
| reliability | CLEAR |
| maintainer | CLEAR |
| test-skeptic | CLEAR |
| consumer | FINDINGS 1 |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | yes | `crates/conjure-core/src/compact.rs:25-115` (`asset_to_rows`, `compact_from_assets`, `exemplar_from_asset`); `crates/conjure-core/tests/compact_exemplars.rs` (`ac1_compact_from_assets_round_trips_sprite_and_tileset`, `ac1_exemplar_from_asset_preserves_rows_and_rejects_oversized`) |
| AC-2 | yes | `crates/conjure-agent/src/prompt.rs:8-82` (`system_prompt_with_exemplars`), `crates/conjure-agent/src/gen.rs:56-114` (`validate_exemplars`, `generate_with_context`); `crates/conjure-agent/tests/exemplars_and_refinement.rs` (`ac2_reference_exemplars_included_in_prompt_and_omitted_when_empty`) |
| AC-3 | yes | `crates/conjure-agent/src/gen.rs:116-126` (`generate_with_context` refinement turns + repair loop), `crates/conjure-agent/src/prompt.rs:87-91` (`refine_user_prompt`); `crates/conjure-agent/tests/exemplars_and_refinement.rs` (`ac3_conversational_refinement_over_http_and_opencode_with_repair_loop`) |
| AC-4 | yes | `crates/conjure-cli/src/main.rs:256-449` (`--reference`, `--from-assets`, `--refine`); `crates/conjure-cli/tests/agent_refine_refs.rs` (`ac4_cli_agent_reference_and_refine_flags_sent_to_model`) |
| AC-5 | yes | `crates/conjure-mcp/src/params.rs:61-66` (`GenerateParams`), `crates/conjure-mcp/src/server.rs:224-295` (`conjure_generate` `reference_hashes` & `refine_from`/`refine_instruction`); `crates/conjure-mcp/tests/generate_refine_refs.rs` (`ac5_mcp_conjure_generate_with_reference_hashes_and_refinement`) |
| AC-6 | yes | `crates/conjure-app/src/store_io.rs:144-177` (`eligible_exemplars`, `load_exemplars`), `crates/conjure-app/src/state.rs:96,234` (`use_exemplars: true`), `crates/conjure-app/src/ui.rs:1529` (`gen-use-exemplars`); `crates/conjure-app/tests/consistency_and_refinement.rs` (`ac6_auto_style_exemplars_toggle_filters_card_and_size_and_respects_off`) |
| AC-7 | yes | `crates/conjure-app/src/gen.rs:195-258` (`offline_refine_seed`, `run_offline_refine`), `crates/conjure-app/src/ui.rs:709-733` (`refine-bar`, `refine-prompt`, `refine-run`); `crates/conjure-app/tests/consistency_and_refinement.rs` (`ac7_and_e4_refine_pending_and_saved_assets_and_offline_determinism`) |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| F-1 | should-fix | `crates/conjure-app/src/ui.rs:1732` | `run_refine` checks `s.preview.is_some() && s.selection.last()` before `s.r#gen.pending.as_ref()`, unlike `preview_pane` which prioritizes `pending`. | A user selects a saved asset, submits a refine prompt (staging `s.r#gen.pending` without clearing `s.preview`), and submits a second refine prompt — `run_refine` re-encodes the saved asset instead of chaining onto `s.r#gen.pending`. | Check `if let Some(pending) = s.r#gen.pending.as_ref()` first in `run_refine`, and `else if s.preview.is_some() && let Some((asset_hash, asset_name)) = s.selection.last().cloned()` second. | bug-hunter-1 |
| F-2 | should-fix | `README.md:70-71` | `conjure agent` usage examples list `[--reference <hash>...]` instead of `[--reference <assets.json>]...`. | A user follows `README.md` and passes an asset hash to `conjure agent --reference <hash>`, which fails with a file-read error. | Change `[--reference <hash>...]` to `[--reference <assets.json>]...` on both `conjure agent` lines in `README.md`. | consumer-1 |

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

**Result:** FINDINGS 2

## Round 2 — Fix — c757bbe..ed383e9

| Persona | Result |
|---|---|
| spec-auditor | SKIPPED fix round |
| bug-hunter | CLEAR |
| attacker | SKIPPED fix round |
| performance | SKIPPED fix round |
| reliability | SKIPPED fix round |
| maintainer | SKIPPED fix round |
| test-skeptic | SKIPPED fix round |
| consumer | CLEAR |

### Previous findings
| ID | Fixed? |
|---|---|
| F-1 | yes |
| F-2 | yes |

**Result:** CLEAR
