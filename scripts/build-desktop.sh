#!/usr/bin/env bash
# Compile the GTK front end and replace the launcher atomically.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
project="$root/.config/hyprdots"
cargo build --manifest-path "$project/Cargo.toml" --target-dir "$project/target" --release --locked
binary="$project/target/release/hyprdots"
if [[ $# -eq 1 && $1 == --build-only ]]; then
    printf '%s\n' "$binary"
    exit 0
fi
dir="$HOME/.config/bin"
mkdir -p "$dir"
tmp=$(mktemp "$dir/.hyprdots.XXXXXXXX")
trap 'unlink "$tmp" 2>/dev/null || true' EXIT
install -m 755 "$binary" "$tmp"
mv -fT "$tmp" "$dir/hyprdots"
