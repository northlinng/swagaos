#!/bin/sh
# Установка TuffOS. Готовый бинарник из релиза, а если его нет, сборка из исходников.
# Права root не нужны.
set -eu

repo=https://github.com/northlinng/tuffos
name=tuffos-linux-x86_64.tar.gz

from_release() {
    [ "$(uname -s)-$(uname -m)" = "Linux-x86_64" ] || return 1
    command -v curl >/dev/null 2>&1 || return 1
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    curl -fsSL -o "$tmp/$name" "$repo/releases/latest/download/$name" || return 1
    curl -fsSL -o "$tmp/$name.sha256" "$repo/releases/latest/download/$name.sha256" || return 1
    # Несовпадение суммы означает повреждённый или подменённый файл: останавливаемся.
    (cd "$tmp" && sha256sum -c "$name.sha256" >/dev/null) || {
        echo "Контрольная сумма не совпала, установка прервана." >&2
        exit 1
    }
    # Внутри `a || b` оболочка не прерывается по ошибке сама, поэтому проверяем явно.
    target=$(command -v tuffos 2>/dev/null || true)
    [ -n "$target" ] || target="$HOME/.local/bin/tuffos"
    target=$(readlink -f "$target" 2>/dev/null || printf '%s' "$target")
    mkdir -p "$(dirname "$target")"
    tar -xzf "$tmp/$name" -C "$tmp" tuffos &&
        install -m 755 "$tmp/tuffos" "$target.new" &&
        mv -f "$target.new" "$target" || exit 1
    echo "Installed to $target"
}

from_source() {
    command -v cargo >/dev/null 2>&1 || {
        echo "Готового релиза нет. Нужен Rust: https://rustup.rs" >&2
        exit 1
    }
    command -v cc >/dev/null 2>&1 || {
        echo "Нужен компоновщик C (пакет build-essential или gcc)." >&2
        exit 1
    }
    cargo install --locked --force --git "$repo"
    echo "Готово. Запуск: tuffos"
}

from_release || from_source
