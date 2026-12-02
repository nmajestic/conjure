#!/usr/bin/env bash
# Deterministic git worktree manager for Specflow implement stage.
# Creates worktrees sequentially (avoiding git lock races), links read-only
# dependency dirs when safe, and cleans up branches + worktrees cleanly.
#
# Usage:
#   worktree.sh create <run-id> <task-id> [<base-ref>] [--no-link-deps]
#   worktree.sh cleanup <run-id> [<task-id>]
#   worktree.sh list <run-id>
set -euo pipefail

cmd="${1:-}"
run_id="${2:-}"

usage() { sed -n '6,9p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
[ -n "$cmd" ] && [ -n "$run_id" ] || usage

git_common="$(git rev-parse --git-common-dir)"
case "$git_common" in
  /*) common_abs="$git_common" ;;
  *) common_abs="$(cd "$git_common" && pwd)" ;;
esac
repo_root="$(dirname "$common_abs")"
repo_name="$(basename "$repo_root")"
parent_dir="$(dirname "$repo_root")"

wt_base="$parent_dir/${repo_name}.specflow-wt/$run_id"
if ! mkdir -p "$wt_base" 2>/dev/null; then
  wt_base="${TMPDIR:-/tmp}/specflow-wt/${repo_name}/$run_id"
  mkdir -p "$wt_base"
fi

case "$cmd" in
  create)
    task_id="${3:-}"; [ -n "$task_id" ] || usage
    shift 3
    base_ref="HEAD"
    link_deps=1
    while [ $# -gt 0 ]; do
      case "$1" in
        --no-link-deps) link_deps=0; shift ;;
        *) base_ref="$1"; shift ;;
      esac
    done

    wt_path="$wt_base/$task_id"
    branch="specflow-wt/$run_id/$task_id"

    # Remove stale worktree/branch for same task if left from an interrupted run
    if [ -d "$wt_path" ]; then
      git worktree remove --force "$wt_path" >/dev/null 2>&1 || rm -rf "$wt_path"
    fi
    git branch -D "$branch" >/dev/null 2>&1 || true

    if ! err_out="$(git worktree add -b "$branch" "$wt_path" "$base_ref" 2>&1)"; then
      printf '%s\n' "$err_out" >&2
      exit 1
    fi

    # Reuse top-level gitignored dependency dirs via symlink when task doesn't modify deps
    if [ "$link_deps" -eq 1 ]; then
      for dep in node_modules .venv venv; do
        if [ -d "$repo_root/$dep" ] && [ ! -e "$wt_path/$dep" ] && git -C "$repo_root" check-ignore -q "$dep/"; then
          ln -s "$repo_root/$dep" "$wt_path/$dep"
          # Trailing-slash .gitignore rules (e.g. "node_modules/") ignore dirs but not symlinks.
          # Add local exclude so git status stays clean and git add -A never commits the symlink.
          if ! git -C "$wt_path" check-ignore -q "$dep"; then
            mkdir -p "$common_abs/info"
            grep -Fxq "/$dep" "$common_abs/info/exclude" 2>/dev/null || printf '/%s\n' "$dep" >> "$common_abs/info/exclude"
          fi
        fi
      done
    fi

    echo "$wt_path"
    ;;

  cleanup)
    task_id="${3:-}"
    if [ -n "$task_id" ]; then
      wt_path="$wt_base/$task_id"
      branch="specflow-wt/$run_id/$task_id"
      if [ -d "$wt_path" ]; then
        git worktree remove --force "$wt_path" >/dev/null 2>&1 || rm -rf "$wt_path"
      fi
      git branch -D "$branch" >/dev/null 2>&1 || true
    else
      if [ -d "$wt_base" ]; then
        for d in "$wt_base"/*; do
          [ -d "$d" ] || continue
          git worktree remove --force "$d" >/dev/null 2>&1 || rm -rf "$d"
        done
        rmdir "$wt_base" 2>/dev/null || true
      fi
      for b in $(git for-each-ref --format='%(refname:short)' "refs/heads/specflow-wt/$run_id/"); do
        git branch -D "$b" >/dev/null 2>&1 || true
      done
    fi
    git worktree prune
    echo "cleanup DONE $run_id${task_id:+/$task_id}"
    ;;

  list)
    git worktree list --porcelain | awk -v pat="specflow-wt/$run_id/" '
      /^worktree / { wt=$2 }
      /^branch / { if (index($2, pat)) print wt " " $2 }
    '
    ;;

  *) usage ;;
esac
