#!/bin/sh
set -eu

repo=https://github.com/northlinng/tuffos
asset=tuffos-linux-x86_64.tar.gz
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

target=$(command -v tuffos 2>/dev/null || true)
if [ -z "$target" ]; then
    target="$HOME/.local/bin/tuffos"
fi
target=$(readlink -f "$target" 2>/dev/null || printf '%s' "$target")
mkdir -p "$(dirname "$target")"

if [ "$(uname -s)-$(uname -m)" = "Linux-x86_64" ] &&
    curl -fsSL -o "$tmp/$asset" "$repo/releases/latest/download/$asset" &&
    curl -fsSL -o "$tmp/$asset.sha256" "$repo/releases/latest/download/$asset.sha256"
then
    (cd "$tmp" && sha256sum -c "$asset.sha256")
    tar -xzf "$tmp/$asset" -C "$tmp" tuffos
    install -m 755 "$tmp/tuffos" "$target.new"
    mv -f "$target.new" "$target"
    echo "TuffOS updated successfully."
    echo "Restart TuffOS to use the new version."
else
    if ! command -v cargo >/dev/null 2>&1; then
        echo "No release build is available and Cargo is not installed." >&2
        exit 1
    fi
    echo "No release build found. Building the latest source with Cargo..."
    cargo install --locked --force --git "$repo" --root "$(dirname "$(dirname "$target")")"
    echo "TuffOS updated successfully."
    echo "Restart TuffOS to use the new version."
fi
