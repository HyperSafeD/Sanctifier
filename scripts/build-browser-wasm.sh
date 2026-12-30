#!/usr/bin/env bash
# Build the browser copy of the analysis engine used by the web app.
#
#   scripts/build-browser-wasm.sh           rebuild frontend/public/wasm
#   scripts/build-browser-wasm.sh --check   fail if the committed build is stale
#
# The build is committed because the web host has no Rust toolchain.
# engine-source.sha256 records which engine sources it was built from, so CI can
# spot a stale copy without needing byte-identical builds across machines.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/frontend/public/wasm"
STAMP="$OUT/engine-source.sha256"
cd "$ROOT"

source_hash() {
  git ls-files --cached --others --exclude-standard -- \
    tooling/sanctifier-core/src tooling/sanctifier-core/Cargo.toml \
    tooling/sanctifier-wasm/src tooling/sanctifier-wasm/Cargo.toml |
    LC_ALL=C sort |
    while IFS= read -r file; do
      printf '%s %s\n' "$(git hash-object "$file")" "$file"
    done | git hash-object --stdin
}

if [ "${1:-}" = "--check" ]; then
  if [ "$(cat "$STAMP" 2>/dev/null || true)" != "$(source_hash)" ]; then
    echo "frontend/public/wasm is out of date with the analysis engine." >&2
    echo "Run scripts/build-browser-wasm.sh and commit the result." >&2
    exit 1
  fi
  echo "frontend/public/wasm matches the engine sources."
  exit 0
fi

want="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/"/, "", $3); print $3; exit }' Cargo.lock)"
have="$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }' || true)"
if [ "$have" != "$want" ]; then
  echo "wasm-bindgen $want is required (found: ${have:-none})." >&2
  echo "Install it with: cargo install wasm-bindgen-cli --version $want --locked" >&2
  exit 1
fi

# Panic messages embed source paths; keep the builder's home directory out of a
# file that is served publicly.
sysroot="$(rustc --print sysroot)"
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$sysroot=/rustc --remap-path-prefix=$ROOT=/src"

cargo build --release --locked --target wasm32-unknown-unknown -p sanctifier-wasm
wasm-bindgen --target web --no-typescript --out-dir "$OUT" \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/sanctifier_wasm.wasm"
source_hash > "$STAMP"
echo "Wrote $OUT"
