# Spec: OpenCode backend works from any project directory

- **Run:** 0001-opencode-any-project
- **Type:** feat
- **Scale:** S
- **Issue:** none
- **Status:** approved

## Problem
Users running Conjure (CLI, MCP server, or desktop app) with the OpenCode model provider outside the Conjure source repository cannot generate assets, because OpenCode currently relies on finding the tool-less `conjure` agent configuration by walking upward from the working directory inside this repository. This blocks solo developers from using OpenCode in their own game project folders.

## Scope & Behavior
1. Running OpenCode-backed generation from any working directory — including an empty folder outside this repository, a read-only folder, or a folder containing the user's own unrelated OpenCode configuration — succeeds using Conjure's tool-less `conjure` agent policy.
2. Conjure never creates, modifies, or leaves behind files in the user's working directory during or after an OpenCode run (whether it succeeds, fails, or times out).
3. OpenCode is invoked with every tool permission denied (matching the current tool-less `conjure` agent contract), and Conjure never reads, stores, or injects API keys or credential variables.
4. OpenCode model discovery returns the models reported by the OpenCode CLI identically from any working directory without creating or modifying files in the working directory.
5. Documentation that currently states the OpenCode backend only works from inside this repository is updated to reflect that it works from any directory.

## Non-goals
- Desktop app project folder picker, editable HTTP base URL, or offline placeholder mode (Milestone 5, Part 2).
- Starter style card presets, in-app style card creator/import, or `save_card` CLI/MCP commands (Milestone 5, Part 3).
- Adding new model providers, cloud endpoints, or credential management.
- Modifying, merging, or writing into a user's existing OpenCode configuration files.

## Acceptance criteria
- **AC-1:** Given a working directory outside the Conjure repository containing no OpenCode configuration files, when OpenCode-backed generation runs with a valid request and model, then OpenCode is invoked with Conjure's tool-less `conjure` agent configuration (all tool permissions denied), returns the generated text output, and 0 files are created or modified in the working directory.
- **AC-2:** Given a working directory outside the Conjure repository containing a user's own `.opencode/opencode.json` that does not define a `conjure` agent, when OpenCode-backed generation runs, then generation succeeds with Conjure's tool-less `conjure` agent configuration and the user's `.opencode/opencode.json` remains byte-for-byte unchanged.
- **AC-3:** Given a working directory outside the Conjure repository, when OpenCode model discovery runs, then all models emitted by the OpenCode CLI are returned and 0 files are created or modified in the working directory.
- **AC-4:** Given an OpenCode generation run from any working directory, when Conjure launches the OpenCode subprocess, then Conjure injects no API-key or credential variables and passes only the non-secret configuration needed to enforce the tool-less `conjure` agent.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | OpenCode subprocess exits non-zero or times out from an external directory | Returns the existing failure or timeout error message and leaves 0 stray files in the working directory (and cleans up any temporary resources Conjure created) | test |
| E-2 | Working directory is read-only | OpenCode-backed generation succeeds without failing on a write error in the working directory | test |
| E-3 | Running inside the Conjure repository alongside its `.opencode/opencode.json` | Generation continues to succeed identically with all tools denied | no test |
| E-4 | Empty or missing OpenCode binary path | Returns existing binary error without creating any files | no test |

## Constraints
- Must preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4): Conjure never asks for, stores, reads, or sends API keys or credentials.
- Must preserve deterministic, offline test rules (`docs/rules.md` §9): all automated tests use an in-process stub OpenCode binary, never a real model or network.
- Must update affected user/architecture docs in the same PR (`docs/rules.md` §11).
- Must work on Linux without requiring write permission in the user's working directory.

## Split
Ordered Milestone 5 parts (each its own Specflow run and PR; this spec covers **Part 1 only**):
1. **Part 1 (this run, `0001-opencode-any-project`):** Make OpenCode backend and model discovery work from any working directory without modifying user project files.
2. **Part 2 (`0002-project-picker-and-model-setup`):** Desktop app project folder picker, editable HTTP base URL, clear model status, and offline placeholder generation mode.
3. **Part 3 (`0003-style-card-creation`):** Starter style card presets, in-app style card creator & JSON import, and `save_card` CLI/MCP parity.

## Open questions
None.
