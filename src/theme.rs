//! Цвета интерфейса.

use ratatui::style::{Color, Style};

pub const BG: Color = Color::Rgb(18, 18, 22);
pub const PANEL: Color = Color::Rgb(34, 34, 40);
pub const FG: Color = Color::Rgb(232, 232, 237);
pub const DIM: Color = Color::Rgb(120, 120, 132);
pub const RED: Color = Color::Rgb(255, 95, 87);
pub const YELLOW: Color = Color::Rgb(254, 188, 46);
pub const GREEN: Color = Color::Rgb(40, 200, 64);

pub const ACCENTS: [(&str, Color); 5] = [
    ("Синий", Color::Rgb(10, 132, 255)),
    ("Фиолетовый", Color::Rgb(160, 90, 242)),
    ("Розовый", Color::Rgb(255, 55, 95)),
    ("Оранжевый", Color::Rgb(230, 130, 10)),
    ("Графит", Color::Rgb(100, 100, 112)),
];

type Rgb = (u8, u8, u8);

pub const WALLPAPERS: [(&str, Rgb, Rgb); 5] = [
    ("Сумерки", (24, 20, 52), (120, 52, 110)),
    ("Океан", (8, 32, 50), (20, 110, 110)),
    ("Графит", (12, 12, 14), (60, 60, 68)),
    ("Закат", (50, 18, 20), (180, 96, 40)),
    ("Лес", (8, 24, 16), (44, 104, 60)),
];

pub fn selected(accent: Color) -> Style {
    Style::new().bg(accent).fg(Color::White)
}
