## consumer-1: `README.md` documents wrong flags for `conjure pack`
- **Where:** `README.md:24`
- **Problem:** The `conjure pack` usage line in `README.md` lists non-existent flags (`--provider opencode|offline`, `--save`, `--out <dir>`), marks required flags (`--base-url`/`--provider`, `--model`) as optional, and omits `--set <name>` and `--keep-going`.
- **Fails when:** A user follows `README.md` to run `conjure pack` with `--provider offline`, `--save`, or `--out`, and the CLI exits `2` with `unknown pack option` or unsupported provider.
- **Fix:** Replace line 24 in `README.md` with the actual `PACK_USAGE` lines from `crates/conjure-cli/src/main.rs`:
  ```
  conjure pack <pack.json> --base-url <url> --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
  conjure pack <pack.json> --provider opencode --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
  ```
- **Severity (proposed):** should-fix
- **Confidence:** high
