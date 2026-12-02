# Specflow conventions (Conjure)

Source of truth: `.agents/shared/conventions.md` (synced to `.agents/skills/*/references/conventions.md` via `scripts/sync-skills.sh`).

**Load once:** Standalone runs read this file first. Pipeline runs read it **once** at start; stage skills skip re-reading it if already in context.

## Conjure project invariants

Every run follows [docs/rules.md](../../../docs/rules.md) and [AGENTS.md](../../../AGENTS.md):

- **Layering:** `crates/conjure-core` (pure, `serde` only) ← libraries (`conjure-inference`, `conjure-agent`, `conjure-store`, `conjure-export`) ← shells (`conjure-cli`, `conjure-mcp`, `conjure-app`). Shells hold no business logic.
- **Zero credentials, local-first:** Conjure never asks for, stores, or sends API keys, tokens, or `Authorization` headers. Only local OpenAI-compatible HTTP servers or the local OpenCode CLI.
- **Indexed pixels & verifier trust layer:** assets are palette-indexed grids, models emit `CompactSpec`, and every verifier check emits a typed `Diagnostic` with a `DiagnosticCode` and unit test.
- **Rust workspace checks:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `cargo build --workspace`, `cargo audit`, and `bash scripts/check-skills.sh` (when skills/workflow files change).
- **Shared Cargo target dir:** pass `CARGO_TARGET_DIR="<repo-root>/target"` to multi-task worktree workers to avoid cold Rune/workspace rebuilds.
- **Linux UI tests:** `conjure-app` links `libxkbcommon` and uses Mesa Vulkan software rendering when headless (`libxkbcommon-dev mesa-vulkan-drivers libvulkan1`).
- **PR scope:** aim for under ~400 lines of code diff (`.record/` excluded); split bigger ideas in `spec`.

## Stages

`spec` (approval) → `plan` (approval + design forks) → `write-tests` → `implement` → `verify` → `review` → `open-pr`.
Orchestrated by `run-pipeline`. Every change runs all 7 stages; **Run Scale** controls fan-out and depth.

## Run scale

Inferred in `spec`, confirmed in `plan`:

| Scale | Criteria | Exploration / Workers / Review |
|---|---|---|
| `S` | ≤2 code files and ≤3 ACs (or `docs`-only) | 1–2 explorers; direct branch for 1-task waves; bundled/applicable review |
| `M` | 3–6 code files or 4–6 ACs | 3–4 explorers; worktrees for multi-task waves; parallel applicable personas |
| `L` | 7+ code files or 7+ ACs | Up to 8 explorers, 8 workers, full 8-persona panel |

## Paths & skill scripts

Committed record: `.record/NNNN-<slug>/` (`spec.md`, `plan.md`, `tests.md`, `implementation.md`, `verify.md`, `review.md`, `review/round-N/`, `pr.md`, `status.md`).

- `NNNN`: 4-digit monotonic number, one above the highest in `.record/` across all local and remote refs (`git for-each-ref --format='%(refname)' | xargs -I{} git ls-tree --name-only {} .record/ 2>/dev/null`). Start at `0001`.
- `<slug>`: short kebab-case name (e.g. `style-card-creator`).

Uncommitted local state: `<git-common-dir>/specflow/` (`git rev-parse --git-common-dir`, safe inside worktrees). Stores `active`, `drafts/`, `tmp/NNNN/`, `notes/NNNN/`, `logs/NNNN/`. Never committed; needs no `.gitignore` entry.

Vendored skill scripts live at `.agents/skills/<stage>/scripts/<name>.sh` (also linked at `.claude/skills/` and `.opencode/skills/`). Always run them from the Conjure repository root.

## Modes

- **Pipeline:** invoked by `run-pipeline`; return receipt to it.
- **Standalone:** invoked directly; perform one stage, report, stop.
- Missing or unapproved prerequisite → stop and name the stage to run first.

## Subagents & token discipline

- **Parallel cap:** max **8 concurrent** subagents (Antigravity: `invoke_subagent`; Claude Code: `Agent`/`Task`; OpenCode: `task`). Issue parallel calls in one message; queue overflow.
- **Right-size:** never spawn N subagents when 1 suffices (scale to repo/diff size; run independent shell checks concurrently in one script/runner).
- **Minimal prompts:** pass file paths, section names, line ranges, or pre-computed diff paths (never paste whole files), exact output path, and exact receipt format. Instruct every subagent: *"Return ONLY the receipt line(s). No prose."*
- **Model tiering (where supported):** use a fast/lightweight model for mechanical jobs (repo scan, stubbing, CI watch); use the primary reasoning model for `plan`, `implement`, `review` personas, and verifier.
- **Thin orchestrator:** read receipts and `status.md` only—never source code, diffs, or full logs unless routing a failure that requires it.
- **Just-in-time loading:** read templates and secondary `references/*.md` only right before using them.
- **Bounded debugging:** max **3 distinct diagnostic hypotheses** per failure (logged in `<git-common-dir>/specflow/notes/NNNN/<task>.md`). Never repeat a failed attempt. After 3 failed hypotheses without progress, stop and return `BLOCKED plan-mismatch`, `spec-gap`, or `stuck`.

## Receipts & status words

Format: `<id> <STATUS>[ <≤10-word detail>]` (omit detail if empty).
Examples: `T3 DONE 4f2a9c1` · `T5 BLOCKED plan-mismatch: save_card returns RecordId` · `lint FAIL 3 warnings` · `attacker CLEAR`

| Word | Meaning |
|---|---|
| `PASS` / `FAIL` | Check or gate passed / failed |
| `DONE` | Task or stage completed and committed |
| `BLOCKED` | Needs user decision, plan/spec revision, missing tool, or escalation |
| `CLEAR` / `FINDINGS` | Reviewer found nothing / found issues |
| `FLAKY` | Test both passed and failed on same code (counts as `FAIL`) |
| `CONFLICT` | Commit collided on merge |
| `SKIPPED` | Not applicable (allowed only with explicit reason from `plan.md` or `review` routing) |
| `ATTENTION` | Review item questioning a user-approved decision |
| `WAITING` | Stopped for user input; detail states why |

`status.md` states: `PENDING`, `RUNNING`, `WAITING`, `PASS`, `FAIL`, `BLOCKED`, `DONE`, `CANCELLED`.
Standard `BLOCKED` reasons: `plan-mismatch`, `spec-gap`, `needs-test-change`, `needs-file:<path>`, `missing-tool:<name>`, `merge-conflict`, `stuck`.

## Waiting for the user

For any approval, design fork, test change, `ATTENTION`, `BLOCKED`, or loop safeguard:
1. Pipeline mode: set `status.md` to `WAITING` with a one-line reason.
2. Present the decision concisely in chat with options and a recommended default where applicable.
3. Stop until the user replies.

## Change types

| Type | Use for | New tests |
|---|---|---|
| `feat` | New behavior | 1 per AC (+ `test` edge cases) |
| `fix` | Bug fix | Regression test failing before fix |
| `refactor` / `chore` / `docs` | Behavior-preserving / tooling / docs | May be 0 (existing suite baseline) |

## Git, tools & safety

- **Branch:** `<type>/<slug>` from latest `main`. Never dirty or commit to `main`. One active run per repo (`<git-common-dir>/specflow/active`).
- **Commits:** Conventional Commits (`feat(app): add project folder picker [T3]`, `fix(store): keep duplicate names [F2]`, `chore(record): <what> [NNNN]`, `revert: <original summary> [Tn]`), all lowercase except the ID, imperative mood, no trailing period. 1 commit per task. Piggyback `status.md` updates onto stage record commits when convenient.
- **PR safety:** never merge a PR; never push unless told to (starting `run-pipeline` authorizes pushing that run's branch and opening its PR); never force-push shared branches (`--force-with-lease` on run branch after rebase only); never push extra commits after CI passes on an open PR.
- **Tools:** derive real commands from manifests, scripts, and `.github/workflows/ci.yml`—never guess. Lint warnings are errors. Missing required tool → `BLOCKED missing-tool:<name>`, never skipped.
- **Safety:** never read `.env`, credentials, private keys, or secret stores; never write secrets or PII to `.record/`; never run `git clean` or delete files outside scope; follow `AGENTS.md` and `docs/rules.md` unless they conflict with an approved spec/plan (if so, ask user).
