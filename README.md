# Conjure

> **Describe your game's look once (palette, grid, style) and Conjure's agent generates, validates and manages a whole consistent pixel-art set.**

Pixel art is easy to generate once and hard to generate consistently. Conjure
treats it as a contract, not a prompt: **spec → generate → validate → repair →
ship**. Every asset is checked against your style card, and the same request
and seed always give the same result.

Conjure is local-first and never handles API keys. It drives a local
OpenAI-compatible server (Ollama, LM Studio, llama.cpp, vLLM) or the OpenCode
CLI, which owns any credentials.

## Status

Early development. Everything below is built and tested.

| Milestone | What it added |
|---|---|
| 1a | Pure engine and verifier: style cards, indexed assets, deterministic generator, repair. |
| 1b | Model loop: the model writes a compact text spec, Conjure expands and verifies it, with up to 3 repair turns and then a deterministic fallback. |
| 1c | OpenCode as a model provider. |
| 2 | Project library (`.conjure/`: SQLite and content-addressed files) and indexed PNG + manifest/engine export (`conjure`, Godot 4, Aseprite, Unity) with extrusion, padding, and per-asset pivots. |
| 3 | MCP server with 15 tools over the same operations. |
| 4 | Linux desktop app: library browser (thumbnails, search, tags, multi-select), pixel-exact preview (backdrops, grid, 3×3 tile, Consistency Wall, inline Animation Player), inline Style Card editor/fork, `.hex`/`.gpl`/`.pal` palette import, zero-cost palette swaps, batch export, session persistence, and live generation (`sprite`, `tile` with autotile seam checks, `animation`) with quality/critique toggles and diagnostics. |

Planned: packaging.

## Quick start

```sh
cargo test --workspace
cargo run -p conjure-cli -- --help
```

Generate placeholder tiles from the demo request without a model, then
validate them:

```sh
cargo run -p conjure-cli -- generate examples/demo/request.json 42 > /tmp/assets.json
cargo run -p conjure-cli -- validate examples/demo/request.json /tmp/assets.json
```

Save them to a library, export a sheet, and open the app:

```sh
cargo run -p conjure-cli -- init
cargo run -p conjure-cli -- save examples/demo/request.json /tmp/assets.json
cargo run -p conjure-cli -- export <hash-prefix> --out build/
cargo run -p conjure-app
```

Generate with a model, through OpenCode (works from any directory) or a local server:

```sh
cargo run -p conjure-cli -- models
cargo run -p conjure-cli -- agent examples/demo/request.json --provider opencode --model <provider/model>
cargo run -p conjure-cli -- agent examples/demo/request.json --base-url http://localhost:11434/v1 --model <model>
```

On Linux, the desktop app needs `libxkbcommon-dev` to build.

## Commands

```
conjure generate <request.json> <seed>
conjure expand <request.json> <spec.json>
conjure validate <request.json> <assets.json>
conjure repair <request.json> <assets.json>
conjure models
conjure agent <request.json> --base-url <url> --model <id> [--prompt <text>] [--reference <assets.json>]... [--from-assets <assets.json> --refine <text>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
conjure agent <request.json> --provider opencode --model <id> [--prompt <text>] [--reference <assets.json>]... [--from-assets <assets.json> --refine <text>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
conjure pack <pack.json> --base-url <url> --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
conjure pack <pack.json> --provider opencode --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
conjure bench --base-url <url> --model <id> [--runs <n>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>] [--json]
conjure bench --provider opencode --model <id> [--runs <n>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>] [--json]
conjure card-generate <prompt> --base-url <url> --model <id> [--palette-size <2-32>] [--tile-size <WxH>]
conjure card-generate <prompt> --provider opencode --model <id> [--palette-size <2-32>] [--tile-size <WxH>]
conjure card-generate <prompt> --provider offline [--palette-size <2-32>] [--tile-size <WxH>]
conjure init
conjure save <request.json> <assets.json> [--provenance <file.json>] [--prompt <text>] [--model <id>] [--provider <name>] [--repairs-used <n>] [--parent-hash <hash-or-prefix>] [--spec <file.json>]
conjure save-card <card.json>
conjure palette import <file> [--card <prefix>] [--as-swap <name>]
conjure ls [--tag <tag>] [--set <name>]
conjure show <hash-or-prefix> [--meta]
conjure pivot <hash-or-prefix> (<x,y>|top-left|center|bottom-center|--clear)
conjure export [<hash-or-prefix>...] [--tag <tag>] [--set <set-name>] [--layout strip_horizontal|grid] [--columns <n>] [--scale <1-16>] [--extrude <0-4>] [--padding <0-16>] [--format conjure|godot|aseprite|unity] [--palette-swap <name-or-card-prefix-or-file>] --out <dir>
conjure tag <hash-or-prefix> <tag>
conjure untag <hash-or-prefix> <tag>
conjure rename <hash-or-prefix> <new-name>
conjure rm <hash-or-prefix>
conjure sets
conjure set add <name> <hash-or-prefix>...
conjure set rm <name> <hash-or-prefix>...
conjure gc
conjure mcp [--root <path>] [--http 127.0.0.1:9711]
```

`validate` prints a JSON report and exits 0 on pass and 1 on failure. `save`
exits 1 and prints the report if verification fails. Any other error exits 2.
Defaults are a horizontal strip at scale 1, and mixed-size sets are refused
because strips need equal heights and grids need uniform tiles. Identical
pixels saved under different names keep every name, so `ls` shows one row per
name. `bench` runs the 4-case starter-card suite (`dungeon-sprite`,
`dungeon-tiles`, `gameboy-sprite`, `cozy-sprite`) `--runs` times (default `1`)
and prints a summary table (or structured JSON with `--json`).

## Layout

| Path | What it is |
|---|---|
| `crates/conjure-core/` | Pure engine: style card, request, compact spec, assets, verifier, generator, repair. |
| `crates/conjure-inference/` | Model backends: local OpenAI-compatible servers and the OpenCode CLI. |
| `crates/conjure-agent/` | The generate → verify → repair loop. |
| `crates/conjure-store/` | The `.conjure/` library. |
| `crates/conjure-export/` | Indexed PNG and JSON manifest export. |
| `crates/conjure-cli/` | The `conjure` command. |
| `crates/conjure-mcp/` | MCP server. |
| `crates/conjure-app/` | Rune desktop app. |
| `examples/demo/` | A dungeon tileset request: three 8×8 tiles, six colors. |
| `.agents/skills/` | Vendored Specflow workflow skills (linked to `.claude/skills` and `.opencode/skills`). |
| `scripts/` | Skill sync and validation scripts (`sync-skills.sh`, `check-skills.sh`). |

## Docs

- [Product](docs/product.md): what Conjure is for and who it's for.
- [Architecture](docs/architecture.md): how it's built and why.
- [Rules](docs/rules.md): the rules every change follows.
- Reference: [store](docs/reference/store.md), [export](docs/reference/export.md),
  [MCP server](docs/reference/mcp.md), [desktop app](docs/reference/desktop-app.md).
- [AGENTS.md](AGENTS.md): how changes are made (the Specflow workflow).
