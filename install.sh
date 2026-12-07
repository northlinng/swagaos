#!/bin/sh
# Установка SwagaOS. Готовый бинарник из релиза, а если его нет, сборка из исходников.
# Права root не нужны.
set -eu

repo=https://github.com/northlinng/swagaos
name=swagaos-linux-x86_64.tar.gz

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
    tar -xzf "$tmp/$name" -C "$tmp" swagaos &&
        mkdir -p "$HOME/.local/bin" &&
        install -m 755 "$tmp/swagaos" "$HOME/.local/bin/swagaos" || exit 1
    echo "Установлено в ~/.local/bin/swagaos"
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
    echo "Готово. Запуск: swagaos"
}

from_release || from_source
