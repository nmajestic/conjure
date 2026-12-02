#!/usr/bin/env bash
# Pre-compute the review diff once and emit compact routing stats so review
# personas read a single diff file instead of running git diff 8 times.
#
# Usage:
#   prepare-diff.sh --run NNNN --round N [--from <ref>]
#     If --from is omitted, uses merge-base with the default branch (Full/Final).
set -euo pipefail

run_id=""
round="1"
from_ref=""

while [ $# -gt 0 ]; do
  case "$1" in
    --run) run_id="${2:-}"; shift 2 ;;
    --round) round="${2:-1}"; shift 2 ;;
    --from) from_ref="${2:-}"; shift 2 ;;
    -h|--help) sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "ERROR unknown flag: $1" >&2; exit 2 ;;
  esac
done

[ -n "$run_id" ] || { echo "ERROR --run is required" >&2; exit 2; }

git_common="$(git rev-parse --git-common-dir 2>/dev/null || echo .git)"
tmp_dir="$git_common/specflow/tmp/$run_id"
mkdir -p "$tmp_dir"

if [ -z "$from_ref" ]; then
  default_branch="$(git symbolic-ref --short refs/remotes/origin/HEAD 2>/dev/null | sed 's|^origin/||' || true)"
  if [ -n "$default_branch" ] && git rev-parse --verify "origin/$default_branch" >/dev/null 2>&1; then
    from_ref="$(git merge-base "origin/$default_branch" HEAD)"
  elif git rev-parse --verify main >/dev/null 2>&1; then
    from_ref="$(git merge-base main HEAD)"
  elif git rev-parse --verify master >/dev/null 2>&1; then
    from_ref="$(git merge-base master HEAD)"
  else
    from_ref="$(git rev-list --max-parents=0 HEAD | head -n1)"
  fi
fi

head_sha="$(git rev-parse --short HEAD)"
from_sha="$(git rev-parse --short "$from_ref")"
diff_path="$tmp_dir/review-r${round}.diff"

git diff "$from_ref"..HEAD -- . ':!.record' > "$diff_path"
diff_lines="$(wc -l < "$diff_path" | tr -d ' ')"

changed="$(git diff --name-only "$from_ref"..HEAD -- . ':!.record')"
file_count=0
has_code=0
has_tests=0
has_docs=0
has_deps=0

while IFS= read -r f; do
  [ -n "$f" ] || continue
  file_count=$((file_count + 1))
  base="$(basename "$f")"
  case "$f" in
    *.md|*.mdx|*.txt|*.rst|docs/*|*/docs/*)
      has_docs=1 ;;
    test/*|tests/*|*/test/*|*/tests/*|__tests__/*|*/__tests__/*|spec/*|*/spec/*)
      has_tests=1 ;;
    *)
      case "$base" in
        README*|LICENSE*|CHANGELOG*)
          has_docs=1 ;;
        *.test.*|*.spec.*|*_test.*|test_*.*|*_spec.*)
          has_tests=1 ;;
        package.json|package-lock.json|pnpm-lock.yaml|yarn.lock|\
        Cargo.toml|Cargo.lock|pyproject.toml|requirements*.txt|poetry.lock|uv.lock|\
        go.mod|go.sum|Gemfile|Gemfile.lock|pom.xml|build.gradle|build.gradle.kts)
          has_deps=1; has_code=1 ;;
        *)
          has_code=1 ;;
      esac ;;
  esac
done <<< "$changed"

docs_only=0
if [ "$has_docs" -eq 1 ] && [ "$has_code" -eq 0 ] && [ "$has_tests" -eq 0 ]; then
  docs_only=1
fi

echo "DIFF_FILE=$diff_path"
echo "RANGE=${from_sha}..${head_sha}"
echo "FILES=$file_count"
echo "DIFF_LINES=$diff_lines"
echo "HAS_CODE=$has_code HAS_TESTS=$has_tests DOCS_ONLY=$docs_only HAS_DEPS=$has_deps"
echo "CHANGED_FILES:"
printf '%s\n' "$changed"
