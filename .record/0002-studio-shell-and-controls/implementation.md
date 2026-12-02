# Implementation: Usable studio shell, project switcher, and fixed desktop controls

- **Run:** 0002-studio-shell-and-controls
- **Plan revision:** 1

## Tasks
| ID | Wave | Status | Commit | Deviations |
|---|---|---|---|---|
| T1 | 1 | DONE | `875be6c` | — |
| T2 | 2 | DONE | `a4621da` | — |
| T3 | 2 | DONE | `4fe3a91` | — |

## Fixes
| ID | Source | Status | Commit | Summary |
|---|---|---|---|---|
| F1 | verify r1: tests | DONE | `4a5f4d7` | Show all assets before card selection, render `export.message` only in `export-result`, and label `gen-name` input |
| F2 | review r1: F1 | DONE | `b86130a` | Guard `u32`/`u64` dimension overflow with `checked_mul` in `pixels::compose` and `compose_rgba` + unit test |

## Reverted (plan revisions)
| Task | Reverted by | Rebuilt as |
|---|---|---|

## Follow-ups
- Run `0003-starter-cards-and-offline-gen`: built-in starter style cards, typed `Provider` enum (`Http`/`OpenCode`/`Offline`), editable HTTP base URL, setup guidance, and offline placeholder generation.
