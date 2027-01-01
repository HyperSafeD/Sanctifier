#!/usr/bin/env bash
# Download the benchmark corpus at the commits pinned in
# benchmarks/corpus/manifest.toml. Repositories already at the right commit are
# left alone.
#
# Usage: scripts/fetch-corpus.sh [DEST]     (default: target/corpus)
# Needs: git, python3 >= 3.11
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
dest="${1:-$root/target/corpus}"

fetch() {
  local name="$1" repo="$2" commit="$3" dir="$dest/$1" attempt
  if [ "$(git -C "$dir" rev-parse --verify --quiet HEAD 2>/dev/null)" = "$commit" ]; then
    echo "$name: up to date"
    return
  fi
  git init --quiet "$dir"
  for attempt in 1 2 3; do
    if git -C "$dir" fetch --quiet --depth 1 "$repo" "$commit"; then
      git -C "$dir" -c advice.detachedHead=false checkout --quiet --force FETCH_HEAD
      echo "$name: fetched $commit"
      return
    fi
    sleep $((attempt * 5))
  done
  echo "error: could not fetch $repo at $commit" >&2
  return 1
}

repos="$(python3 - "$root/benchmarks/corpus/manifest.toml" <<'PY'
import sys, tomllib

with open(sys.argv[1], "rb") as f:
    for r in tomllib.load(f)["repo"]:
        print(r["name"], r["repo"], r["commit"])
PY
)"

mkdir -p "$dest"
pids=()
while read -r name repo commit; do
  fetch "$name" "$repo" "$commit" &
  pids+=("$!")
done <<<"$repos"

status=0
for pid in "${pids[@]}"; do
  wait "$pid" || status=1
done
exit "$status"
