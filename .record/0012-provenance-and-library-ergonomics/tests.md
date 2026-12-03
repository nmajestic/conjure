# Tests: Store generation provenance, sets, natural sorting, library mutations, and export selectors

- **Run:** 0012-provenance-and-library-ergonomics
- **Frozen test commit:** e24770b
- **Frozen test files:** `crates/conjure-store/tests/provenance_and_ergonomics.rs`, `crates/conjure-agent/tests/spec_json_provenance.rs`, `crates/conjure-cli/tests/provenance_sets_and_export.rs`, `crates/conjure-mcp/tests/sets_and_export_selectors.rs`
- **Budget:** 12 / 12 (6 ACs + 6 test edge cases)
- **Baseline:** existing suite PASS

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1, E-4 | `ac1_and_e4_provenance_hash_invariance_resave_merge_and_meta` | `crates/conjure-store/tests/provenance_and_ergonomics.rs` | Provenance mutating hashes, missing fields, or overwriting existing provenance on re-save | stub `todo!()` |
| AC-2, AC-3 | `ac2_and_ac3_natural_sort_and_ordered_sets` | `crates/conjure-store/tests/provenance_and_ergonomics.rs` | Lexicographic `floor#10 < floor#2` sort, missing tileset auto-set, or wrong set ordering | stub `todo!()` |
| AC-4, AC-5, E-3, E-5 | `ac4_ac5_e3_e5_untag_rename_delete_and_validation` | `crates/conjure-store/tests/provenance_and_ergonomics.rs` | `rm` deleting shared blob, `rename` changing hash, or accepting blank names/bad prefixes | stub `todo!()` |
| E-6 | `e6_legacy_pre_0012_sqlite_migrates_idempotently` | `crates/conjure-store/tests/provenance_and_ergonomics.rs` | Pre-0012 SQLite store failing migration or losing legacy records | legacy schema missing new tables |
| AC-1 | `ac1_agent_captures_spec_json_on_pass_and_critique_and_none_on_fallback` | `crates/conjure-agent/tests/spec_json_provenance.rs` | `GenResult.spec_json` missing on pass, stale after critique revision, or set on fallback | `spec_json` is `None` |
| AC-1 | `ac1_cli_save_provenance_and_show_vs_show_meta` | `crates/conjure-cli/tests/provenance_sets_and_export.rs` | `conjure save` ignoring provenance flags or `conjure show` leaking provenance | `save` rejects flags |
| AC-2, AC-3, AC-4, AC-5 | `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` | `crates/conjure-cli/tests/provenance_sets_and_export.rs` | CLI `ls`/`sets`/`set`/`untag`/`rename`/`rm` missing or breaking shared blobs/cards | unknown commands |
| AC-6 | `ac6_cli_export_tag_set_and_flexible_out` | `crates/conjure-cli/tests/provenance_sets_and_export.rs` | `--tag` not natural-sorted, `--set` not set-ordered, or `--out` position-restricted | unknown `--tag`/`--set` |
| E-1, E-2, E-3, E-5 | `e1_e2_e3_e5_cli_invalid_selectors_names_and_prefixes` | `crates/conjure-cli/tests/provenance_sets_and_export.rs` | Mixed selectors/cards, empty names, or bad prefixes not exiting `2` cleanly | unknown flags |
| AC-2, AC-3 | `ac2_ac3_mcp_list_natural_order_and_set_filter` | `crates/conjure-mcp/tests/sets_and_export_selectors.rs` | MCP `conjure_list` lexicographic order or ignoring `set` filter | stub `todo!()` |
| AC-6 | `ac6_mcp_export_tag_and_set_selectors` | `crates/conjure-mcp/tests/sets_and_export_selectors.rs` | MCP `conjure_export` ignoring `tag`/`set` or exporting in wrong order | stub `todo!()` |
| E-1, E-2 | `e1_e2_mcp_export_selector_errors_and_mixed_cards` | `crates/conjure-mcp/tests/sets_and_export_selectors.rs` | MCP `conjure_export` accepting conflicting selectors or mixed style cards | stub `todo!()` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-store/src/store.rs`, `crates/conjure-store/src/lib.rs` | `Provenance`, `AssetMeta`, `SetSummary`, `natural_cmp`, 11 `Store` methods |
| `crates/conjure-agent/src/gen.rs` | `GenResult.spec_json` |
| `crates/conjure-mcp/src/{params,results,server}.rs` | `ListParams.set`, `ExportParams.{tag,set}`, `GenOutput.spec_json` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
