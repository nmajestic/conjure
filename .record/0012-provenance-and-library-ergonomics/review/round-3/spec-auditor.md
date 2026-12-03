# Spec Auditor — Round 3

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-store/src/store.rs:309-437` (`save_assets_with_provenance`, `asset_meta`), `crates/conjure-agent/src/gen.rs:81-280` (`GenResult.spec_json`), `crates/conjure-cli/src/main.rs:908-1057` (`run_save`, `run_show --meta`); tests: `ac1_and_e4_provenance_hash_invariance_resave_merge_and_meta`, `ac1_agent_captures_spec_json_on_pass_and_critique_and_none_on_fallback`, `ac1_cli_save_provenance_and_show_vs_show_meta` |
| AC-2 | Yes | `crates/conjure-store/src/store.rs:129-170,942-947` (`natural_cmp`, `list_assets`), `crates/conjure-mcp/src/server.rs:486-492` (`conjure_list`); tests: `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` |
| AC-3 | Yes | `crates/conjure-store/src/store.rs:439-623` (`save_assets_with_provenance` auto-set, `list_sets`, `set_add`, `set_remove`, `list_set_assets`), `crates/conjure-cli/src/main.rs:1060-1102,1529-1580` (`run_ls`, `run_sets`, `run_set`), `crates/conjure-mcp/src/server.rs:486-492`; tests: `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` |
| AC-4 | Yes | `crates/conjure-store/src/store.rs:625-658` (`untag`, `rename_asset`), `crates/conjure-cli/src/main.rs:1460-1494` (`run_untag`, `run_rename`); tests: `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` |
| AC-5 | Yes | `crates/conjure-store/src/store.rs:660-713` (`delete_asset`, `delete_card`), `crates/conjure-cli/src/main.rs:1496-1527` (`run_rm`); tests: `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` |
| AC-6 | Yes | `crates/conjure-store/src/store.rs:600-644` (`list_set_assets`, `list_tagged_assets_unique`), `crates/conjure-cli/src/main.rs:1234-1378` (`run_export`), `crates/conjure-mcp/src/server.rs:537-598` (`conjure_export`); tests: `ac6_cli_export_tag_set_and_flexible_out`, `ac6_mcp_export_tag_and_set_selectors` |

## Result
`spec-auditor CLEAR`
