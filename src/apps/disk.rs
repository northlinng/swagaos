//! Анализатор диска: что съело место. Считает в фоне, чтобы окно не зависало.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::files::human_size;
use super::{Applet, Ctx, Request, draw_list, step};
use crate::theme::{DIM, PANEL};

type Scan = Vec<(u64, PathBuf)>;

/// Разбирает вывод `du -x -d1 -B1`: размер, табуляция, путь. Последняя строка это сам каталог.
fn parse(text: &str, dir: &Path) -> Scan {
    let mut rows: Scan = text
        .lines()
        .filter_map(|l| {
            let (size, path) = l.split_once('\t')?;
            Some((size.parse().ok()?, PathBuf::from(path)))
        })
        .filter(|(_, p)| p != dir)
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));
    rows
}

fn scan(dir: PathBuf) -> Receiver<Result<Scan, String>> {
    let (tx, rx) = channel();
    thread::spawn(move || {
        let out = Command::new("du")
            .args(["-x", "-d1", "-B1"])
            .arg(&dir)
            .output();
        let result = match out {
            // du возвращает ненулевой код при закрытых подкаталогах, но размеры при этом верные.
            Ok(o) if !o.stdout.is_empty() => Ok(parse(&String::from_utf8_lossy(&o.stdout), &dir)),
            Ok(o) => Err(String::from_utf8_lossy(&o.stderr)
                .lines()
                .next()
                .unwrap_or("ошибка")
                .to_string()),
            Err(_) => Err("Нет программы du".to_string()),
        };
        let _ = tx.send(result);
    });
    rx
}

pub struct Disk {
    dir: PathBuf,
    rows: Scan,
    pending: Option<Receiver<Result<Scan, String>>>,
    error: Option<String>,
    selected: usize,
    offset: usize,
    ticks: usize,
}

impl Disk {
    pub fn open(dir: PathBuf) -> Self {
        let pending = Some(scan(dir.clone()));
        Self {
            dir,
            rows: Vec::new(),
            pending,
            error: None,
            selected: 0,
            offset: 0,
            ticks: 0,
        }
    }

    fn go(&mut self, dir: PathBuf) {
        self.pending = Some(scan(dir.clone()));
        self.dir = dir;
        self.rows.clear();
        self.error = None;
        self.selected = 0;
        self.offset = 0;
    }
}

impl Applet for Disk {
    fn title(&self) -> String {
        "Диск".into()
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("disk", self.dir.display().to_string()))
    }

    fn tick(&mut self) {
        self.ticks += 1;
        if let Some(rx) = &self.pending
            && let Ok(result) = rx.try_recv()
        {
            self.pending = None;
            match result {
                Ok(rows) => self.rows = rows,
                Err(e) => self.error = Some(e),
            }
        }
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let [head, list, status] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(area);
        let total: u64 = self.rows.iter().map(|r| r.0).sum();
        let busy = if self.pending.is_some() {
            const SPIN: [char; 4] = ['|', '/', '-', '\\'];
            format!("  считаю {}", SPIN[self.ticks / 3 % 4])
        } else {
            String::new()
        };
        f.render_widget(
            Paragraph::new(format!(
                " {}  всего {}{busy}",
                self.dir.display(),
                human_size(total)
            ))
            .style(Style::new().bg(PANEL)),
            head,
        );
        let width = 12usize;
        let lines: Vec<Line> = match &self.error {
            Some(e) => vec![Line::from(format!(" {e}"))],
            None => self
                .rows
                .iter()
                .map(|(size, path)| {
                    let share = (*size * width as u64).checked_div(total).unwrap_or(0) as usize;
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    let mark = if path.is_dir() { "/" } else { "" };
                    format!(
                        " {:>10}  {}{}  {name}{mark}",
                        human_size(*size),
                        "█".repeat(share),
                        "·".repeat(width - share)
                    )
                })
                .map(Line::from)
                .collect(),
        };
        let accent = ctx.config.accent_color();
        self.offset = draw_list(f, list, lines, self.selected, self.offset, accent);
        f.render_widget(
            Paragraph::new(" Enter внутрь  ←/Backspace наверх  T терминал здесь  F5 заново")
                .style(Style::new().bg(PANEL).fg(DIM)),
            status,
        );
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        let len = self.rows.len();
        match key.code {
            KeyCode::Up => self.selected = step(self.selected, -1, len),
            KeyCode::Down => self.selected = step(self.selected, 1, len),
            KeyCode::Enter | KeyCode::Right => {
                if let Some((_, p)) = self.rows.get(self.selected)
                    && p.is_dir()
                {
                    let p = p.clone();
                    self.go(p);
                }
            }
            KeyCode::Left | KeyCode::Backspace => {
                if let Some(parent) = self.dir.parent() {
                    let parent = parent.to_path_buf();
                    self.go(parent);
                }
            }
            KeyCode::F(5) => {
                let dir = self.dir.clone();
                self.go(dir);
            }
            KeyCode::Char('t') => return Request::Terminal(self.dir.clone()),
            _ => {}
        }
        Request::None
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        let row = self.offset + usize::from(at.y.saturating_sub(1));
        if at.y >= 1 && row < self.rows.len() {
            self.selected = row;
        }
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        self.selected = step(self.selected, -delta, self.rows.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biggest_first_and_total_line_dropped() {
        let text = "10\t/d/a\n300\t/d/b\n310\t/d\n";
        let rows = parse(text, Path::new("/d"));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0, 300);
    }

    #[test]
    fn garbage_lines_are_skipped() {
        assert!(parse("du: нет доступа\nxx\t/a\n", Path::new("/")).is_empty());
    }
}
