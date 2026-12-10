//! Состояние рабочего стола и маршрутизация ввода.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};

use crate::apps::calc::Calc;
use crate::apps::calendar::Calendar;
use crate::apps::disk::Disk;
use crate::apps::files::Files;
use crate::apps::git::Git;
use crate::apps::monitor::Monitor;
use crate::apps::notes::Notes;
use crate::apps::panel::{Kind, Panel};
use crate::apps::settings::Settings;
use crate::apps::store::Store;
use crate::apps::tabs::Tabs;
use crate::apps::tasks::Tasks;
use crate::apps::terminal::Program;
use crate::apps::update::Update;
use crate::apps::{Applet, Ctx, Request};
use crate::catalog;
use crate::clipboard::{self, History};
use crate::config::{self, Config, EDITORS};
use crate::picker::{Item, Pick, Picker};
use crate::sys::Stats;
use crate::theme::THEMES;
use crate::wm::{self, Snap, WORKSPACES, Wm};
use crate::{projects, session, wallpaper};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Terminal,
    Files,
    Git,
    Notes,
    Monitor,
    Settings,
    Update,
    Store,
    Calc,
    Calendar,
    Tasks,
    Services,
    Docker,
    Ssh,
    Ports,
    Logs,
    Disk,
    Apps,
    Clipboard,
    Projects,
    Quick,
    Close,
    Minimize,
    Fullscreen,
    Tile,
    SnapLeft,
    SnapRight,
    NextWindow,
    NextWallpaper,
    Spotlight,
    Quit,
}

pub const COMMANDS: &[(Action, &str, &str)] = &[
    (Action::Terminal, "Новый терминал", "Alt+T"),
    (Action::Files, "Файлы", "Alt+F"),
    (Action::Git, "Git", "Alt+I"),
    (Action::Notes, "Заметки", "Alt+N"),
    (Action::Monitor, "Монитор системы", "Alt+M"),
    (Action::Settings, "Настройки", "Alt+,"),
    (Action::Update, "Обновление TuffOS", "Alt+U"),
    (Action::Store, "Стор", "Alt+S"),
    (Action::Calc, "Калькулятор", "Alt+C"),
    (Action::Calendar, "Календарь", "Alt+K"),
    (Action::Tasks, "Дела", "Alt+L"),
    (Action::Services, "Службы systemd", "Alt+E"),
    (Action::Docker, "Docker", "Alt+X"),
    (Action::Ssh, "SSH-серверы", "Alt+R"),
    (Action::Ports, "Открытые порты", "Alt+Y"),
    (Action::Logs, "Журналы", "Alt+A"),
    (Action::Disk, "Анализатор диска", ""),
    (Action::Apps, "Все приложения", "Alt+P"),
    (Action::Clipboard, "История буфера", "Alt+V"),
    (Action::Projects, "Переключить проект", "Alt+O"),
    (Action::Quick, "Быстрые настройки", "Alt+Q"),
    (Action::Close, "Закрыть окно", "Alt+W"),
    (Action::Minimize, "Свернуть окно", "Alt+D"),
    (Action::Fullscreen, "Полный экран", "Alt+Z"),
    (Action::Tile, "Разложить плиткой", "Alt+G"),
    (Action::SnapLeft, "Прижать влево", "Alt+Left"),
    (Action::SnapRight, "Прижать вправо", "Alt+Right"),
    (Action::NextWindow, "Следующее окно", "Alt+J"),
    (Action::NextWallpaper, "Сменить обои", "Alt+B"),
    (Action::Quit, "Выйти из TuffOS", "Ctrl+Q"),
];

/// Встроенные приложения: ключ для дока, подпись и действие.
pub const BUILTIN: [(&str, &str, Action); 17] = [
    ("terminal", ">_ Терминал", Action::Terminal),
    ("files", "▸ Файлы", Action::Files),
    ("git", "⎇ Git", Action::Git),
    ("store", "⊕ Стор", Action::Store),
    ("notes", "✎ Заметки", Action::Notes),
    ("monitor", "▤ Монитор", Action::Monitor),
    ("settings", "⚙ Настройки", Action::Settings),
    ("update", "↻ Обновить", Action::Update),
    ("calc", "∑ Калькулятор", Action::Calc),
    ("calendar", "▦ Календарь", Action::Calendar),
    ("tasks", "☑ Дела", Action::Tasks),
    ("services", "⚒ Службы", Action::Services),
    ("docker", "▣ Docker", Action::Docker),
    ("ssh", "⇄ SSH", Action::Ssh),
    ("ports", "◉ Порты", Action::Ports),
    ("logs", "≡ Журналы", Action::Logs),
    ("disk", "◔ Диск", Action::Disk),
];

/// Кликабельная область панели или дока.
#[derive(Debug, Clone, Copy)]
pub enum Hit {
    Run(Action),
    Workspace(usize),
    Window(u64),
    /// Номер своей программы из настроек.
    Custom(usize),
}

#[derive(Clone, Copy)]
enum Drag {
    Move {
        id: u64,
        dx: u16,
    },
    Resize {
        id: u64,
    },
    /// Кнопка зажата внутри программы, которая сама обрабатывает мышь.
    Inside {
        id: u64,
    },
}

pub struct App {
    pub wm: Wm<Box<dyn Applet>>,
    pub stats: Stats,
    pub config: Config,
    pub config_dir: PathBuf,
    pub area: Rect,
    pub hits: Vec<(Rect, Hit)>,
    pub picker: Option<Picker>,
    pub history: History,
    pub wallpapers: Vec<String>,
    /// Байты, которые надо отдать внешнему терминалу (буфер обмена).
    pub outbox: String,
    /// Всплывающие уведомления, новые в конце.
    pub toasts: Vec<(String, Instant)>,
    pub quit: bool,
    cwd: PathBuf,
    drag: Option<Drag>,
    saved_session: String,
}

/// Содержимое окна без рамки; в полном экране это весь экран.
fn inner(rect: Rect) -> Rect {
    Rect::new(
        rect.x + 1,
        rect.y + 1,
        rect.width.saturating_sub(2),
        rect.height.saturating_sub(2),
    )
}

fn relative(at: Position, area: Rect) -> Position {
    Position::new(at.x.saturating_sub(area.x), at.y.saturating_sub(area.y))
}

impl App {
    pub fn new(screen: Rect, config_dir: PathBuf) -> Self {
        Self {
            wm: Wm::new(),
            stats: Stats::default(),
            config: Config::load(&config_dir),
            config_dir,
            area: desktop_area(screen),
            hits: Vec::new(),
            picker: None,
            history: History::default(),
            wallpapers: Vec::new(),
            outbox: String::new(),
            saved_session: String::new(),
            toasts: Vec::new(),
            quit: false,
            cwd: std::env::current_dir().unwrap_or_else(|_| config::home_dir()),
            drag: None,
        }
    }

    pub fn wallpaper_dir(&self) -> PathBuf {
        self.config_dir.join("wallpapers")
    }

    pub fn refresh_wallpapers(&mut self) {
        self.wallpapers = wallpaper::all(&self.wallpaper_dir());
    }

    fn session_text(&self) -> String {
        let entries: Vec<session::Entry> = self
            .wm
            .windows
            .iter()
            .filter_map(|w| {
                let (kind, arg) = w.content.session()?;
                Some(session::Entry {
                    kind: kind.to_string(),
                    workspace: w.workspace,
                    rect: w.rect,
                    minimized: w.minimized,
                    fullscreen: w.fullscreen,
                    arg,
                })
            })
            .collect();
        session::serialize(&entries)
    }

    pub fn save_session(&mut self) {
        if !self.config.restore {
            return;
        }
        let text = self.session_text();
        if text == self.saved_session {
            return;
        }
        let result = std::fs::create_dir_all(&self.config_dir)
            .and_then(|_| std::fs::write(self.config_dir.join("session"), &text));
        match result {
            Ok(()) => self.saved_session = text,
            Err(e) => self.notify(format!("Сессия не сохранена: {e}")),
        }
    }

    /// Открывает окна из прошлого запуска. false, если восстанавливать нечего.
    pub fn restore_session(&mut self) -> bool {
        if !self.config.restore {
            return false;
        }
        let Ok(text) = std::fs::read_to_string(self.config_dir.join("session")) else {
            return false;
        };
        for e in session::parse(&text) {
            let dir = Some(PathBuf::from(&e.arg)).filter(|d| d.is_dir());
            let dir = dir.unwrap_or_else(|| self.cwd.clone());
            let before = self.wm.windows.len();
            match e.kind.as_str() {
                "terminal" => self.terminal(&dir, Program::Shell),
                "files" => self.open(Box::new(Files::new(dir, self.config.show_hidden))),
                "git" => self.open(Box::new(Git::open(&dir))),
                "notes" => self.run(Action::Notes),
                "monitor" => self.run(Action::Monitor),
                "settings" => self.run(Action::Settings),
                "update" => self.run(Action::Update),
                "store" => self.run(Action::Store),
                "calc" => self.run(Action::Calc),
                "calendar" => self.run(Action::Calendar),
                "tasks" => self.run(Action::Tasks),
                "services" => self.run(Action::Services),
                "docker" => self.run(Action::Docker),
                "ssh" => self.run(Action::Ssh),
                "ports" => self.run(Action::Ports),
                "logs" => self.run(Action::Logs),
                "disk" => self.run(Action::Disk),
                _ => {}
            }
            if self.wm.windows.len() > before {
                self.wm
                    .place(e.workspace, e.rect, e.minimized, e.fullscreen, self.area);
            }
        }
        !self.wm.windows.is_empty()
    }

    pub fn tick(&mut self) {
        let before = self.stats.battery;
        self.stats.refresh();
        // Предупреждаем один раз, когда заряд опускается ниже порога.
        if let (Some((was, _)), Some((now, false))) = (before, self.stats.battery)
            && was > 15
            && now <= 15
        {
            self.notify(format!("Батарея садится: {now}%"));
        }
        self.wm.windows.iter_mut().for_each(|w| w.content.tick());
        self.wm.windows.retain(|w| !w.content.finished());
        self.toasts
            .retain(|t| t.1.elapsed() < Duration::from_secs(5));
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.toasts.retain(|t| t.0 != text);
        self.toasts.push((text, Instant::now()));
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    fn open(&mut self, applet: Box<dyn Applet>) {
        self.wm.open(applet, self.area);
    }

    /// Открывает единственный экземпляр приложения или поднимает уже открытый.
    fn open_single<A: Applet>(&mut self, make: impl FnOnce(&Self) -> A) {
        let found = self.wm.windows.iter().find(|w| {
            let any: &dyn Any = w.content.as_ref();
            any.is::<A>()
        });
        match found.map(|w| w.id) {
            Some(id) => self.wm.raise(id),
            None => {
                let applet = make(self);
                self.open(Box::new(applet));
            }
        }
    }

    /// Панель одного вида открывается в единственном окне.
    fn open_panel(&mut self, kind: Kind) {
        let found = self.wm.windows.iter().find(|w| {
            w.content
                .session()
                .is_some_and(|(k, _)| Kind::from_key(k) == Some(kind))
        });
        match found.map(|w| w.id) {
            Some(id) => self.wm.raise(id),
            None => self.open(Box::new(Panel::new(kind))),
        }
    }

    fn terminal(&mut self, dir: &Path, program: Program) {
        match Tabs::spawn(dir, program) {
            Ok(t) => self.open(Box::new(t)),
            Err(e) => self.notify(format!("Не удалось запустить: {e}")),
        }
    }

    fn handle_request(&mut self, request: Request) {
        match request {
            Request::None => {}
            Request::Terminal(dir) => self.terminal(&dir, Program::Shell),
            Request::Run { title, script, dir } => {
                let dir = dir.unwrap_or_else(|| self.cwd.clone());
                self.terminal(&dir, Program::Script(&title, &script));
            }
            Request::Edit(file) => {
                let editor = editor(self.config.editor);
                let dir = file.parent().unwrap_or(&self.cwd).to_path_buf();
                self.terminal(&dir, Program::Edit(&editor, &file));
            }
            Request::SaveConfig => {
                if let Err(e) = self.config.save(&self.config_dir) {
                    self.notify(format!("Настройки не сохранены: {e}"));
                }
            }
            Request::Notify(text) => self.notify(text),
        }
    }

    pub fn run(&mut self, action: Action) {
        let area = self.area;
        match action {
            Action::Terminal => {
                let dir = self.cwd.clone();
                self.terminal(&dir, Program::Shell);
            }
            Action::Store => self.open_single(|_| Store::default()),
            Action::Apps => self.picker = Some(Picker::new("Приложения", self.app_items())),
            Action::Clipboard => {
                if self.history.0.is_empty() {
                    self.notify("Буфер пуст: выделите текст в терминале мышью");
                } else {
                    let items = self
                        .history
                        .0
                        .iter()
                        .map(|t| Item {
                            label: t.split_whitespace().collect::<Vec<_>>().join(" "),
                            hint: String::new(),
                            pick: Pick::Paste(t.clone()),
                        })
                        .collect();
                    self.picker = Some(Picker::new("Буфер", items));
                }
            }
            Action::Projects => {
                let items = projects::find(&config::home_dir())
                    .into_iter()
                    .map(|p| Item {
                        label: p.to_string_lossy().into_owned(),
                        hint: String::new(),
                        pick: Pick::Project(p),
                    })
                    .collect::<Vec<_>>();
                if items.is_empty() {
                    self.notify("В домашней папке нет git-проектов");
                } else {
                    self.picker = Some(Picker::new("Проекты", items));
                }
            }
            Action::Quick => {
                self.refresh_wallpapers();
                self.picker = Some(Picker::new("Быстрые настройки", self.quick_items()));
            }
            Action::Files => {
                let files = Files::new(self.cwd.clone(), self.config.show_hidden);
                self.open(Box::new(files));
            }
            Action::Git => self.open(Box::new(Git::open(&self.cwd))),
            Action::Notes => {
                self.open_single(|app| Notes::open(app.config_dir.join("notes.md")));
            }
            Action::Monitor => self.open_single(|_| Monitor::default()),
            Action::Calc => self.open_single(|_| Calc::default()),
            Action::Calendar => self.open_single(|_| Calendar::default()),
            Action::Tasks => self.open_single(|app| Tasks::open(app.config_dir.join("tasks.txt"))),
            Action::Services => self.open_panel(Kind::Services),
            Action::Docker => self.open_panel(Kind::Docker),
            Action::Ssh => self.open_panel(Kind::Ssh),
            Action::Ports => self.open_panel(Kind::Ports),
            Action::Logs => self.open_panel(Kind::Logs),
            Action::Disk => self.open_single(|_| Disk::open(crate::config::home_dir())),
            Action::Settings => self.open_single(|_| Settings::default()),
            Action::Update => self.open_single(|_| Update::default()),
            Action::Close => {
                if let Some(id) = self.wm.focused_id() {
                    self.wm.close(id);
                }
            }
            Action::Minimize => {
                if let Some(w) = self.wm.focused_mut() {
                    w.minimized = true;
                }
            }
            Action::Fullscreen => {
                if let Some(w) = self.wm.focused_mut() {
                    w.fullscreen = !w.fullscreen;
                }
            }
            Action::Tile => self.wm.tile(area),
            Action::SnapLeft => self.wm.snap(Snap::Left, area),
            Action::SnapRight => self.wm.snap(Snap::Right, area),
            Action::NextWindow => self.wm.cycle(),
            Action::NextWallpaper => {
                self.refresh_wallpapers();
                let now = self
                    .wallpapers
                    .iter()
                    .position(|w| *w == self.config.wallpaper);
                let next = now.map_or(0, |i| (i + 1) % self.wallpapers.len().max(1));
                if let Some(name) = self.wallpapers.get(next) {
                    self.config.wallpaper.clone_from(name);
                    self.handle_request(Request::SaveConfig);
                }
            }
            Action::Spotlight => {
                let items = COMMANDS
                    .iter()
                    .map(|&(a, label, keys)| Item {
                        label: label.into(),
                        hint: keys.into(),
                        pick: Pick::Action(a),
                    })
                    .collect();
                self.picker = Some(Picker::new("Spotlight", items));
            }
            Action::Quit => self.quit = true,
        }
    }

    pub fn handle(&mut self, event: Event, screen: Rect) {
        match event {
            Event::Key(k) if k.kind != KeyEventKind::Release => self.key(k),
            Event::Mouse(m) => self.mouse(m, screen),
            Event::Paste(text) => {
                self.history.push(text.clone());
                if let Some(w) = self.wm.focused_mut() {
                    w.content.paste(&text);
                }
            }
            Event::Resize(w, h) => {
                self.area = desktop_area(Rect::new(0, 0, w, h));
                for win in &mut self.wm.windows {
                    win.rect = wm::clamp(win.rect, self.area);
                }
            }
            _ => {}
        }
    }

    fn key(&mut self, k: KeyEvent) {
        if self.picker.is_some() {
            return self.picker_key(k);
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('q') {
            return self.run(Action::Quit);
        }
        if k.code == KeyCode::F(1) {
            return self.run(Action::Spotlight);
        }
        if k.modifiers.contains(KeyModifiers::ALT) && self.hotkey(k.code) {
            return;
        }
        let Some(id) = self.wm.focused_id() else {
            return;
        };
        let mut ctx = Ctx {
            wallpapers: &self.wallpapers,
            config: &mut self.config,
            stats: &self.stats,
        };
        if let Some(w) = self.wm.get_mut(id) {
            let request = w.content.key(k, &mut ctx);
            self.handle_request(request);
        }
    }

    /// Обрабатывает сочетания с Alt. Возвращает false, если клавиша не наша.
    fn hotkey(&mut self, code: KeyCode) -> bool {
        let action = match code {
            KeyCode::Char(' ') => Action::Spotlight,
            KeyCode::Char('t') => Action::Terminal,
            KeyCode::Char('f') => Action::Files,
            KeyCode::Char('i') => Action::Git,
            KeyCode::Char('n') => Action::Notes,
            KeyCode::Char('m') => Action::Monitor,
            KeyCode::Char(',') => Action::Settings,
            KeyCode::Char('s') => Action::Store,
            KeyCode::Char('c') => Action::Calc,
            KeyCode::Char('k') => Action::Calendar,
            KeyCode::Char('l') => Action::Tasks,
            KeyCode::Char('e') => Action::Services,
            KeyCode::Char('x') => Action::Docker,
            KeyCode::Char('r') => Action::Ssh,
            KeyCode::Char('y') => Action::Ports,
            KeyCode::Char('a') => Action::Logs,
            KeyCode::Char('u') => Action::Update,
            KeyCode::Char('p') => Action::Apps,
            KeyCode::Char('v') => Action::Clipboard,
            KeyCode::Char('o') => Action::Projects,
            KeyCode::Char('q') => Action::Quick,
            KeyCode::Char('h') => Action::Spotlight,
            KeyCode::Char('w') => Action::Close,
            KeyCode::Char('d') => Action::Minimize,
            KeyCode::Char('z') => Action::Fullscreen,
            KeyCode::Char('g') => Action::Tile,
            KeyCode::Char('j') => Action::NextWindow,
            KeyCode::Char('b') => Action::NextWallpaper,
            KeyCode::Left => Action::SnapLeft,
            KeyCode::Right => Action::SnapRight,
            KeyCode::Char(c @ '1'..='4') => {
                self.wm.workspace = c as usize - '1' as usize;
                return true;
            }
            // Alt+Shift+цифра приходит как символ верхнего регистра.
            KeyCode::Char(c) => match "!@#$".find(c) {
                Some(ws) if ws < WORKSPACES => {
                    if let Some(w) = self.wm.focused_mut() {
                        w.workspace = ws;
                    }
                    return true;
                }
                _ => return false,
            },
            _ => return false,
        };
        self.run(action);
        true
    }

    /// Встроенные приложения, свои программы и установленные программы из стора.
    fn app_items(&self) -> Vec<Item> {
        let pinned = |key: &str| {
            if self.config.dock.iter().any(|d| d == key) {
                "★"
            } else {
                ""
            }
            .to_string()
        };
        let builtin = BUILTIN.iter().map(|&(key, label, action)| Item {
            label: label.into(),
            hint: pinned(key),
            pick: Pick::Action(action),
        });
        let custom = self.config.custom.iter().map(|(name, cmd)| Item {
            label: name.clone(),
            hint: pinned(name),
            pick: Pick::Program(name.clone(), cmd.clone()),
        });
        let store = catalog::PACKAGES
            .iter()
            .filter(|p| p.tui && catalog::installed(p))
            .filter(|p| !self.config.custom.iter().any(|c| c.0 == p.name))
            .map(|p| Item {
                label: p.name.into(),
                hint: String::new(),
                pick: Pick::Program(p.name.into(), p.bin.into()),
            });
        builtin.chain(custom).chain(store).collect()
    }

    fn quick_items(&self) -> Vec<Item> {
        let item = |label: String, on: bool, pick: Pick| Item {
            label,
            hint: if on { "✓".into() } else { String::new() },
            pick,
        };
        let mut items = Vec::new();
        if catalog::in_path("wpctl") {
            for (label, args) in [
                ("Громче", "set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+"),
                ("Тише", "set-volume @DEFAULT_AUDIO_SINK@ 5%-"),
                ("Звук вкл/выкл", "set-mute @DEFAULT_AUDIO_SINK@ toggle"),
            ] {
                items.push(item(label.into(), false, Pick::Volume(args)));
            }
        }
        for (i, (name, _)) in THEMES.iter().enumerate() {
            items.push(item(
                format!("Тема: {name}"),
                i == self.config.theme,
                Pick::Theme(i),
            ));
        }
        for name in &self.wallpapers {
            let on = *name == self.config.wallpaper;
            items.push(item(
                format!("Обои: {name}"),
                on,
                Pick::Wallpaper(name.clone()),
            ));
        }
        items
    }

    /// Закрепляет выбранное приложение в доке или открепляет его.
    fn toggle_pin(&mut self, pick: &Pick) {
        let key = match pick {
            Pick::Action(a) => BUILTIN.iter().find(|b| b.2 == *a).map(|b| b.0.to_string()),
            Pick::Program(name, cmd) => {
                if !self.config.custom.iter().any(|c| c.0 == *name) {
                    self.config.custom.push((name.clone(), cmd.clone()));
                }
                Some(name.clone())
            }
            _ => None,
        };
        let Some(key) = key else { return };
        match self.config.dock.iter().position(|d| *d == key) {
            Some(i) => drop(self.config.dock.remove(i)),
            None => self.config.dock.push(key),
        }
        self.handle_request(Request::SaveConfig);
    }

    pub fn start_program(&mut self, name: &str, command: &str) {
        let dir = self.cwd.clone();
        self.terminal(&dir, Program::Script(name, command));
    }

    fn choose(&mut self, pick: Pick) {
        match pick {
            Pick::Action(a) => self.run(a),
            Pick::Paste(text) => {
                if let Some(w) = self.wm.focused_mut() {
                    w.content.paste(&text);
                }
            }
            Pick::Project(dir) => {
                self.notify(format!("Проект: {}", dir.display()));
                self.cwd = dir;
            }
            Pick::Program(name, command) => self.start_program(&name, &command),
            Pick::Wallpaper(name) => {
                self.config.wallpaper = name;
                self.handle_request(Request::SaveConfig);
            }
            Pick::Theme(theme) => {
                self.config.theme = theme;
                self.handle_request(Request::SaveConfig);
            }
            Pick::Volume(args) => {
                let ok = std::process::Command::new("wpctl")
                    .args(args.split(' '))
                    .output()
                    .is_ok_and(|o| o.status.success());
                if !ok {
                    self.notify("Не удалось изменить громкость");
                }
            }
        }
    }

    fn picker_key(&mut self, k: KeyEvent) {
        let Some(s) = &mut self.picker else { return };
        let count = s.matches().len();
        match k.code {
            KeyCode::Esc => self.picker = None,
            KeyCode::Up => s.selected = s.selected.saturating_sub(1),
            KeyCode::Down => s.selected = (s.selected + 1).min(count.saturating_sub(1)),
            KeyCode::Backspace => {
                s.query.pop();
                s.selected = 0;
            }
            KeyCode::Char(c) => {
                s.query.push(c);
                s.selected = 0;
            }
            KeyCode::Tab if s.title == "Приложения" => {
                let (selected, query) = (s.selected, s.query.clone());
                if let Some(pick) = s.matches().get(selected).map(|i| i.pick.clone()) {
                    self.toggle_pin(&pick);
                    let mut fresh = Picker::new("Приложения", self.app_items());
                    fresh.selected = selected;
                    fresh.query = query;
                    self.picker = Some(fresh);
                }
            }
            KeyCode::Enter => {
                let pick = s.matches().get(s.selected).map(|i| i.pick.clone());
                // Ничего не нашлось в приложениях: добавляем запрос как свою программу.
                let add = (pick.is_none() && s.title == "Приложения" && !s.query.trim().is_empty())
                    .then(|| s.query.trim().to_string());
                self.picker = None;
                if let Some(p) = pick {
                    self.choose(p);
                } else if let Some(command) = add {
                    let name = command
                        .split_whitespace()
                        .next()
                        .unwrap_or("app")
                        .replace([',', '|', '='], "");
                    self.toggle_pin(&Pick::Program(name.clone(), command));
                    self.notify(format!("Добавлено в док: {name}"));
                }
            }
            _ => {}
        }
    }

    /// Отдаёт событие мыши приложению в окне `id`. true, если оно его забрало.
    fn forward(&mut self, id: u64, event: MouseEvent, screen: Rect) -> bool {
        let Some(w) = self.wm.get_mut(id) else {
            return false;
        };
        let area = if w.fullscreen { screen } else { inner(w.rect) };
        if area.is_empty() {
            return false;
        }
        let x = event.column.clamp(area.x, area.right() - 1);
        let y = event.row.clamp(area.y, area.bottom() - 1);
        let taken = w
            .content
            .raw_mouse(event, relative(Position::new(x, y), area));
        if let Some(text) = w.content.take_copied() {
            self.outbox.push_str(&clipboard::osc52(&text));
            self.history.push(text);
            self.notify("Скопировано");
        }
        taken
    }

    /// Окно под курсором (в полном экране всегда активное).
    fn window_at(&self, at: Position) -> Option<(u64, Rect, bool)> {
        let focused = self.wm.focused_id();
        self.wm
            .windows
            .iter()
            .rev()
            .filter(|w| self.wm.visible(w))
            .find(|w| (w.fullscreen && Some(w.id) == focused) || w.rect.contains(at))
            .map(|w| (w.id, w.rect, w.fullscreen))
    }

    fn mouse(&mut self, m: MouseEvent, screen: Rect) {
        let at = Position::new(m.column, m.row);
        if let Some(picker) = &mut self.picker {
            let count = picker.matches().len();
            match m.kind {
                MouseEventKind::ScrollUp => {
                    picker.selected = picker.selected.saturating_sub(3);
                    return;
                }
                MouseEventKind::ScrollDown => {
                    picker.selected = (picker.selected + 3).min(count.saturating_sub(1));
                    return;
                }
                _ => {}
            }
        }
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => self.click(m, screen),
            MouseEventKind::Drag(_) => match self.drag {
                Some(Drag::Inside { id }) => {
                    self.forward(id, m, screen);
                }
                _ => self.drag_to(at),
            },
            MouseEventKind::Up(_) => {
                if let Some(Drag::Inside { id }) = self.drag.take() {
                    self.forward(id, m, screen);
                }
            }
            MouseEventKind::Down(_) => {
                if let Some((id, rect, full)) = self.window_at(at)
                    && (full || inner(rect).contains(at))
                {
                    self.wm.raise(id);
                    if self.forward(id, m, screen) {
                        self.drag = Some(Drag::Inside { id });
                    }
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let delta = if m.kind == MouseEventKind::ScrollUp {
                    3
                } else {
                    -3
                };
                // Колесо крутит окно под курсором, не меняя фокус.
                if let Some((id, _, _)) = self.window_at(at)
                    && !self.forward(id, m, screen)
                    && let Some(w) = self.wm.get_mut(id)
                {
                    w.content.scroll(delta);
                }
            }
            _ => {}
        }
    }

    fn click(&mut self, m: MouseEvent, screen: Rect) {
        let at = Position::new(m.column, m.row);
        if self.picker.is_some() {
            let picked = self.picker.as_ref().and_then(|picker| {
                let found = picker.matches();
                let width = 60.min(screen.width);
                let height = (found.len() as u16 + 4).clamp(5, 24).min(screen.height);
                let rect = Rect::new(
                    (screen.width - width) / 2,
                    (screen.height - height) / 3,
                    width,
                    height,
                );
                if !rect.contains(at) {
                    return None;
                }
                let rows = usize::from(height.saturating_sub(4));
                let top = picker.selected.saturating_add(1).saturating_sub(rows);
                let row = usize::from(at.y.saturating_sub(rect.y.saturating_add(3))) + top;
                found.get(row).map(|item| item.pick.clone())
            });
            if let Some(pick) = picked {
                self.picker = None;
                self.choose(pick);
            } else if self.picker.as_ref().is_some_and(|_| {
                let width = 60.min(screen.width);
                let height = (self.picker.as_ref().unwrap().matches().len() as u16 + 4)
                    .clamp(5, 24)
                    .min(screen.height);
                Rect::new(
                    (screen.width - width) / 2,
                    (screen.height - height) / 3,
                    width,
                    height,
                )
                .contains(at)
            }) {
                // Clicked the picker frame or its search field; keep it open.
            } else {
                self.picker = None;
            }
            return;
        }
        let full = self.wm.focused_mut().is_some_and(|w| w.fullscreen);
        if !full && let Some(&(_, hit)) = self.hits.iter().find(|(r, _)| r.contains(at)) {
            match hit {
                Hit::Run(a) => self.run(a),
                Hit::Workspace(ws) => self.wm.workspace = ws,
                Hit::Window(id) => self.wm.raise(id),
                Hit::Custom(i) => {
                    if let Some((name, cmd)) = self.config.custom.get(i).cloned() {
                        self.start_program(&name, &cmd);
                    }
                }
            }
            return;
        }
        let Some((id, r, full)) = self.window_at(at) else {
            return;
        };
        self.wm.raise(id);
        if !full && at.y == r.y {
            // Три кнопки слева в заголовке: закрыть, свернуть, развернуть.
            match at.x - r.x {
                2 => self.run(Action::Close),
                4 => self.run(Action::Minimize),
                6 => self.run(Action::Fullscreen),
                dx => self.drag = Some(Drag::Move { id, dx }),
            }
        } else if !full && at.x + 2 >= r.right() && at.y + 1 == r.bottom() {
            self.drag = Some(Drag::Resize { id });
        } else {
            let area = if full { screen } else { inner(r) };
            if !area.contains(at) {
                return;
            }
            if self.forward(id, m, screen) {
                self.drag = Some(Drag::Inside { id });
                return;
            }
            let mut ctx = Ctx {
                wallpapers: &self.wallpapers,
                config: &mut self.config,
                stats: &self.stats,
            };
            if let Some(w) = self.wm.get_mut(id) {
                let request = w.content.click(relative(at, area), &mut ctx);
                self.handle_request(request);
            }
        }
    }

    fn drag_to(&mut self, at: Position) {
        let area = self.area;
        match self.drag {
            Some(Drag::Move { id, dx }) => {
                if let Some(w) = self.wm.get_mut(id) {
                    let moved = Rect {
                        x: at.x.saturating_sub(dx),
                        y: at.y,
                        ..w.rect
                    };
                    w.rect = wm::clamp(moved, area);
                }
            }
            Some(Drag::Resize { id }) => {
                if let Some(w) = self.wm.get_mut(id) {
                    let width = (at.x + 1)
                        .saturating_sub(w.rect.x)
                        .min(area.right().saturating_sub(w.rect.x));
                    let height = (at.y + 1)
                        .saturating_sub(w.rect.y)
                        .min(area.bottom().saturating_sub(w.rect.y));
                    w.rect = wm::clamp(
                        Rect {
                            width,
                            height,
                            ..w.rect
                        },
                        area,
                    );
                }
            }
            _ => {}
        }
    }
}

/// Выбранный в настройках, затем $VISUAL, $EDITOR и то, что есть в системе.
fn editor(choice: usize) -> String {
    let chosen = EDITORS
        .get(choice)
        .filter(|name| choice > 0 && catalog::in_path(name));
    chosen
        .map(|s| s.to_string())
        .or_else(|| {
            ["VISUAL", "EDITOR"]
                .iter()
                .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        })
        .unwrap_or_else(|| {
            ["micro", "nano", "vim"]
                .into_iter()
                .find(|n| catalog::in_path(n))
                .unwrap_or("vi")
                .to_string()
        })
}

/// Всё между верхней панелью (1 строка) и доком (3 строки).
pub fn desktop_area(screen: Rect) -> Rect {
    Rect::new(0, 1, screen.width, screen.height.saturating_sub(4))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    /// Все приложения открываются и рисуются на экранах разного размера без паники.
    #[test]
    fn every_app_draws_at_any_size() {
        let dir = std::env::temp_dir().join(format!("tuffos-ui-{}", std::process::id()));
        for (w, h) in [(120, 40), (40, 12), (10, 5), (2, 2)] {
            let screen = Rect::new(0, 0, w, h);
            let mut app = App::new(screen, dir.clone());
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut paper = crate::wallpaper::Wallpaper::default();
            app.refresh_wallpapers();
            for &(action, _, _) in COMMANDS {
                if matches!(action, Action::Quit | Action::Terminal | Action::Projects) {
                    continue;
                }
                app.run(action);
                app.tick();
                term.draw(|f| ui::draw(f, &mut app, &mut paper)).unwrap();
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn single_instance_apps_are_not_duplicated() {
        let dir = std::env::temp_dir().join(format!("tuffos-one-{}", std::process::id()));
        let mut app = App::new(Rect::new(0, 0, 100, 30), dir);
        app.run(Action::Settings);
        app.run(Action::Settings);
        assert_eq!(app.wm.windows.len(), 1);
    }
}
