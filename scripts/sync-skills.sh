#!/usr/bin/env bash
# Copy .agents/shared/conventions.md into every vendored skill's references/
# folder so each skill stays self-contained across Antigravity, Claude Code,
# and OpenCode.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
src="$root/.agents/shared/conventions.md"

for skill in "$root"/.agents/skills/*/; do
  mkdir -p "$skill/references"
  cp "$src" "$skill/references/conventions.md"
  echo "synced $(basename "$skill")"
done
