## maintainer-1: `conjure save` CLI flags and docs are out of sync
- **Where:** `README.md:78`, `docs/reference/store.md:141`, `crates/conjure-cli/src/main.rs:23`
- **Problem:** `README.md` and `docs/reference/store.md` document `conjure save` with `--repairs <n>`, `--parent <hash-or-prefix>`, and `--set <name>`, and omit `--provenance <file.json>`. In `crates/conjure-cli/src/main.rs`, `run_save` implements `--repairs-used`, `--parent-hash`, and `--provenance`, and does not accept `--set`.
- **Fails when:** A user follows `README.md` or `docs/reference/store.md` and runs `conjure save req.json assets.json --repairs 1`, `--parent <hash>`, or `--set <name>` — the CLI rejects them with `unknown save option`.
- **Fix:** Align `README.md` and `docs/reference/store.md` with the actual `conjure save` flags in `crates/conjure-cli/src/main.rs` (or update `run_save` to match the documented flags if those are the intended CLI surface).
- **Severity (proposed):** should-fix
- **Confidence:** high
