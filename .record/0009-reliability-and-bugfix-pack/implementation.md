# Implementation: Phase 0 reliability and bugfix pack

- **Run:** 0009-reliability-and-bugfix-pack
- **Mode:** Build
- **Status:** DONE

## Tasks
| Task | Wave | Commit | Notes |
|---|---|---|---|
| T1 | 1 | `e55ace1` | `gameboy-4color` index-0 transparent slot, collect-all `expand` errors (cap 20), 2D `repair` + palette clamp |
| T2 | 1 | `57e0f46` | Align `card_system_prompt` `style.outline` enum with `Outline` |
| T3 | 1 | `99536c1` | Schema-agnostic `.opencode/opencode.json` prompt, `OnceLock` pooled HTTP client, concurrent `discover` |
| T4 | 1 | `95ef713` | Async `GenCommand::Discover` with `tokio::join!` on dedicated abortable `JoinHandle` |

## Follow-ups
- None.
