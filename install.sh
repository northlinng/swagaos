#!/bin/sh
# Установка и обновление TuffOS одной командой: скачать, проверить, поставить, запустить.
# Root, Rust и компилятор не нужны. TUFFOS_NO_RUN=1 только устанавливает.
set -eu

repo=https://github.com/northlinng/tuffos

die() {
    echo "$*" >&2
    exit 1
}

fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL -o "$2" "$1"
    else
        wget -q -O "$2" "$1"
    fi
}

# Дописывает ~/.local/bin в PATH, если его там нет.
add_to_path() {
    case ":$PATH:" in *":$dir:"*) return 0 ;; esac
    line='export PATH="$HOME/.local/bin:$PATH"'
    for rc in "$HOME/.profile" "$HOME/.bashrc" "$HOME/.zshrc"; do
        [ "$rc" = "$HOME/.profile" ] || [ -f "$rc" ] || continue
        grep -qsF "$line" "$rc" || printf '\n%s\n' "$line" >>"$rc"
    done
    reopen=1
}

# Всё внутри функции: оборванная на середине загрузка скрипта ничего не выполнит.
main() {
    [ "$(uname -s)" = "Linux" ] || die "TuffOS работает только на Linux."
    case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    aarch64 | arm64) arch=aarch64 ;;
    *) die "Готовой сборки для $(uname -m) нет. С Rust: cargo install --locked --git $repo" ;;
    esac
    name=tuffos-linux-$arch.tar.gz

    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    echo "Качаю TuffOS..."
    fetch "$repo/releases/latest/download/$name" "$tmp/$name" &&
        fetch "$repo/releases/latest/download/$name.sha256" "$tmp/$name.sha256" ||
        die "Не удалось скачать релиз с $repo"
    # Несовпадение суммы означает повреждённый или подменённый файл.
    (cd "$tmp" && sha256sum -c "$name.sha256" >/dev/null) ||
        die "Контрольная сумма не совпала, установка прервана."
    tar -xzf "$tmp/$name" -C "$tmp" tuffos

    # Уже установленный tuffos обновляем на месте, иначе ставим в ~/.local/bin (root: /usr/local/bin).
    target=$(command -v tuffos 2>/dev/null || true)
    if [ -n "$target" ]; then
        target=$(readlink -f "$target" 2>/dev/null || printf '%s' "$target")
    elif [ "$(id -u)" = 0 ]; then
        target=/usr/local/bin/tuffos
    else
        target=$HOME/.local/bin/tuffos
    fi
    dir=$(dirname "$target")
    mkdir -p "$dir"
    install -m 755 "$tmp/tuffos" "$target.new"
    mv -f "$target.new" "$target"
    reopen=0
    [ "$dir" = /usr/local/bin ] || [ "$dir" = /usr/bin ] || add_to_path

    echo "Готово. Запуск: tuffos"
    [ "$reopen" = 0 ] || echo "Команда появится в новом окне терминала."
    # Скрипт пришёл по конвейеру, поэтому клавиатуру берём напрямую у терминала.
    if [ -z "${TUFFOS_NO_RUN:-}" ] && [ -t 1 ] && (: </dev/tty) 2>/dev/null; then
        exec "$target" </dev/tty
    fi
}

main
