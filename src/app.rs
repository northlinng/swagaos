//! Состояние рабочего стола и обработка ввода.

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};

use crate::sys::Stats;
use crate::term::Term;
use crate::wm::{self, Snap, WORKSPACES, Wm};

pub enum Content {
    Terminal(Box<Term>),
    Monitor,
}

impl Content {
    pub fn title(&self) -> &'static str {
        match self {
            Content::Terminal(_) => "Терминал",
            Content::Monitor => "Монитор",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    NewTerminal,
    OpenMonitor,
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
    (Action::NewTerminal, "Новый терминал", "Alt+T"),
    (Action::OpenMonitor, "Монитор системы", "Alt+M"),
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
    Move { id: u64, dx: u16, dy: u16 },
    Resize { id: u64 },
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
    pub wm: Wm<Content>,
    pub stats: Stats,
    pub area: Rect,
    pub hits: Vec<(Rect, Hit)>,
    pub spotlight: Option<Spotlight>,
    pub wallpaper: usize,
    pub error: Option<String>,
    pub quit: bool,
    drag: Option<Drag>,
}

impl App {
    pub fn new(screen: Rect) -> Self {
        Self {
            wm: Wm::new(),
            stats: Stats::default(),
            area: desktop_area(screen),
            hits: Vec::new(),
            spotlight: None,
            wallpaper: 0,
            error: None,
            quit: false,
            drag: None,
        }
    }

    pub fn tick(&mut self) {
        self.stats.refresh();
        self.wm
            .windows
            .retain(|w| !matches!(&w.content, Content::Terminal(t) if t.exited()));
    }

    pub fn run(&mut self, action: Action) {
        let area = self.area;
        let focused = self.wm.focused_id();
        match action {
            Action::NewTerminal => match Term::spawn() {
                Ok(t) => self.wm.open(Content::Terminal(Box::new(t)), area),
                Err(e) => self.error = Some(format!("Не удалось открыть терминал: {e}")),
            },
            Action::OpenMonitor => {
                let existing = self
                    .wm
                    .windows
                    .iter()
                    .find(|w| matches!(w.content, Content::Monitor));
                match existing.map(|w| w.id) {
                    Some(id) => self.wm.raise(id),
                    None => self.wm.open(Content::Monitor, area),
                }
            }
            Action::Close => {
                if let Some(id) = focused {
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
            Action::NextWallpaper => self.wallpaper += 1,
            Action::Spotlight => self.spotlight = Some(Spotlight::default()),
            Action::Quit => self.quit = true,
        }
    }

    pub fn handle(&mut self, event: Event) {
        match event {
            Event::Key(k) if k.kind != KeyEventKind::Release => self.key(k),
            Event::Mouse(m) => self.mouse(m),
            Event::Paste(text) => {
                if let Some(t) = self.focused_term() {
                    let bracketed = t.parser.lock().is_ok_and(|p| p.screen().bracketed_paste());
                    if bracketed {
                        t.send(format!("\x1b[200~{text}\x1b[201~").as_bytes());
                    } else {
                        t.send(text.as_bytes());
                    }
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

    fn focused_term(&mut self) -> Option<&mut Term> {
        match &mut self.wm.focused_mut()?.content {
            Content::Terminal(t) => Some(t),
            Content::Monitor => None,
        }
    }

    fn key(&mut self, k: KeyEvent) {
        self.error = None;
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
        if let Some(t) = self.focused_term() {
            let app_cursor = t
                .parser
                .lock()
                .is_ok_and(|p| p.screen().application_cursor());
            if let Some(bytes) = encode_key(k, app_cursor) {
                t.send(&bytes);
            }
        }
    }

    /// Обрабатывает сочетания с Alt. Возвращает false, если клавиша не наша.
    fn hotkey(&mut self, code: KeyCode) -> bool {
        let action = match code {
            KeyCode::Char(' ') => Action::Spotlight,
            KeyCode::Char('t') => Action::NewTerminal,
            KeyCode::Char('m') => Action::OpenMonitor,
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

    fn mouse(&mut self, m: MouseEvent) {
        let at = Position::new(m.column, m.row);
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => self.click(at),
            MouseEventKind::Drag(MouseButton::Left) => self.drag_to(at),
            MouseEventKind::Up(_) => self.drag = None,
            MouseEventKind::ScrollUp => self.scroll(3),
            MouseEventKind::ScrollDown => self.scroll(-3),
            _ => {}
        }
    }

    fn scroll(&mut self, delta: isize) {
        if let Some(t) = self.focused_term() {
            t.scroll(delta);
        }
    }

    fn click(&mut self, at: Position) {
        self.error = None;
        if self.spotlight.take().is_some() {
            return;
        }
        let full = self.wm.focused_mut().is_some_and(|w| w.fullscreen);
        if full {
            return;
        }
        if let Some(&(_, hit)) = self.hits.iter().find(|(r, _)| r.contains(at)) {
            match hit {
                Hit::Run(a) => self.run(a),
                Hit::Workspace(ws) => self.wm.workspace = ws,
                Hit::Window(id) => self.wm.raise(id),
            }
            return;
        }
        let Some((id, r)) = self
            .wm
            .windows
            .iter()
            .rev()
            .find(|w| self.wm.visible(w) && w.rect.contains(at))
            .map(|w| (w.id, w.rect))
        else {
            return;
        };
        self.wm.raise(id);
        if at.y == r.y {
            // Три кнопки слева в заголовке: закрыть, свернуть, развернуть.
            match at.x - r.x {
                2 => self.run(Action::Close),
                4 => self.run(Action::Minimize),
                6 => self.run(Action::Fullscreen),
                _ => {
                    self.drag = Some(Drag::Move {
                        id,
                        dx: at.x - r.x,
                        dy: 0,
                    })
                }
            }
        } else if at.x + 2 >= r.right() && at.y + 1 == r.bottom() {
            self.drag = Some(Drag::Resize { id });
        }
    }

    fn drag_to(&mut self, at: Position) {
        let area = self.area;
        match self.drag {
            Some(Drag::Move { id, dx, dy }) => {
                if let Some(w) = self.wm.get_mut(id) {
                    let moved = Rect {
                        x: at.x.saturating_sub(dx),
                        y: at.y.saturating_sub(dy),
                        ..w.rect
                    };
                    w.rect = wm::clamp(moved, area);
                }
            }
            Some(Drag::Resize { id }) => {
                if let Some(w) = self.wm.get_mut(id) {
                    let width = (at.x + 1)
                        .saturating_sub(w.rect.x)
                        .min(area.right() - w.rect.x);
                    let height = (at.y + 1)
                        .saturating_sub(w.rect.y)
                        .min(area.bottom() - w.rect.y);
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
            None => {}
        }
    }
}

/// Всё между верхней панелью (1 строка) и доком (3 строки).
pub fn desktop_area(screen: Rect) -> Rect {
    Rect::new(0, 1, screen.width, screen.height.saturating_sub(4))
}

/// Переводит нажатие в байты, которые ждёт программа в терминале.
pub fn encode_key(k: KeyEvent, app_cursor: bool) -> Option<Vec<u8>> {
    let arrow = |c: char| {
        let prefix = if app_cursor { "\x1bO" } else { "\x1b[" };
        format!("{prefix}{c}").into_bytes()
    };
    let mut out = match k.code {
        KeyCode::Char(c) if k.modifiers.contains(KeyModifiers::CONTROL) => match c {
            'a'..='z' | 'A'..='Z' => vec![c.to_ascii_lowercase() as u8 - b'a' + 1],
            ' ' => vec![0],
            _ => return None,
        },
        KeyCode::Char(c) => c.to_string().into_bytes(),
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Backspace => vec![0x7f],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Esc => vec![0x1b],
        KeyCode::Up => arrow('A'),
        KeyCode::Down => arrow('B'),
        KeyCode::Right => arrow('C'),
        KeyCode::Left => arrow('D'),
        KeyCode::Home => arrow('H'),
        KeyCode::End => arrow('F'),
        KeyCode::Insert => b"\x1b[2~".to_vec(),
        KeyCode::Delete => b"\x1b[3~".to_vec(),
        KeyCode::PageUp => b"\x1b[5~".to_vec(),
        KeyCode::PageDown => b"\x1b[6~".to_vec(),
        KeyCode::F(n @ 1..=4) => vec![0x1b, b'O', b'P' + n - 1],
        KeyCode::F(n @ 5..=12) => {
            let code = [15, 17, 18, 19, 20, 21, 23, 24][usize::from(n - 5)];
            format!("\x1b[{code}~").into_bytes()
        }
        _ => return None,
    };
    if k.modifiers.contains(KeyModifiers::ALT) {
        out.insert(0, 0x1b);
    }
    Some(out)
}
