#!/usr/bin/env bash
# Compile the GTK front end and replace the launcher atomically.
set -euo pipefail
build_only=false
for arg in "$@"; do
    case "$arg" in
        --build-only) build_only=true ;;
        --thin-lto) export CARGO_PROFILE_RELEASE_LTO=thin ;;
        *) printf 'Usage: %s [--build-only] [--thin-lto]\n' "$0" >&2; exit 2 ;;
    esac
done
root=$(cd "$(dirname "$0")/.." && pwd)
project="$root/.config/aether"
cargo build --manifest-path "$project/Cargo.toml" --target-dir "$project/target" --release --locked
binary="$project/target/release/aether"
if [[ $build_only == true ]]; then
    printf '%s\n' "$binary"
    exit 0
fi
dir="$HOME/.config/bin"
mkdir -p "$dir"
tmp=$(mktemp "$dir/.aether.XXXXXXXX")
trap 'unlink "$tmp" 2>/dev/null || true' EXIT
install -m 755 "$binary" "$tmp"
mv -fT "$tmp" "$dir/aether"
