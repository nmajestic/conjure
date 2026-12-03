# Plan: Store generation provenance, sets, natural sorting, library mutations, and export selectors

- **Run:** 0012-provenance-and-library-ergonomics
- **Spec:** spec.md (approved)
- **Scale:** L
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-store/src/store.rs`, `crates/conjure-store/src/lib.rs` — SQLite schema/migrations, save/load/list/tag/gc, prefix resolution, natural sorting, provenance, sets, and delete/rename/untag mutations.
  - `crates/conjure-agent/src/gen.rs` — `GenResult` (`spec_json` captured from winning `CompactSpec` on non-fallback runs).
  - `crates/conjure-cli/src/main.rs` — CLI commands (`save`, `ls`, `show`, `export`, `tag`, `untag`, `rename`, `rm`, `sets`, `set add`/`set rm`) and usage text.
  - `crates/conjure-mcp/src/{params,results,server}.rs` — `conjure_list` (`set` filter), `conjure_export` (`tag`/`set` selectors), and `GenOutput.spec_json`.
  - `docs/reference/{store,export,mcp}.md`, `README.md` — user-facing CLI, store, export, and MCP documentation.
- **Conventions:**
  - Crate layering (`docs/rules.md` §1): all store/sorting/migration/provenance/set logic lives in `conjure-store`; `conjure-cli` and `conjure-mcp` remain thin shells.
  - Zero new external crate dependencies (`docs/rules.md` §6); reuse `rusqlite`, `serde`, `serde_json`, `blake3`, `thiserror`.
  - Zero credentials/secrets (`docs/rules.md` §4).
  - CLI exits `0` on success, `1` on verification failure, `2` on usage/input/store errors (`error: <message>` on stderr).
  - MCP returns `isError: true` with `error: <message>` for invalid/failed calls.
- **Reuse:**
  - `Store::setup` additive `CREATE TABLE IF NOT EXISTS` migration pattern (same pattern as `asset_names`).
  - `Store::resolve_asset`, `Store::resolve_card`, `Store::tags_for`, `Store::asset_summary`, `write_blob_atomic`.
  - `conjure-cli`: `read_json`, `print_json`, `err`, `open_store`, `find_or_create_store`, `safe_output_stem`.
- **Landmines:**
  - `ListFilter { tag: None }` is constructed as an explicit struct literal in ~25 places across `conjure-app`, `conjure-cli`, `conjure-mcp`, and `conjure-store` tests. Keep `ListFilter` unchanged and expose `list_set_assets(set_name, tag)` instead of adding a breaking field.
  - `crates/conjure-mcp/src/results.rs` has a unit test asserting `asset_summary_json` has exactly 8 keys. Keep `AssetSummary` unchanged and add a dedicated `AssetMeta` struct for `show --meta` / provenance + sets.
  - `crates/conjure-cli/tests/cli.rs::export_missing_out_usage_unchanged` asserts stderr contains `"export expects <hash-or-prefix>... --out <dir>"` when `--out` is missing; preserve that exact substring in the updated error message.
  - `crates/conjure-cli/tests/cli.rs::ls_lists_each_name_for_shared_pixels` saves a 2-tile tileset with two identical tiles (`[H, H]`) and verifies `list_assets` returns all `asset_names` rows (`coin`, `floor#0`, `floor#1`). `set_members` with `PRIMARY KEY(set_name, asset_hash)` and `INSERT OR IGNORE` handles identical tiles cleanly without failing auto-set creation.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests use Mesa Vulkan software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `N/A: zero new dependencies; cargo-audit not installed in this environment` | installable via `cargo install cargo-audit` if desired |
| skills | `N/A: .agents/, scripts/, AGENTS.md unchanged` | |
| ci | `.github/workflows/ci.yml` | runs skills, fmt, clippy, test |

## Approach
Extend `conjure-store` with three additive SQLite tables (`asset_provenance`, `sets`, `set_members`) migrated idempotently on `Store::setup()`, a pure overflow-free `natural_cmp` comparator applied to asset/set listings and `--tag` exports, hash-preserving `untag`/`rename_asset`/`delete_asset`/`delete_card` mutations, and ordered set management with auto-set creation on multi-asset saves. Surface `spec_json: Option<String>` on `conjure_agent::GenResult` for non-fallback runs. Wire the new store capabilities into `conjure-cli` (`save` provenance flags, `show --meta`, `ls --set`, `untag`, `rename`, `rm`, `sets`, `set add`/`rm`, flexible `export --tag`/`--set`/`--out`) and into existing `conjure-mcp` `conjure_list` (`set`) and `conjure_export` (`tag`/`set`) tools while preserving 100% backwards compatibility with existing `ListFilter`, `AssetSummary`, `show <hash>`, and content hashes.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Provenance visibility in `show` | Keep `conjure show <hash>` as raw `Asset`/`StyleCard` JSON; add `conjure show --meta <hash>` | Embed provenance inside `conjure show <hash>` | Accepted in spec clarification: preserves backwards compatibility for `--from-assets` and scripts |
| Set creation | Auto-create/update ordered set on multi-asset saves (2+ assets) + explicit `set add`/`set rm`/`sets` | Manual sets only | Accepted in spec clarification: zero-friction tileset sets plus arbitrary manual packs |
| `rm` and `rename` semantics | `rm` deletes DB rows/links (blobs reaped by `gc`) and refuses deleting referenced cards; `rename` replaces stored names without changing hash | Immediate disk blob deletion; alias-only rename | Accepted in spec clarification: preserves shared-blob integrity and `gc` grace window |
| Export selectors & MCP scope | Mutually exclusive (`hashes` OR `--tag` OR `--set`), flexible `--out`, update CLI + existing MCP `list`/`export` (defer new MCP mutation tools to Part 9) | CLI-only or full new MCP mutation tool suite in Part 4 | Accepted in spec clarification: keeps Part 4 focused while giving MCP agents natural sort, set listing, and tag/set export |
| Additive SQLite tables vs `ALTER TABLE` | Additive `asset_provenance`, `sets`, `set_members` tables via `CREATE TABLE IF NOT EXISTS` | `ALTER TABLE assets ADD COLUMN ...` | Matches existing `asset_names` migration pattern, idempotent on legacy DBs, avoids rewriting existing rows |
| Backwards-compatible `ListFilter` & `AssetSummary` | Keep `ListFilter` and `AssetSummary` unchanged; add `list_set_assets`, `list_tagged_assets_unique`, and `AssetMeta` | Add `set` field to `ListFilter` and provenance fields to `AssetSummary` | Avoids breaking 25+ existing struct literals and exact 8-key MCP summary contract |

## Interfaces
```rust
// crates/conjure-store/src/store.rs (re-exported from crates/conjure-store/src/lib.rs)

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Provenance {
    pub prompt: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub repairs_used: Option<u32>,
    pub parent_hash: Option<String>,
    pub spec_json: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AssetMeta {
    pub hash: String,
    pub style_card_hash: String,
    pub name: String,
    pub kind: String,
    pub width: u32,
    pub height: u32,
    pub saved_at: i64,
    pub tags: Vec<String>,
    pub sets: Vec<String>,
    pub prompt: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub repairs_used: Option<u32>,
    pub parent_hash: Option<String>,
    pub spec_json: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SetSummary {
    pub name: String,
    pub asset_count: usize,
    pub created_at: i64,
}

/// Natural numeric order comparison (ASCII digit runs compared by numeric value
/// without overflow; non-digit spans compared lexicographically; deterministic tie-break).
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering;

impl Store {
    // Existing save_assets delegates to save_assets_with_provenance(request, assets, &Provenance::default()).
    pub fn save_assets_with_provenance(
        &self,
        request: &AssetRequest,
        assets: &[Asset],
        provenance: &Provenance,
    ) -> Result<Vec<RecordId>, StoreError>;

    pub fn asset_meta(&self, hash: &str) -> Result<AssetMeta, StoreError>;
    pub fn untag(&self, hash: &str, tag: &str) -> Result<(), StoreError>;
    pub fn rename_asset(&self, hash: &str, new_name: &str) -> Result<(), StoreError>;
    pub fn delete_asset(&self, hash: &str) -> Result<(), StoreError>;
    pub fn delete_card(&self, hash: &str) -> Result<(), StoreError>;

    pub fn list_sets(&self) -> Result<Vec<SetSummary>, StoreError>;
    pub fn set_add(&self, set_name: &str, asset_hashes: &[String]) -> Result<(), StoreError>;
    pub fn set_remove(&self, set_name: &str, asset_hashes: &[String]) -> Result<(), StoreError>;
    pub fn list_set_assets(
        &self,
        set_name: &str,
        tag: Option<&str>,
    ) -> Result<Vec<AssetSummary>, StoreError>;
    pub fn list_tagged_assets_unique(&self, tag: &str) -> Result<Vec<AssetSummary>, StoreError>;
}

// crates/conjure-agent/src/gen.rs (re-exported from crates/conjure-agent/src/lib.rs)
pub struct GenResult {
    pub assets: Vec<Asset>,
    pub repairs_used: u32,
    pub used_fallback: bool,
    pub spec_json: Option<String>,
}

// crates/conjure-mcp/src/params.rs
pub struct ListParams {
    pub tag: Option<String>,
    #[serde(default)]
    pub set: Option<String>,
}

pub struct ExportParams {
    #[serde(default)]
    pub hashes: Vec<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub set: Option<String>,
    pub layout: Option<String>,
    pub columns: Option<u32>,
    pub scale: Option<u32>,
}

// crates/conjure-mcp/src/results.rs
pub struct GenOutput {
    pub assets: Vec<conjure_core::Asset>,
    pub repairs_used: u32,
    pub used_fallback: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spec_json: Option<String>,
}
```

## Tasks

### T1: Add provenance, sets, natural sorting, and library mutations to `conjure-store`
- **Commit:** `feat(store): add provenance, sets, natural sort, and library mutations [T1]`
- **Files:** `MODIFY crates/conjure-store/src/lib.rs`, `MODIFY crates/conjure-store/src/store.rs`
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, E-2, E-3, E-4, E-5, E-6
- **Change:**
  - Add `natural_cmp(a: &str, b: &str) -> std::cmp::Ordering`: compare alternating non-digit byte slices lexicographically and contiguous ASCII digit slices numerically (strip leading `'0'`, compare remaining length then bytes; fall back to `a.cmp(b)` on full numeric tie so ordering is strict and deterministic with zero integer overflow).
  - In `Store::setup`, idempotently create tables:
    - `asset_provenance(asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE, prompt TEXT, model TEXT, provider TEXT, repairs_used INTEGER, parent_hash TEXT, spec_json TEXT)`
    - `sets(name TEXT PRIMARY KEY, created_at INTEGER NOT NULL)`
    - `set_members(set_name TEXT NOT NULL REFERENCES sets(name) ON DELETE CASCADE, asset_hash TEXT NOT NULL REFERENCES assets(hash) ON DELETE CASCADE, position INTEGER NOT NULL, PRIMARY KEY(set_name, asset_hash))`
  - Add `Provenance`, `AssetMeta`, `SetSummary` structs and re-export them + `natural_cmp` from `lib.rs`.
  - Implement `Store::save_assets_with_provenance`:
    - Keep all existing validation, atomic blob writing, `style_cards` insert, `assets` insert, and `asset_names` insert unchanged.
    - Compute effective provenance by normalizing trimmed non-empty string fields (`prompt`, `model`, `provider`, `parent_hash`, `spec_json`), defaulting `prompt` from `request.effective_prompt()` when `provenance.prompt` is `None`/blank.
    - For each saved asset hash, if any provenance field is `Some`, upsert into `asset_provenance` using `ON CONFLICT(asset_hash) DO UPDATE SET col = COALESCE(excluded.col, asset_provenance.col)` so re-saving never wipes existing non-null provenance.
    - When `assets.len() >= 2` and `!request.name.trim().is_empty()`, automatically create/update a set named `request.name.trim()`: `INSERT OR IGNORE INTO sets(name, created_at)`, `DELETE FROM set_members WHERE set_name = ?1`, and `INSERT OR IGNORE INTO set_members(set_name, asset_hash, position)` for `(i, hash)` in order. Single-asset saves (`assets.len() == 1`) do NOT auto-create a set.
    - Delegate existing `Store::save_assets` to `save_assets_with_provenance(request, assets, &Provenance::default())`.
  - Update `Store::list_assets` to sort returned `Vec<AssetSummary>` by `(natural_cmp(&a.name, &b.name), a.name.cmp(&b.name), a.hash.cmp(&b.hash))`.
  - Implement `Store::list_tagged_assets_unique(&self, tag: &str)` querying `assets` (1 row per distinct `asset_hash` carrying `tag`), attaching `tags`, and sorting by `(natural_cmp(&a.name, &b.name), a.name.cmp(&b.name), a.hash.cmp(&b.hash))`.
  - Implement `Store::asset_meta(&self, hash: &str) -> Result<AssetMeta, StoreError>`: load `asset_summary(hash)`, query `set_members` for sorted set names (`natural_cmp`), LEFT JOIN / query `asset_provenance` for the 6 optional provenance fields, and return `AssetMeta`.
  - Implement `Store::untag(&self, hash: &str, tag: &str)`: verify asset exists (else `NotFound`), `DELETE FROM tags WHERE asset_hash = ?1 AND tag = ?2` (idempotent if tag absent).
  - Implement `Store::rename_asset(&self, hash: &str, new_name: &str)`: validate `new_name.trim()` is non-empty (else `StoreError::Invalid("asset name must not be empty")`), verify asset exists (else `NotFound`), in one transaction update `assets SET name = ?1 WHERE hash = ?2`, delete all `asset_names WHERE asset_hash = ?1`, and insert `(hash, trimmed_name)` into `asset_names`.
  - Implement `Store::delete_asset(&self, hash: &str)`: verify asset exists (else `NotFound`), in one immediate transaction delete from `tags`, `asset_names`, `asset_provenance`, `set_members`, `assets` for `hash`, then `DELETE FROM sets WHERE NOT EXISTS (SELECT 1 FROM set_members WHERE set_name = sets.name)`. Do NOT delete any blob file from disk.
  - Implement `Store::delete_card(&self, hash: &str)`: verify style card exists (else `NotFound`); count referencing rows in `assets WHERE style_card_hash = ?1`; if `count > 0`, return `StoreError::Invalid(format!("cannot delete style card {hash}: referenced by {count} asset(s)"))`; else delete from `style_cards WHERE hash = ?1`.
  - Implement `Store::list_sets(&self)`: query all sets with `COUNT(m.asset_hash)` and sort by `natural_cmp(&a.name, &b.name)`.
  - Implement `Store::set_add(&self, set_name: &str, asset_hashes: &[String])`: validate `set_name.trim()` non-empty and `!asset_hashes.is_empty()` (else `StoreError::Invalid`); verify every hash exists in `assets` (else `NotFound`); in one transaction `INSERT OR IGNORE INTO sets`, compute `COALESCE(MAX(position) + 1, 0)`, and for each hash `INSERT OR IGNORE INTO set_members` incrementing position for newly inserted rows.
  - Implement `Store::set_remove(&self, set_name: &str, asset_hashes: &[String])`: validate `set_name.trim()` non-empty and `!asset_hashes.is_empty()`; verify set exists (else `NotFound`); in one transaction delete each `(set_name, hash)` from `set_members` and delete the set row from `sets` if zero members remain.
  - Implement `Store::list_set_assets(&self, set_name: &str, tag: Option<&str>)`: verify set exists (else `NotFound`), query `set_members m JOIN assets a ON a.hash = m.asset_hash WHERE m.set_name = ?1` (plus `AND a.hash IN (SELECT asset_hash FROM tags WHERE tag = ?2)` when `tag` is `Some`) `ORDER BY m.position ASC`, attach `tags` to each summary, and return in exact set order.
- **Done check:** `cargo test -p conjure-store && cargo clippy -p conjure-store --all-targets -- -D warnings`

### T2: Capture passing `spec_json` on `conjure_agent::GenResult`
- **Commit:** `feat(agent): capture passing compact spec json in gen result [T2]`
- **Files:** `MODIFY crates/conjure-agent/src/gen.rs`
- **Depends on:** —
- **Serves:** AC-1
- **Change:**
  - Add `pub spec_json: Option<String>` to `GenResult`.
  - In `generate_with_context`: track `let mut winning_spec = spec;` when `report.passed` is true; if `opts.critique` runs and accepts a valid revised spec, update `winning_spec = revised_spec;` alongside `final_assets = revised_assets;`.
  - Serialize `winning_spec` via `serde_json::to_string(&winning_spec).map_err(|e| e.to_string())?` and return `spec_json: Some(winning_spec_json)`.
  - On deterministic fallback (`used_fallback: true`), return `spec_json: None`.
- **Done check:** `cargo test -p conjure-agent && cargo clippy -p conjure-agent --all-targets -- -D warnings`

### T3: Wire provenance, sets, mutations, and export selectors into `conjure-cli`
- **Commit:** `feat(cli): add provenance save/show, sets, mutations, and export selectors [T3]`
- **Files:** `MODIFY crates/conjure-cli/src/main.rs`
- **Depends on:** T1
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6, E-1, E-2, E-3, E-4, E-5
- **Change:**
  - Update `USAGE` and command dispatch in `main()` to add: `untag`, `rename`, `rm`, `sets`, `set`, plus updated flags for `save`, `ls`, `show`, `export`.
  - **`run_save`:** accept `<request.json> <assets.json>` plus optional flags: `--provenance <file.json>`, `--prompt <text>`, `--model <id>`, `--provider <name>`, `--repairs-used <u32>`, `--parent-hash <hash-or-prefix>`, `--spec <file.json>` (reject duplicate/unknown flags or invalid integers/JSON with exit `2`). Load base `Provenance` from `--provenance` if given, overlay inline flags, validate `--spec` file is valid JSON and store compact JSON string, resolve `--parent-hash` (if valid 64-char hex, store lowercase; else try `store.resolve_asset` if 8..64 hex chars; else exit `2`), and call `store.save_assets_with_provenance(&request, &assets, &provenance)`. Output JSON remains `{"card_hash", "asset_hashes"}`.
  - **`run_ls`:** parse optional `--tag <tag>` and/or `--set <set-name>` in any order (reject duplicates/unknown flags with exit `2`). When `--set` is provided, call `store.list_set_assets(&set, tag.as_deref())`; otherwise call `store.list_assets(&ListFilter { tag })`. Output format unchanged.
  - **`run_show`:** accept `<hash-or-prefix>` (unchanged raw `StyleCard` or `Asset` JSON) OR `--meta <hash-or-prefix>` / `<hash-or-prefix> --meta` (resolve asset via `store.resolve_asset` — if not found as asset but matches a card, exit `2` with actionable message `show --meta applies to assets, not style cards`; print `store.asset_meta(&hash)` JSON).
  - **`run_untag`:** `conjure untag <hash-or-prefix> <tag>` → `store.resolve_asset` + `store.untag(&hash, tag)`.
  - **`run_rename`:** `conjure rename <hash-or-prefix> <new-name>` → `store.resolve_asset` + `store.rename_asset(&hash, new_name)`.
  - **`run_rm`:** `conjure rm <hash-or-prefix>` → check both `store.resolve_card` and `store.resolve_asset` (if both succeed, exit `2` with ambiguous error; if only asset matches, `store.delete_asset(&hash)`; if only card matches, `store.delete_card(&hash)`; if neither matches, exit `2` with `no card or asset matches <prefix>`).
  - **`run_sets`:** `conjure sets` (0 args) → print `sets:` followed by `  <name> <asset_count>` lines.
  - **`run_set`:** `conjure set add <set-name> <hash-or-prefix>...` and `conjure set rm <set-name> <hash-or-prefix>...` → resolve all prefixes via `store.resolve_asset` and call `store.set_add` / `store.set_remove`.
  - **`run_export`:** parse `--out <dir>`, `--tag <tag>`, `--set <set-name>`, `--layout <...>`, `--columns <u32>`, `--scale <u32>`, and positional `<hash-or-prefix>...` in ANY order (reject duplicate flags or missing values with exit `2`). Require `--out <dir>` (if missing, include `"export expects <hash-or-prefix>... --out <dir>"` in error message). Enforce mutually exclusive selectors (`prefixes` vs `--tag` vs `--set`): if 0 selectors → `"export expects <hash-or-prefix>... --out <dir> (or --tag <tag> / --set <set>)"`; if >1 selector → `"export accepts only one of <hash-or-prefix>..., --tag, or --set"`. Resolve summaries via `list_tagged_assets_unique(&tag)` for `--tag`, `list_set_assets(&set, None)` for `--set`, or per-prefix `resolve_asset`+`asset_summary` for explicit hashes; error with exit `2` if empty or mixed style cards; never create `--out` dir before validation succeeds.
- **Done check:** `cargo test -p conjure-cli && cargo clippy -p conjure-cli --all-targets -- -D warnings`

### T4: Add `set` filter to MCP `conjure_list`, `tag`/`set` selectors to `conjure_export`, and `spec_json` to `GenOutput`
- **Commit:** `feat(mcp): add set filter to conjure_list and tag/set selectors to conjure_export [T4]`
- **Files:** `MODIFY crates/conjure-mcp/src/params.rs`, `MODIFY crates/conjure-mcp/src/results.rs`, `MODIFY crates/conjure-mcp/src/server.rs`
- **Depends on:** T1, T2
- **Serves:** AC-1, AC-2, AC-3, AC-6, E-1, E-2
- **Change:**
  - In `params.rs`: add `#[serde(default)] pub set: Option<String>` to `ListParams`; add `#[serde(default)]` to `ExportParams.hashes` and add `#[serde(default)] pub tag: Option<String>` and `#[serde(default)] pub set: Option<String>` to `ExportParams`.
  - In `results.rs`: add `#[serde(skip_serializing_if = "Option::is_none")] pub spec_json: Option<String>` to `GenOutput`.
  - In `server.rs`:
    - Forward `spec_json: result.spec_json` in `conjure_generate`.
    - In `conjure_list`: when `p.set` is `Some(set_name)`, call `store.list_set_assets(&set_name, p.tag.as_deref())`; otherwise call `store.list_assets(&ListFilter { tag: p.tag })`.
    - In `conjure_export`: validate mutually exclusive selectors (`!p.hashes.is_empty()` vs `p.tag.is_some()` vs `p.set.is_some()`): 0 selectors → `tool_error("no assets to export")`; >1 selector → `tool_error("export accepts only one of hashes, tag, or set")`; resolve summaries via `store.list_tagged_assets_unique` (error if empty) / `store.list_set_assets` (error if missing or empty) / explicit prefix resolution. Existing style-card check, layout/scale validation, PNG size cap, and manifest generation stay identical.
    - Update the 6 inline unit-test `ListParams` / `ExportParams` literals in `server.rs` (`set: None`, `tag: None`).
- **Done check:** `cargo test -p conjure-mcp && cargo clippy -p conjure-mcp --all-targets -- -D warnings`

### T5: Update reference docs and `README.md`
- **Commit:** `docs: document store provenance, sets, library mutations, and export selectors [T5]`
- **Files:** `MODIFY docs/reference/store.md`, `MODIFY docs/reference/export.md`, `MODIFY docs/reference/mcp.md`, `MODIFY README.md`
- **Depends on:** T1, T2
- **Serves:** AC-1, AC-2, AC-3, AC-4, AC-5, AC-6
- **Change:**
  - Update `docs/reference/store.md` with `asset_provenance`, `sets`, `set_members` tables, natural numeric sorting, `show --meta`, `save` provenance flags, `untag`, `rename`, `rm`, `sets`, `set add`/`rm`, and `ls --set`.
  - Update `docs/reference/export.md` with `--tag <tag>`, `--set <set-name>`, flexible `--out <dir>`, and ordering semantics.
  - Update `docs/reference/mcp.md` with `conjure_list` `set` filter, `conjure_export` `tag`/`set` selectors, and `conjure_generate` `spec_json`.
  - Update `README.md` `Commands` section with the new store/set/export commands and flags.
- **Done check:** `cargo fmt --all -- --check && cargo test --workspace`

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1, T2 |
| 2 | T3, T4, T5 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1, T2, T3, T4, T5 | `crates/conjure-store/tests/provenance_and_ergonomics.rs`, `crates/conjure-agent/tests/spec_json_provenance.rs`, `crates/conjure-cli/tests/provenance_sets_and_export.rs` |
| AC-2 | T1, T3, T4, T5 | `crates/conjure-store/tests/provenance_and_ergonomics.rs`, `crates/conjure-cli/tests/provenance_sets_and_export.rs`, `crates/conjure-mcp/tests/sets_and_export_selectors.rs` |
| AC-3 | T1, T3, T4, T5 | `crates/conjure-store/tests/provenance_and_ergonomics.rs`, `crates/conjure-cli/tests/provenance_sets_and_export.rs`, `crates/conjure-mcp/tests/sets_and_export_selectors.rs` |
| AC-4 | T1, T3, T5 | `crates/conjure-store/tests/provenance_and_ergonomics.rs`, `crates/conjure-cli/tests/provenance_sets_and_export.rs` |
| AC-5 | T1, T3, T5 | `crates/conjure-store/tests/provenance_and_ergonomics.rs`, `crates/conjure-cli/tests/provenance_sets_and_export.rs` |
| AC-6 | T1, T3, T4, T5 | `crates/conjure-cli/tests/provenance_sets_and_export.rs`, `crates/conjure-mcp/tests/sets_and_export_selectors.rs` |
| E-1 | T3, T4 | `crates/conjure-cli/tests/provenance_sets_and_export.rs`, `crates/conjure-mcp/tests/sets_and_export_selectors.rs` |
| E-2 | T1, T3, T4 | `crates/conjure-cli/tests/provenance_sets_and_export.rs`, `crates/conjure-mcp/tests/sets_and_export_selectors.rs` |
| E-3 | T1, T3 | `crates/conjure-store/tests/provenance_and_ergonomics.rs`, `crates/conjure-cli/tests/provenance_sets_and_export.rs` |
| E-4 | T1, T3 | `crates/conjure-store/tests/provenance_and_ergonomics.rs`, `crates/conjure-cli/tests/provenance_sets_and_export.rs` |
| E-5 | T1, T3 | `crates/conjure-store/tests/provenance_and_ergonomics.rs`, `crates/conjure-cli/tests/provenance_sets_and_export.rs` |
| E-6 | T1 | `crates/conjure-store/tests/provenance_and_ergonomics.rs` |

## Risks
- SQLite migration on existing `.conjure/conjure.sqlite` databases: additive `CREATE TABLE IF NOT EXISTS` tables preserve all existing rows and are tested explicitly in E-6.
- Adding `spec_json` to `GenResult` affects only `crates/conjure-agent/src/gen.rs` and `crates/conjure-mcp/src/server.rs` (checked across the workspace).
- Zero new external dependencies.
- `cargo-audit` is not installed in this environment (noted in Commands).

## Changelog
- r1: initial plan
