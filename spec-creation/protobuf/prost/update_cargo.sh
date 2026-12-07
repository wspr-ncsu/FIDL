#!/usr/bin/env bash
set -euo pipefail

TOML="Cargo.toml"

# Remove any existing [[bin]] sections
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
awk '/^\[\[bin\]\]/{skip=1} /^\[/{if ($0 != "[[bin]]") skip=0} !skip' "$TOML" > "$tmp"
mv "$tmp" "$TOML"

# Append [[bin]] entries for each file in src/bin
if [ -d "src/bin" ]; then
    for f in src/bin/*.rs; do
        [ -f "$f" ] || continue
        bin_name=$(basename "$f" .rs)
        cat >> "$TOML" <<EOF

[[bin]]
name = "$bin_name"
path = "$f"
EOF
    done
fi
