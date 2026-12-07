//! Блокнот с автосохранением.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthChar;

use super::{Applet, Ctx, Request, scroll_offset};
use crate::theme::{DIM, PANEL};

/// Текст и курсор. Колонка считается в символах, а не в байтах.
pub struct Buffer {
    pub lines: Vec<String>,
    pub row: usize,
    pub col: usize,
}

fn byte_at(s: &str, col: usize) -> usize {
    s.char_indices().nth(col).map_or(s.len(), |(i, _)| i)
}

fn width(c: char) -> usize {
    c.width().unwrap_or(0)
}

impl Buffer {
    pub fn new(text: &str) -> Self {
        let mut lines: Vec<String> = text.lines().map(|l| l.replace('\t', "    ")).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        Self {
            lines,
            row: 0,
            col: 0,
        }
    }

    pub fn text(&self) -> String {
        let mut s = self.lines.join("\n");
        s.push('\n');
        s
    }

    fn len(&self) -> usize {
        self.lines[self.row].chars().count()
    }

    pub fn insert(&mut self, c: char) {
        if c == '\n' {
            let at = byte_at(&self.lines[self.row], self.col);
            let rest = self.lines[self.row].split_off(at);
            self.lines.insert(self.row + 1, rest);
            self.row += 1;
            self.col = 0;
        } else {
            let at = byte_at(&self.lines[self.row], self.col);
            self.lines[self.row].insert(at, c);
            self.col += 1;
        }
    }

    pub fn backspace(&mut self) {
        if self.col > 0 {
            self.col -= 1;
            self.delete();
        } else if self.row > 0 {
            let line = self.lines.remove(self.row);
            self.row -= 1;
            self.col = self.len();
            self.lines[self.row].push_str(&line);
        }
    }

    pub fn delete(&mut self) {
        if self.col < self.len() {
            let at = byte_at(&self.lines[self.row], self.col);
            self.lines[self.row].remove(at);
        } else if self.row + 1 < self.lines.len() {
            let next = self.lines.remove(self.row + 1);
            self.lines[self.row].push_str(&next);
        }
    }

    pub fn goto(&mut self, row: usize, col: usize) {
        self.row = row.min(self.lines.len() - 1);
        self.col = col.min(self.len());
    }

    fn left(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            self.goto(self.row - 1, usize::MAX);
        }
    }

    fn right(&mut self) {
        if self.col < self.len() {
            self.col += 1;
        } else if self.row + 1 < self.lines.len() {
            self.goto(self.row + 1, 0);
        }
    }
}

pub struct Notes {
    path: PathBuf,
    buffer: Buffer,
    changed: Option<Instant>,
    error: Option<String>,
    /// false, если файл не удалось прочитать: тогда его нельзя перезаписывать.
    writable: bool,
    top: usize,
    left: usize,
}

impl Notes {
    pub fn open(path: PathBuf) -> Self {
        let (text, error) = match fs::read_to_string(&path) {
            Ok(t) => (t, None),
            Err(e) if e.kind() == ErrorKind::NotFound => (String::new(), None),
            Err(e) => (String::new(), Some(format!("Не читается: {e}"))),
        };
        Self {
            path,
            buffer: Buffer::new(&text),
            changed: None,
            writable: error.is_none(),
            error,
            top: 0,
            left: 0,
        }
    }

    fn save(&mut self) {
        if !self.writable || self.changed.is_none() {
            return;
        }
        let result = self
            .path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|_| fs::write(&self.path, self.buffer.text()));
        match result {
            Ok(()) => {
                self.changed = None;
                self.error = None;
            }
            Err(e) => {
                self.changed = Some(Instant::now());
                self.error = Some(format!("Не сохранено: {e}"));
            }
        }
    }

    fn touch(&mut self) {
        self.changed = Some(Instant::now());
    }
}

impl Drop for Notes {
    fn drop(&mut self) {
        self.save();
    }
}

impl Applet for Notes {
    fn title(&self) -> String {
        "Заметки".into()
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("notes", String::new()))
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, active: bool, _ctx: &mut Ctx) {
        let [text, status] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
        let b = &self.buffer;
        let height = usize::from(text.height);
        self.top = scroll_offset(self.top, b.row, height, b.lines.len());
        let cursor: usize = b.lines[b.row].chars().take(b.col).map(width).sum();
        let room = usize::from(text.width).saturating_sub(1);
        self.left = self.left.min(cursor).max(cursor.saturating_sub(room));
        let lines: Vec<Line> = b
            .lines
            .iter()
            .skip(self.top)
            .take(height)
            .map(|l| Line::from(l.as_str()))
            .collect();
        f.render_widget(Paragraph::new(lines).scroll((0, self.left as u16)), text);
        if active && height > 0 {
            f.set_cursor_position((
                text.x + (cursor - self.left) as u16,
                text.y + (b.row - self.top) as u16,
            ));
        }
        let state = match (&self.error, self.changed) {
            (Some(e), _) => e.clone(),
            (None, Some(_)) => "изменено".into(),
            (None, None) => "сохранено".into(),
        };
        let info = format!(" {}:{}  {state}  Ctrl+S", b.row + 1, b.col + 1);
        f.render_widget(
            Paragraph::new(info).style(Style::new().bg(PANEL).fg(DIM)),
            status,
        );
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        let b = &mut self.buffer;
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if key.code == KeyCode::Char('s') {
                self.save();
            }
            return Request::None;
        }
        match key.code {
            KeyCode::Left => b.left(),
            KeyCode::Right => b.right(),
            KeyCode::Up => b.goto(b.row.saturating_sub(1), b.col),
            KeyCode::Down => b.goto(b.row + 1, b.col),
            KeyCode::PageUp => b.goto(b.row.saturating_sub(10), b.col),
            KeyCode::PageDown => b.goto(b.row + 10, b.col),
            KeyCode::Home => b.col = 0,
            KeyCode::End => b.goto(b.row, usize::MAX),
            KeyCode::Char(c) => {
                b.insert(c);
                self.touch();
            }
            KeyCode::Enter => {
                b.insert('\n');
                self.touch();
            }
            KeyCode::Tab => {
                (0..4).for_each(|_| b.insert(' '));
                self.touch();
            }
            KeyCode::Backspace => {
                b.backspace();
                self.touch();
            }
            KeyCode::Delete => {
                b.delete();
                self.touch();
            }
            _ => {}
        }
        Request::None
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        let row = (self.top + usize::from(at.y)).min(self.buffer.lines.len() - 1);
        let target = self.left + usize::from(at.x);
        let mut seen = 0;
        let col = self.buffer.lines[row]
            .chars()
            .take_while(|&c| {
                seen += width(c);
                seen <= target
            })
            .count();
        self.buffer.goto(row, col);
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        let row = self.buffer.row.saturating_add_signed(-delta);
        self.buffer.goto(row, self.buffer.col);
    }

    fn paste(&mut self, text: &str) {
        for c in text.replace("\r\n", "\n").replace('\r', "\n").chars() {
            match c {
                '\t' => (0..4).for_each(|_| self.buffer.insert(' ')),
                c if c == '\n' || !c.is_control() => self.buffer.insert(c),
                _ => {}
            }
        }
        self.touch();
    }

    fn tick(&mut self) {
        if self
            .changed
            .is_some_and(|t| t.elapsed() > Duration::from_secs(1))
        {
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_cyrillic() {
        let mut b = Buffer::new("привет");
        b.goto(0, 3);
        b.insert('\n');
        assert_eq!(b.text(), "при\nвет\n");
        b.backspace();
        assert_eq!(b.text(), "привет\n");
        b.delete();
        assert_eq!(b.text(), "приет\n");
    }
}
