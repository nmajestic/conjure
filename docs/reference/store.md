# Reference: the store

`conjure-store` keeps a project's style cards and verified assets in a
`.conjure/` folder, like `.git`. Records are immutable and content-addressed:
the hash is the version.

## Finding the store

Commands look for `.conjure/` in the current directory and then each parent,
and use the nearest one. `conjure init` creates it in the current directory.
`conjure save` and `conjure save-card` also create it there if none is found.
Every other command fails with `no .conjure/ found (run conjure init)`.

`.conjure/` is project data and is not git-ignored by default, so a project
can commit its library. `blobs/` can grow large.

## Layout

```
.conjure/
  conjure.sqlite   # metadata
  blobs/
    <blake3-hex>   # raw palette indices of one asset, nothing else
```

A blob holds only the pixel indices. Width, height and palette live in
SQLite, so assets with identical indices share one blob even if their sizes
or style cards differ.

## Hashes

All hashes are BLAKE3, written as lowercase hex.

| Hash | Over |
|---|---|
| Style card | `conjure-card-v1\0` (16 bytes), then the card's compact JSON |
| Asset | `conjure-asset-v1` (16 bytes), the style card's `id` length as u32 little-endian, the `id` bytes, width as u32 LE, height as u32 LE, then the pixel indices |
| Blob | The pixel indices only; this is the blob's file name |

The asset hash uses the style card's `id` field, not the card's hash. Names,
tags and save times are not part of any hash, so renaming or re-saving never
changes one.

## Schema

SQLite in WAL mode with foreign keys on and a 5-second busy timeout.

```sql
CREATE TABLE style_cards(
  hash TEXT PRIMARY KEY,   -- card hash
  id TEXT NOT NULL,        -- StyleCard.id
  name TEXT NOT NULL,
  json TEXT NOT NULL,      -- full StyleCard JSON
  saved_at INTEGER NOT NULL
);

CREATE TABLE assets(
  hash TEXT PRIMARY KEY,   -- asset hash
  style_card_hash TEXT NOT NULL REFERENCES style_cards(hash),
  name TEXT NOT NULL,      -- request name, or "<name>#<i>" for tiles/animations
  kind TEXT NOT NULL,      -- "sprite", "tile", or "animation"
  width INTEGER NOT NULL,
  height INTEGER NOT NULL,
  blob_hash TEXT NOT NULL, -- file name under blobs/
  saved_at INTEGER NOT NULL
);

CREATE TABLE asset_animations(
  asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE,
  fps INTEGER NOT NULL,
  looping INTEGER NOT NULL
);

CREATE TABLE tags(
  asset_hash TEXT NOT NULL REFERENCES assets(hash),
  tag TEXT NOT NULL,
  PRIMARY KEY(asset_hash, tag)
);

CREATE TABLE asset_provenance(
  asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE,
  prompt TEXT,
  model TEXT,
  provider TEXT,
  repairs_used INTEGER,
  parent_hash TEXT,
  spec_json TEXT
);

CREATE TABLE sets(
  name TEXT PRIMARY KEY,
  created_at INTEGER NOT NULL
);

CREATE TABLE set_members(
  set_name TEXT NOT NULL REFERENCES sets(name) ON DELETE CASCADE,
  asset_hash TEXT NOT NULL REFERENCES assets(hash) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  PRIMARY KEY(set_name, asset_hash)
);

CREATE TABLE asset_pivots(
  asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE,
  x INTEGER NOT NULL,
  y INTEGER NOT NULL
);
```

`saved_at` is Unix seconds and is metadata only.

## Saving

1. The style card must be valid and every asset must pass `verify_request`.
   Every asset must reference the request's style card `id`. If anything
   fails, nothing is written.
2. Each blob is written to a temporary file and renamed into place. An
   existing blob whose contents don't match its hash is rewritten.
3. The card and asset rows are inserted in one transaction with
   `INSERT OR IGNORE`. Saving identical content again changes nothing,
   including `saved_at`.

Saving a style card alone (`conjure save-card` / `conjure_save_card`) validates
the card and inserts only the `style_cards` row with `INSERT OR IGNORE`,
writing nothing on failure.

A `StyleCard` may also carry an optional `swaps` map (`name -> palette`,
omitted from JSON when empty) for zero-cost palette swaps without re-generating
assets.

## Palette import

`conjure palette import <file> [--card <prefix>] [--as-swap <name>]` imports
`.hex` (Lospec-style hex lines), `.gpl` (GIMP Palette), or `.pal` (JASC-PAL)
palettes:

- Duplicate colors are deduplicated in order.
- A non-colliding transparent slot is synthesized at index `0` (choosing a
  transparent color not present in the imported palette) so pixel index `0`
  remains transparent.
- Without `--card`, prints the parsed palette entries as JSON without modifying
  `.conjure/`; with `--card <prefix>`, saves a new content-addressed copy of
  the target card with its base palette replaced (or adds/updates `swaps.<name>`
  when `--as-swap <name>` is given, leaving the original card untouched).

Pixels are never updated in place. A changed asset is a new row with a new
hash. Names aren't unique; listings show the name and a short hash, sorted in
natural numeric order (e.g. `tile#2` before `tile#10`).

## Loading

Loading an asset reads its blob and checks it against the stored blob hash. A
missing or corrupt blob is an error, never silently wrong pixels.

## Hash prefixes

Commands accept a full hash or a prefix of at least 8 hex characters (case
doesn't matter). A prefix matching nothing or more than one record is an
error.

## Garbage collection

`conjure gc` deletes blobs no asset references, but only ones older than one
hour, so a save in progress is never cut short. Files in `blobs/` that aren't
named like a hash are left alone. It prints how many blobs it removed and
kept.

## Commands

| Command | Does | Output |
|---|---|---|
| `conjure init` | Creates `.conjure/` in the current directory | nothing |
| `conjure save <request.json> <assets.json> [--provenance <file.json>] [--prompt <text>] [--model <id>] [--provider <name>] [--repairs-used <n>] [--parent-hash <hash-or-prefix>] [--spec <file.json>]` | Verifies, then saves the card, assets, and optional provenance (auto-creating a set for multi-asset saves) | `{"card_hash", "asset_hashes"}` JSON; on failed verification, the `ValidationReport` JSON and exit code 1 |
| `conjure save-card <card.json>` | Validates, then saves the style card | `{"card_hash"}` JSON |
| `conjure ls [--tag <tag>] [--set <name>]` | Lists cards and assets, optionally filtered by tag and/or set, in natural numeric order (or set order when `--set` is given) | text listing with short hashes |
| `conjure show <hash-or-prefix> [--meta]` | Prints one card or asset, or its `AssetMeta` (metadata, tags, sets, provenance, `AnimationMeta` `animation`, and optional `pivot` `{"x", "y"}` when present) with `--meta` | its JSON |
| `conjure pivot <hash-or-prefix> (<x,y>\|top-left\|center\|bottom-center\|--clear)` | Sets or clears an asset's pivot point | the resolved asset hash |
| `conjure tag <hash-or-prefix> <tag>` | Adds a tag to an asset | nothing |
| `conjure untag <hash-or-prefix> <tag>` | Removes a tag from an asset | nothing |
| `conjure rename <hash-or-prefix> <new-name>` | Renames an asset (without changing its hash) | nothing |
| `conjure rm <hash-or-prefix>` | Deletes an asset or an unreferenced style card (refuses cards still referenced by assets) | nothing |
| `conjure sets` | Lists all sets with asset counts | text listing |
| `conjure set add <name> <hash-or-prefix>...` | Adds assets to a set (creates the set if needed) | nothing |
| `conjure set rm <name> <hash-or-prefix>...` | Removes assets from a set | nothing |
| `conjure gc` | Removes old unreferenced blobs | counts |

Any other error prints `error: <message>` and exits with code 2.
