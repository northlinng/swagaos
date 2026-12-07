//! Стор: установка и удаление программ через пакетный менеджер системы.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::{Applet, Ctx, Request, draw_list, step};
use crate::catalog::{self, Manager, PACKAGES, Package};
use crate::theme::{DIM, PANEL, selected};

const TABS: [&str; 8] = [
    "Все",
    "Установленные",
    "AI",
    "Приложения",
    "Редакторы",
    "Разработка",
    "Языки",
    "DevOps",
];

pub struct Store {
    manager: Option<Manager>,
    installed: Vec<bool>,
    tab: usize,
    query: String,
    searching: bool,
    selected: usize,
    offset: usize,
    confirm: Option<(String, String)>,
    ticks: u32,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            manager: catalog::detect_manager(),
            installed: PACKAGES.iter().map(catalog::installed).collect(),
            tab: 0,
            query: String::new(),
            searching: false,
            selected: 0,
            offset: 0,
            confirm: None,
            ticks: 0,
        }
    }
}

impl Store {
    fn shown(&self) -> Vec<(usize, &'static Package)> {
        let q = self.query.to_lowercase();
        PACKAGES
            .iter()
            .enumerate()
            .filter(|(i, p)| match self.tab {
                0 => true,
                1 => self.installed[*i],
                t => p.category == TABS[t],
            })
            .filter(|(_, p)| {
                p.name.to_lowercase().contains(&q) || p.about.to_lowercase().contains(&q)
            })
            .collect()
    }

    fn ask(&mut self, remove: bool) -> Option<String> {
        let (i, pkg) = *self.shown().get(self.selected)?;
        if remove != self.installed[i] {
            return Some(
                if remove {
                    "Не установлено"
                } else {
                    "Уже установлено"
                }
                .into(),
            );
        }
        match catalog::command(pkg, self.manager, catalog::is_root(), remove) {
            Some(cmd) => {
                let verb = if remove {
                    "Удалить"
                } else {
                    "Установить"
                };
                self.confirm = Some((format!("{verb} {}", pkg.name), cmd));
                None
            }
            None if remove && pkg.keep => Some("Это часть системы, удаление отключено".into()),
            None => Some("В вашем пакетном менеджере такого пакета нет".into()),
        }
    }

    fn set_tab(&mut self, delta: isize) {
        self.tab = (self.tab as isize + delta).rem_euclid(TABS.len() as isize) as usize;
        self.selected = 0;
    }
}

impl Applet for Store {
    fn title(&self) -> String {
        "Стор".into()
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("store", String::new()))
    }

    fn tick(&mut self) {
        // Раз в пару секунд проверяем, не появилось ли что-то новое.
        self.ticks += 1;
        if self.ticks.is_multiple_of(60) {
            self.installed = PACKAGES.iter().map(catalog::installed).collect();
        }
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let [tabs, list, status] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(area);
        let accent = ctx.config.accent_color();
        let bar = Style::new().bg(PANEL);
        let spans: Vec<_> = TABS
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let s = if i == self.tab {
                    selected(accent)
                } else {
                    bar.fg(DIM)
                };
                ratatui::text::Span::styled(format!(" {t} "), s)
            })
            .collect();
        f.render_widget(Paragraph::new(Line::from(spans)).style(bar), tabs);

        let lines = self
            .shown()
            .iter()
            .map(|(i, p)| {
                let mark = if self.installed[*i] { "✓" } else { " " };
                Line::from(format!(" {mark} {:<14} {}", p.name, p.about))
            })
            .collect();
        self.offset = draw_list(f, list, lines, self.selected, self.offset, accent);

        let text = match &self.confirm {
            Some((what, cmd)) => format!(" {what}: {cmd}   y / n"),
            None if self.searching || !self.query.is_empty() => format!(" Поиск: {}▏", self.query),
            None => " Enter установить  Del удалить  ←→ категории  / поиск".into(),
        };
        f.render_widget(Paragraph::new(text).style(bar.fg(DIM)), status);
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        if let Some((what, cmd)) = self.confirm.take() {
            if key.code == KeyCode::Char('y') {
                return Request::Run {
                    title: what,
                    script: cmd,
                    dir: None,
                };
            }
            return Request::None;
        }
        if self.searching {
            match key.code {
                KeyCode::Char(c) => self.query.push(c),
                KeyCode::Backspace => drop(self.query.pop()),
                KeyCode::Esc => {
                    self.query.clear();
                    self.searching = false;
                }
                _ => self.searching = false,
            }
            self.selected = 0;
            return Request::None;
        }
        let len = self.shown().len();
        let note = match key.code {
            KeyCode::Up => {
                self.selected = step(self.selected, -1, len);
                None
            }
            KeyCode::Down => {
                self.selected = step(self.selected, 1, len);
                None
            }
            KeyCode::Left => {
                self.set_tab(-1);
                None
            }
            KeyCode::Right | KeyCode::Tab => {
                self.set_tab(1);
                None
            }
            KeyCode::Char('/') => {
                self.searching = true;
                None
            }
            KeyCode::Esc => {
                self.query.clear();
                None
            }
            KeyCode::Enter => self.ask(false),
            KeyCode::Delete => self.ask(true),
            _ => None,
        };
        note.map_or(Request::None, Request::Notify)
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        if self.confirm.is_some() {
            return Request::None;
        }
        if at.y == 0 {
            let mut x = 0;
            for (i, t) in TABS.iter().enumerate() {
                x += t.chars().count() as u16 + 2;
                if at.x < x {
                    self.tab = i;
                    self.selected = 0;
                    break;
                }
            }
        } else {
            let row = self.offset + usize::from(at.y - 1);
            if row < self.shown().len() {
                self.selected = row;
            }
        }
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        self.selected = step(self.selected, -delta, self.shown().len());
    }
}
