//! Список дел. Хранится в tasks.txt рядом с настройками.

use std::fs;
use std::path::PathBuf;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::{Applet, Ctx, Request, draw_list, step};
use crate::theme::{DIM, PANEL};

pub struct Tasks {
    path: PathBuf,
    items: Vec<(bool, String)>,
    selected: usize,
    offset: usize,
    adding: Option<String>,
}

fn parse(text: &str) -> Vec<(bool, String)> {
    text.lines()
        .filter_map(|l| {
            l.strip_prefix("[x] ")
                .map(|t| (true, t))
                .or_else(|| l.strip_prefix("[ ] ").map(|t| (false, t)))
        })
        .map(|(done, t)| (done, t.to_string()))
        .collect()
}

fn serialize(items: &[(bool, String)]) -> String {
    items
        .iter()
        .map(|(done, t)| format!("[{}] {t}\n", if *done { 'x' } else { ' ' }))
        .collect()
}

impl Tasks {
    pub fn open(path: PathBuf) -> Self {
        let items = fs::read_to_string(&path)
            .map(|t| parse(&t))
            .unwrap_or_default();
        Self {
            path,
            items,
            selected: 0,
            offset: 0,
            adding: None,
        }
    }

    fn save(&self) -> Request {
        let written = self
            .path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&self.path, serialize(&self.items)));
        match written {
            Ok(()) => Request::None,
            Err(e) => Request::Notify(format!("Дела не сохранены: {e}")),
        }
    }
}

impl Applet for Tasks {
    fn title(&self) -> String {
        let open = self.items.iter().filter(|i| !i.0).count();
        format!("Дела: {open}")
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("tasks", String::new()))
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let [list, status] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
        let lines: Vec<Line> = if self.items.is_empty() {
            vec![Line::from(" Пусто. Нажмите A, чтобы добавить дело")]
        } else {
            self.items
                .iter()
                .map(|(done, t)| Line::from(format!(" {} {t}", if *done { "☑" } else { "☐" })))
                .collect()
        };
        let accent = ctx.config.accent_color();
        self.offset = draw_list(f, list, lines, self.selected, self.offset, accent);
        let text = match &self.adding {
            Some(t) => format!(" Новое дело: {t}▏"),
            None => " A добавить  Space готово  Del удалить  C убрать готовые".into(),
        };
        f.render_widget(
            Paragraph::new(text).style(Style::new().bg(PANEL).fg(DIM)),
            status,
        );
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        if let Some(text) = &mut self.adding {
            match key.code {
                KeyCode::Char(c) => text.push(c),
                KeyCode::Backspace => drop(text.pop()),
                KeyCode::Esc => self.adding = None,
                KeyCode::Enter => {
                    let t = text.trim().to_string();
                    self.adding = None;
                    if !t.is_empty() {
                        self.items.push((false, t));
                        self.selected = self.items.len() - 1;
                        return self.save();
                    }
                }
                _ => {}
            }
            return Request::None;
        }
        let len = self.items.len();
        match key.code {
            KeyCode::Up => self.selected = step(self.selected, -1, len),
            KeyCode::Down => self.selected = step(self.selected, 1, len),
            KeyCode::Char('a') => self.adding = Some(String::new()),
            KeyCode::Char(' ') | KeyCode::Enter => {
                if let Some(item) = self.items.get_mut(self.selected) {
                    item.0 = !item.0;
                    return self.save();
                }
            }
            KeyCode::Delete | KeyCode::Char('d') if self.selected < len => {
                self.items.remove(self.selected);
                self.selected = step(self.selected, 0, self.items.len());
                return self.save();
            }
            KeyCode::Char('c') => {
                self.items.retain(|i| !i.0);
                self.selected = step(self.selected, 0, self.items.len());
                return self.save();
            }
            _ => {}
        }
        Request::None
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        let row = self.offset + usize::from(at.y);
        if let Some(item) = self.items.get_mut(row) {
            self.selected = row;
            item.0 = !item.0;
            return self.save();
        }
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        self.selected = step(self.selected, -delta, self.items.len());
    }

    fn paste(&mut self, text: &str) {
        if let Some(t) = &mut self.adding {
            t.push_str(text.lines().next().unwrap_or(""));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_round_trip() {
        let items = vec![
            (false, "купить хлеб".to_string()),
            (true, "сдать".to_string()),
        ];
        assert_eq!(parse(&serialize(&items)), items);
    }

    #[test]
    fn junk_lines_are_ignored() {
        assert_eq!(parse("мусор\n[x] ок\n").len(), 1);
    }
}
