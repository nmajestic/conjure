# Review: provenance-and-library-ergonomics

- **Run:** 0012-provenance-and-library-ergonomics
- **Verdict:** approved

## Round 1 — Full

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| attacker | CLEAR |
| performance | CLEAR |
| reliability | CLEAR |
| maintainer | FINDINGS 1 |
| test-skeptic | FINDINGS 1 |
| consumer | FINDINGS 2 |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | yes | `crates/conjure-store/src/store.rs:2093-2120`, `crates/conjure-store/src/store.rs:2208-2245`, `crates/conjure-agent/src/gen.rs:36,79-92`, `crates/conjure-cli/src/main.rs:308-330`; `ac1_and_e4_provenance_hash_invariance_resave_merge_and_meta`, `ac1_agent_captures_spec_json_on_pass_and_critique_and_none_on_fallback`, `ac1_cli_save_provenance_and_show_vs_show_meta` |
| AC-2 | yes | `crates/conjure-store/src/store.rs:2129-2170`, `crates/conjure-mcp/src/server.rs:1643-1650`; `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` |
| AC-3 | yes | `crates/conjure-store/src/store.rs:2122-2127,2189-2199`, `crates/conjure-cli/src/main.rs:300-301`, `crates/conjure-mcp/src/server.rs:1643-1646`; `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` |
| AC-4 | yes | `crates/conjure-cli/src/main.rs:297-298`; `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` |
| AC-5 | yes | `crates/conjure-cli/src/main.rs:299`; `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` |
| AC-6 | yes | `crates/conjure-cli/src/main.rs:282,295`, `crates/conjure-mcp/src/server.rs:1659-1698`; `ac6_cli_export_tag_set_and_flexible_out`, `ac6_mcp_export_tag_and_set_selectors` |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| R1-1 | should-fix | `README.md:78`, `docs/reference/store.md:141` | `conjure save` docs list `--repairs`, `--parent`, and `--set`, and omit `--provenance`, whereas `crates/conjure-cli/src/main.rs:23` implements `--provenance`, `--repairs-used`, and `--parent-hash` and has no `--set` | A user runs `conjure save` with `--repairs`, `--parent`, or `--set` from the docs and the CLI exits 2 with `unknown save option` | Update `README.md:78` and `docs/reference/store.md:141` to match `crates/conjure-cli/src/main.rs:23` | maintainer-1, consumer-1 |
| R1-2 | nit | `docs/reference/export.md:79-80` | States `--tag` and `--set` select unique assets sorted in natural numeric order, whereas `--set` preserves the set's stored order | A user reads `docs/reference/export.md` expecting `--set` to sort members naturally | Update `docs/reference/export.md:79-80` to state `--tag` sorts in natural numeric order while `--set` exports in the set's stored order | consumer-2 |

### Dropped
| Persona finding | Why disproved |
|---|---|
| test-skeptic-1 | Prefix ambiguity is already unit-tested in `crates/conjure-store/src/store.rs:1490-1525` (`resolve_rejects_short_unknown_and_ambiguous_prefixes`), 1-char/empty prefixes are invalid under the 8-hex-char rule, and the cited line `1570` does not exist in `provenance_sets_and_export.rs` (719 lines). |

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

**Result:** FINDINGS 2

## Round 2 — Fix — `49a21b5..fdbfb30`

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| maintainer | CLEAR |
| consumer | CLEAR |

### Previous findings
| ID | Status | Evidence |
|---|---|---|
| F1 | fixed | `f2d9316` (`README.md`, `docs/reference/store.md`) |
| F2 | fixed | `f2d9316` (`docs/reference/export.md`) |

**Result:** CLEAR (proceeding to Final Full round)

## Round 3 — Final

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| maintainer | FINDINGS 1 |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | yes | `crates/conjure-store/src/store.rs:309-437` (`save_assets_with_provenance`, `asset_meta`), `crates/conjure-agent/src/gen.rs:81-280` (`GenResult.spec_json`), `crates/conjure-cli/src/main.rs:908-1057` (`run_save`, `run_show --meta`); `ac1_and_e4_provenance_hash_invariance_resave_merge_and_meta`, `ac1_agent_captures_spec_json_on_pass_and_critique_and_none_on_fallback`, `ac1_cli_save_provenance_and_show_vs_show_meta` |
| AC-2 | yes | `crates/conjure-store/src/store.rs:129-170,942-947` (`natural_cmp`, `list_assets`), `crates/conjure-mcp/src/server.rs:486-492` (`conjure_list`); `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` |
| AC-3 | yes | `crates/conjure-store/src/store.rs:439-623` (`save_assets_with_provenance` auto-set, `list_sets`, `set_add`, `set_remove`, `list_set_assets`), `crates/conjure-cli/src/main.rs:1060-1102,1529-1580` (`run_ls`, `run_sets`, `run_set`), `crates/conjure-mcp/src/server.rs:486-492`; `ac2_and_ac3_natural_sort_and_ordered_sets`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm`, `ac2_ac3_mcp_list_natural_order_and_set_filter` |
| AC-4 | yes | `crates/conjure-store/src/store.rs:625-658` (`untag`, `rename_asset`), `crates/conjure-cli/src/main.rs:1460-1494` (`run_untag`, `run_rename`); `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` |
| AC-5 | yes | `crates/conjure-store/src/store.rs:660-713` (`delete_asset`, `delete_card`), `crates/conjure-cli/src/main.rs:1496-1527` (`run_rm`); `ac4_ac5_e3_e5_untag_rename_delete_and_validation`, `ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm` |
| AC-6 | yes | `crates/conjure-store/src/store.rs:600-644` (`list_set_assets`, `list_tagged_assets_unique`), `crates/conjure-cli/src/main.rs:1234-1378` (`run_export`), `crates/conjure-mcp/src/server.rs:537-598` (`conjure_export`); `ac6_cli_export_tag_set_and_flexible_out`, `ac6_mcp_export_tag_and_set_selectors` |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| R3-1 | should-fix | `docs/reference/store.md:92` | `docs/reference/store.md` documents `set_members` with `added_at INTEGER NOT NULL`, whereas `Store::setup` in `crates/conjure-store/src/store.rs` creates `set_members` with `position INTEGER NOT NULL` | A developer or user reads `docs/reference/store.md` to inspect or query the SQLite schema and expects `set_members.added_at` to exist | Replace `added_at INTEGER NOT NULL,` with `position INTEGER NOT NULL,` in `docs/reference/store.md:92` | maintainer-1 |

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

**Result:** FINDINGS 1

## Round 4 — Fix — `4ffc4b2..ff548c6`

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| maintainer | CLEAR |

### Previous findings
| ID | Status | Evidence |
|---|---|---|
| R3-1 | fixed | `85c5cbb` (`docs/reference/store.md:92`) |

**Result:** CLEAR (approved)
