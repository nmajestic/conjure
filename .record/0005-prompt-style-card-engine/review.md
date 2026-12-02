# Review: Prompt-to-style-card generation, optional style notes, and CLI/MCP card tools

- **Run:** 0005-prompt-style-card-engine
- **Verdict:** approved

## Round 1 — Full — efaab15..16abf7b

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

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | yes | `crates/conjure-core/src/style.rs:46-47`, `crates/conjure-agent/src/prompt.rs:216-223`; `ac1_style_notes_serde_and_hash_compat`, `ac1_asset_prompt_includes_style_notes` |
| AC-2 | yes | `crates/conjure-core/src/style.rs:128-167`; `ac2_style_card_validate_rejects_malformed_fields` |
| AC-3 | yes | `crates/conjure-agent/src/card.rs:69-126`; `ac3_card_generation_repairs_and_emits_events` |
| AC-4 | yes | `crates/conjure-agent/src/card.rs:122-125`; `ac4_card_generation_exhausted_repairs_fails_without_fallback` |
| AC-5 | yes | `crates/conjure-core/src/card_gen.rs:1439-1488`; `ac5_offline_generate_card_deterministic_and_distinct` |
| AC-6 | yes | `crates/conjure-cli/src/main.rs:848-1017`; `ac6_cli_card_generate_and_save_card` |
| AC-7 | yes | `crates/conjure-mcp/src/server.rs:2170-2243,2253-2275`; `ac7_mcp_generate_card_and_save_card` |
| AC-8 | yes | `.gitignore`; `ac8_repo_gitignore_ignores_dot_conjure` |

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
