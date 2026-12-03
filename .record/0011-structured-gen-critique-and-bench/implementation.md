# Implementation: Local HTTP structured outputs, grid self-critique, and `conjure bench`

- **Run:** 0011-structured-gen-critique-and-bench
- **Plan revision:** 1

## Tasks
| ID | Wave | Status | Commit | Deviations |
|---|---|---|---|---|
| T1 | 1 | DONE | `559bdf7` | — |
| T2 | 2 | DONE | `8681a40` | — |
| T3 | 3 | DONE | `78098e4` | Approved frozen test fixture fix (`9581a64`) applied before completing T3 |
| T4 | 3 | DONE | `b66304e` | — |

## Fixes
| ID | Source | Status | Commit | Summary |
|---|---|---|---|---|
| F1 | review R1 (F1, F3) | DONE | `06fe4bc` | Propagate `asset_to_rows` errors from `critique_user_prompt` and tighten critique turn test assertions |
| F2 | review R1 (F2, F6) | DONE | `c3c5418` | Extract `AgentSpec::resolve` helper in `conjure-cli` and tighten per-case `bench` assertions |
| F3 | review R1 (F4, F5) | DONE | `07966e5` | Harden `opencode-stub.sh` arg checks and add no-`response_format` HTTP 400 test subcase |

## Reverted (plan revisions)
| Task | Reverted by | Rebuilt as |
|---|---|---|

## Follow-ups
- Part 4 of 9 (`0012-provenance-and-library-ergonomics`) after this PR merges.
