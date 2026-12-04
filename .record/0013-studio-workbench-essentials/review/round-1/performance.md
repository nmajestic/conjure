## performance-1: N+1 asset queries and synchronous thumbnail composition on UI thread
- **Where:** crates/conjure-app/src/store_io.rs:38
- **Problem:** `load_library` calls `store.load_asset(&asset.hash)` and `pixels::compose_thumbnail` for every asset in `assets` inside `refresh(state)` and `open_project(state)`. Each `refresh` (triggered on save, tag/untag, delete asset, delete card) performs N+1 SQLite/blob reads and N thumbnail rasterizations synchronously on the Rune UI thread.
- **Fails when:** A project library grows to hundreds of assets; every tag edit, asset deletion, or save stalls the UI thread while re-reading all asset blobs and recomposing all thumbnails.
- **Fix:** Reuse existing `AssetRow.thumbnail` entries keyed by `asset.hash` across `refresh(state)` so only newly added or changed assets are loaded and rasterized, or move thumbnail loading/composition to a background worker.
- **Severity (proposed):** should-fix
- **Confidence:** high
