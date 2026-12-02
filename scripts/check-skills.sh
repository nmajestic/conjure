#!/usr/bin/env bash
# Validate Conjure's vendored Specflow skills. Run before committing; CI runs it too.
set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
skills_dir="$root/.agents/skills"
shared="$root/.agents/shared/conventions.md"
fail=0
err() { echo "FAIL $*"; fail=1; }

[ -f "$shared" ] || err "missing .agents/shared/conventions.md"

# 1. Tool symlinks resolve to .agents/skills.
for link in "$root/.claude/skills" "$root/.opencode/skills"; do
  rel="${link#"$root"/}"
  if [ ! -L "$link" ]; then
    err "$rel must be a symlink to ../.agents/skills"
  else
    target="$(cd "$link" 2>/dev/null && pwd -P || true)"
    expected_dir="$(cd "$skills_dir" 2>/dev/null && pwd -P || true)"
    [ "$target" = "$expected_dir" ] || err "$rel does not resolve to .agents/skills"
  fi
done

# 2. Every skill has valid frontmatter whose name matches its folder.
for dir in "$skills_dir"/*/; do
  name=$(basename "$dir")
  file="$dir/SKILL.md"
  [ -f "$file" ] || { err "$name: missing SKILL.md"; continue; }
  [[ "$name" =~ ^[a-z0-9]+(-[a-z0-9]+)*$ ]] || err "$name: folder name is not lowercase kebab-case"
  [ "$(head -n1 "$file")" = "---" ] || err "$name: SKILL.md must start with frontmatter"
  fm=$(awk 'NR==1{next} /^---$/{exit} {print}' "$file")
  fm_name=$(printf '%s\n' "$fm" | sed -n 's/^name: *//p')
  [ "$fm_name" = "$name" ] || err "$name: frontmatter name '$fm_name' does not match folder"
  desc=$(printf '%s\n' "$fm" | sed -n 's/^description: *//p')
  [ -n "$desc" ] || err "$name: missing description"
  [ "${#desc}" -le 1024 ] || err "$name: description longer than 1024 characters"
  extra=$(printf '%s\n' "$fm" | grep -vE '^(name|description|license):' | grep -vE '^\s*$' || true)
  [ -z "$extra" ] || err "$name: frontmatter keys other than name, description, license"

  # 3. Shared conventions copy is in sync.
  cmp -s "$shared" "$dir/references/conventions.md" \
    || err "$name: references/conventions.md is out of sync (run scripts/sync-skills.sh)"

  # 4. Every file a skill points to exists.
  for ref in $(grep -oE '(templates|references)/[a-z0-9_.-]+\.md' "$file" | sort -u); do
    [ -f "$dir/$ref" ] || err "$name: SKILL.md mentions $ref, which does not exist"
  done
  for ref in $(grep -oE 'scripts/[a-z0-9_.-]+\.sh' "$file" | sort -u); do
    if [ -f "$dir/$ref" ]; then
      [ -x "$dir/$ref" ] || err "$name: $dir/$ref is not executable"
    elif [ -f "$root/$ref" ]; then
      [ -x "$root/$ref" ] || err "$name: $root/$ref is not executable"
    else
      err "$name: SKILL.md mentions $ref, which does not exist"
    fi
  done
done

# 5. The pipeline has exactly the expected skills.
expected="implement open-pr plan review run-pipeline spec verify write-tests"
actual=$(ls "$skills_dir" | sort | tr '\n' ' ' | sed 's/ $//')
[ "$actual" = "$expected" ] || err "skills folder has '$actual', expected '$expected'"

# 6. Shell scripts parse.
for s in "$root"/scripts/*.sh "$skills_dir"/*/scripts/*.sh; do
  [ -f "$s" ] || continue
  bash -n "$s" || err "$s has a syntax error"
done

if [ "$fail" -eq 0 ]; then echo "PASS all skill checks"; fi
exit "$fail"
