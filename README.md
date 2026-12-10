<p align="center"><img src="banner.svg?v=3" alt="TuffOS project banner" width="100%"></p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.88%2B-555b5f?style=flat-square&logo=rust&logoColor=white" alt="Rust 1.88+">
  <img src="https://img.shields.io/badge/Platform-Linux-292d30?style=flat-square&logo=linux&logoColor=white" alt="Linux">
  <img src="https://img.shields.io/badge/Access-SSH-8b9093?style=flat-square&logo=openssh&logoColor=white" alt="SSH">
</p>

<h1 align="center">TUFFOS</h1>

<p align="center"><b>YOUR SERVER HAS NO SCREEN. WE GAVE IT SWAGGER.</b></p>

<p align="center">A whole desktop inside your terminal. Windows, dock, apps, mouse. Works over SSH.</p>

---

You SSH into a box and get a blinking cursor. Cute. Very 1978.

Now type `tuffos` and get **draggable windows**, a **dock**, **Spotlight**, **four workspaces**
and traffic-light buttons. In a terminal. Yes, really.

**3 MB binary. About 5 MB of RAM at rest. No Electron. No excuses.**

## GET IT. NOW.

```sh
curl -fsSL https://raw.githubusercontent.com/northlinng/tuffos/main/install.sh | sh
```

**That's it. That's the install.** It downloads, checks SHA-256 and launches. No Rust, no root, no compiling.

Linux x86_64 and ARM64. Update from inside: open **Update Center** in TuffOS, or run the same line again.

## PROOF, NOT PROMISES

![TuffOS desktop overview](assets/desktop-overview.svg?v=3)


A real screen, trimmed to fit:

```text
 ◆ TuffOS   1   2   3   4                                         ⇅ eth0  CPU   2%  RAM   4%  11:43
╭─●─●─●──────────────Терминал────────────────────╮╭─●─●─●────────────Git: project──────────────────╮
│$ ls                                            ││ ⎇ main                                         │
│main.rs                                         ││ [ ]  M main.rs                                 │
│$                                               ││diff --git a/main.rs b/main.rs                  │
│                                                ││@@ -1 +1 @@                                     │
│                                                ││-fn main() {}                                   │
│                                                ││+fn main() { println!("tuff"); }                │
╰────────────────────────────────────────────────╯╰────────────────────────────────────────────────╯
╭─●─●─●────────────────────────────────────Файлы: project──────────────────────────────────────────╮
│ ← /tmp/play/project                                                                              │
│   main.rs                                                                                   32 Б │
╰──────────────────────────────────────────────────────────────────────────────────────────────────╯
       ╭────────────────────────────────────────────────────────────────────────────────────╮
       │  >_ Терминал   ▸ Файлы   ⎇ Git   ⊕ Стор   ✎ Заметки   ▤ Монитор   ⚙ Настройки   ⊞  │
       ╰────────────────────────────────────────────────────────────────────────────────────╯
```

> **Heads up:** the interface currently speaks **Russian only**. English UI is not here yet.

## THE ARSENAL

| App | What it does |
| --- | --- |
| **Terminal** | A real shell. Tabs, split view, scrollback, select-to-copy. htop and vim get your mouse |
| **Files** | Our own file manager: copy, move, rename, delete, search |
| **Git** | Stage, diff, commit, log, branches, push, pull. Stop memorizing flags |
| **Store** | 56 tools and ready-made packs via apt, dnf, pacman, brew and npm |
| **Monitor** | CPU, RAM, open TCP ports, processes. Kill what annoys you |
| **Notes** | Autosaved. Your 3 a.m. ideas survive |
| **Services** | systemd units: failed ones on top, start, stop, restart, logs |
| **Docker** | Containers: logs, shell inside, start, stop, remove |
| **SSH** | Hosts from `~/.ssh/config`, Enter and you are in |
| **Disk** | What ate your space: biggest folders first, dive in, climb out |
| **Ports** | Who listens on what, kill the culprit |
| **Logs** | `journalctl` and `/var/log` files, live |
| **Calculator** | Real expressions: `sqrt(16)^2`, `pi`, `ans`, history |
| **Calendar** | Month view, flip through years |
| **Tasks** | A to-do list that survives restarts |
| **Settings** | Themes, accents, wallpapers, editor, desktop clock |

Plus: session restore, clipboard history, project switcher, your own apps in the dock,
a big clock on the desktop, and image wallpapers in true pixels on Kitty, Ghostty and WezTerm (half-blocks elsewhere).

## BETTER WITH N.SUITE

[n.suite](https://github.com/northlinng/n.suite) is our server toolkit. Together they click:

- Install, update and remove it from the Store, tab **n.suite** (Ubuntu / apt).
- `stk`, `nexp`, `nmail`, `nbots` show up in the app list. `Tab` pins them to the dock.
- Already have `nsuite` on the box? First launch comes up in n.suite colors.
- Terminal windows advertise truecolor, so n.suite renders with its full gradients.

Neither one needs the other.

## MUSCLE MEMORY

| Keys | Action |
| --- | --- |
| `Alt+Space` / `F1` | Spotlight, the answer to everything |
| `Alt+T` `F` `I` `S` `N` `M` `,` | Terminal, Files, Git, Store, Notes, Monitor, Settings |
| `Alt+W` / `Alt+D` / `Alt+Z` | Close / minimize / fullscreen |
| `Alt+G`, `Alt+Left`, `Alt+Right` | Tile all, snap left, snap right |
| `Alt+J` | Next window |
| `Alt+1..4` / `Alt+Shift+1..4` | Go to workspace / send window there |
| `Alt+Enter` / `Alt+\` / `Alt+PageDown` | Terminal: new tab / split / next tab |
| `Alt+P` / `Alt+V` / `Alt+O` | All apps (`Tab` pins) / clipboard / projects |
| `Alt+C` `K` `L` `E` `X` `R` `Y` `A` | Calculator, Calendar, Tasks, Services, Docker, SSH, Ports, Logs |
| `Alt+Q` / `Alt+B` | Quick settings / next wallpaper |
| `Ctrl+Q` | Quit (but why) |

Drag a window by its title. Resize from the bottom-right corner.

## THE FINE PRINT

- **Linux only.**
- Young project, version 0.9. Expect rough edges, report them.
- Settings, notes and session live in `~/.config/tuffos/`. Custom wallpapers go to
  `~/.config/tuffos/wallpapers/` (PNG, JPEG, WebP).
- `tuffos --fresh` starts with a clean desktop.
- Hacking on it: `cargo run --release`.

---

<p align="center"><b>STAY TUFF.</b></p>
