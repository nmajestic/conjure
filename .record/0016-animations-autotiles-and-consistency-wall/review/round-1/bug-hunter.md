## bug-hunter-1: `run_generate` in Studio ignores `GenAssetKind::Animation` and generates a tileset instead
- **Where:** `crates/conjure-app/src/ui.rs:2785`
- **Problem:** `run_generate` branches on `s.r#gen.is_sprite` (`AssetKind::Sprite` vs `AssetKind::Tileset`) and never checks `s.r#gen.effective_asset_kind()` for `GenAssetKind::Animation`.
- **Fails when:** User selects `animation` mode in Studio's Generate cockpit (`s.r#gen.set_asset_kind(GenAssetKind::Animation)`, which sets `is_sprite = false`) and triggers generation -> `run_generate` constructs `AssetKind::Tileset` instead of `AssetKind::Animation { size: Dimensions { w: s.r#gen.anim_w, h: s.r#gen.anim_h }, frames: s.r#gen.anim_frames as usize, fps: s.r#gen.anim_fps, looping: s.r#gen.anim_looping }`.
- **Fix:** Match on `s.r#gen.effective_asset_kind()` in `run_generate` and construct `AssetKind::Animation` for `GenAssetKind::Animation`.
- **Severity (proposed):** blocking
- **Confidence:** high

## bug-hunter-2: `poll` uses `0.0` instead of `now` as the initial `last_clock` fallback, causing a 0.5s frame jump on play start
- **Where:** `crates/conjure-app/src/ui.rs:1575`
- **Problem:** `let prev = s.player.last_clock.unwrap_or(0.0);` computes `dt = (now - 0.0).clamp(0.0, 0.5)` on the first poll tick after playback starts, injecting a 0.5-second delta that immediately skips multiple frames.
- **Fails when:** User clicks Play when `last_clock` is `None` and `now >= 0.5` -> `tick_animation` advances by 0.5s on the first tick instead of starting cleanly at the current frame.
- **Fix:** Use `s.player.last_clock.unwrap_or(now)` so the first tick has `dt == 0.0` and initializes `last_clock = Some(now)`.
- **Severity (proposed):** should-fix
- **Confidence:** high
