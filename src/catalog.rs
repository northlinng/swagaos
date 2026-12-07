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
    /// Программа набора n.suite: ставится его менеджером nsuite.
    suite: &'static str,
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
        suite: "",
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
        suite: "",
        keep: false,
        tui: true,
    }
}

const fn suite(
    name: &'static str,
    about: &'static str,
    bin: &'static str,
    id: &'static str,
) -> Package {
    let mut pkg = p(name, "n.suite", about, bin, [""; 4]);
    pkg.suite = id;
    pkg.tui = true;
    pkg
}

/// У n.panel интерфейс в браузере, в списке приложений ей делать нечего.
const fn web(mut pkg: Package) -> Package {
    pkg.tui = false;
    pkg
}

const GET_SUITE: &str =
    "curl -fsSL https://raw.githubusercontent.com/northlinng/n.suite/main/get.sh";

/// n.suite рассчитан на Ubuntu, поэтому без apt команд нет.
fn suite_command(pkg: &Package, verb: &str, ready: bool, sudo: &str) -> String {
    let id = pkg.suite;
    match (verb, ready) {
        (_, true) => format!("{sudo}nsuite {verb} {id}"),
        // Менеджера ещё нет: его вместе с программой принесёт установщик.
        // Без аргументов он открывает мастер настройки сервера.
        (_, false) if id == "core" => format!("{GET_SUITE} | {sudo}bash"),
        (_, false) => format!("{GET_SUITE} | {sudo}bash -s -- {id}"),
    }
}

const fn same(n: &'static str) -> [&'static str; 4] {
    [n, n, n, n]
}

pub const PACKAGES: &[Package] = &[
    keep(suite(
        "n.suite",
        "Менеджер набора и мастер настройки сервера",
        "nsuite",
        "core",
    )),
    suite(
        "VPS STK",
        "Пульт сервера: сайты, службы, бэкапы, файрвол",
        "stk",
        "stk",
    ),
    suite(
        "n.exp",
        "Файловый менеджер, удобный с телефона",
        "nexp",
        "exp",
    ),
    suite("n.mail", "Почта в терминале и в браузере", "nmail", "mail"),
    suite("n.bots", "Telegram-боты и сторож сервера", "nbots", "bots"),
    web(suite(
        "n.panel",
        "Веб-панель сервера в браузере",
        "npanel",
        "panel",
    )),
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

/// Наборы пакетов, которые ставятся одной командой.
pub const PACKS: [(&str, &[&str]); 4] = [
    (
        "Веб-разработка",
        &["Git", "Node.js", "npm", "nginx", "SQLite", "jq", "HTTPie"],
    ),
    (
        "Системный набор",
        &[
            "htop", "ncdu", "tmux", "rsync", "ripgrep", "fd", "fzf", "tree",
        ],
    ),
    ("Python", &["Python", "pipx", "SQLite", "jq"]),
    ("AI-агенты", &["Claude Code", "Codex", "Gemini CLI"]),
];

/// Ставит всё, чего ещё нет. None, если ставить нечего.
pub fn pack_command(names: &[&str], manager: Option<Manager>, root: bool) -> Option<String> {
    let missing = PACKAGES
        .iter()
        .filter(|p| names.contains(&p.name) && !installed(p));
    let (npm, system): (Vec<&Package>, Vec<&Package>) = missing.partition(|p| !p.npm.is_empty());
    let sudo = if root { "" } else { "sudo " };
    let mut commands = Vec::new();
    if let Some(m) = manager {
        let mut list: Vec<&str> = system
            .iter()
            .map(|p| p.names[m as usize])
            .filter(|n| !n.is_empty())
            .collect();
        list.dedup();
        if !list.is_empty() {
            let verb = match m {
                Manager::Apt => format!("{sudo}apt-get install"),
                Manager::Dnf => format!("{sudo}dnf install"),
                Manager::Pacman => format!("{sudo}pacman -S"),
                Manager::Brew => "brew install".into(),
            };
            commands.push(format!("{verb} {}", list.join(" ")));
        }
    }
    if !npm.is_empty() {
        let list: Vec<&str> = npm.iter().map(|p| p.npm).collect();
        commands.push(format!("{sudo}npm install -g {}", list.join(" ")));
    }
    (!commands.is_empty()).then(|| commands.join(" && "))
}

pub fn update_command(pkg: &Package, manager: Option<Manager>, root: bool) -> Option<String> {
    let sudo = if root { "" } else { "sudo " };
    if !pkg.suite.is_empty() {
        return (manager == Some(Manager::Apt))
            .then(|| suite_command(pkg, "update", in_path("nsuite"), sudo));
    }
    if !pkg.npm.is_empty() {
        return Some(format!("{sudo}npm install -g {}@latest", pkg.npm));
    }
    let manager = manager?;
    let name = pkg.names[manager as usize];
    (!name.is_empty()).then(|| match manager {
        Manager::Apt => format!("{sudo}apt-get install --only-upgrade {name}"),
        Manager::Dnf => format!("{sudo}dnf upgrade {name}"),
        // Обновлять один пакет без всей системы в Arch небезопасно.
        Manager::Pacman => format!("{sudo}pacman -Syu"),
        Manager::Brew => format!("brew upgrade {name}"),
    })
}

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
    if !pkg.suite.is_empty() {
        let verb = if remove { "remove" } else { "install" };
        let allowed = manager == Some(Manager::Apt) && !(remove && pkg.keep);
        return allowed.then(|| suite_command(pkg, verb, in_path("nsuite"), sudo));
    }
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
    fn suite_programs_go_through_nsuite() {
        let stk = find("VPS STK");
        assert_eq!(
            suite_command(stk, "install", true, "sudo "),
            "sudo nsuite install stk"
        );
        assert!(suite_command(stk, "install", false, "sudo ").ends_with("| sudo bash -s -- stk"));
        assert!(suite_command(find("n.suite"), "install", false, "").ends_with("| bash"));
        assert_eq!(command(stk, Some(Manager::Pacman), false, false), None);
        assert_eq!(
            command(find("n.suite"), Some(Manager::Apt), false, true),
            None
        );
    }

    #[test]
    fn packs_name_only_known_packages() {
        for (pack, names) in PACKS {
            for name in names {
                assert!(PACKAGES.iter().any(|p| p.name == *name), "{pack}: {name}");
            }
        }
    }

    #[test]
    fn system_packages_cannot_be_removed() {
        assert_eq!(
            command(find("Python"), Some(Manager::Apt), true, true),
            None
        );
    }
}
