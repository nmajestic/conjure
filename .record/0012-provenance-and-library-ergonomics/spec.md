# Spec: Store generation provenance, sets, natural sorting, library mutations, and export selectors

- **Run:** 0012-provenance-and-library-ergonomics
- **Type:** feat
- **Scale:** L
- **Issue:** none
- **Status:** approved

## Problem
Conjure's local library store currently tracks only bare asset dimensions, names, and flat tags, leaving four everyday workflow gaps for solo developers and agents:
1. **No generation provenance:** Once an asset is saved, there is no record of what prompt, model, provider, repair count, parent asset, or compact spec produced it — making iteration, debugging, and reproducibility opaque.
2. **Broken lexicographic sorting:** Asset listings sort `floor#10` before `floor#2`, scrambling multi-tile tilesets and numbered sprites.
3. **No grouping or library maintenance:** Tilesets and curated packs have no first-class ordered `set` grouping, and there is no way to remove a tag (`untag`), rename a saved asset (`rename`), or delete unwanted assets or unreferenced cards (`rm`).
4. **Tedious exports:** Exporting a tagged group or tileset requires manually pasting every individual hash prefix and placing `--out <dir>` strictly at the end of the command.

## Scope & Behavior
1. **Generation provenance (backwards-compatible metadata + `show --meta`):**
   - Assets saved to the store can carry optional provenance metadata: `prompt` (string), `model` (string), `provider` (string, e.g. `http`, `opencode`, `offline`), `repairs_used` (non-negative integer), `parent_hash` (hash of a refined parent asset), and `spec_json` (the compact JSON spec string that passed verification; omitted on deterministic fallback).
   - Provenance is metadata only and never changes content hashes (card, asset, and blob hashes remain byte-for-byte identical).
   - When saving with a request that has a non-empty `prompt`, that prompt is recorded automatically unless explicitly overridden. Re-saving identical pixels preserves the existing asset hash and updates provenance only for newly supplied fields (never overwriting recorded provenance with empty/null provenance).
   - Model-backed generation surfaces the passing compact spec JSON on non-fallback runs (and leaves it unset when deterministic fallback is used) so callers saving generated output can record complete provenance.
   - `conjure save` accepts optional provenance metadata via `--provenance <file.json>` and/or inline flags (`--prompt`, `--model`, `--provider`, `--repairs-used`, `--parent-hash`, `--spec <file.json>`).
   - `conjure show <hash-or-prefix>` keeps printing the raw `StyleCard` or `Asset` JSON unchanged.
   - `conjure show --meta <hash-or-prefix>` prints a JSON object containing the asset's metadata summary (hash, style card hash, name, kind, dimensions, saved timestamp, tags, set names) and its provenance fields (`prompt`, `model`, `provider`, `repairs_used`, `parent_hash`, `spec_json`, each `null` when unset).
   - Opening a pre-existing store created before this change migrates automatically and idempotently without losing cards, assets, names, or tags; existing assets report `null` provenance fields.

2. **Natural numeric sorting:**
   - Asset listings (`conjure ls`, library listings, MCP `conjure_list`) and `--tag` exports sort asset names in natural numeric order — comparing contiguous ASCII digit sequences by numeric value and non-digit spans lexicographically (breaking ties deterministically by raw name then hash) — so `floor#2` sorts before `floor#10` and `hero_2` sorts before `hero_10`.

3. **Ordered `sets` grouping:**
   - A set is a named, ordered collection of saved asset hashes.
   - Saving a multi-asset request (2 or more assets, such as a tileset) automatically creates or updates a set named after the request's base name containing those saved asset hashes in their `0..N` order. Single-asset saves do not auto-create a set.
   - CLI commands for sets:
     - `conjure sets` lists all sets with their member counts (in natural numeric set-name order).
     - `conjure set add <set-name> <hash-or-prefix>...` creates the set if absent and appends each resolved asset in order (deduplicating assets already in the set).
     - `conjure set rm <set-name> <hash-or-prefix>...` removes the specified assets from the set (deleting the set once empty; erroring with exit code `2` if the set does not exist).
     - `conjure ls [--tag <tag>] [--set <set-name>]` filters by tag and/or set; when `--set` is provided, results preserve the set's member order (otherwise natural numeric name order).
   - Existing MCP `conjure_list` accepts an optional `set` filter alongside existing `tag`, using the same ordering and intersection rules.

4. **Library mutations (`untag`, `rename`, `rm`):**
   - `conjure untag <hash-or-prefix> <tag>`: removes `<tag>` from the resolved asset; succeeds idempotently if the tag is not present; exits `2` on unknown/ambiguous prefix.
   - `conjure rename <hash-or-prefix> <new-name>`: replaces the asset's stored names with `<new-name>` without changing its content hash or pixels; rejects empty or whitespace-only names with exit code `2`.
   - `conjure rm <hash-or-prefix>`:
     - When resolving an asset: atomically removes the asset record along with its tags, stored names, provenance, and set memberships (removing any set that becomes empty). Underlying pixel blobs stay on disk to be reaped safely by `conjure gc` so other assets sharing the same pixel blob remain intact.
     - When resolving a style card: refuses deletion with exit code `2` and an actionable error if any saved asset still references that card; deletes the card record when zero assets reference it.

5. **Export selectors (`--tag`, `--set`) and flexible `--out`:**
   - `conjure export` accepts one of three mutually exclusive asset selectors:
     - explicit `<hash-or-prefix>...` (exported in caller-given order),
     - `--tag <tag>` (exported in natural numeric name order), or
     - `--set <set-name>` (exported in the set's stored order).
   - `--out <dir>` (along with `--layout`, `--columns`, `--scale`) is accepted in any flag position.
   - Mixing explicit hashes with `--tag`/`--set`, combining `--tag` and `--set`, selecting zero assets, naming a nonexistent set, or matching assets from multiple style cards exits with code `2` and writes no files.
   - Existing MCP `conjure_export` supports the same mutually exclusive selectors (`hashes`, `tag`, or `set`) with the same ordering and error rules.

6. **Documentation:**
   - Update `docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, and `README.md` to document provenance, `show --meta`, natural sorting, sets, `untag`/`rename`/`rm`, and `--tag`/`--set` export selectors.

## Non-goals
- Desktop Studio UI controls for multi-select, batch export, thumbnails, search, tag/delete buttons, or session persistence (Part 5 / Run `0013`).
- Adding brand-new MCP mutation tools (`conjure_untag`, `conjure_rename`, `conjure_delete`, `conjure_set_*`) or typed `schemars` schema migration (Part 9 / Run `0017`).
- Immediate disk blob deletion during `conjure rm` (blob cleanup stays strictly in `conjure gc` with its grace window).
- Style card editing/palette swaps (Part 6 / Run `0014`), animations/autotiles (Part 7 / Run `0015`), or engine-specific exporters (Part 8 / Run `0016`).

## Acceptance criteria
- **AC-1:** Given a newly saved asset with provenance (`prompt: "iron shield"`, `model: "qwen"`, `provider: "http"`, `repairs_used: 1`, `parent_hash: "<64-hex>"`, `spec_json: "{\"type\":\"sprite\",...}"`), when `conjure show <prefix>` and `conjure show --meta <prefix>` run, then the saved asset hash equals the hash produced without provenance, `conjure show <prefix>` prints only the raw `Asset` JSON (no provenance fields), and `conjure show --meta <prefix>` prints JSON containing all 6 provenance fields alongside tags and sets; and when model-backed asset generation succeeds without fallback, the returned result includes the passing `spec_json` (while deterministic fallback leaves `spec_json` unset).
- **AC-2:** Given saved assets named `floor#0`, `floor#1`, `floor#2`, `floor#10`, `hero_2`, and `hero_10`, when `conjure ls` and MCP `conjure_list` run, then assets are listed in natural numeric order (`floor#0`, `floor#1`, `floor#2`, `floor#10`, `hero_2`, `hero_10`).
- **AC-3:** Given a saved 3-tile tileset named `dungeon` and two standalone sprites `hero` and `slime`, when `conjure sets`, `conjure set add pack <hero> <slime>`, `conjure ls --set dungeon`, `conjure ls --set pack`, MCP `conjure_list` with `set: "pack"`, and `conjure set rm pack <hero>` run, then saving `dungeon` auto-creates ordered set `dungeon` (`[tile#0, tile#1, tile#2]`), saving single sprites creates no sets, `pack` lists `hero` before `slime` in both CLI and MCP, and removing `hero` leaves `pack` with 1 member (`slime`).
- **AC-4:** Given a saved asset `old_name` at hash `H` with tags `["hero", "ui"]`, when `conjure untag <prefix> ui`, `conjure untag <prefix> nonexistent`, and `conjure rename <prefix> new_name` run, then all three commands exit `0`, the asset still resolves at exact hash `H`, its tags are `["hero"]`, and `conjure ls` lists `new_name` without `old_name`.
- **AC-5:** Given two distinct assets `a1` and `a2` sharing identical pixel content under style card `C` (with `a1` tagged and in a set), plus an unreferenced style card `U`, when `conjure rm <a1>`, `conjure rm <card-C>`, and `conjure rm <card-U>` run, then `<a1>` is removed from listings, tags, sets, and provenance while `<a2>` still loads with verified pixels and the blob file remains until `conjure gc` reaps unreferenced blobs; `conjure rm <card-C>` exits `2` leaving `C` intact; and `conjure rm <card-U>` exits `0` removing `U`.
- **AC-6:** Given saved assets from one style card tagged `batch` (`tile#10`, `tile#2`) and an ordered set `custom` containing `[tile#10, tile#2]`, when `conjure export --out <dir1> --tag batch`, `conjure export --set custom --out <dir2>`, and MCP `conjure_export` with `tag: "batch"` and `set: "custom"` run, then `--tag` exports `tile#2` before `tile#10` (natural order), `--set` exports `tile#10` before `tile#2` (set order), `--out` succeeds in any flag position, and every exported PNG and manifest passes verification deterministically.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | `conjure export` or MCP `conjure_export` mixing hashes with `--tag`/`--set`, combining `--tag` and `--set`, matching 0 assets, or naming a nonexistent set | Exits `2` (or MCP `isError: true`) with an actionable error and writes no files | test |
| E-2 | `conjure export --tag <tag>` or `--set <set>` (CLI or MCP) matching assets from 2 different style cards | Exits `2` (or MCP `isError: true`) refusing mixed style cards and writes no files | test |
| E-3 | `conjure rename <prefix> "   "` or `conjure set add "   " <prefix>` (empty/whitespace name) | Exits `2` with an actionable validation error and mutates nothing | test |
| E-4 | `conjure rm` deleting the last remaining member of a set, or re-saving identical pixels with additional provenance | Empty set is cleaned up with no dangling member rows; re-save preserves hash/pixels and fills new provenance without wiping existing non-null fields | test |
| E-5 | `conjure rm`, `conjure untag`, `conjure rename`, `conjure show --meta`, or `conjure set add` with an unknown or ambiguous hash prefix | Exits `2` with an actionable error and leaves the store untouched | test |
| E-6 | Opening a legacy pre-0012 SQLite store (only `style_cards`, `assets`, `tags`, `asset_names` tables) | Migrates idempotently on open, preserves all existing records, reports `null` provenance on old assets, and supports all new operations | test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): `conjure-core` remains pure (`serde` only); shells (`conjure-cli`, `conjure-mcp`) hold no business logic.
- Zero new external crate dependencies (`docs/rules.md` §6).
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4): provenance records only non-secret metadata (never tokens, keys, or auth headers).
- Preserve backwards compatibility of existing store hashes, `conjure show <hash>` JSON, `conjure save` output JSON, `conjure ls` default output format, and existing workspace tests.
- All tests remain 100% deterministic and offline (`docs/rules.md` §9).
- Update `docs/reference/store.md`, `docs/reference/export.md`, `docs/reference/mcp.md`, and `README.md` in the same PR (`docs/rules.md` §11).

## Split
Part 4 of 9 of the 10× Conjure roadmap (Parts 1–3 merged in PRs #11–#13; this spec covers **Part 4 / Run `0012` only**):
1. **Part 1 — Run `0009-reliability-and-bugfix-pack` (merged PR #11):** Phase 0 bugfixes, collect-all-errors expansion, non-destructive 2D repair, concurrent non-blocking discovery, and HTTP client reuse.
2. **Part 2 — Run `0010-draw-spec-and-smart-verifier` (merged PR #12):** Pure deterministic `DrawSpec` layered pixel DSL (`sprite_draw`/`tileset_draw`), richer pixel-art verifier `DiagnosticCode`s (`verify_quality`), procedural offline generator, and agent DSL + opt-in quality repair loop.
3. **Part 3 — Run `0011-structured-gen-critique-and-bench` (merged PR #13):** Local HTTP structured JSON outputs (`response_format`/`seed`/`temperature`), grid self-critique repair loop, and `conjure bench` model reliability harness.
4. **Part 4 — Run `0012-provenance-and-library-ergonomics` (this spec):** Store generation provenance (`prompt`, `model`, `provider`, `repairs_used`, `parent_hash`, `spec_json`), natural numeric sorting, `sets` grouping, `untag`/`rename`/`delete`, and `--tag`/`--set` export selectors.
5. **Part 5 — Run `0013-studio-workbench-essentials`:** Desktop studio multi-select + batch sheet export, library pixel thumbnails, search/tag/delete controls, backdrop/grid/3×3 tile preview, session persistence, and detailed live event diagnostics.
6. **Part 6 — Run `0014-style-card-workbench-and-palette-swaps`:** Inline Style Card editor & fork/clone, `.hex`/`.gpl`/`.pal` palette import, and zero-cost palette swaps across core, export, CLI, MCP, and Studio.
7. **Part 7 — Run `0015-animations-autotiles-and-consistency-wall`:** First-class `AssetKind::Animation` + frame-coherent generation, autotile roles + `SeamMismatch` verifier, cohesive pack generator, Studio animation player, and Consistency Wall.
8. **Part 8 — Run `0016-engine-exporters`:** Godot 4 (`.tres` `TileSet`/`SpriteFrames` + `.png.import`), Aseprite JSON, Unity `.meta`, 1px tile extrusion & padding, and per-asset pivots.
9. **Part 9 — Run `0017-agent-grade-mcp-and-packaging`:** Typed `schemars` MCP tool schemas, PNG `ImageContent` visual feedback, MCP resources, tool parity, and cross-platform release packaging (`cargo-dist`).

## Open questions
None.
