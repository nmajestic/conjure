# Reliability Review — Round 1

## Findings

### [LOW] Potential `u32` multiplication overflow before bounds check in `pixels::compose`
- **File:** `crates/conjure-app/src/pixels.rs:112-114`
- **Issue:** `compose` computes `let w = asset.width * zoom;` and `let h = asset.height * zoom;` before calling `compose_rgba(asset, card, zoom)?`, which performs the `u64` overflow/cap check (`MAX_PREVIEW_PIXELS`). If `asset.width * zoom` or `asset.height * zoom` overflows `u32`, `compose` panics in debug builds (or wraps in release) instead of returning `None`.
- **Fix:** Return `(u32, u32, Vec<u8>)` from `compose_rgba` (or compute `w`/`h` via `u64` after `compose_rgba` succeeds) so `u32` multiplication only happens after the `MAX_PREVIEW_PIXELS` check.
