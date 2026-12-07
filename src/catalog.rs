//! Каталог стора и команды пакетных менеджеров. Все строки здесь фиксированы,
//! пользовательский ввод в команды не попадает.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manager {
    Apt,
    Dnf,
    Pacman,
    Brew,
}

pub struct Package {
    pub name: &'static str,
    pub category: &'static str,
    pub about: &'static str,
    /// Исполняемый файл, по которому видно, что пакет установлен.
    pub bin: &'static str,
    /// Имена в apt, dnf, pacman, brew; пустая строка означает «нет».
    names: [&'static str; 4],
    /// Пакет из npm, одинаковый для всех систем.
    npm: &'static str,
    /// Системные вещи, удалять которые из стора нельзя.
    pub keep: bool,
    /// Программа с полноэкранным интерфейсом, её можно открыть из списка приложений.
    pub tui: bool,
}

const fn p(
    name: &'static str,
    category: &'static str,
    about: &'static str,
    bin: &'static str,
    names: [&'static str; 4],
) -> Package {
    Package {
        name,
        category,
        about,
        bin,
        names,
        npm: "",
        keep: false,
        tui: false,
    }
}

const fn tui(mut pkg: Package) -> Package {
    pkg.tui = true;
    pkg
}

const fn keep(mut pkg: Package) -> Package {
    pkg.keep = true;
    pkg
}

const fn npm(
    name: &'static str,
    about: &'static str,
    bin: &'static str,
    pkg: &'static str,
) -> Package {
    Package {
        name,
        category: "AI",
        about,
        bin,
        names: [""; 4],
        npm: pkg,
        keep: false,
        tui: true,
    }
}

const fn same(n: &'static str) -> [&'static str; 4] {
    [n, n, n, n]
}

pub const PACKAGES: &[Package] = &[
    npm(
        "Claude Code",
        "AI-агент Anthropic",
        "claude",
        "@anthropic-ai/claude-code",
    ),
    npm("Codex", "AI-агент OpenAI", "codex", "@openai/codex"),
    npm(
        "Gemini CLI",
        "AI-агент Google",
        "gemini",
        "@google/gemini-cli",
    ),
    tui(p(
        "htop",
        "Приложения",
        "Монитор процессов",
        "htop",
        same("htop"),
    )),
    tui(p(
        "btop",
        "Приложения",
        "Красивый монитор системы",
        "btop",
        same("btop"),
    )),
    tui(p(
        "ncdu",
        "Приложения",
        "Что занимает диск",
        "ncdu",
        same("ncdu"),
    )),
    tui(p(
        "mc",
        "Приложения",
        "Midnight Commander",
        "mc",
        same("mc"),
    )),
    tui(p(
        "ranger",
        "Приложения",
        "Файловый менеджер",
        "ranger",
        same("ranger"),
    )),
    tui(p(
        "nnn",
        "Приложения",
        "Быстрый файловый менеджер",
        "nnn",
        same("nnn"),
    )),
    tui(p(
        "cmus",
        "Приложения",
        "Музыкальный плеер",
        "cmus",
        same("cmus"),
    )),
    tui(p(
        "w3m",
        "Приложения",
        "Браузер в терминале",
        "w3m",
        same("w3m"),
    )),
    tui(p(
        "micro",
        "Редакторы",
        "Простой редактор",
        "micro",
        same("micro"),
    )),
    tui(p("Neovim", "Редакторы", "Редактор", "nvim", same("neovim"))),
    tui(p(
        "Vim",
        "Редакторы",
        "Классика",
        "vim",
        ["vim", "vim-enhanced", "vim", "vim"],
    )),
    keep(p(
        "Git",
        "Разработка",
        "Контроль версий",
        "git",
        same("git"),
    )),
    tui(p("tig", "Разработка", "История git", "tig", same("tig"))),
    tui(p(
        "lazygit",
        "Разработка",
        "Git с интерфейсом",
        "lazygit",
        ["", "", "lazygit", "lazygit"],
    )),
    p(
        "GitHub CLI",
        "Разработка",
        "GitHub из терминала",
        "gh",
        ["gh", "gh", "github-cli", "gh"],
    ),
    p(
        "delta",
        "Разработка",
        "Красивый diff",
        "delta",
        same("git-delta"),
    ),
    p(
        "ShellCheck",
        "Разработка",
        "Проверка shell-скриптов",
        "shellcheck",
        ["shellcheck", "ShellCheck", "shellcheck", "shellcheck"],
    ),
    p(
        "Node.js",
        "Языки",
        "JavaScript",
        "node",
        ["nodejs", "nodejs", "nodejs", "node"],
    ),
    p(
        "npm",
        "Языки",
        "Пакеты JavaScript",
        "npm",
        ["npm", "npm", "npm", "node"],
    ),
    keep(p(
        "Python",
        "Языки",
        "Python 3",
        "python3",
        ["python3", "python3", "python", "python"],
    )),
    p(
        "pipx",
        "Языки",
        "Программы на Python",
        "pipx",
        ["pipx", "pipx", "python-pipx", "pipx"],
    ),
    p(
        "Go",
        "Языки",
        "Компилятор Go",
        "go",
        ["golang-go", "golang", "go", "go"],
    ),
    p(
        "rustup",
        "Языки",
        "Инструменты Rust",
        "rustup",
        same("rustup"),
    ),
    p("Ruby", "Языки", "Ruby", "ruby", same("ruby")),
    p(
        "PHP",
        "Языки",
        "PHP в консоли",
        "php",
        ["php-cli", "php-cli", "php", "php"],
    ),
    p(
        "Docker",
        "DevOps",
        "Контейнеры",
        "docker",
        ["docker.io", "moby-engine", "docker", ""],
    ),
    p("nginx", "DevOps", "Веб-сервер", "nginx", same("nginx")),
    p(
        "PostgreSQL",
        "DevOps",
        "База данных",
        "psql",
        [
            "postgresql",
            "postgresql-server",
            "postgresql",
            "postgresql",
        ],
    ),
    p(
        "SQLite",
        "DevOps",
        "База в файле",
        "sqlite3",
        ["sqlite3", "sqlite", "sqlite", "sqlite"],
    ),
    p(
        "Redis",
        "DevOps",
        "Хранилище в памяти",
        "redis-cli",
        ["redis-server", "redis", "redis", "redis"],
    ),
    p(
        "Ansible",
        "DevOps",
        "Автоматизация серверов",
        "ansible",
        same("ansible"),
    ),
    p(
        "certbot",
        "DevOps",
        "Сертификаты Let's Encrypt",
        "certbot",
        same("certbot"),
    ),
    p(
        "UFW",
        "DevOps",
        "Простой файрвол",
        "ufw",
        ["ufw", "ufw", "ufw", ""],
    ),
    p(
        "fail2ban",
        "DevOps",
        "Защита от перебора",
        "fail2ban-client",
        same("fail2ban"),
    ),
    p(
        "ripgrep",
        "CLI",
        "Быстрый поиск по файлам",
        "rg",
        same("ripgrep"),
    ),
    p(
        "fd",
        "CLI",
        "Поиск файлов",
        "fd",
        ["fd-find", "fd-find", "fd", "fd"],
    ),
    p("bat", "CLI", "cat с подсветкой", "bat", same("bat")),
    p("fzf", "CLI", "Нечёткий поиск", "fzf", same("fzf")),
    p("jq", "CLI", "Работа с JSON", "jq", same("jq")),
    p("tree", "CLI", "Дерево каталогов", "tree", same("tree")),
    tui(p("tmux", "CLI", "Сессии терминала", "tmux", same("tmux"))),
    keep(p("curl", "CLI", "HTTP-запросы", "curl", same("curl"))),
    p(
        "HTTPie",
        "CLI",
        "Удобные HTTP-запросы",
        "http",
        same("httpie"),
    ),
    p("nmap", "CLI", "Сканер сети", "nmap", same("nmap")),
    p(
        "mtr",
        "CLI",
        "Трассировка",
        "mtr",
        ["mtr-tiny", "mtr", "mtr", "mtr"],
    ),
    p(
        "rsync",
        "CLI",
        "Синхронизация файлов",
        "rsync",
        same("rsync"),
    ),
    p("FFmpeg", "CLI", "Видео и звук", "ffmpeg", same("ffmpeg")),
];

pub fn in_path(bin: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

pub fn detect_manager() -> Option<Manager> {
    [
        ("apt-get", Manager::Apt),
        ("dnf", Manager::Dnf),
        ("pacman", Manager::Pacman),
        ("brew", Manager::Brew),
    ]
    .into_iter()
    .find(|(bin, _)| in_path(bin))
    .map(|(_, m)| m)
}

pub fn is_root() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .is_ok_and(|s| s.lines().any(|l| l.starts_with("Uid:\t0\t")))
}

/// Debian и Ubuntu ставят часть программ под другими именами.
pub fn installed(pkg: &Package) -> bool {
    in_path(pkg.bin)
        || match pkg.bin {
            "fd" => in_path("fdfind"),
            "bat" => in_path("batcat"),
            _ => false,
        }
}

/// Команда установки или удаления. Менеджер сам спросит подтверждение.
pub fn command(
    pkg: &Package,
    manager: Option<Manager>,
    root: bool,
    remove: bool,
) -> Option<String> {
    let sudo = if root { "" } else { "sudo " };
    if !pkg.npm.is_empty() {
        let verb = if remove { "uninstall" } else { "install" };
        return Some(format!("{sudo}npm {verb} -g {}", pkg.npm));
    }
    let manager = manager?;
    let name = pkg.names[manager as usize];
    if name.is_empty() || (remove && pkg.keep) {
        return None;
    }
    Some(match (manager, remove) {
        (Manager::Apt, false) => format!("{sudo}apt-get install {name}"),
        (Manager::Apt, true) => format!("{sudo}apt-get remove {name}"),
        (Manager::Dnf, false) => format!("{sudo}dnf install {name}"),
        (Manager::Dnf, true) => format!("{sudo}dnf remove {name}"),
        (Manager::Pacman, false) => format!("{sudo}pacman -S {name}"),
        (Manager::Pacman, true) => format!("{sudo}pacman -R {name}"),
        (Manager::Brew, false) => format!("brew install {name}"),
        (Manager::Brew, true) => format!("brew uninstall {name}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(name: &str) -> &'static Package {
        PACKAGES.iter().find(|p| p.name == name).unwrap()
    }

    #[test]
    fn commands_follow_the_manager() {
        let fd = find("fd");
        assert_eq!(
            command(fd, Some(Manager::Apt), true, false).as_deref(),
            Some("apt-get install fd-find")
        );
        assert_eq!(
            command(fd, Some(Manager::Pacman), false, false).as_deref(),
            Some("sudo pacman -S fd")
        );
        assert_eq!(
            command(find("lazygit"), Some(Manager::Apt), true, false),
            None
        );
    }

    #[test]
    fn system_packages_cannot_be_removed() {
        assert_eq!(
            command(find("Python"), Some(Manager::Apt), true, true),
            None
        );
    }
}
