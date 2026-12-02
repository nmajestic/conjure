# AGENTS.md

How to make changes to Conjure. Every change also follows
[docs/rules.md](docs/rules.md), including the most important one: Conjure
never handles API keys or credentials.

For context: [product](docs/product.md), [architecture](docs/architecture.md),
and the [reference](docs/reference/) pages for the store, export, MCP server
and desktop app.

## Workflow: Specflow

Every change goes through the vendored **Specflow** pipeline (adapted from
[nmajestic/skills](https://github.com/nmajestic/skills)), however small:
features, fixes, refactors, scripts, config and docs.

| # | Skill | What it does |
|---|---|---|
| 1 | `spec` | Writes `.record/NNNN-<slug>/spec.md` with Given/When/Then acceptance criteria and Run Scale (`S`/`M`/`L`). The user approves it. |
| 2 | `plan` | Explores the code (scale-aware), verifies tools, asks the user at every design fork, and splits work into tasks and parallel waves. The user approves it. |
| 3 | `write-tests` | Writes a minimal, intentional set of failing tests from the acceptance criteria into dedicated test files (`crates/<crate>/tests/*.rs`) and commits them frozen first. |
| 4 | `implement` | Builds tasks wave by wave (direct on branch for 1-task waves; parallel worktrees sharing `CARGO_TARGET_DIR` for multi-task waves), one commit per task. |
| 5 | `verify` | Runs every check in [Commands](#commands) in parallel via `run-checks.sh`. Never changes code. |
| 6 | `review` | Smart-routed fresh-context review across up to 8 personas on a pre-computed diff, plus an adversarial verifier. Every finding is fixed. |
| 7 | `open-pr` | Rebases, pushes the run's branch, opens or updates the pull request, and watches CI without pushing after green CI. Never merges. |
| 8 | `run-pipeline` | Orchestrates stages 1–7 in order, routes failures automatically, and resumes cleanly. |

- **Start** with `run-pipeline <request>`. Resume with `run-pipeline resume`,
  inspect with `run-pipeline status`, or stop with `run-pipeline cancel`.
- **One skill:** when the user names a single skill, run only that skill.
- **Read-only requests** (explaining code, answering questions, reading logs)
  skip the pipeline.
- **Don't write implementation code** until the spec and plan are approved.
- **Records:** each run's spec, plan, tests, checks and review are committed in
  `.record/NNNN-<slug>/`. Uncommitted run state lives in
  `<git-common-dir>/specflow/`.
- **Vendored skills:** the canonical skills live in `.agents/skills/` (with
  shared rules in `.agents/shared/conventions.md`), symlinked to
  `.claude/skills` and `.opencode/skills` so Antigravity, Claude Code and
  OpenCode load the exact same files.
  - Edit `.agents/shared/conventions.md`, never the copies in
    `.agents/skills/*/references/conventions.md`, then run
    `bash scripts/sync-skills.sh`.
  - Validate skills with `bash scripts/check-skills.sh` before committing.

## Commands

| Check | Command |
|---|---|
| test | `cargo test --workspace` |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| format | `cargo fmt --all -- --check` |
| type-check | Covered by lint and build |
| build | `cargo build --workspace` |
| audit | `cargo audit` (install with `cargo install cargo-audit`) |
| skills | `bash scripts/check-skills.sh` |

CI (`.github/workflows/ci.yml`) runs format, clippy, test and skills checks on
every push to `main` and every pull request.

**Linux:** `conjure-app` links `libxkbcommon`, and its headless UI tests need a
Vulkan adapter. Without a GPU, use Mesa's software driver:
`sudo apt-get install libxkbcommon-dev mesa-vulkan-drivers libvulkan1`.

## Commits

- `<label>(<optional-scope>): <description>`, optionally ending with one
  Specflow ID: a task `[T3]`, a fix `[F2]` or a run `[0007]`.
- All lowercase except the ID, imperative mood, no trailing period.
- Labels: `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `chore`, `style`,
  `revert` (for a task undone by an approved plan revision).

## Pull requests

- Title in the commit format, without an ID.
- Body uses Specflow's `open-pr` template: Summary, Acceptance criteria,
  Checks, Review, Follow-ups, Record.
- One primary label, under about 400 lines of code diff. `.record/` doesn't
  count. `spec` splits bigger ideas into separate runs.
- Existing docs in `docs/` are inputs to `spec`, not a substitute for it.

## Pushing

- Never `git push` unless told to.
- Starting `run-pipeline` counts as being told to push that run's own branch
  and open its pull request. Nothing else is pushed without asking.

## Keeping this file true

This file is the only place the workflow is written down. When the workflow or
the vendored Specflow skills change, update it in the same change.
