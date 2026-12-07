//! Стор: установка и удаление программ через пакетный менеджер системы.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Wrap};

use super::{Applet, Ctx, Request, draw_list, step};
use crate::catalog::{self, Manager, PACKAGES, PACKS, Package};
use crate::theme::{DIM, PANEL, selected};

const PACK_TAB: usize = 9;
const TABS: [&str; 10] = [
    "Все",
    "Установленные",
    "n.suite",
    "AI",
    "Приложения",
    "Редакторы",
    "Разработка",
    "Языки",
    "DevOps",
    "Паки",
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
    tab_scroll: u16,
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
            tab_scroll: 0,
            ticks: 0,
        }
    }
}

fn tab_width(name: &str) -> u16 {
    name.chars().count() as u16 + 2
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

    fn len(&self) -> usize {
        if self.tab == PACK_TAB {
            PACKS.len()
        } else {
            self.shown().len()
        }
    }

    fn ask_pack(&mut self) -> Option<String> {
        let (name, list) = PACKS.get(self.selected)?;
        match catalog::pack_command(list, self.manager, catalog::is_root()) {
            Some(cmd) => {
                self.confirm = Some((format!("Установить пак «{name}»"), cmd));
                None
            }
            None => Some("Всё из этого пака уже установлено".into()),
        }
    }

    fn ask_update(&mut self) -> Option<String> {
        let (i, pkg) = *self.shown().get(self.selected)?;
        if !self.installed[i] {
            return Some("Не установлено".into());
        }
        match catalog::update_command(pkg, self.manager, catalog::is_root()) {
            Some(cmd) => {
                self.confirm = Some((format!("Обновить {}", pkg.name), cmd));
                None
            }
            None => Some("Нечем обновить".into()),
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
        // Команду перед подтверждением надо видеть целиком, поэтому переносим её по строкам.
        let question = self
            .confirm
            .as_ref()
            .map(|(what, cmd)| format!(" {what}? y / n\n {cmd}"));
        let rows = question.as_ref().map_or(1, |q| {
            let width = usize::from(area.width.max(1));
            q.lines()
                .map(|l| l.chars().count().div_ceil(width) + 1)
                .sum::<usize>() as u16
        });
        let [tabs, list, status] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(rows.min(area.height.saturating_sub(2))),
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
        // Прокручиваем полосу так, чтобы активная категория была видна.
        let end: u16 = TABS[..=self.tab].iter().map(|t| tab_width(t)).sum();
        self.tab_scroll = end.saturating_sub(tabs.width);
        f.render_widget(
            Paragraph::new(Line::from(spans))
                .style(bar)
                .scroll((0, self.tab_scroll)),
            tabs,
        );

        let lines: Vec<Line> = if self.tab == PACK_TAB {
            PACKS
                .iter()
                .map(|(name, list)| Line::from(format!("   {name:<18} {}", list.join(", "))))
                .collect()
        } else {
            self.shown()
                .iter()
                .map(|(i, p)| {
                    let mark = if self.installed[*i] { "✓" } else { " " };
                    Line::from(format!(" {mark} {:<14} {}", p.name, p.about))
                })
                .collect()
        };
        self.offset = draw_list(f, list, lines, self.selected, self.offset, accent);

        let text = question.unwrap_or_else(|| {
            if self.searching || !self.query.is_empty() {
                format!(" Поиск: {}▏", self.query)
            } else {
                " Enter установить  u обновить  Del удалить  ←→ категории  / поиск".into()
            }
        });
        f.render_widget(
            Paragraph::new(text)
                .wrap(Wrap { trim: false })
                .style(bar.fg(DIM)),
            status,
        );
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
        let len = self.len();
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
            KeyCode::Enter if self.tab == PACK_TAB => self.ask_pack(),
            KeyCode::Enter => self.ask(false),
            KeyCode::Delete if self.tab != PACK_TAB => self.ask(true),
            KeyCode::Char('u') if self.tab != PACK_TAB => self.ask_update(),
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
                x += tab_width(t);
                if at.x + self.tab_scroll < x {
                    self.tab = i;
                    self.selected = 0;
                    break;
                }
            }
        } else {
            let row = self.offset + usize::from(at.y - 1);
            if row < self.len() {
                self.selected = row;
            }
        }
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        self.selected = step(self.selected, -delta, self.len());
    }
}
