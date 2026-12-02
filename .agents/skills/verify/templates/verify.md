# Verify: <title>

- **Run:** NNNN-<slug>

## Round <n> — <sha> — <PASS | FAIL>

| Check | Command | Status | Excerpt |
|---|---|---|---|
| clean-tree | `git status --porcelain` | PASS | |
| tests | `<cmd>` | PASS | |
| lint | `<cmd>` | PASS | |
| format | `<cmd>` | PASS | |
| type-check | `<cmd>` | SKIPPED | N/A in plan: <reason> |
| build | `<cmd>` | PASS | |
| audit | `<cmd>` | PASS | |
| ac-tests | — | PASS | |
| test-budget | — | PASS | |
| frozen-tests | — | PASS | |
| deps | — | PASS | |
| hygiene | — | PASS | |
| secrets | `gitleaks` / pattern-scan | PASS | |

Sent to implement: <failing checks + log paths, or "none">
