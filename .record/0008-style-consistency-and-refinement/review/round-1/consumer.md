## consumer-1: `README.md` documents `--reference <hash>...` instead of `<assets.json>`
- **Where:** README.md:70-71
- **Problem:** The `conjure agent` usage examples in `README.md` list `[--reference <hash>...]`, which does not match the actual CLI flag (`--reference <assets.json>`) that reads a JSON file path.
- **Fails when:** A user follows `README.md` and passes an asset hash to `conjure agent --reference <hash>`, which fails with a file-read error instead of loading an asset JSON file.
- **Fix:** Change `[--reference <hash>...]` to `[--reference <assets.json>]...` on both `conjure agent` lines in `README.md`.
- **Severity (proposed):** should-fix
- **Confidence:** high
