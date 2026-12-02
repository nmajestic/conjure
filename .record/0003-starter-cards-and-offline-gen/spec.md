# Spec: Starter style cards, editable HTTP endpoint, auto-discovery, and offline placeholder generation

- **Run:** 0003-starter-cards-and-offline-gen
- **Type:** feat
- **Scale:** M
- **Issue:** none
- **Status:** approved

## Problem
Opening a brand-new or empty project in the Conjure desktop studio still hits two immediate usability dead-ends:
1. An empty `.conjure/` store has zero style cards and the desktop app offers no way to add one, so users cannot run generation without dropping to the CLI to hand-author JSON.
2. Model setup in Generate has multiple friction points: the HTTP server URL is read-only (preventing custom local ports from being configured or discovered), switching to OpenCode erases the HTTP server URL when switching back, discovered models are not automatically selected when none is chosen, and users with no local LLM or OpenCode configured get a terse dead-end with no setup instructions and no way to test the end-to-end Generate → Save → Preview → Export workflow offline.

## Scope & Behavior
1. **Built-in starter style cards:**
   - Conjure provides a deterministic built-in catalog of 3 valid starter style cards covering distinct pixel-art styles (`dungeon-16bit`, `gameboy-4color`, and `cozy-pastel`), each passing style card validation.
   - The desktop studio's Library sidebar displays one-click buttons to add any starter style card to the active project.
   - Clicking a starter card button saves that card into the active `.conjure/` store, refreshes the library, selects the card in the Library sidebar, and sets it as Generate's active style card. Re-adding a starter card that already exists in the store is idempotent (no duplicate card row) and selects the existing card.
2. **Three explicit generation providers (`http`, `opencode`, `offline`):**
   - Generate offers three provider options: **HTTP**, **OpenCode**, and **Offline**.
   - Switching from HTTP to OpenCode or Offline and back to HTTP preserves the configured HTTP server URL instead of clearing it.
   - **Offline** requires no external model server or OpenCode installation. When Offline is selected and idle, **run** is enabled; running completes immediately with deterministic verified placeholder assets matching the chosen style card, asset name, sprite/tileset kind, and dimensions, clearly notes that deterministic placeholders were generated, and makes them ready to save with one click just like model-generated assets.
3. **Editable HTTP server URL and auto-discovery:**
   - When the HTTP provider is selected, Generate displays an editable single-line server URL field (defaulting to `http://localhost:11434/v1`) instead of static text.
   - Clicking **refresh models** probes the configured HTTP server URL (when non-empty) alongside the standard local server URLs and OpenCode.
   - When discovery finishes with no model currently selected and the provider is not Offline, Generate automatically selects the first discovered HTTP model (preferring a model from the configured HTTP server URL if present), or the first discovered OpenCode model if no HTTP models were found, updates the active provider/URL/model accordingly, and clears any stale empty-discovery note. If Offline is selected when discovery completes, Offline stays selected.
4. **Actionable setup guidance:**
   - When discovery finds 0 HTTP models and 0 OpenCode models and Generate is on HTTP or OpenCode, Generate displays concrete setup instructions covering: starting a local OpenAI-compatible server (Ollama or LM Studio) and clicking **refresh models**, configuring OpenCode, or switching to **Offline** for immediate placeholder generation.

## Non-goals
- Custom style card form editor or JSON file import UI (planned for a later run).
- Previewing pending generated assets in the center canvas before saving (planned for a later run).
- Adding a free-text prompt brief field to asset requests (planned for a later run).
- Multi-select asset sheet export in the desktop app (planned for a later run).
- Cloud model endpoints, API keys, or authentication headers (explicitly forbidden by Conjure's local-first, zero-credentials rule).
- New CLI or MCP subcommands for starter cards.

## Acceptance criteria
- **AC-1:** Given Conjure's built-in starter style card catalog, when queried, then it returns 3 distinct starter cards (`dungeon-16bit`, `gameboy-4color`, `cozy-pastel`), each with a non-empty name, unique id, positive grid tile size, and 2–32 unique valid hex palette colors passing style card validation.
- **AC-2:** Given a project open in the desktop studio with 0 style cards, when the user clicks a starter card button in the Library sidebar, then that card is saved to `.conjure/`, appears in the Library card list with its palette swatches, becomes the selected Library card, and becomes Generate's active style card.
- **AC-3:** Given Generate is on the HTTP provider with server URL `http://localhost:1234/v1`, when the user switches to OpenCode or Offline and switches back to HTTP, then the HTTP server URL remains `http://localhost:1234/v1`.
- **AC-4:** Given a local OpenAI-compatible HTTP server serving `/models` on a custom non-default port, when the user enters that server's URL in Generate's HTTP server URL input and clicks **refresh models**, then discovery queries that URL and lists its model(s) in Generate's model list.
- **AC-5:** Given Generate has no model selected and is not on Offline, when model discovery finds one or more HTTP models (or, if none, one or more OpenCode models), then Generate automatically selects the first discovered model (preferring the configured HTTP URL when matched), sets its provider and URL, and clears any empty-discovery note; when Generate is on Offline during discovery, Offline remains selected.
- **AC-6:** Given model discovery finds 0 HTTP models and 0 OpenCode models, when Generate is viewed on HTTP or OpenCode, then Generate displays actionable setup guidance mentioning local HTTP servers (Ollama/LM Studio), OpenCode, and the Offline provider, while keeping **run** disabled when no HTTP server URL or model is available.
- **AC-7:** Given a project with a style card selected and Generate on the Offline provider with an asset name (sprite or tileset), even with 0 HTTP models and 0 OpenCode models available, when the user clicks **run**, then **run** is enabled and succeeds immediately without any network or OpenCode call, marks the result as deterministic placeholders, produces verified assets matching the requested name, style card, kind, and dimensions (identical across repeated runs for the same request), and clicking **save** writes them to `.conjure/` and lists them in the Library.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | User clicks a starter card button that is already saved in the active `.conjure/` store | No duplicate style card row is created in the store or Library; the existing card is selected and synced to Generate | test |
| E-2 | User clicks **refresh models** while the HTTP server URL input is empty, whitespace-only, or points to an unreachable local port | Discovery does not crash or hang, still probes standard local URLs and OpenCode, and shows setup guidance if nothing responds | test |
| E-3 | User clicks **run** in Offline mode without a selected style card or with an empty asset name | Shows the global notice `"select a style card first"` or `"name is required"` and produces no assets | no test |
| E-4 | User switches projects via **open folder** while an Offline generation result is pending | Pending result and generation state reset to idle for the new project (covered by Run `0002` AC-3) | no test |

## Constraints
- Local-first and zero-credentials (`docs/rules.md` §4): Conjure never asks for, stores, or sends API keys, tokens, or `Authorization` headers, even when using a custom HTTP server URL.
- Core purity (`docs/rules.md` §2): starter style card definitions have zero I/O, zero async/UI dependencies, and no panics.
- Determinism (`docs/rules.md` §2, §9): Offline placeholder generation and all automated tests remain 100% deterministic and offline (using in-process mock servers / stubs, never real models or the public network).
- Existing desktop acceptance tests (including `no_model_state_disables_run` and `generate_with_httpmock_streams_events_and_saves`) remain passing.

## Split
Not split (vertical slice 3 of the desktop usability roadmap; custom style card creator, preview-before-save, prompt briefs, and multi-select export stay in subsequent runs).

## Open questions
