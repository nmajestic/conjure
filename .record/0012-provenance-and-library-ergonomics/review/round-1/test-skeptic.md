## test-skeptic-1: E-5 tests only unknown hash prefixes, not ambiguous prefixes
- **Where:** `crates/conjure-cli/tests/provenance_sets_and_export.rs:1570`
- **Problem:** `E-5` specifies that `rm`, `untag`, `rename`, `show --meta`, and `set add` must exit `2` on an *unknown or ambiguous* hash prefix, but `e1_e2_e3_e5_cli_invalid_selectors_names_and_prefixes` only exercises an unknown prefix (`"deadbeef0000"`).
- **Fails when:** A regression in prefix resolution (e.g., picking the first match instead of rejecting ambiguity) would pass the entire test suite undetected.
- **Fix:** In `e1_e2_e3_e5_cli_invalid_selectors_names_and_prefixes`, pass an ambiguous prefix shared by `ha` and `hb` (or `""` / a 1-char common prefix if they share one, or create two assets whose hashes share a prefix) to `rm`, `untag`, `rename`, `show --meta`, and `set add` and assert exit code `2` (requires user approval to edit frozen test).
- **Severity (proposed):** should-fix
- **Confidence:** high
