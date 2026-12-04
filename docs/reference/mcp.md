# Reference: MCP server

`conjure-mcp` exposes Conjure's operations as MCP tools, so any agent can use
Conjure's contract: generate pixels however it likes, then validate, repair,
save and export through Conjure. It is a shell over the same crates the CLI
uses and adds no logic of its own.

## Running it

```
conjure mcp                           # stdio, project root = current directory
conjure mcp --root <path>             # stdio, explicit project root
conjure mcp --http 127.0.0.1:9711     # Streamable HTTP on loopback
```

The `conjure-mcp` binary takes the same flags.

- stdio is the default. No port is opened unless `--http` is given.
- `--http` accepts only `127.0.0.1` or `::1`. Any other address is refused.
- There is no token or other auth. The server is local only.
- The store is found from the project root the same way as the CLI.

## Tools

Inputs and outputs are JSON using Conjure's own types (`StyleCard`,
`AssetRequest`, `Asset`, `CompactSpec`, `ValidationReport`, `Dimensions`).
`AssetRequest` supports `sprite`, `tile` (with optional `AutotileLayout`:
`seamless` or `grid_3x3`, verified for `SeamMismatch`), and `animation` (`size`,
`frames`, `fps`, `looping`), plus an optional `prompt` string on
`conjure_generate` and `conjure_generate_seeded`.

### Check and transform (no model, no store)

| Tool | Input | Output |
|---|---|---|
| `conjure_validate_card` | `style_card` | `{"ok": true}` or `{"ok": false, "error"}` |
| `conjure_validate` | `request`, `assets` | `ValidationReport`, or `{"ok": false, "error"}` if the request's style card is invalid |
| `conjure_expand` | `request`, `spec` | `{"assets"}`, or `{"error"}` if the spec is rejected |
| `conjure_repair` | `request`, `assets` | `{"assets", "verify"}`: the repaired set and its report |
| `conjure_generate_seeded` | `request`, `seed` | `{"assets"}` from the deterministic generator |

### Generate

| Tool | Input | Output |
|---|---|---|
| `conjure_models` | none | `{"local_servers": [{"base_url", "models"}], "opencode_models", "opencode_error"}` |
| `conjure_generate` | `request`, `provider` (`http` or `opencode`), `model`, `base_url` (http only, required), `max_repairs` (optional), `reference_hashes` (optional), `refine_from` (optional), `refine_instruction` (optional) | `{"assets", "repairs_used", "used_fallback", "spec_json"?}` |
| `conjure_generate_card` | `prompt`, `provider` (`http`, `opencode`, or `offline`), `model` (required for `http`/`opencode`; refused for `offline`), `base_url` (required for `http`; refused for `opencode`/`offline`), `palette_size` (optional, `2..=32`), `tile_size` (optional, `{"w", "h"}`), `max_repairs` (optional) | `{"style_card", "repairs_used"}` |

`conjure_models` succeeds with empty lists when nothing is running. A missing
OpenCode binary shows up in `opencode_error`, not as a failed call.

### Store and export

| Tool | Input | Output |
|---|---|---|
| `conjure_init` | `root` (optional; relative paths are under the server's root) | `{"path"}` of the created `.conjure/` |
| `conjure_save` | `request`, `assets` | `{"card_hash", "asset_hashes"}` (persisting `asset_animations` for `animation` requests), or the `ValidationReport` if verification fails |
| `conjure_save_card` | `style_card` | `{"card_hash"}`, or `{"ok": false, "error"}` if card validation fails |
| `conjure_list` | `tag` (optional), `set` (optional) | `{"cards", "assets"}` summaries, never pixel data |
| `conjure_show` | `hash` (full or a unique prefix of 8+ hex characters) | the card or asset JSON |
| `conjure_set_pivot` | `hash` (full or unique 8+ hex prefix), `pivot` (optional: preset string `"top-left"` / `"center"` / `"bottom-center"`, `{"x", "y"}` object, or `null`/omitted to clear) | `{"hash", "pivot"}` (where `pivot` is `{"x", "y"}` or `null` when cleared) |
| `conjure_export` | `hashes` (optional), `tag` (optional), `set` (optional), `layout` (`strip_horizontal` or `grid`), `columns` (grid only), `scale`, `extrude` (optional, `0..=4`), `padding` (optional, `0..=16`), `format` (optional: `conjure`, `godot`, `aseprite`, `unity`), `palette_swap` (optional) | `{"png_base64", "manifest"}` for `conjure` (including `manifest.animation` for animation assets), or `{"png_base64", "format", "files"}` for engine formats |

Unlike `conjure save` and `conjure save-card`, `conjure_save` and
`conjure_save_card` never create a store. Call `conjure_init` first.

`conjure_export` returns the PNG inline as base64 and never writes a file.
A PNG over 8 MiB is refused. Export rules are in [export.md](export.md).

## Errors

- **Invalid input or a failed operation** (bad JSON, unknown provider,
  `base_url` given for `opencode` or `offline`, `model` given for `offline`,
  invalid `palette_size` or `tile_size`, ambiguous prefix, missing store,
  oversize export, a model call that fails or times out, or exhausted style card
  repairs): a tool result with `isError: true` and the same message the CLI
  would print.
- **A contract check that fails** (invalid card on `conjure_validate_card` or
  `conjure_save_card`, rejected spec, verification failure): a normal result
  containing the report or error. These are answers, not errors.
- For asset generation (`conjure_generate`), the model fallback happens inside
  the agent loop, never in the MCP layer; it shows up as `used_fallback: true`.
  Style card generation (`conjure_generate_card`) has no fallback and returns
  `isError: true` if repairs are exhausted.

## Boundaries

- No tool runs arbitrary commands.
- No tool writes outside `.conjure/`.
- No tool returns the agent's prompt; callers use `conjure_generate`,
  `conjure_generate_card`, or `conjure_expand`.
- The only network access is `conjure_models`, `conjure_generate`, and
  `conjure_generate_card` (`http` or `opencode`), all local (`offline` makes
  no network or subprocess calls).

## Using it from OpenCode

The committed `.opencode/opencode.json` does not enable this server, because
starting `cargo run` on every OpenCode launch would be surprising. To enable
it yourself, add:

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "servers": {
      "conjure": {
        "type": "local",
        "command": ["cargo", "run", "-q", "-p", "conjure-mcp", "--", "--root", "/path/to/project"]
      }
    }
  }
}
```

When `conjure_generate` uses the OpenCode provider, it starts a second
OpenCode process with `--agent conjure`, which has every tool denied, so it
can't call back into the MCP server.
