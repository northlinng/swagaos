//! Окно настроек.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::Paragraph;
use ratatui::text::Line;

use super::{Applet, Ctx, Request, draw_list, step};
use crate::config::{Config, EDITORS};
use crate::theme::{ACCENTS, DIM, PANEL, THEMES};

const ROWS: usize = 7;

#[derive(Default)]
pub struct Settings {
    selected: usize,
    offset: usize,
}

fn rotate(value: usize, delta: isize, len: usize) -> usize {
    (value as isize + delta).rem_euclid(len.max(1) as isize) as usize
}

fn change(config: &mut Config, wallpapers: &[String], row: usize, delta: isize) {
    match row {
        0 => {
            let now = wallpapers
                .iter()
                .position(|w| *w == config.wallpaper)
                .unwrap_or(0);
            if let Some(next) = wallpapers.get(rotate(now, delta, wallpapers.len())) {
                config.wallpaper.clone_from(next);
            }
        }
        1 => config.theme = rotate(config.theme, delta, THEMES.len()),
        2 => config.accent = rotate(config.accent, delta, ACCENTS.len()),
        3 => config.editor = rotate(config.editor, delta, EDITORS.len()),
        4 => config.clock_24h = !config.clock_24h,
        5 => config.show_hidden = !config.show_hidden,
        _ => config.restore = !config.restore,
    }
}

impl Applet for Settings {
    fn title(&self) -> String {
        "Настройки".into()
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("settings", String::new()))
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let c = &*ctx.config;
        let yes = |v: bool| if v { "да" } else { "нет" };
        let rows = [
            ("Обои", c.wallpaper.as_str()),
            ("Тема", THEMES[c.theme % THEMES.len()].0),
            ("Акцентный цвет", ACCENTS[c.accent % ACCENTS.len()].0),
            ("Редактор", EDITORS[c.editor % EDITORS.len()]),
            ("Часы 24 часа", yes(c.clock_24h)),
            ("Скрытые файлы", yes(c.show_hidden)),
            ("Восстанавливать окна", yes(c.restore)),
        ];
        let [header, list, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ]).areas(area);
        let accent = c.accent_color();
        f.render_widget(
            Paragraph::new("  ПЕРСОНАЛИЗАЦИЯ  ·  Выбери параметр и измени его стрелками")
                .style(Style::new().bg(PANEL).fg(accent)),
            header,
        );
        let lines = rows
            .iter()
            .map(|(name, value)| Line::from(format!("  {name:<22} ‹ {value} ›")))
            .collect();
        self.offset = draw_list(f, list, lines, self.selected, self.offset, accent);
        f.render_widget(
            Paragraph::new("  ↑↓ выбрать   ←→ изменить   клик изменить   колесо прокрутить")
                .style(Style::new().bg(PANEL).fg(DIM)),
            footer,
        );
    }

    fn key(&mut self, key: KeyEvent, ctx: &mut Ctx) -> Request {
        let delta = match key.code {
            KeyCode::Up => {
                self.selected = step(self.selected, -1, ROWS);
                return Request::None;
            }
            KeyCode::Down => {
                self.selected = step(self.selected, 1, ROWS);
                return Request::None;
            }
            KeyCode::Left => -1,
            KeyCode::Right | KeyCode::Enter | KeyCode::Char(' ') => 1,
            _ => return Request::None,
        };
        change(ctx.config, ctx.wallpapers, self.selected, delta);
        Request::SaveConfig
    }

    fn click(&mut self, at: Position, ctx: &mut Ctx) -> Request {
        if at.y == 0 || at.y + 1 >= 1 {
            // Header and footer are excluded by the valid row check below.
        }
        let row = self.offset + usize::from(at.y.saturating_sub(1));
        if at.y == 0 || row >= ROWS {
            return Request::None;
        }
        self.selected = row;
        change(ctx.config, ctx.wallpapers, row, 1);
        Request::SaveConfig
    }

    fn scroll(&mut self, delta: isize) {
        self.selected = step(self.selected, -delta, ROWS);
    }
}
