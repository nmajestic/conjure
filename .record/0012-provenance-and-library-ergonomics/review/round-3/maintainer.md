## maintainer-1: `docs/reference/store.md` documents `added_at` instead of `position` in `set_members`
- **Where:** `docs/reference/store.md:90` (diff line 3289)
- **Problem:** `docs/reference/store.md` documents the `set_members` table schema with `added_at INTEGER NOT NULL`, but `Store::setup` in `crates/conjure-store/src/store.rs` creates `set_members` with `position INTEGER NOT NULL`. This violates `docs/rules.md` §11 ("Docs stay true").
- **Fails when:** A developer or user reads `docs/reference/store.md` to inspect or query the SQLite schema and expects `set_members.added_at` to exist.
- **Fix:** Replace `added_at INTEGER NOT NULL,` with `position INTEGER NOT NULL,` in `docs/reference/store.md`.
- **Severity (proposed):** should-fix
- **Confidence:** high
