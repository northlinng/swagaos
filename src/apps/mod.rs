//! Приложения в окнах. Каждое реализует [`Applet`].

pub mod calc;
pub mod calendar;
pub mod disk;
pub mod files;
pub mod git;
pub mod monitor;
pub mod notes;
pub mod panel;
pub mod settings;
pub mod store;
pub mod tabs;
pub mod tasks;
pub mod terminal;
pub mod update;

use std::any::Any;
use std::path::PathBuf;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyEvent, MouseEvent};
use ratatui::layout::{Position, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::config::Config;
use crate::sys::Stats;
use crate::theme;

/// Общие данные, доступные приложениям.
pub struct Ctx<'a> {
    /// Названия всех доступных обоев.
    pub wallpapers: &'a [String],
    pub config: &'a mut Config,
    pub stats: &'a Stats,
}

/// Просьба приложения к рабочему столу.
#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    None,
    /// Открыть терминал в каталоге.
    Terminal(PathBuf),
    /// Открыть файл в редакторе.
    Edit(PathBuf),
    /// Выполнить команду в окне терминала. Строка берётся только из каталога или настроек.
    Run {
        title: String,
        script: String,
        dir: Option<PathBuf>,
    },
    /// Настройки изменены, их надо сохранить.
    SaveConfig,
    /// Показать сообщение в верхней панели.
    Notify(String),
}

pub trait Applet: Any {
    fn title(&self) -> String;
    fn draw(&mut self, f: &mut Frame, area: Rect, active: bool, ctx: &mut Ctx);
    fn key(&mut self, key: KeyEvent, ctx: &mut Ctx) -> Request;

    /// Клик левой кнопкой; `at` задан относительно левого верхнего угла окна.
    fn click(&mut self, _at: Position, _ctx: &mut Ctx) -> Request {
        Request::None
    }

    /// Любое событие мыши, пока курсор над содержимым. true, если приложение забрало его целиком.
    fn raw_mouse(&mut self, _event: MouseEvent, _at: Position) -> bool {
        false
    }

    /// Текст, выделенный мышью с прошлого вызова.
    fn take_copied(&mut self) -> Option<String> {
        None
    }

    /// Вид и параметр окна для восстановления сессии.
    fn session(&self) -> Option<(&'static str, String)> {
        None
    }

    fn scroll(&mut self, _delta: isize) {}
    fn paste(&mut self, _text: &str) {}
    fn tick(&mut self) {}

    /// true, когда окно пора закрыть.
    fn finished(&self) -> bool {
        false
    }
}

/// Список с прокруткой: рисует строки так, чтобы выбранная оставалась видимой.
/// Возвращает индекс первой показанной строки.
pub fn draw_list(
    f: &mut Frame,
    area: Rect,
    lines: Vec<Line>,
    selected: usize,
    offset: usize,
    accent: ratatui::style::Color,
) -> usize {
    let height = usize::from(area.height);
    let offset = scroll_offset(offset, selected, height, lines.len());
    for (row, (i, line)) in lines
        .into_iter()
        .enumerate()
        .skip(offset)
        .take(height)
        .enumerate()
    {
        let rect = Rect::new(area.x, area.y + row as u16, area.width, 1);
        let mut p = Paragraph::new(line);
        if i == selected {
            p = p.style(theme::selected(accent));
        }
        f.render_widget(p, rect);
    }
    offset
}

pub fn scroll_offset(offset: usize, selected: usize, height: usize, len: usize) -> usize {
    if height == 0 {
        return 0;
    }
    let offset = offset.min(len.saturating_sub(height));
    if selected < offset {
        selected
    } else if selected >= offset + height {
        selected + 1 - height
    } else {
        offset
    }
}

/// Перемещает курсор списка на `delta`, не выходя за границы.
pub fn step(selected: usize, delta: isize, len: usize) -> usize {
    selected
        .saturating_add_signed(delta)
        .min(len.saturating_sub(1))
}
