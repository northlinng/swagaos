//! Цвета интерфейса.

use ratatui::style::{Color, Style};

pub const BG: Color = Color::Rgb(18, 18, 22);
pub const PANEL: Color = Color::Rgb(34, 34, 40);
pub const FG: Color = Color::Rgb(232, 232, 237);
pub const DIM: Color = Color::Rgb(120, 120, 132);
pub const RED: Color = Color::Rgb(255, 95, 87);
pub const YELLOW: Color = Color::Rgb(254, 188, 46);
pub const GREEN: Color = Color::Rgb(40, 200, 64);

pub const ACCENTS: [(&str, Color); 6] = [
    ("Синий", Color::Rgb(10, 132, 255)),
    ("Фиолетовый", Color::Rgb(160, 90, 242)),
    ("Розовый", Color::Rgb(255, 55, 95)),
    ("Оранжевый", Color::Rgb(230, 130, 10)),
    ("Графит", Color::Rgb(100, 100, 112)),
    ("n.suite", Color::Rgb(139, 109, 255)),
];

type Rgb = (u8, u8, u8);

pub const WALLPAPERS: [(&str, Rgb, Rgb); 6] = [
    ("Сумерки", (24, 20, 52), (120, 52, 110)),
    ("Океан", (8, 32, 50), (20, 110, 110)),
    ("Графит", (12, 12, 14), (60, 60, 68)),
    ("Закат", (50, 18, 20), (180, 96, 40)),
    ("Лес", (8, 24, 16), (44, 104, 60)),
    ("n.suite", (10, 8, 26), (62, 36, 118)),
];

/// Темы: фон окна, панели, текст, приглушённый текст.
pub const THEMES: [(&str, [Color; 4]); 5] = [
    ("Графит", [BG, PANEL, FG, DIM]),
    (
        "Nord",
        [
            Color::Rgb(46, 52, 64),
            Color::Rgb(59, 66, 82),
            Color::Rgb(236, 239, 244),
            Color::Rgb(129, 140, 160),
        ],
    ),
    (
        "Dracula",
        [
            Color::Rgb(40, 42, 54),
            Color::Rgb(68, 71, 90),
            Color::Rgb(248, 248, 242),
            Color::Rgb(139, 150, 190),
        ],
    ),
    (
        "Светлая",
        [
            Color::Rgb(250, 250, 252),
            Color::Rgb(226, 226, 232),
            Color::Rgb(28, 28, 32),
            Color::Rgb(110, 110, 120),
        ],
    ),
    (
        "n.suite",
        [
            Color::Rgb(22, 18, 44),
            Color::Rgb(36, 30, 72),
            Color::Rgb(226, 226, 245),
            Color::Rgb(121, 126, 168),
        ],
    ),
];

/// Цвета интерфейса заданы палитрой «Графит»; для других тем переводим их.
pub fn remap(color: Color, theme: usize) -> Color {
    let target = THEMES[theme % THEMES.len()].1;
    THEMES[0]
        .1
        .iter()
        .position(|&c| c == color)
        .map_or(color, |i| target[i])
}

/// Узоры из точек Брайля поверх тёмного фона.
pub const PATTERNS: [&str; 2] = ["Звёзды", "Контуры"];

pub fn selected(accent: Color) -> Style {
    Style::new().bg(accent).fg(Color::White)
}
