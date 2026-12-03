# Spec Auditor Review — Round 1

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-store/src/store.rs:2093-2120`, `crates/conjure-store/src/store.rs:2208-2245`, `crates/conjure-agent/src/gen.rs:36,79-92`, `crates/conjure-cli/src/main.rs:308-330`; `ac1_and_e4_provenance_hash_invariance_resave_merge_and_meta`, `ac1_agent_captures_spec_json_on_pass_and_critique_and_none_on_fallback`, `ac1_cli_save_provenance_and_show_vs_show_meta` |
| AC-2 | Yes | `crates/conjure-store/src/store.rs:2129-2170`, `crates/conjure-mcp/src/server.rs:1643-1650`; `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` |
| AC-3 | Yes | `crates/conjure-store/src/store.rs:2122-2127,2189-2199`, `crates/conjure-cli/src/main.rs:300-301`, `crates/conjure-mcp/src/server.rs:1643-1646`; `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` |
| AC-4 | Yes | `crates/conjure-cli/src/main.rs:297-298`; `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` |
| AC-5 | Yes | `crates/conjure-cli/src/main.rs:299`; `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` |
| AC-6 | Yes | `crates/conjure-cli/src/main.rs:282,295`, `crates/conjure-mcp/src/server.rs:1659-1698`; `ac6_cli_export_tag_set_and_flexible_out`, `ac6_mcp_export_tag_and_set_selectors` |

Result: `spec-auditor CLEAR`
