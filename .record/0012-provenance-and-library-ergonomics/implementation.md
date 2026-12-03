# Implementation: Store generation provenance, sets, natural sorting, library mutations, and export selectors

- **Run:** 0012-provenance-and-library-ergonomics
- **Plan revision:** 1

## Tasks
| ID | Wave | Status | Commit | Deviations |
|---|---|---|---|---|
| T1 | 1 | DONE | `3a0d323` | `d02e4bc` moved `natural_cmp` sort from `list_set_assets` to `list_assets` |
| T2 | 1 | DONE | `7e47258` | — |
| T3 | 2 | DONE | `bd7cb1f` | — |
| T4 | 2 | DONE | `e2d8033` | — |
| T5 | 2 | DONE | `f85c658` | — |

## Fixes
| ID | Source | Status | Commit | Summary |
|---|---|---|---|---|
| F1 | review R1 (consumer-1/2, maintainer-1) | DONE | `f2d9316` | Align `conjure save` flags in `README.md`/`store.md` and clarify `--set` export order in `export.md` |
| F2 | review R3 (R3-1, maintainer-1) | DONE | `85c5cbb` | Fix `set_members.position` column name in `docs/reference/store.md` |

## Reverted (plan revisions)
| Task | Reverted by | Rebuilt as |
|---|---|---|

## Follow-ups
- Part 5 of 9 (`0013-studio-workbench-essentials`) after this PR merges.
