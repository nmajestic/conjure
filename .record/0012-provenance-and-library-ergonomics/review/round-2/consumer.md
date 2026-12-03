# Consumer Review — Round 2 (Fix Round)

**Status:** CLEAR

## Verified Round 1 Fixes
- **consumer-1 (`conjure save` docs):** `README.md` and `docs/reference/store.md` now match the implemented `conjure save` flags (`--provenance <file.json>`, `--repairs-used <n>`, `--parent-hash <hash-or-prefix>`, `--spec <file.json>`, without `--set <name>`).
- **consumer-2 (`export.md` `--set` ordering):** `docs/reference/export.md` now accurately documents that `--tag` and `--set` are mutually exclusive, `--tag` selects unique assets sorted in natural numeric order, and `--set` exports unique assets in the set's stored order. `docs/reference/store.md` also notes set order when `--set` is given.

No new findings.
