# Bug Hunter Review — Round 2

## bug-hunter-1: `refresh` clears `state.assets` before fallible `load_library` call
- **Where:** `crates/conjure-app/src/store_io.rs:69-79`
- **Issue:** `refresh` calls `std::mem::take(&mut state.assets)` to build `cached_thumbnails` before calling `load_library(&store, &mut cached_thumbnails)`. If `load_library` returns `Err(e)`, `refresh` sets `state.notice` and returns early, leaving `state.assets` empty instead of preserving the previous asset list.
- **Fix:** Clone or borrow `state.assets` (or restore `state.assets` on `Err`), or only `take` / replace `state.assets` after `load_library` succeeds.
