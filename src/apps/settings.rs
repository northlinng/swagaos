//! Окно настроек.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Position, Rect};
use ratatui::text::Line;

use super::{Applet, Ctx, Request, draw_list, step};
use crate::config::Config;
use crate::theme::{ACCENTS, WALLPAPERS};

const ROWS: usize = 4;

#[derive(Default)]
pub struct Settings {
    selected: usize,
    offset: usize,
}

fn rotate(value: usize, delta: isize, len: usize) -> usize {
    (value as isize + delta).rem_euclid(len as isize) as usize
}

fn change(config: &mut Config, row: usize, delta: isize) {
    match row {
        0 => config.wallpaper = rotate(config.wallpaper, delta, WALLPAPERS.len()),
        1 => config.accent = rotate(config.accent, delta, ACCENTS.len()),
        2 => config.clock_24h = !config.clock_24h,
        _ => config.show_hidden = !config.show_hidden,
    }
}

impl Applet for Settings {
    fn title(&self) -> String {
        "Настройки".into()
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let c = &*ctx.config;
        let yes = |v: bool| if v { "да" } else { "нет" };
        let rows = [
            ("Обои", WALLPAPERS[c.wallpaper % WALLPAPERS.len()].0),
            ("Акцентный цвет", ACCENTS[c.accent % ACCENTS.len()].0),
            ("Часы 24 часа", yes(c.clock_24h)),
            ("Скрытые файлы", yes(c.show_hidden)),
        ];
        let lines = rows
            .iter()
            .map(|(name, value)| Line::from(format!(" {name:<18} ‹ {value} ›")))
            .collect();
        let accent = c.accent_color();
        self.offset = draw_list(f, area, lines, self.selected, self.offset, accent);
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
        change(ctx.config, self.selected, delta);
        Request::SaveConfig
    }

    fn click(&mut self, at: Position, ctx: &mut Ctx) -> Request {
        let row = self.offset + usize::from(at.y);
        if row >= ROWS {
            return Request::None;
        }
        self.selected = row;
        change(ctx.config, row, 1);
        Request::SaveConfig
    }
}
