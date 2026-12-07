//! Гит: статус, индексация, просмотр diff и коммит.

use std::path::{Path, PathBuf};
use std::process::Command;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::{Applet, Ctx, Request, draw_list, step};
use crate::theme::{DIM, GREEN, PANEL, RED};

#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    pub index: char,
    pub tree: char,
    pub path: String,
    /// Старое имя при переименовании.
    pub from: Option<String>,
}

impl Change {
    fn staged(&self) -> bool {
        !matches!(self.index, ' ' | '?')
    }

    fn unstaged(&self) -> bool {
        self.tree != ' '
    }
}

/// Разбирает вывод `git status --porcelain=v1 -z --branch`.
pub fn parse_status(out: &str) -> (String, Vec<Change>) {
    let mut branch = String::new();
    let mut changes = Vec::new();
    let mut parts = out.split('\0').filter(|p| !p.is_empty());
    while let Some(part) = parts.next() {
        if let Some(b) = part.strip_prefix("## ") {
            branch = b.to_string();
            continue;
        }
        let mut chars = part.chars();
        let (Some(index), Some(tree), Some(_)) = (chars.next(), chars.next(), chars.next()) else {
            continue;
        };
        let renamed = matches!(index, 'R' | 'C') || matches!(tree, 'R' | 'C');
        changes.push(Change {
            index,
            tree,
            path: chars.as_str().to_string(),
            from: if renamed {
                parts.next().map(str::to_string)
            } else {
                None
            },
        });
    }
    (branch, changes)
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("--literal-pathspecs")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("git не запустился: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().next().unwrap_or("ошибка git").to_string())
    }
}

#[derive(Default)]
pub struct Git {
    root: PathBuf,
    branch: String,
    changes: Vec<Change>,
    selected: usize,
    offset: usize,
    diff: Vec<String>,
    diff_top: usize,
    commit: Option<String>,
    message: Option<String>,
}

impl Git {
    pub fn open(dir: &Path) -> Self {
        let mut g = Self {
            root: dir.to_path_buf(),
            ..Self::default()
        };
        // Пути в статусе даны от корня репозитория, поэтому работаем из него.
        match git(dir, &["rev-parse", "--show-toplevel"]) {
            Ok(top) => {
                g.root = PathBuf::from(top.trim_end_matches('\n'));
                g.refresh();
            }
            Err(e) => g.message = Some(e),
        }
        g
    }

    fn refresh(&mut self) {
        match git(&self.root, &["status", "--porcelain=v1", "-z", "--branch"]) {
            Ok(out) => (self.branch, self.changes) = parse_status(&out),
            Err(e) => self.message = Some(e),
        }
        self.selected = step(self.selected, 0, self.changes.len());
        self.load_diff();
    }

    fn load_diff(&mut self) {
        self.diff_top = 0;
        let Some(c) = self.changes.get(self.selected) else {
            self.diff.clear();
            return;
        };
        let text = if c.index == '?' {
            Ok("Новый файл, ещё не в индексе".to_string())
        } else {
            let mut args = vec!["diff", "--no-color", "--no-ext-diff"];
            if !c.unstaged() {
                args.push("--cached");
            }
            args.extend(["--", c.path.as_str()]);
            git(&self.root, &args)
        };
        self.diff = text
            .unwrap_or_else(|e| e)
            .lines()
            .take(2000)
            .map(|l| l.replace('\t', "    "))
            .collect();
    }

    fn select(&mut self, to: usize) {
        if to != self.selected && to < self.changes.len() {
            self.selected = to;
            self.load_diff();
        }
    }

    fn toggle(&mut self) {
        let Some(c) = self.changes.get(self.selected) else {
            return;
        };
        let mut args = if c.unstaged() {
            vec!["add", "-A", "--"]
        } else {
            vec!["reset", "-q", "--"]
        };
        args.push(&c.path);
        if let Some(from) = c.from.as_deref().filter(|_| !c.unstaged()) {
            args.push(from);
        }
        if let Err(e) = git(&self.root, &args) {
            self.message = Some(e);
        }
        self.refresh();
    }

    fn do_commit(&mut self, text: &str) {
        self.message = Some(match git(&self.root, &["commit", "-q", "-m", text]) {
            Ok(_) => "Коммит создан".into(),
            Err(e) => e,
        });
        self.refresh();
    }
}

impl Applet for Git {
    fn title(&self) -> String {
        format!(
            "Git: {}",
            self.root.file_name().unwrap_or_default().to_string_lossy()
        )
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("git", self.root.to_string_lossy().into_owned()))
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let list_height = (self.changes.len() as u16).clamp(1, (area.height / 3).max(1));
        let [head, list, diff, status] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(list_height),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(area);
        let bar = Style::new().bg(PANEL);
        f.render_widget(
            Paragraph::new(format!(" ⎇ {}", self.branch)).style(bar),
            head,
        );

        let lines = self
            .changes
            .iter()
            .map(|c| {
                let mark = if c.staged() && !c.unstaged() {
                    "[x]"
                } else if c.staged() {
                    "[~]"
                } else {
                    "[ ]"
                };
                Line::from(format!(" {mark} {}{} {}", c.index, c.tree, c.path))
            })
            .collect();
        if self.changes.is_empty() {
            f.render_widget(Paragraph::new(" Изменений нет"), list);
        }
        let accent = ctx.config.accent_color();
        self.offset = draw_list(f, list, lines, self.selected, self.offset, accent);

        let shown: Vec<Line> = self
            .diff
            .iter()
            .skip(self.diff_top)
            .take(usize::from(diff.height))
            .map(|l| {
                let color = match l.chars().next() {
                    Some('+') => GREEN,
                    Some('-') => RED,
                    Some('@') => Color::Cyan,
                    _ => DIM,
                };
                Line::styled(l.as_str(), Style::new().fg(color))
            })
            .collect();
        f.render_widget(Paragraph::new(shown), diff);

        let text = match (&self.commit, &self.message) {
            (Some(t), _) => format!(" Сообщение коммита: {t}▏"),
            (None, Some(m)) => format!(" {m}"),
            (None, None) => " Пробел индекс  c коммит  r обновить  PgUp/PgDn diff".into(),
        };
        f.render_widget(Paragraph::new(text).style(bar.fg(DIM)), status);
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        if let Some(mut text) = self.commit.take() {
            match key.code {
                KeyCode::Esc => {}
                KeyCode::Enter if !text.trim().is_empty() => self.do_commit(&text),
                code => {
                    match code {
                        KeyCode::Char(c) => text.push(c),
                        KeyCode::Backspace => drop(text.pop()),
                        _ => {}
                    }
                    self.commit = Some(text);
                }
            }
            return Request::None;
        }
        self.message = None;
        match key.code {
            KeyCode::Up => self.select(self.selected.saturating_sub(1)),
            KeyCode::Down => self.select(self.selected + 1),
            KeyCode::PageUp => self.diff_top = self.diff_top.saturating_sub(10),
            KeyCode::PageDown => self.diff_top = step(self.diff_top, 10, self.diff.len()),
            KeyCode::Char(' ') => self.toggle(),
            KeyCode::Char('r') => self.refresh(),
            KeyCode::Char('c') => {
                if self.changes.iter().any(Change::staged) {
                    self.commit = Some(String::new());
                } else {
                    self.message = Some("В индексе пусто".into());
                }
            }
            _ => {}
        }
        Request::None
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        if self.commit.is_none() && at.y >= 1 {
            let row = self.offset + usize::from(at.y - 1);
            if row == self.selected && at.x < 5 {
                self.toggle();
            } else {
                self.select(row);
            }
        }
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        self.diff_top = step(self.diff_top, -delta, self.diff.len());
    }

    fn paste(&mut self, text: &str) {
        if let Some(t) = &mut self.commit {
            t.extend(text.chars().filter(|c| !c.is_control()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn porcelain_with_rename() {
        let (branch, changes) = parse_status("## main\0R  new.rs\0old.rs\0?? a b.txt\0");
        assert_eq!(branch, "main");
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].from.as_deref(), Some("old.rs"));
        assert_eq!(changes[1].path, "a b.txt");
        assert!(!changes[1].staged());
    }
}
