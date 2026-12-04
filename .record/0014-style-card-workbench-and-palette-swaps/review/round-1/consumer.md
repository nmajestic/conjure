## consumer-1: `docs/reference/store.md` misstates `conjure palette import` behavior without `--card`
- **Where:** `docs/reference/store.md:130-133`
- **Problem:** The Palette import section states: "Without `--card`, creates and saves a new `StyleCard`" (and also mentions `RIFF` alongside `JASC-PAL` for `.pal`). In `crates/conjure-cli/src/main.rs` (`run_palette_import`), omitting `--card` prints the parsed palette entries as JSON to stdout and exits without opening the store or saving a `StyleCard`, and only `JASC-PAL` `.pal` files are supported.
- **Fails when:** A user follows `docs/reference/store.md` expecting `conjure palette import palette.hex` to create and save a new `StyleCard` in `.conjure/`.
- **Fix:** Update `docs/reference/store.md` to state that without `--card`, `conjure palette import <file>` prints the parsed palette entries as JSON (index-`0` transparent slot + imported colors) without modifying `.conjure/`, and remove the `RIFF` mention for `.pal`.
- **Severity (proposed):** should-fix
- **Confidence:** high
