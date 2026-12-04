# Test Skeptic Review — Round 1

**Status:** CLEAR

Reviewed `spec.md` (`Acceptance criteria`, `Edge cases`), `tests.md`, and all test hunks in `.git/specflow/tmp/0014/review-r1.diff`:
- `crates/conjure-core/tests/palette_and_swaps.rs`: Covers AC-1, AC-2, E-1, E-2, E-3 with exact palette/hex/name/JSON/validation assertions.
- `crates/conjure-export/tests/palette_swap_export.rs`: Covers AC-3, E-4, E-5, verifying byte-identical decoded pixel indices, `PLTE` RGB values, `tRNS`, and `manifest.palette_swap`.
- `crates/conjure-cli/tests/palette_and_swaps.rs`: Covers AC-1, AC-2, AC-3, E-1, E-3, E-4, verifying exit codes (`0` and `2`), zero-file writes on failure, PNG indices/palette, and manifest metadata.
- `crates/conjure-mcp/tests/palette_swap_export.rs`: Covers AC-4, E-4, E-5, verifying `is_error`, PNG indices/palette, and manifest `palette_swap`.
- `crates/conjure-app/tests/card_workbench_and_swaps.rs`: Covers AC-5, AC-6, E-3, E-6, E-7 headlessly and deterministically, verifying store immutability, draft preservation on invalid edits, preview RGBA changes, export output, and reset on project/card switch.

No weak assertions, non-determinism, or missing spec coverage found.
