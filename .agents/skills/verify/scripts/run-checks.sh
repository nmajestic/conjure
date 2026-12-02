#!/usr/bin/env bash
# Run Specflow verify checks in parallel and emit one-line receipts.
# Never modifies repository files; writes full logs under <git-common-dir>/specflow/logs/<run>/.
#
# Usage:
#   run-checks.sh --run NNNN --round N [--base <ref>] \
#     [--frozen-commit <hash>] [--frozen-files "a,b"] [--approved-files "a"] \
#     [--check tests="npm test"] [--check lint="npm run lint"] ... \
#     [--skip type-check="plain JS"]
set -uo pipefail

run_id=""
round="1"
base_ref=""
frozen_commit=""
frozen_files=""
approved_files=""

declare -a check_names=()
declare -a check_cmds=()
declare -a skip_names=()
declare -a skip_reasons=()

while [ $# -gt 0 ]; do
  case "$1" in
    --run) run_id="${2:-}"; shift 2 ;;
    --round) round="${2:-1}"; shift 2 ;;
    --base) base_ref="${2:-}"; shift 2 ;;
    --frozen-commit) frozen_commit="${2:-}"; shift 2 ;;
    --frozen-files) frozen_files="${2:-}"; shift 2 ;;
    --approved-files) approved_files="${2:-}"; shift 2 ;;
    --check)
      kv="${2:-}"; shift 2
      check_names+=("${kv%%=*}")
      check_cmds+=("${kv#*=}")
      ;;
    --skip)
      kv="${2:-}"; shift 2
      skip_names+=("${kv%%=*}")
      skip_reasons+=("${kv#*=}")
      ;;
    -h|--help)
      sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "ERROR unknown flag: $1" >&2; exit 2 ;;
  esac
done

[ -n "$run_id" ] || { echo "ERROR --run is required" >&2; exit 2; }

git_common="$(git rev-parse --git-common-dir 2>/dev/null || echo .git)"
log_dir="$git_common/specflow/logs/$run_id"
mkdir -p "$log_dir"

if [ -z "$base_ref" ]; then
  default_branch="$(git symbolic-ref --short refs/remotes/origin/HEAD 2>/dev/null | sed 's|^origin/||' || true)"
  if [ -n "$default_branch" ] && git rev-parse --verify "origin/$default_branch" >/dev/null 2>&1; then
    base_ref="$(git merge-base "origin/$default_branch" HEAD 2>/dev/null || echo HEAD~1)"
  elif git rev-parse --verify main >/dev/null 2>&1; then
    base_ref="$(git merge-base main HEAD 2>/dev/null || echo HEAD~1)"
  elif git rev-parse --verify master >/dev/null 2>&1; then
    base_ref="$(git merge-base master HEAD 2>/dev/null || echo HEAD~1)"
  else
    base_ref="$(git rev-list --max-parents=0 HEAD | head -n1)"
  fi
fi

excerpt_from_log() {
  local logfile="$1"
  local line
  line="$(grep -Eim1 '(error|fail|warning|panic|assert|exception|fatal)' "$logfile" 2>/dev/null || tail -n1 "$logfile" 2>/dev/null || true)"
  # Collapse whitespace and limit to 10 words
  printf '%s\n' "$line" | tr '\t\r\n' '   ' | sed 's/  */ /g; s/^ //; s/ $//' | awk '{for(i=1;i<=NF&&i<=10;i++) printf "%s%s",$i,(i<NF&&i<10?" ":""); printf "\n"}'
}

# 1. clean-tree
dirty="$(git status --porcelain)"
if [ -z "$dirty" ]; then
  echo "clean-tree PASS"
else
  count="$(printf '%s\n' "$dirty" | wc -l | tr -d ' ')"
  echo "clean-tree FAIL $count uncommitted change(s)"
fi

# 2. Launch code checks in parallel
declare -a pids=()
for i in "${!check_names[@]}"; do
  name="${check_names[$i]}"
  cmd="${check_cmds[$i]}"
  logfile="$log_dir/verify-r${round}-${name}.log"
  rcfile="$log_dir/verify-r${round}-${name}.rc"
  (
    # Check first executable token exists if it's a bare command
    first_tok="$(printf '%s' "$cmd" | awk '{print $1}')"
    if [[ "$first_tok" =~ ^[A-Za-z0-9_./-]+$ ]] && ! command -v "$first_tok" >/dev/null 2>&1 && ! [ -x "$first_tok" ]; then
      printf 'missing-tool:%s\n' "$first_tok" > "$logfile"
      echo "127:$first_tok" > "$rcfile"
      exit 0
    fi
    bash -c "$cmd" >"$logfile" 2>&1
    rc=$?
    if [ "$rc" -eq 127 ]; then
      miss_bin="$(sed -n 's/.*: *\([^:]*\): *command not found.*/\1/p' "$logfile" | head -n1 | awk '{print $NF}')"
      echo "127:${miss_bin:-$first_tok}" > "$rcfile"
      exit 0
    fi
    # Flaky detection: retry tests once if failed
    if [ "$name" = "tests" ] && [ "$rc" -ne 0 ]; then
      printf '\n--- FLAKY RETRY ---\n' >> "$logfile"
      bash -c "$cmd" >>"$logfile" 2>&1
      rc2=$?
      if [ "$rc2" -eq 0 ]; then
        echo "FLAKY" > "$rcfile"
        exit 0
      fi
    fi
    echo "$rc" > "$rcfile"
  ) &
  pids+=($!)
done

# 3. Deterministic rule checks while code checks run
diff_file="$log_dir/verify-r${round}-diff.tmp"
git diff -U0 "$base_ref"..HEAD -- . ':!.record' > "$diff_file" 2>/dev/null || : > "$diff_file"

# 3a. frozen-tests
if [ -n "$frozen_commit" ] && [ -n "$frozen_files" ]; then
  changed_after="$(git diff --name-only "$frozen_commit"..HEAD 2>/dev/null || true)"
  violated=""
  IFS=',' read -r -a f_arr <<< "$frozen_files"
  IFS=',' read -r -a a_arr <<< "$approved_files"
  for ff in "${f_arr[@]}"; do
    ff="$(printf '%s' "$ff" | sed 's/^ *//; s/ *$//')"
    [ -n "$ff" ] || continue
    if printf '%s\n' "$changed_after" | grep -Fxq "$ff"; then
      approved=0
      for af in "${a_arr[@]}"; do
        af="$(printf '%s' "$af" | sed 's/^ *//; s/ *$//')"
        [ "$af" = "$ff" ] && approved=1
      done
      [ "$approved" -eq 0 ] && violated="${violated:+$violated, }$ff"
    fi
  done
  if [ -z "$violated" ]; then
    echo "frozen-tests PASS"
  else
    echo "frozen-tests FAIL modified: $violated"
  fi
else
  echo "frozen-tests SKIPPED no frozen test files"
fi

# 3b. deps (detect root or nested monorepo manifest/lockfile modifications)
dep_arr=()
while IFS= read -r cf; do
  [ -n "$cf" ] || continue
  base="$(basename "$cf")"
  case "$base" in
    package.json|package-lock.json|pnpm-lock.yaml|yarn.lock|\
    Cargo.toml|Cargo.lock|pyproject.toml|requirements*.txt|poetry.lock|uv.lock|\
    go.mod|go.sum|Gemfile|Gemfile.lock|pom.xml|build.gradle|build.gradle.kts)
      dep_arr+=("$cf") ;;
  esac
done < <(git diff --name-only "$base_ref"..HEAD -- . ':!.record' 2>/dev/null || true)

if [ "${#dep_arr[@]}" -eq 0 ]; then
  echo "deps PASS no manifest changes"
else
  dep_log="$log_dir/verify-r${round}-deps.log"
  git diff "$base_ref"..HEAD -- "${dep_arr[@]}" > "$dep_log" 2>/dev/null || true
  dep_list="$(printf '%s ' "${dep_arr[@]}" | sed 's/ $//')"
  echo "deps CHECK verify against plan Risks: $dep_list"
fi

# 3c. hygiene (added code lines only, excluding .record and markdown/text docs)
hygiene_log="$log_dir/verify-r${round}-hygiene.log"
awk '
  /^\+\+\+ b\// { file = substr($0, 7); next }
  /^\+[^+]/ {
    if (file ~ /\.(md|mdx|txt|rst)$/) next
    line = substr($0, 2)
    if (line ~ /(console\.log\(|dbg!\(|pdb\.set_trace|breakpoint\(\)|debugger;|fmt\.Println\("DEBUG|TODO:|FIXME:)/) {
      print file ": " line
    }
  }
' "$diff_file" > "$hygiene_log"
if [ ! -s "$hygiene_log" ]; then
  echo "hygiene PASS"
else
  hcount="$(wc -l < "$hygiene_log" | tr -d ' ')"
  echo "hygiene FAIL $hcount match(es) see $hygiene_log"
fi

# 3d. secrets
secrets_log="$log_dir/verify-r${round}-secrets.log"
gitleaks_ran=0
if command -v gitleaks >/dev/null 2>&1; then
  if gitleaks git --help >/dev/null 2>&1; then
    gitleaks_ran=1
    if gitleaks git --log-opts="${base_ref}..HEAD" --no-banner >"$secrets_log" 2>&1; then
      echo "secrets PASS gitleaks"
    else
      echo "secrets FAIL gitleaks found leaks see $secrets_log"
    fi
  elif gitleaks detect --help >/dev/null 2>&1; then
    gitleaks_ran=1
    if gitleaks detect --log-opts="${base_ref}..HEAD" --no-banner >"$secrets_log" 2>&1; then
      echo "secrets PASS gitleaks"
    else
      echo "secrets FAIL gitleaks found leaks see $secrets_log"
    fi
  fi
fi
if [ "$gitleaks_ran" -eq 0 ]; then
  awk '
    /^\+\+\+ b\// { file = substr($0, 7); next }
    /^\+[^+]/ {
      line = substr($0, 2)
      if (line ~ /(AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,}|sk-[A-Za-z0-9]{20,}|xox[baprs]-[A-Za-z0-9-]+|AIza[0-9A-Za-z_-]{35}|-----BEGIN [A-Z ]*PRIVATE KEY-----)/) {
        print file ": [REDACTED SECRET MATCH]"
      }
    }
  ' "$diff_file" > "$secrets_log"
  if [ ! -s "$secrets_log" ]; then
    echo "secrets PASS pattern-scan"
  else
    scount="$(wc -l < "$secrets_log" | tr -d ' ')"
    echo "secrets FAIL $scount potential secret(s) see $secrets_log"
  fi
fi
rm -f "$diff_file"

# 4. Wait for parallel code checks and emit receipts in original order
for pid in "${pids[@]}"; do
  wait "$pid" || true
done

for i in "${!check_names[@]}"; do
  name="${check_names[$i]}"
  logfile="$log_dir/verify-r${round}-${name}.log"
  rcfile="$log_dir/verify-r${round}-${name}.rc"
  rc="$(cat "$rcfile" 2>/dev/null || echo 1)"
  rm -f "$rcfile"
  if [ "$rc" = "0" ]; then
    echo "$name PASS"
  elif [ "$rc" = "FLAKY" ]; then
    echo "$name FLAKY failed then passed on rerun ($logfile)"
  elif [[ "$rc" == 127:* ]]; then
    echo "$name BLOCKED missing-tool:${rc#127:}"
  else
    ex="$(excerpt_from_log "$logfile")"
    echo "$name FAIL ${ex:-exit $rc} ($logfile)"
  fi
done

for i in "${!skip_names[@]}"; do
  echo "${skip_names[$i]} SKIPPED ${skip_reasons[$i]}"
done
