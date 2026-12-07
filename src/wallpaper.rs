//! Обои: градиенты и картинки пользователя (полублоки, два пикселя на ячейку).

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::{ImageFormat, ImageReader, RgbImage};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::clipboard::base64;
use crate::theme::{PATTERNS, WALLPAPERS};

/// Файлы картинок из каталога обоев.
pub fn images(dir: &Path) -> Vec<String> {
    let Ok(list) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = list
        .filter_map(Result::ok)
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| {
            let ext = n.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp")
        })
        .collect();
    names.sort();
    names
}

/// Все доступные обои: сначала градиенты, потом картинки.
pub fn all(dir: &Path) -> Vec<String> {
    WALLPAPERS
        .iter()
        .map(|w| w.0)
        .chain(PATTERNS)
        .map(str::to_string)
        .chain(images(dir))
        .collect()
}

const KITTY_ID: u32 = 77;
/// Ниже этого уровня картинка лежит под ячейками с собственным фоном, то есть под окнами.
const KITTY_Z: i32 = -1_073_741_825;

/// Умеет ли внешний терминал графический протокол Kitty.
pub fn kitty_supported(env: impl Fn(&str) -> Option<String>) -> bool {
    // Мультиплексоры протокол не пропускают.
    if env("TMUX").is_some() || env("STY").is_some() {
        return false;
    }
    env("KITTY_WINDOW_ID").is_some()
        || env("TERM").is_some_and(|t| t.contains("kitty") || t.contains("ghostty"))
        || env("TERM_PROGRAM").is_some_and(|t| t == "WezTerm" || t == "ghostty")
}

fn kitty_transmit(png: &[u8], cols: u16, rows: u16) -> String {
    let data = base64(png);
    let mut out = String::from("\x1b7\x1b[H");
    let chunks: Vec<&[u8]> = data.as_bytes().chunks(4096).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let more = u8::from(i + 1 < chunks.len());
        out.push_str("\x1b_G");
        if i == 0 {
            out.push_str(&format!(
                "a=T,f=100,i={KITTY_ID},p=1,c={cols},r={rows},z={KITTY_Z},C=1,q=2,"
            ));
        }
        out.push_str(&format!("m={more};"));
        out.push_str(std::str::from_utf8(chunk).unwrap_or_default());
        out.push_str("\x1b\\");
    }
    out.push_str("\x1b8");
    out
}

pub fn kitty_delete() -> String {
    format!("\x1b_Ga=d,d=I,i={KITTY_ID},q=2\x1b\\")
}

#[derive(Default)]
pub struct Wallpaper {
    /// Рисовать картинки в настоящих пикселях (графика Kitty).
    pub kitty: bool,
    /// Байты для внешнего терминала.
    pub outbox: String,
    shown: Option<(PathBuf, u16, u16)>,
    key: Option<(PathBuf, u16, u16)>,
    pixels: Option<RgbImage>,
}

impl Wallpaper {
    /// Загружает картинку только при смене файла или размера экрана.
    fn load(&mut self, path: PathBuf, w: u16, h: u16) -> Option<&RgbImage> {
        let key = (path, w, h);
        if self.key.as_ref() != Some(&key) {
            self.pixels = ImageReader::open(&key.0)
                .ok()
                .and_then(|r| r.with_guessed_format().ok())
                .and_then(|r| r.decode().ok())
                .map(|img| {
                    img.resize_to_fill(u32::from(w), u32::from(h) * 2, FilterType::Triangle)
                        .to_rgb8()
                });
            self.key = Some(key);
        }
        self.pixels.as_ref()
    }

    /// Убирает картинку Kitty, если она на экране.
    pub fn hide(&mut self) {
        if self.shown.take().is_some() {
            self.outbox.push_str(&kitty_delete());
        }
    }

    fn paint_kitty(&mut self, path: &Path, area: Rect) -> bool {
        let key = (path.to_path_buf(), area.width, area.height);
        if self.shown.as_ref() == Some(&key) {
            return true;
        }
        let png = ImageReader::open(path)
            .ok()
            .and_then(|r| r.with_guessed_format().ok())
            .and_then(|r| r.decode().ok())
            .and_then(|img| {
                let mut bytes = Cursor::new(Vec::new());
                img.thumbnail(1920, 1200)
                    .write_to(&mut bytes, ImageFormat::Png)
                    .ok()?;
                Some(bytes.into_inner())
            });
        let Some(png) = png else { return false };
        self.hide();
        self.outbox
            .push_str(&kitty_transmit(&png, area.width, area.height));
        self.shown = Some(key);
        true
    }

    pub fn paint(&mut self, buf: &mut Buffer, area: Rect, name: &str, dir: &Path) {
        let gradient = WALLPAPERS.iter().find(|w| w.0 == name);
        let picture = gradient.is_none() && !PATTERNS.contains(&name);
        if picture && self.kitty && !area.is_empty() && self.paint_kitty(&dir.join(name), area) {
            for y in area.top()..area.bottom() {
                for x in area.left()..area.right() {
                    if let Some(cell) = buf.cell_mut((x, y)) {
                        cell.reset();
                    }
                }
            }
            return;
        }
        self.hide();
        if picture
            && !area.is_empty()
            && let Some(img) = self.load(dir.join(name), area.width, area.height)
        {
            for y in 0..area.height {
                for x in 0..area.width {
                    let px = |row: u32| {
                        let p = img.get_pixel(u32::from(x), row);
                        Color::Rgb(p[0], p[1], p[2])
                    };
                    if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
                        cell.reset();
                        cell.set_symbol("▀")
                            .set_fg(px(u32::from(y) * 2))
                            .set_bg(px(u32::from(y) * 2 + 1));
                    }
                }
            }
            return;
        }
        let (_, a, b) = *gradient.unwrap_or(&WALLPAPERS[0]);
        let span = f32::from(area.height.max(2) - 1);
        for y in area.top()..area.bottom() {
            let t = f32::from(y - area.y) / span;
            let mix =
                |from: u8, to: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * t) as u8;
            let bg = Color::Rgb(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2));
            for x in area.left()..area.right() {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.reset();
                    cell.set_bg(bg);
                }
            }
        }
        if PATTERNS.contains(&name) {
            for y in area.top()..area.bottom() {
                for x in area.left()..area.right() {
                    let dot = pattern(name == PATTERNS[0], x, y);
                    if let (Some(c), Some(cell)) = (dot, buf.cell_mut((x, y))) {
                        cell.set_char(c).set_fg(Color::Rgb(150, 150, 190));
                    }
                }
            }
        }
    }
}

/// Символ Брайля для ячейки: 2×4 точки. Результат зависит только от координат.
fn pattern(stars: bool, x: u16, y: u16) -> Option<char> {
    const BITS: [[u32; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
    let mut mask = 0;
    for (dx, column) in BITS.iter().enumerate() {
        for (dy, bit) in column.iter().enumerate() {
            let (px, py) = (u32::from(x) * 2 + dx as u32, u32::from(y) * 4 + dy as u32);
            let lit = if stars {
                let h = (px.wrapping_mul(374_761_393) ^ py.wrapping_mul(668_265_263))
                    .wrapping_mul(1_274_126_177);
                (h >> 16).is_multiple_of(149)
            } else {
                let (fx, fy) = (px as f32 / 23.0, py as f32 / 19.0);
                let v = fx.sin() + fy.cos() + ((fx + fy) * 0.6).sin();
                (v * 3.0).rem_euclid(1.0) < 0.09
            };
            if lit {
                mask |= bit;
            }
        }
    }
    (mask != 0).then(|| char::from_u32(0x2800 + mask)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kitty_is_detected_but_not_inside_tmux() {
        let env = |vars: &'static [(&str, &str)]| {
            move |k: &str| vars.iter().find(|v| v.0 == k).map(|v| v.1.to_string())
        };
        assert!(kitty_supported(env(&[("TERM", "xterm-kitty")])));
        assert!(!kitty_supported(env(&[
            ("TERM", "xterm-kitty"),
            ("TMUX", "1")
        ])));
        assert!(!kitty_supported(env(&[("TERM", "xterm-256color")])));
    }

    #[test]
    fn kitty_payload_is_chunked() {
        let out = kitty_transmit(&[0; 10_000], 80, 24);
        assert_eq!(out.matches("\x1b_G").count(), 4);
        assert_eq!(out.matches("m=0;").count(), 1);
    }
}
