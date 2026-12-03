## consumer-1: `conjure save` docs list wrong flag names and nonexistent `--set` flag
- **Where:** README.md:78, docs/reference/store.md:141
- **Problem:** Both `README.md` and `docs/reference/store.md` document `conjure save` as accepting `--repairs <n>`, `--parent <hash-or-prefix>`, and `--set <name>`, and omit `--provenance <file.json>`. In `crates/conjure-cli/src/main.rs`, `run_save` actually accepts `--provenance <file.json>`, `--repairs-used <u32>`, and `--parent-hash <hash-or-prefix>`, and does not accept `--set`.
- **Fails when:** A user follows `README.md` or `docs/reference/store.md` and runs `conjure save req.json assets.json --repairs 1` or `--parent <hash>` or `--set my-set` → CLI exits with code 2 (`error: unknown save option ...`).
- **Fix:** Update `README.md:78` and `docs/reference/store.md:141` to match `crates/conjure-cli/src/main.rs`: `conjure save <request.json> <assets.json> [--provenance <file.json>] [--prompt <text>] [--model <id>] [--provider <name>] [--repairs-used <u32>] [--parent-hash <hash-or-prefix>] [--spec <file.json>]`.
- **Severity (proposed):** should-fix
- **Confidence:** high

## consumer-2: `docs/reference/export.md` misstates `--set` ordering
- **Where:** docs/reference/export.md:75
- **Problem:** `docs/reference/export.md` states: "`--tag` and `--set` select unique assets sorted in natural numeric order (e.g. `tile#2` before `tile#10`)." Per `spec.md` (`Scope & Behavior` §5), `--set <set-name>` exports in the set's stored order, not natural numeric order.
- **Fails when:** A user reads `docs/reference/export.md` expecting `--set` to sort members naturally rather than preserving the set's stored order.
- **Fix:** Update `docs/reference/export.md:75` to state that `--tag` selects unique assets sorted in natural numeric order, while `--set` exports unique assets in the set's stored order.
- **Severity (proposed):** nit
- **Confidence:** high
