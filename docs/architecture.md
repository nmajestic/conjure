# Conjure: architecture

How Conjure is built and why. The rules every change must follow are in
[rules.md](rules.md). Formats and behavior of each part are in
[reference/](reference/).

## Overview

```
style card ─┐
            ├─▶ conjure-agent ──model call──▶ conjure-inference ──▶ local server or OpenCode
request ────┘        │
                     ▼
              compact spec ──▶ conjure-core: expand ──▶ indexed assets ──▶ verify
                                                                            │
                                     fail: diagnostics back to the agent ◀──┤
                                     pass ──▶ conjure-store / conjure-export
```

Three shells drive the same libraries the same way: the CLI, the MCP server
and the desktop app.

## Crates

| Crate | What it does | Depends on |
|---|---|---|
| `conjure-core` | Style card (with optional `Style.notes`), `StyleCardRequest`, asset request, compact spec, assets, verifier, deterministic asset and offline style card generators, repair. Pure. | `serde` |
| `conjure-inference` | Model backends: a keyless OpenAI-compatible HTTP client with local server discovery, and an OpenCode CLI driver. | `reqwest`, `tokio` |
| `conjure-agent` | The generate → verify → repair loop for assets and model-backed style card generation. | core, inference |
| `conjure-store` | The project's `.conjure/` library: SQLite metadata and content-addressed pixel blobs. `asset_names(asset_hash, name)` keeps every name an asset was saved under; `list_assets` returns one row per (asset, name), and identical pixels under different names share one blob and one asset row. | core, `rusqlite`, `blake3` |
| `conjure-export` | Indexed PNG sheets and JSON manifests. | core, `png` |
| `conjure-cli` | The `conjure` command. | all libraries, mcp |
| `conjure-mcp` | MCP server exposing the same operations as tools. | all libraries, `rmcp`, `axum` |
| `conjure-app` | Rune desktop app: browse, preview, export, generate. | all libraries, `rune` |

## Stack

| Layer | Choice | Why |
|---|---|---|
| Language | Rust, edition 2024 | One language for core, CLI, MCP and UI. |
| UI | [Rune](https://github.com/anomalyco/rune), pinned git revision | GPU-rendered with wgpu, and it can render headlessly so the UI can be tested without a screen. |
| HTTP | `reqwest` + `tokio` | `rmcp` needs tokio anyway, and the app streams progress. |
| MCP | `rmcp` (official Rust SDK) | stdio and Streamable HTTP transports. |
| Storage | SQLite (`rusqlite`, bundled) + files | Metadata in SQLite, pixels as content-addressed files. |
| Hashing | BLAKE3 | Content addressing for assets, cards and blobs. |
| Images | `png` | Writes indexed color (`PLTE` + `tRNS`) directly, which the `image` wrapper can't. |
| Agent loop | Hand-rolled | No LLM framework; JSON reply, lenient parse, re-prompt on failure. |

## Assets and the compact spec

An asset is a grid of indices into its style card's palette (2 to 32 colors).
Palette fidelity is structural: an asset can't contain a color the palette
doesn't have. Color is applied only at export.

Models never write pixel arrays. They write a `CompactSpec`: either raw-row
specs (`sprite` / `tileset`) where rows of text have one character per pixel
(`0`–`9` for palette indices 0–9, `a`–`v` for 10–31), or layered `DrawSpec`s
(`sprite_draw` / `tileset_draw`) composed of drawing primitives and passes
(`fill`, `rect`, `ellipse`, `line`, `polygon`, `flood_fill`, `pixel`, `patch`,
`mirror_x`/`mirror_y`, `auto_shade`, `auto_outline`, `overlay`).

```json
{"type": "sprite", "rows": ["0110", "1221", "1221", "0110"]}
{"type": "tileset", "tiles": [["01", "10"], ["22", "22"]]}
{"type": "sprite_draw", "ops": [{"op": "ellipse", "cx": 8, "cy": 8, "rx": 6, "ry": 6, "color": 1}], "mirror_x": true, "auto_outline": true}
```

`conjure_core::expand` turns it into assets strictly. A wrong row length,
unknown character, invalid draw op, or index past the palette is an error
message the agent sends back to the model.

The verifier then checks the hard constraints: dimensions, pixel count,
palette range and asset count. Each failure is a typed `Diagnostic` with a
`DiagnosticCode`. An optional `verify_quality` pass checks pixel-art quality
and emits four additional `DiagnosticCode`s: `empty_asset`, `monochrome_asset`,
`duplicate_tile`, and `missing_outline`.

## The agent loop

`conjure_agent::generate` runs up to `max_repairs + 1` model calls (3 repairs
by default), passing `ChatOpts` (`response_format: json_object` by default when
`GenOpts.json_mode` is true, plus optional `temperature` and `seed`):

1. Send the system prompt and the request, asking for a compact spec as JSON.
2. Parse the reply leniently (code fences and surrounding text are tolerated).
   If it isn't valid JSON, say so and ask again.
3. Expand the spec. If expansion fails, send the error back and ask again.
4. Verify. If `GenOpts.check_quality` is enabled, `verify_quality` runs
   alongside the hard-constraint checks. If checks fail, send every diagnostic
   back and ask again.
5. Optional self-critique (`GenOpts.critique`, off by default): once an attempt
   passes verification before fallback, Conjure renders each generated asset as
   a compact ASCII character grid paired with a palette legend and sends one
   critique turn asking the model to reply either `{"approved": true}` or a
   revised `CompactSpec`. A revised spec is adopted only if it parses, expands,
   and passes the same verification checks; otherwise the already-verified
   initial asset is kept so critique never regresses a passing result.

If no attempt passes, the deterministic fallback takes over: `repair` on the
last expanded assets, or procedural offline generation (`conjure_core::generate`
with seed 0) if nothing ever expanded. Self-critique is skipped when fallback
runs. The result says how many repairs were used and whether the fallback ran.

Progress is reported as events: model call, spec parsed, verify failed,
repair turn, critique turn/approved/revised/kept, fallback engaged, passed. The
desktop app shows them live.

For repeatable model evaluation, `conjure_agent::bench` (exposed via
`conjure bench`) runs `default_bench_cases()`—four starter-card requests
covering sprites and tilesets (`dungeon-sprite`, `dungeon-tiles`,
`gameboy-sprite`, `cozy-sprite`)—and aggregates per-case and total first-try
passes, non-fallback passes, quality passes, fallback counts, average repairs,
and latency.

## Style cards and card generation

`Style` includes an optional `notes: Option<String>` field (omitted from JSON
when absent, keeping existing card hashes unchanged). When `notes` is present
and non-empty, `conjure_agent::generate` appends it to the asset system prompt.

`StyleCardRequest` carries a required `prompt` plus optional `palette_size`
(2–32) and positive `tile_size`, and powers two generation paths:

- **Offline (`conjure_core::generate_card`):** deterministically synthesizes a
  valid `StyleCard` from the request with zero network or subprocess calls.
- **Model-backed (`conjure_agent::generate_card`):** runs up to
  `max_repairs + 1` model calls (`http` or `opencode`), leniently parses and
  validates the returned `StyleCard` JSON (including requested `palette_size`
  and `tile_size`), emits the same progress events on repair turns, and returns
  an actionable error without a dummy fallback if repairs are exhausted.

## Model backends

Conjure never runs a model and never holds a credential. It has two
backends, both exposing `chat` and `chat_with_opts(&messages, &ChatOpts)`
(`response_format`, finite `temperature`, `seed`):

- **HTTP:** a keyless OpenAI-compatible client (`Client::chat_with_opts`) for
  local servers. It never sends an `Authorization` header and times out after
  180 seconds. Unset `ChatOpts` fields are omitted from the request body; when
  `ResponseFormat::JsonObject` is set (`{"type": "json_object"}`) and a server
  rejects the request with HTTP `400` or `422`, the client automatically retries
  once without `response_format` (preserving `temperature` and `seed`). Other
  error statuses are returned without retrying. Discovery probes Ollama
  (`11434`), LM Studio (`1234`), llama.cpp (`8080`) and vLLM (`8000`) on
  localhost and reads `/v1/models`. Any other OpenAI-compatible server works
  through `--base-url`.
- **OpenCode:** runs `opencode run --format json --archived --model <id>
  --agent conjure --standalone` as a subprocess, killed after 180 seconds, and
  reads the reply from its JSON output. OpenCode owns all auth, and accepts
  `ChatOpts` while ignoring HTTP-only options (`response_format`,
  `temperature`, `seed`). Each repair turn resends the whole conversation, since
  runs are stateless. The binary can be overridden with `CONJURE_OPENCODE_BIN`.

The `conjure` OpenCode agent is defined in `.opencode/opencode.json` with every
tool denied. `conjure-inference` embeds that file at compile time and passes it
inline via `OPENCODE_CONFIG_CONTENT` alongside `--standalone`, so the OpenCode
backend works from any project directory without writing files or modifying a
user's own OpenCode configuration.

## The desktop app at runtime

Rune owns the UI thread. A background thread runs a tokio runtime for
generation. The UI sends commands over a channel, and generation events come
back as state updates. Cancelling aborts the running task. Details:
[reference/desktop-app.md](reference/desktop-app.md).

## Decisions

| Date | Decision |
|---|---|
| 2026-11-16 | Indexed pixels plus a palette as the canonical asset form. |
| 2026-11-16 | Models emit a compact text spec, not raw index arrays. |
| 2026-11-16 | `reqwest` + `tokio` for HTTP. |
| 2026-11-16 | Hand-rolled agent loop instead of an LLM framework (Rig). |
| 2026-11-16 | OpenCode CLI as a second backend, so hosted models work without Conjure touching a key. |
| 2026-11-16 | Project-local `.conjure/` library, content-addressed and immutable. |
| 2026-11-16 | Indexed PNG export with palette index 0 transparent. |
| 2026-11-18 | Desktop app uses the crates in-process (not as an MCP client); Linux first. |

## Risks

- **Rune is pre-release.** Its API may change. It is pinned to one revision and
  used only by `conjure-app`.
- **Local models vary in quality.** Mitigated by bounded repair turns and the
  deterministic fallback.
- **The app needs a GPU.** The CLI and MCP server don't, and the app's tests
  run headlessly (on a software Vulkan driver when there's no GPU).
