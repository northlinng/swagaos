//! Настройки: простой файл `ключ=значение` в ~/.config/tuffos.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ratatui::style::Color;

use crate::theme::{ACCENTS, THEMES, WALLPAPERS};

pub const EDITORS: [&str; 6] = ["авто", "micro", "nano", "vim", "nvim", "hx"];
pub const DEFAULT_DOCK: &str = "terminal,files,git,store,notes,monitor,settings";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Название градиента или имя файла картинки.
    pub wallpaper: String,
    pub theme: usize,
    pub accent: usize,
    pub clock_24h: bool,
    pub show_hidden: bool,
    pub editor: usize,
    pub restore: bool,
    /// Большие часы и дата на рабочем столе.
    pub widget: bool,
    /// Что закреплено в доке: ключи приложений или имена своих программ.
    pub dock: Vec<String>,
    /// Свои программы: имя и команда.
    pub custom: Vec<(String, String)>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            wallpaper: WALLPAPERS[0].0.to_string(),
            theme: 0,
            accent: 0,
            clock_24h: true,
            show_hidden: false,
            editor: 0,
            restore: true,
            widget: true,
            dock: DEFAULT_DOCK.split(',').map(str::to_string).collect(),
            custom: Vec::new(),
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
            let number = |len: usize| value.parse::<usize>().unwrap_or(0) % len;
            match key {
                // В 0.2 обои хранились номером.
                "wallpaper" => {
                    c.wallpaper = match value.parse::<usize>() {
                        Ok(n) => WALLPAPERS[n % WALLPAPERS.len()].0.to_string(),
                        Err(_) => value.to_string(),
                    }
                }
                "theme" => c.theme = number(THEMES.len()),
                "accent" => c.accent = number(ACCENTS.len()),
                "editor" => c.editor = number(EDITORS.len()),
                "clock_24h" => c.clock_24h = value != "false",
                "show_hidden" => c.show_hidden = value == "true",
                "restore" => c.restore = value != "false",
                "widget" => c.widget = value != "false",
                "dock" => {
                    c.dock = value
                        .split(',')
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                }
                "custom" => {
                    if let Some((name, cmd)) = value.split_once('|') {
                        c.custom.push((name.to_string(), cmd.to_string()));
                    }
                }
                _ => {}
            }
        }
        c
    }

    pub fn serialize(&self) -> String {
        let mut s = format!(
            "wallpaper={}\ntheme={}\naccent={}\nclock_24h={}\nshow_hidden={}\neditor={}\nrestore={}\nwidget={}\ndock={}\n",
            self.wallpaper,
            self.theme,
            self.accent,
            self.clock_24h,
            self.show_hidden,
            self.editor,
            self.restore,
            self.widget,
            self.dock.join(",")
        );
        for (name, cmd) in &self.custom {
            s.push_str(&format!("custom={name}|{cmd}\n"));
        }
        s
    }

    pub fn load(dir: &Path) -> Self {
        fs::read_to_string(dir.join("config"))
            .map(|s| Self::parse(&s))
            .unwrap_or_else(|_| Self::fresh(crate::catalog::in_path("nsuite")))
    }

    /// Настройки первого запуска: на сервере с n.suite берём его цвета.
    fn fresh(with_suite: bool) -> Self {
        let mut config = Self::default();
        if with_suite {
            config.theme = THEMES.iter().position(|t| t.0 == "n.suite").unwrap_or(0);
            config.accent = ACCENTS.iter().position(|a| a.0 == "n.suite").unwrap_or(0);
            config.wallpaper = "n.suite".into();
        }
        config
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
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| home_dir().join(".config"), PathBuf::from);
    migrate(&base)
}

/// До 0.6 проект назывался SwagaOS: переносим настройки и заметки в новый каталог.
fn migrate(base: &Path) -> PathBuf {
    let (old, new) = (base.join("swagaos"), base.join("tuffos"));
    if old.is_dir() && !new.exists() && fs::rename(&old, &new).is_err() {
        // Перенести не вышло: лучше работать со старым каталогом, чем потерять заметки.
        return old;
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_directory_is_moved() {
        let base = std::env::temp_dir().join(format!("tuffos-migrate-{}", std::process::id()));
        fs::create_dir_all(base.join("swagaos")).unwrap();
        fs::write(base.join("swagaos/notes.md"), "x").unwrap();
        assert_eq!(migrate(&base), base.join("tuffos"));
        assert!(base.join("tuffos/notes.md").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn roundtrip() {
        let c = Config {
            wallpaper: "фото.png".into(),
            theme: 2,
            clock_24h: false,
            restore: false,
            custom: vec![("логи".into(), "tail -f /var/log/syslog | grep x".into())],
            ..Config::default()
        };
        assert_eq!(Config::parse(&c.serialize()), c);
    }

    #[test]
    fn suite_server_starts_in_suite_colors() {
        let config = Config::fresh(true);
        assert_eq!(THEMES[config.theme].0, "n.suite");
        assert_eq!(ACCENTS[config.accent].0, "n.suite");
        assert_eq!(config.wallpaper, "n.suite");
        assert_eq!(Config::fresh(false).theme, 0);
    }

    #[test]
    fn old_wallpaper_number_is_migrated() {
        assert_eq!(Config::parse("wallpaper=1").wallpaper, WALLPAPERS[1].0);
    }

    #[test]
    fn garbage_falls_back_to_defaults() {
        assert_eq!(Config::parse("theme=abc\nчто-то"), Config::default());
    }
}
