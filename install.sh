#!/bin/sh
# Установка SwagaOS из исходников в ~/.cargo/bin. Права root не нужны.
set -eu

if ! command -v cargo >/dev/null 2>&1; then
    echo "Нужен Rust. Установите его с https://rustup.rs и запустите скрипт снова." >&2
    exit 1
fi
if ! command -v cc >/dev/null 2>&1; then
    echo "Нужен компоновщик C (пакет build-essential или gcc)." >&2
    exit 1
fi

cargo install --locked --force --git https://github.com/northlinng/swagaos
echo "Готово. Запуск: swagaos"
