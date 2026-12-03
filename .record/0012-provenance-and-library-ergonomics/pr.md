# feat(store,agent,cli,mcp): add provenance, sets, natural sort, and export selectors

## Summary
- Added generation provenance (`prompt`, `model`, `provider`, `repairs_used`, `parent_hash`, `spec_json`) to `conjure-store` via additive SQLite tables (`asset_provenance`, `sets`, `set_members`) with idempotent legacy migration, hash-invariance, and `conjure save` / `conjure show --meta` CLI support, plus `GenResult.spec_json` in `conjure-agent` and `GenOutput.spec_json` in `conjure-mcp`.
- Implemented overflow-free `natural_cmp` numeric sorting for asset/set listings (`conjure ls`, MCP `conjure_list`, `--tag` exports) so `floor#2` sorts before `floor#10`.
- Added ordered `sets` grouping (auto-created on multi-asset saves; `conjure sets`, `conjure set add`/`rm`, `conjure ls --set`, MCP `conjure_list` `set` filter), hash-preserving library mutations (`conjure untag`, `conjure rename`, `conjure rm`), and mutually exclusive `--tag`/`--set` export selectors with flexible `--out` positioning in both CLI and MCP `conjure_export`.
- Updated `docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, and `README.md`.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | Provenance metadata saved without changing hashes; `show` raw vs `show --meta` provenance; `GenResult.spec_json` on non-fallback runs | `ac1_and_e4_provenance_hash_invariance_resave_merge_and_meta`, `ac1_agent_captures_spec_json_on_pass_and_critique_and_none_on_fallback`, `ac1_cli_save_provenance_and_show_vs_show_meta` | pass |
| AC-2 | Natural numeric ordering (`floor#0`..`floor#10`, `hero_2`, `hero_10`) in `ls` and MCP `conjure_list` | `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` | pass |
| AC-3 | Multi-asset saves auto-create ordered sets; `sets`, `set add`/`rm`, `ls --set`, MCP `conjure_list` `set` | `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` | pass |
| AC-4 | `untag` (idempotent) and `rename` (hash-preserving, replaces old names) | `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` | pass |
| AC-5 | `rm` removes DB rows/links while preserving shared blobs for `gc`; refuses referenced cards | `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` | pass |
| AC-6 | `--tag` (natural order) and `--set` (set order) export selectors + flexible `--out` in CLI and MCP | `ac6_cli_export_tag_set_and_flexible_out`, `ac6_mcp_export_tag_and_set_selectors` | pass |

## Checks
All automated checks passed on `c6ce2a8` (Round 3): tests (`cargo test --workspace`), lint (`cargo clippy --workspace --all-targets -- -D warnings`), format (`cargo fmt --all -- --check`), type-check (covered by lint and build), build (`cargo build --workspace`), skills (`bash scripts/check-skills.sh`), and Specflow rule checks. `cargo audit` was skipped (zero new dependencies; `cargo-audit` not installed in environment).

## Review
4 rounds across applicable personas (Full → Fix → Final Full → Fix). Fixed before PR: 0 blocking, 2 should-fix (`F1`/`consumer-1`, `R3-1`), 1 nit (`consumer-2`). Round 4 Fix approved with `CLEAR` across `maintainer` and `spec-auditor`.

## Follow-ups
- Part 5 of 9 (`0013-studio-workbench-essentials`) after this PR merges.

## Record
`.record/0012-provenance-and-library-ergonomics/`
