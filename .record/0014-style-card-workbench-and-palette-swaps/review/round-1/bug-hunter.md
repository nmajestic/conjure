## bug-hunter-1: `CardEditorState::add_color` leaves `swaps` out of sync with `palette`
- **Where:** crates/conjure-app/src/card_editor.rs:271
- **Problem:** `CardEditorState::add_color` appends a new `PaletteSlotDraft` to `self.palette`, but does not append a corresponding slot to each `SwapDraft` in `self.swaps`. By contrast, `remove_color`, `move_color_up`, and `move_color_down` all update `self.swaps` to stay aligned with `self.palette`.
- **Impact:** If a style card already has one or more swaps and the user clicks "add color" in the card editor, `to_style_card()` will fail `StyleCard::validate()` with `"swap '<name>' must have <N> colors to match base palette, found <N-1>"`, preventing the edited card from being saved.
- **Fix:** In `CardEditorState::add_color`, after pushing to `self.palette`, also push a `PaletteSlotDraft::new(&name, &hex)` (or a unique hex within that swap) to each `swap.palette` in `&mut self.swaps`.
