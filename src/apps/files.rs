//! Файловый менеджер.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::{Applet, Ctx, Request, draw_list, step};
use crate::fsops;
use crate::theme::{DIM, PANEL};

const HELP: &str = " Enter открыть  Bksp вверх  n папка  r имя  c/x/v буфер  Del удалить  t терминал  / поиск  . скрытые";

struct Entry {
    path: PathBuf,
    name: String,
    is_dir: bool,
    size: u64,
}

enum Mode {
    Browse,
    NewDir(String),
    Rename(PathBuf, String),
    Delete(PathBuf),
    Filter,
}

pub struct Files {
    dir: PathBuf,
    entries: Vec<Entry>,
    selected: usize,
    offset: usize,
    mode: Mode,
    filter: String,
    /// Путь и признак «вырезано».
    clipboard: Option<(PathBuf, bool)>,
    message: Option<String>,
    hidden: bool,
}

fn read_dir(dir: &Path, hidden: bool, filter: &str) -> io::Result<Vec<Entry>> {
    let needle = filter.to_lowercase();
    let mut list: Vec<Entry> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if (!hidden && name.starts_with('.')) || !name.to_lowercase().contains(&needle) {
                return None;
            }
            let meta = fs::metadata(e.path()).or_else(|_| e.metadata()).ok()?;
            Some(Entry {
                path: e.path(),
                name,
                is_dir: meta.is_dir(),
                size: meta.len(),
            })
        })
        .collect();
    list.sort_by_key(|e| (!e.is_dir, e.name.to_lowercase()));
    Ok(list)
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["Б", "КиБ", "МиБ", "ГиБ", "ТиБ"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} Б")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

impl Files {
    pub fn new(dir: PathBuf, hidden: bool) -> Self {
        let mut f = Self {
            dir,
            entries: Vec::new(),
            selected: 0,
            offset: 0,
            mode: Mode::Browse,
            filter: String::new(),
            clipboard: None,
            message: None,
            hidden,
        };
        f.reload();
        f
    }

    fn reload(&mut self) {
        match read_dir(&self.dir, self.hidden, &self.filter) {
            Ok(list) => self.entries = list,
            Err(e) => {
                self.entries.clear();
                self.message = Some(format!("Нет доступа: {e}"));
            }
        }
        self.selected = step(self.selected, 0, self.entries.len());
    }

    fn current(&self) -> Option<PathBuf> {
        self.entries.get(self.selected).map(|e| e.path.clone())
    }

    fn select(&mut self, path: &Path) {
        if let Some(i) = self.entries.iter().position(|e| e.path == path) {
            self.selected = i;
        }
    }

    fn go(&mut self, dir: PathBuf) {
        let from = std::mem::replace(&mut self.dir, dir);
        self.filter.clear();
        self.selected = 0;
        self.offset = 0;
        self.reload();
        // При выходе наверх встаём на папку, из которой пришли.
        if from.parent() == Some(self.dir.as_path()) {
            self.select(&from);
        }
    }

    fn up(&mut self) {
        if let Some(parent) = self.dir.parent() {
            self.go(parent.to_path_buf());
        }
    }

    fn open(&mut self) -> Request {
        match self.current() {
            Some(path) if path.is_dir() => {
                self.go(path);
                Request::None
            }
            Some(path) if path.is_file() => Request::Edit(path),
            _ => Request::None,
        }
    }

    fn finish(&mut self, result: io::Result<PathBuf>) {
        self.reload();
        match result {
            Ok(path) => self.select(&path),
            Err(e) => self.message = Some(format!("Ошибка: {e}")),
        }
    }

    fn paste_clipboard(&mut self) {
        let Some((from, cut)) = self.clipboard.clone() else {
            self.message = Some("Буфер пуст".into());
            return;
        };
        let result = if cut {
            fsops::relocate(&from, &self.dir)
        } else {
            fsops::copy(&from, &self.dir)
        };
        if cut && result.is_ok() {
            self.clipboard = None;
        }
        self.finish(result);
    }

    fn browse_key(&mut self, code: KeyCode, ctx: &mut Ctx) -> Request {
        match code {
            KeyCode::Up => self.selected = step(self.selected, -1, self.entries.len()),
            KeyCode::Down => self.selected = step(self.selected, 1, self.entries.len()),
            KeyCode::PageUp => self.selected = step(self.selected, -10, self.entries.len()),
            KeyCode::PageDown => self.selected = step(self.selected, 10, self.entries.len()),
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = step(self.entries.len(), 0, self.entries.len()),
            KeyCode::Enter | KeyCode::Right => return self.open(),
            KeyCode::Backspace | KeyCode::Left => self.up(),
            KeyCode::Esc => {
                self.filter.clear();
                self.reload();
            }
            KeyCode::Char('/') => self.mode = Mode::Filter,
            KeyCode::Char('.') => {
                self.hidden = !self.hidden;
                ctx.config.show_hidden = self.hidden;
                self.reload();
                return Request::SaveConfig;
            }
            KeyCode::Char('n') => self.mode = Mode::NewDir(String::new()),
            KeyCode::Char('r') => {
                if let (Some(path), Some(e)) = (self.current(), self.entries.get(self.selected)) {
                    self.mode = Mode::Rename(path, e.name.clone());
                }
            }
            KeyCode::Char(c @ ('c' | 'x')) => {
                if let Some(path) = self.current() {
                    let verb = if c == 'x' {
                        "Вырезано"
                    } else {
                        "Скопировано"
                    };
                    self.message = Some(format!("{verb}: {}", path.display()));
                    self.clipboard = Some((path, c == 'x'));
                }
            }
            KeyCode::Char('v') => self.paste_clipboard(),
            KeyCode::Delete => {
                if let Some(path) = self.current() {
                    self.mode = Mode::Delete(path);
                }
            }
            KeyCode::Char('t') => return Request::Terminal(self.dir.clone()),
            _ => {}
        }
        Request::None
    }

    fn input_key(&mut self, code: KeyCode) {
        match std::mem::replace(&mut self.mode, Mode::Browse) {
            Mode::Delete(path) => {
                if code == KeyCode::Char('y') {
                    let result = fsops::remove(&path).map(|_| path);
                    self.finish(result);
                }
            }
            Mode::Filter => match code {
                KeyCode::Esc => {
                    self.filter.clear();
                    self.reload();
                }
                KeyCode::Enter => {}
                _ => {
                    match code {
                        KeyCode::Char(c) => self.filter.push(c),
                        KeyCode::Backspace => drop(self.filter.pop()),
                        _ => {}
                    }
                    self.mode = Mode::Filter;
                    self.reload();
                }
            },
            Mode::NewDir(mut text) => match code {
                KeyCode::Esc => {}
                KeyCode::Enter if fsops::valid_name(&text) => {
                    let path = self.dir.join(&text);
                    let result = fs::create_dir(&path).map(|_| path);
                    self.finish(result);
                }
                _ => {
                    edit_line(&mut text, code);
                    self.mode = Mode::NewDir(text);
                }
            },
            Mode::Rename(path, mut text) => match code {
                KeyCode::Esc => {}
                KeyCode::Enter if fsops::valid_name(&text) => {
                    let to = self.dir.join(&text);
                    let result = if to == path {
                        Ok(to)
                    } else if to.symlink_metadata().is_ok() {
                        Err(io::Error::other("такое имя уже занято"))
                    } else {
                        fs::rename(&path, &to).map(|_| to)
                    };
                    self.finish(result);
                }
                _ => {
                    edit_line(&mut text, code);
                    self.mode = Mode::Rename(path, text);
                }
            },
            Mode::Browse => {}
        }
    }
}

fn edit_line(text: &mut String, code: KeyCode) {
    match code {
        KeyCode::Char(c) => text.push(c),
        KeyCode::Backspace => drop(text.pop()),
        _ => {}
    }
}

impl Applet for Files {
    fn title(&self) -> String {
        let name = self
            .dir
            .file_name()
            .map_or_else(|| "/".into(), |n| n.to_string_lossy().into_owned());
        format!("Файлы: {name}")
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("files", self.dir.to_string_lossy().into_owned()))
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let [path, list, status] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(area);
        let bar = Style::new().bg(PANEL);
        f.render_widget(
            Paragraph::new(format!(" ← {}", self.dir.display())).style(bar),
            path,
        );
        let width = usize::from(list.width);
        let lines = self
            .entries
            .iter()
            .map(|e| {
                let (icon, size) = if e.is_dir {
                    ("▸", String::new())
                } else {
                    (" ", human_size(e.size))
                };
                let left = format!(" {icon} {}", e.name);
                let pad = width
                    .saturating_sub(Line::from(left.as_str()).width() + size.chars().count() + 1);
                Line::from(format!("{left}{}{size} ", " ".repeat(pad)))
            })
            .collect();
        let accent = ctx.config.accent_color();
        self.offset = draw_list(f, list, lines, self.selected, self.offset, accent);

        let text = match &self.mode {
            Mode::NewDir(t) => format!(" Новая папка: {t}▏"),
            Mode::Rename(_, t) => format!(" Новое имя: {t}▏"),
            Mode::Delete(p) => format!(
                " Удалить «{}» безвозвратно? y / n",
                p.file_name().unwrap_or_default().to_string_lossy()
            ),
            Mode::Filter => format!(" Поиск: {}▏", self.filter),
            Mode::Browse => self.message.clone().unwrap_or_else(|| HELP.into()),
        };
        f.render_widget(Paragraph::new(text).style(bar.fg(DIM)), status);
    }

    fn key(&mut self, key: KeyEvent, ctx: &mut Ctx) -> Request {
        self.message = None;
        if matches!(self.mode, Mode::Browse) {
            return self.browse_key(key.code, ctx);
        }
        self.input_key(key.code);
        Request::None
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        if !matches!(self.mode, Mode::Browse) {
            return Request::None;
        }
        if at.y == 0 {
            self.up();
            return Request::None;
        }
        let row = self.offset + usize::from(at.y - 1);
        if row >= self.entries.len() {
            return Request::None;
        }
        // Второй клик по выбранной строке открывает её.
        if row == self.selected {
            return self.open();
        }
        self.selected = row;
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        self.selected = step(self.selected, -delta, self.entries.len());
    }

    fn paste(&mut self, text: &str) {
        if let Mode::NewDir(t) | Mode::Rename(_, t) = &mut self.mode {
            t.extend(text.chars().filter(|c| !c.is_control()));
        }
    }
}
