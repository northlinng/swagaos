//! Состояние рабочего стола и маршрутизация ввода.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};

use crate::apps::files::Files;
use crate::apps::git::Git;
use crate::apps::monitor::Monitor;
use crate::apps::notes::Notes;
use crate::apps::settings::Settings;
use crate::apps::terminal::Term;
use crate::apps::{Applet, Ctx, Request};
use crate::config::{self, Config};
use crate::sys::Stats;
use crate::theme::WALLPAPERS;
use crate::wm::{self, Snap, WORKSPACES, Wm};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Terminal,
    Files,
    Git,
    Notes,
    Monitor,
    Settings,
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
    (Action::Close, "Закрыть окно", "Alt+W"),
    (Action::Minimize, "Свернуть окно", "Alt+D"),
    (Action::Fullscreen, "Полный экран", "Alt+Z"),
    (Action::Tile, "Разложить плиткой", "Alt+G"),
    (Action::SnapLeft, "Прижать влево", "Alt+Left"),
    (Action::SnapRight, "Прижать вправо", "Alt+Right"),
    (Action::NextWindow, "Следующее окно", "Alt+J"),
    (Action::NextWallpaper, "Сменить обои", "Alt+B"),
    (Action::Quit, "Выйти из SwagaOS", "Ctrl+Q"),
];

/// Кликабельная область панели или дока.
#[derive(Debug, Clone, Copy)]
pub enum Hit {
    Run(Action),
    Workspace(usize),
    Window(u64),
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

#[derive(Default)]
pub struct Spotlight {
    pub query: String,
    pub selected: usize,
}

impl Spotlight {
    pub fn matches(&self) -> Vec<&'static (Action, &'static str, &'static str)> {
        let q = self.query.to_lowercase();
        COMMANDS
            .iter()
            .filter(|c| c.1.to_lowercase().contains(&q))
            .collect()
    }
}

pub struct App {
    pub wm: Wm<Box<dyn Applet>>,
    pub stats: Stats,
    pub config: Config,
    pub config_dir: PathBuf,
    pub area: Rect,
    pub hits: Vec<(Rect, Hit)>,
    pub spotlight: Option<Spotlight>,
    pub notice: Option<(String, Instant)>,
    pub quit: bool,
    cwd: PathBuf,
    drag: Option<Drag>,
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
            spotlight: None,
            notice: None,
            quit: false,
            cwd: std::env::current_dir().unwrap_or_else(|_| config::home_dir()),
            drag: None,
        }
    }

    pub fn tick(&mut self) {
        self.stats.refresh();
        self.wm.windows.iter_mut().for_each(|w| w.content.tick());
        self.wm.windows.retain(|w| !w.content.finished());
        if self
            .notice
            .as_ref()
            .is_some_and(|n| n.1.elapsed() > Duration::from_secs(5))
        {
            self.notice = None;
        }
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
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

    fn terminal(&mut self, dir: &Path, program: Option<(&str, &Path)>) {
        match Term::spawn(dir, program) {
            Ok(t) => self.open(Box::new(t)),
            Err(e) => self.notify(format!("Не удалось запустить: {e}")),
        }
    }

    fn handle_request(&mut self, request: Request) {
        match request {
            Request::None => {}
            Request::Terminal(dir) => self.terminal(&dir, None),
            Request::Edit(file) => {
                let editor = editor();
                let dir = file.parent().unwrap_or(&self.cwd).to_path_buf();
                self.terminal(&dir, Some((&editor, &file)));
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
                self.terminal(&dir, None);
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
            Action::Settings => self.open_single(|_| Settings::default()),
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
                self.config.wallpaper = (self.config.wallpaper + 1) % WALLPAPERS.len();
                self.handle_request(Request::SaveConfig);
            }
            Action::Spotlight => self.spotlight = Some(Spotlight::default()),
            Action::Quit => self.quit = true,
        }
    }

    pub fn handle(&mut self, event: Event, screen: Rect) {
        match event {
            Event::Key(k) if k.kind != KeyEventKind::Release => self.key(k),
            Event::Mouse(m) => self.mouse(m, screen),
            Event::Paste(text) => {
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
        self.notice = None;
        if self.spotlight.is_some() {
            return self.spotlight_key(k);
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

    fn spotlight_key(&mut self, k: KeyEvent) {
        let Some(s) = &mut self.spotlight else { return };
        let count = s.matches().len();
        match k.code {
            KeyCode::Esc => self.spotlight = None,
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
            KeyCode::Enter => {
                let action = s.matches().get(s.selected).map(|c| c.0);
                self.spotlight = None;
                if let Some(a) = action {
                    self.run(a);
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
        w.content
            .raw_mouse(event, relative(Position::new(x, y), area))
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
        self.notice = None;
        if self.spotlight.take().is_some() {
            return;
        }
        let full = self.wm.focused_mut().is_some_and(|w| w.fullscreen);
        if !full && let Some(&(_, hit)) = self.hits.iter().find(|(r, _)| r.contains(at)) {
            match hit {
                Hit::Run(a) => self.run(a),
                Hit::Workspace(ws) => self.wm.workspace = ws,
                Hit::Window(id) => self.wm.raise(id),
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

/// $VISUAL, затем $EDITOR, затем то, что есть в системе.
fn editor() -> String {
    ["VISUAL", "EDITOR"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| {
            let found = |name: &str| {
                std::env::var_os("PATH")
                    .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
            };
            ["micro", "nano", "vim"]
                .into_iter()
                .find(|n| found(n))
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
        let dir = std::env::temp_dir().join(format!("swagaos-ui-{}", std::process::id()));
        for (w, h) in [(120, 40), (40, 12), (10, 5), (2, 2)] {
            let screen = Rect::new(0, 0, w, h);
            let mut app = App::new(screen, dir.clone());
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            for &(action, _, _) in COMMANDS {
                if matches!(action, Action::Quit | Action::Terminal) {
                    continue;
                }
                app.run(action);
                app.tick();
                term.draw(|f| ui::draw(f, &mut app)).unwrap();
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn single_instance_apps_are_not_duplicated() {
        let dir = std::env::temp_dir().join(format!("swagaos-one-{}", std::process::id()));
        let mut app = App::new(Rect::new(0, 0, 100, 30), dir);
        app.run(Action::Settings);
        app.run(Action::Settings);
        assert_eq!(app.wm.windows.len(), 1);
    }
}
