# Reliability Review — Round 2

**Result:** `CLEAR`

## Prior Findings Verified Fixed
- **F1 (`crates/conjure-app/src/pixels.rs`):** `compose` and `compose_rgba` now use `checked_mul` for `asset.width * zoom`, `asset.height * zoom`, and `(w as u64).checked_mul(h as u64)` before checking `MAX_PREVIEW_PIXELS`, returning `None` on overflow instead of panicking or wrapping. Regression tests cover `u32::MAX` dimensions.

## Regressions
None.
