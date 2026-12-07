//! Обои: градиенты и картинки пользователя (полублоки, два пикселя на ячейку).

use std::fs;
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::{ImageReader, RgbImage};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::theme::WALLPAPERS;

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
        .map(|w| w.0.to_string())
        .chain(images(dir))
        .collect()
}

#[derive(Default)]
pub struct Wallpaper {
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

    pub fn paint(&mut self, buf: &mut Buffer, area: Rect, name: &str, dir: &Path) {
        let gradient = WALLPAPERS.iter().find(|w| w.0 == name);
        if gradient.is_none()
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
    }
}
