//! Календарь на месяц.

use chrono::{Datelike, Local, NaiveDate};
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Paragraph;

use super::{Applet, Ctx, Request};
use crate::theme::{DIM, selected};

const MONTHS: [&str; 12] = [
    "Январь",
    "Февраль",
    "Март",
    "Апрель",
    "Май",
    "Июнь",
    "Июль",
    "Август",
    "Сентябрь",
    "Октябрь",
    "Ноябрь",
    "Декабрь",
];

pub struct Calendar {
    year: i32,
    month: u32,
}

impl Default for Calendar {
    fn default() -> Self {
        let now = Local::now().date_naive();
        Self {
            year: now.year(),
            month: now.month(),
        }
    }
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let (y, m) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(y, m, 1)
        .and_then(|d| d.pred_opt())
        .map_or(30, |d| d.day())
}

impl Calendar {
    fn shift(&mut self, months: i32) {
        let total = self.year * 12 + self.month as i32 - 1 + months;
        self.year = total.div_euclid(12);
        self.month = total.rem_euclid(12) as u32 + 1;
    }
}

impl Applet for Calendar {
    fn title(&self) -> String {
        "Календарь".into()
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("calendar", String::new()))
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let accent = ctx.config.accent_color();
        let today = Local::now().date_naive();
        let head = format!("‹  {} {}  ›", MONTHS[self.month as usize - 1], self.year);
        let x = area.x + area.width.saturating_sub(22) / 2;
        let at = |row: u16| Rect::new(x, area.y + row, 22.min(area.width), 1);
        f.render_widget(
            Paragraph::new(format!("{head:^22}")).style(Style::new().add_modifier(Modifier::BOLD)),
            at(1),
        );
        f.render_widget(
            Paragraph::new("Пн Вт Ср Чт Пт Сб Вс").style(Style::new().fg(DIM)),
            at(3),
        );
        let Some(first) = NaiveDate::from_ymd_opt(self.year, self.month, 1) else {
            return;
        };
        let offset = first.weekday().num_days_from_monday();
        for day in 1..=days_in_month(self.year, self.month) {
            let cell = offset + day - 1;
            let (col, row) = (cell % 7, cell / 7);
            let rect = Rect::new(x + col as u16 * 3, area.y + 4 + row as u16, 2, 1);
            if rect.bottom() > area.bottom() {
                continue;
            }
            let mut style = Style::new();
            if first.with_day(day) == Some(today) {
                style = selected(accent);
            } else if col >= 5 {
                style = style.fg(accent);
            }
            f.render_widget(Paragraph::new(format!("{day:>2}")).style(style), rect);
        }
        let hint = Rect::new(area.x, area.bottom().saturating_sub(1), area.width, 1);
        f.render_widget(
            Paragraph::new(" ←→ месяц  ↑↓ год  T сегодня").style(Style::new().fg(DIM)),
            hint,
        );
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        match key.code {
            KeyCode::Left | KeyCode::PageUp => self.shift(-1),
            KeyCode::Right | KeyCode::PageDown => self.shift(1),
            KeyCode::Up => self.shift(-12),
            KeyCode::Down => self.shift(12),
            KeyCode::Char('t') => *self = Self::default(),
            _ => {}
        }
        Request::None
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        if at.y <= 2 {
            self.shift(if at.x < 12 { -1 } else { 1 });
        }
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        self.shift(delta.signum() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_lengths() {
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
    }

    #[test]
    fn shifting_crosses_years() {
        let mut c = Calendar {
            year: 2026,
            month: 12,
        };
        c.shift(1);
        assert_eq!((c.year, c.month), (2027, 1));
        c.shift(-2);
        assert_eq!((c.year, c.month), (2026, 11));
    }
}
