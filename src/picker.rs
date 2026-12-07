//! Всплывающий список с поиском: Spotlight, приложения, буфер, проекты.

use std::path::PathBuf;

use crate::app::Action;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Action(Action),
    Paste(String),
    Project(PathBuf),
    Wallpaper(String),
    Theme(usize),
    /// Фиксированная команда wpctl для громкости.
    Volume(&'static str),
    /// Программа из стора или своя: имя и команда.
    Program(String, String),
}

pub struct Item {
    pub label: String,
    pub hint: String,
    pub pick: Pick,
}

pub struct Picker {
    pub title: &'static str,
    pub items: Vec<Item>,
    pub query: String,
    pub selected: usize,
}

impl Picker {
    pub fn new(title: &'static str, items: Vec<Item>) -> Self {
        Self {
            title,
            items,
            query: String::new(),
            selected: 0,
        }
    }

    pub fn matches(&self) -> Vec<&Item> {
        let q = self.query.to_lowercase();
        self.items
            .iter()
            .filter(|i| i.label.to_lowercase().contains(&q))
            .collect()
    }
}
