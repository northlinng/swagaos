//! Настройки: простой файл `ключ=значение` в ~/.config/swagaos.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ratatui::style::Color;

use crate::theme::{ACCENTS, WALLPAPERS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub wallpaper: usize,
    pub accent: usize,
    pub clock_24h: bool,
    pub show_hidden: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            wallpaper: 0,
            accent: 0,
            clock_24h: true,
            show_hidden: false,
        }
    }
}

impl Config {
    pub fn accent_color(&self) -> Color {
        ACCENTS[self.accent % ACCENTS.len()].1
    }

    pub fn parse(text: &str) -> Self {
        let mut c = Self::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let (key, value) = (key.trim(), value.trim());
            match key {
                "wallpaper" => c.wallpaper = value.parse().unwrap_or(0) % WALLPAPERS.len(),
                "accent" => c.accent = value.parse().unwrap_or(0) % ACCENTS.len(),
                "clock_24h" => c.clock_24h = value != "false",
                "show_hidden" => c.show_hidden = value == "true",
                _ => {}
            }
        }
        c
    }

    pub fn serialize(&self) -> String {
        format!(
            "wallpaper={}\naccent={}\nclock_24h={}\nshow_hidden={}\n",
            self.wallpaper, self.accent, self.clock_24h, self.show_hidden
        )
    }

    pub fn load(dir: &Path) -> Self {
        fs::read_to_string(dir.join("config"))
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(dir.join("config"), self.serialize())
    }
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| home_dir().join(".config"), PathBuf::from)
        .join("swagaos")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let c = Config {
            wallpaper: 2,
            accent: 3,
            clock_24h: false,
            show_hidden: true,
        };
        assert_eq!(Config::parse(&c.serialize()), c);
    }

    #[test]
    fn garbage_falls_back_to_defaults() {
        assert_eq!(Config::parse("wallpaper=abc\nчто-то"), Config::default());
    }
}
