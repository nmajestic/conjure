# Performance Review — Round 1

CLEAR — no performance issues found.

- `crates/conjure-core/src/palette.rs`: palette parsing and validation run in linear time over bounded palettes (max 32 colors).
- `crates/conjure-app/src/pixels.rs`: `compose_rgba_with_palette` and `compose_with_palette` reuse `compose_rgba_from_entries`, preserving preview pixel caps without extra pixel-buffer copies.
- `crates/conjure-app/src/store_io.rs`: swap resolution and compatibility checks operate in memory on `state.cards` without N+1 SQLite queries.
- `crates/conjure-export/src/lib.rs`: `export_png_with_palette` reuses `validate` (preserving export pixel caps) and `encode_indexed_png` without extra pixel-buffer allocations.
