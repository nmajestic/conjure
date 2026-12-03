# Spec: Local HTTP structured outputs, grid self-critique, and `conjure bench`

- **Run:** 0011-structured-gen-critique-and-bench
- **Type:** feat
- **Scale:** M
- **Issue:** none
- **Status:** approved

## Problem
Local model reliability on pixel-art specs is hard to maximize and measure:
1. Local OpenAI-compatible servers (Ollama, LM Studio, llama.cpp, vLLM) support `response_format`, `temperature`, and `seed` to enforce valid JSON and reproducible sampling, but Conjure sends only `model`, `messages`, and `stream: false`.
2. Even when a generated `CompactSpec` passes structural and quality checks, models never see the expanded pixel grid they produced and have no opportunity to spot silhouette or proportion flaws and refine them.
3. There is no built-in way to benchmark a local model or OpenCode provider across a consistent set of pixel-art requests and measure first-try pass rate, repair rate, fallback rate, quality-pass rate, and latency.

## Scope & Behavior
1. **Local HTTP structured chat options (`response_format`, `temperature`, `seed`):**
   - Local HTTP chat requests accept optional sampling and format controls: `response_format` (`json_object`), `temperature` (finite floating-point value), and `seed` (unsigned 64-bit integer).
   - Fields that are not set are omitted from the outbound JSON request body. No `Authorization` header is ever sent.
   - Model-backed asset and style card generation request `response_format: {"type": "json_object"}` by default when using the local HTTP backend.
   - If the local HTTP server rejects a request containing `response_format` with HTTP status `400` or `422`, Conjure automatically retries the same request once without `response_format` (preserving `temperature` and `seed`) and returns that response. Non-400/422 errors (e.g. `500`, `404`, connection errors) are returned without retrying.
   - The OpenCode backend accepts the same call options and ignores HTTP-only chat options without error.
2. **Opt-in grid self-critique pass:**
   - Asset generation supports an opt-in self-critique mode (disabled by default).
   - When enabled and an asset passes verification before fallback is engaged, Conjure renders each generated asset as a compact ASCII character grid (one character per pixel matching the palette index encoding) paired with a palette legend (symbol → color name + hex) and sends one follow-up critique turn asking the model to either approve (`{"approved": true}`) or return an improved `CompactSpec` JSON.
   - If the model replies with `{"approved": true}`, the verified asset is kept unchanged.
   - If the model replies with a revised `CompactSpec` that parses, expands, and passes verification (including quality verification when enabled), the revised asset replaces the initial asset.
   - If the critique reply fails to parse, fails to expand, or fails verification, Conjure keeps the already-verified initial asset so critique never regresses a passing result or triggers fallback.
   - Progress events report when self-critique starts and completes (approved, revised, or kept after rejected revision).
   - If the initial generation exhausts repairs and falls back deterministically, self-critique is skipped.
3. **CLI generation flags & `conjure bench` reliability harness:**
   - `conjure agent` accepts optional flags `--check-quality`, `--critique`, `--temperature <f32>`, and `--seed <u64>` and forwards them to generation.
   - New subcommand `conjure bench`:
     - Accepts `--model <id>` (required), `--provider <http|opencode>` / `--base-url <url>` (same backend selection rules as `conjure agent`), `--runs <n>` (positive integer, default `1`), `--check-quality`, `--critique`, `--temperature <f32>`, `--seed <u64>`, and `--json`.
     - Runs a built-in deterministic 4-case benchmark suite covering Conjure's starter cards and both asset kinds:
       1. `dungeon-sprite`: 16×16 sprite on `dungeon-16bit`
       2. `dungeon-tiles`: 3-tile 8×8 tileset on `dungeon-16bit`
       3. `gameboy-sprite`: 16×16 sprite on `gameboy-4color`
       4. `cozy-sprite`: 16×16 sprite on `cozy-pastel`
     - Repeats the suite `--runs` times (total `4 * runs` executions) and records per-case and aggregate metrics: `total_runs`, `first_try_passes` (`repairs_used == 0 && !used_fallback`), `non_fallback_passes` (`!used_fallback`), `quality_passes` (passes `verify_quality`), `fallback_count`, `avg_repairs`, and `avg_latency_ms` / `total_latency_ms`.
     - Prints a human-readable summary table to stdout by default, or a single structured JSON object when `--json` is passed.
     - Exits `0` when all benchmark runs complete; exits `2` on invalid arguments (e.g. missing `--model`, `--runs 0`, invalid `--temperature`) or fatal backend/transport errors.
4. **Documentation:**
   - Update `README.md` and `docs/architecture.md` to document HTTP structured output options, self-critique, the new `conjure agent` flags, and `conjure bench`.

## Non-goals
- Multimodal PNG/vision image upload in self-critique or MCP `ImageContent` (deferred to Part 9 / Run `0017`).
- Full JSON Schema (`type: "json_schema"`) grammar generation per request (only `type: "json_object"` is sent in this run).
- Store schema changes, generation provenance persistence, or desktop studio UI toggles for critique/quality/bench (Parts 4–5 / Runs `0012`–`0013`).
- External benchmark datasets, CSV export, or cloud/credentialed model endpoints (`docs/rules.md` §4).

## Acceptance criteria
- **AC-1:** Given a local mock HTTP server that captures outbound `/v1/chat/completions` request bodies, when asset generation runs with `temperature = 0.2` and `seed = 42`, then the outbound JSON body contains `"response_format": {"type": "json_object"}`, `"temperature": 0.2`, `"seed": 42`, and zero `Authorization` header; when `temperature` and `seed` are unset, those keys are omitted from the JSON body.
- **AC-2:** Given a local mock HTTP server that responds with HTTP `400` (or `422`) whenever the request body contains `"response_format"` and returns a valid `CompactSpec` JSON when `"response_format"` is absent, when generation runs, then the client automatically retries once without `"response_format"` (still preserving `"temperature"` and `"seed"` if set) and succeeds on attempt 0 with `repairs_used == 0` and `!used_fallback`; given a server returning HTTP `500`, the client does NOT retry and returns an error.
- **AC-3:** Given a valid 8×8 sprite request and a mock HTTP server that returns a valid `CompactSpec` on turn 1, when generation runs with `critique: true` and the server returns a valid revised `CompactSpec` on the critique turn, then the critique prompt sent to the model contains the expanded 8×8 character grid and palette legend, the returned asset matches the revised spec, `!used_fallback`, and progress events record the critique pass.
- **AC-4:** Given a valid 8×8 sprite request with `critique: true`, (a) when the mock server replies `{"approved": true}` on the critique turn, then the initial verified asset is returned unchanged; (b) when the mock server replies with invalid JSON or a spec that fails verification on the critique turn, then Conjure retains the already-verified initial asset (`!used_fallback`) instead of failing or regressing; and (c) when initial generation exhausts repairs and engages deterministic fallback, zero critique calls are made.
- **AC-5:** Given a local mock HTTP server serving valid specs (and optionally one spec requiring 1 repair turn), when `conjure bench --base-url <url> --model <id> --runs 2 --json` runs, then it exits `0`, executes all 8 runs (`4` built-in cases × `2` runs), and prints valid JSON containing all 4 case names (`dungeon-sprite`, `dungeon-tiles`, `gameboy-sprite`, `cozy-sprite`) plus accurate `total_runs`, `first_try_passes`, `non_fallback_passes`, `quality_passes`, `fallback_count`, `avg_repairs`, and non-negative latency metrics; without `--json`, it exits `0` and prints a readable table containing the same case names and summary totals.
- **AC-6:** Given `conjure agent <request.json> --base-url <url> --model <id> --check-quality --critique --temperature 0.1 --seed 7`, when run against a local mock HTTP server, then the outbound request includes `"temperature": 0.1` and `"seed": 7`, quality verification and self-critique both execute, and stdout prints the verified assets JSON with exit code `0`.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | `conjure bench` invoked with `--runs 0`, missing `--model`, or non-finite `--temperature` (`NaN` / `inf`) | Exits `2` with an actionable error message on stderr and makes zero HTTP calls | test |
| E-2 | Local HTTP server returns HTTP `400` on BOTH the initial `response_format` call and the retry without `response_format` | Does not loop; returns the retry's HTTP error after exactly 2 HTTP requests | test |
| E-3 | `critique: true` on a multi-tile tileset request (e.g. 2 tiles of 8×8) | Critique prompt renders each tile's grid labeled by tile index alongside the palette legend, and accepts either `{"approved": true}` or a revised `tileset`/`tileset_draw` spec | test |
| E-4 | `critique: true` with `check_quality: true` where the critique revision is structurally valid but fails `verify_quality` (e.g. all-transparent) | Revision is rejected and the already-verified initial asset is kept | test |
| E-5 | OpenCode backend called with `temperature`, `seed`, and `response_format` set | Ignores HTTP-only options without error and succeeds normally against stub `opencode` | test |
| E-6 | `conjure bench` when the mock server returns an unreachable/connection error or HTTP `500` | Exits `2` with the backend error reported on stderr | test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): `conjure-core` stays pure (`serde` only), `conjure-inference` depends on no Conjure crates, and `conjure-cli` holds no business logic (benchmark runner logic lives in `conjure-agent` or `conjure-cli` wiring over `conjure-agent`).
- Local-first, zero credentials (`docs/rules.md` §4): zero `Authorization` headers or cloud endpoints.
- Zero new external crate dependencies (`docs/rules.md` §6).
- Keep existing `conjure_inference::Client { base_url, model }` struct literals and `GenOpts::default()` / `Client::chat` callers backwards-compatible.
- All tests run deterministically offline against in-process mock HTTP servers / stub `opencode` binaries (`docs/rules.md` §9).
- Update `README.md` and `docs/architecture.md` in the same PR (`docs/rules.md` §11).

## Split
Part 3 of 9 of the 10× Conjure roadmap (Part 1 / Run `0009` merged PR #11; Part 2 / Run `0010` merged PR #12; this spec covers **Part 3 / Run `0011` only**):
1. **Part 1 — Run `0009-reliability-and-bugfix-pack` (merged PR #11)**
2. **Part 2 — Run `0010-draw-spec-and-smart-verifier` (merged PR #12)**
3. **Part 3 — Run `0011-structured-gen-critique-and-bench` (this spec):** Local HTTP structured JSON outputs (`response_format`/`seed`/`temperature`), grid self-critique repair pass, `conjure agent` generation flags, and `conjure bench` model reliability harness.
4. **Part 4 — Run `0012-provenance-and-library-ergonomics`:** Store generation provenance, natural numeric sorting, `sets` grouping, `untag`/`rename`/`delete`, and `--tag`/`--set` export selectors.
5. **Part 5 — Run `0013-studio-workbench-essentials`:** Desktop studio multi-select + batch sheet export, thumbnails, search/tag/delete, preview aids, session persistence, and detailed live event diagnostics.
6. **Part 6 — Run `0014-style-card-workbench-and-palette-swaps`:** Inline Style Card editor & fork/clone, palette import, and palette swaps.
7. **Part 7 — Run `0015-animations-autotiles-and-consistency-wall`:** `AssetKind::Animation`, autotiles + `SeamMismatch`, cohesive pack generator, animation player, and Consistency Wall.
8. **Part 8 — Run `0016-engine-exporters`:** Godot 4, Aseprite JSON, Unity `.meta`, tile extrusion/padding, and pivots.
9. **Part 9 — Run `0017-agent-grade-mcp-and-packaging`:** Typed `schemars` MCP schemas, PNG `ImageContent`, MCP resources, tool parity, and `cargo-dist` packaging.

## Open questions
None.
