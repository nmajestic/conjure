# Reliability Review — Round 1

**Status:** CLEAR

No reliability findings in the `0003-starter-cards-and-offline-gen` diff:
- `conjure-core/src/starter.rs` is pure, deterministic, and panic-free (`docs/rules.md` §2).
- `conjure-app/src/store_io.rs` (`add_starter_card`) propagates errors from `starter_card`, `open_store`, and `store.save_card` to `state.notice` without panics or swallowed errors.
- `conjure-app/src/gen.rs` (`discovery_urls`, `apply_discovery`, `offline_seed`, `run_offline`) handles empty/invalid/credentialed URLs safely, increments `run_id` and cancels in-flight async work before running offline generation, and preserves error messages on verification failure.
