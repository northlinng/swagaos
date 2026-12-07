//! Окно терминала с вкладками и разделением пополам.

use std::path::{Path, PathBuf};

use anyhow::Result;
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::terminal::{Program, Term};
use super::{Applet, Ctx, Request};
use crate::theme::{DIM, PANEL, selected};

pub struct Tabs {
    tabs: Vec<Term>,
    active: usize,
    /// Вторая половина при разделении.
    second: Option<usize>,
    /// Где в окне нарисованы панели: номер вкладки и область относительно окна.
    panes: Vec<(usize, Rect)>,
    error: Option<String>,
    dir: PathBuf,
}

impl Tabs {
    pub fn spawn(dir: &Path, program: Program) -> Result<Self> {
        Ok(Self {
            tabs: vec![Term::spawn(dir, program)?],
            active: 0,
            second: None,
            panes: Vec::new(),
            error: None,
            dir: dir.to_path_buf(),
        })
    }

    fn new_tab(&mut self) -> bool {
        let dir = self
            .tabs
            .get(self.active)
            .and_then(Term::cwd)
            .unwrap_or_else(|| self.dir.clone());
        match Term::spawn(&dir, Program::Shell) {
            Ok(t) => {
                self.tabs.push(t);
                self.active = self.tabs.len() - 1;
                true
            }
            Err(e) => {
                self.error = Some(format!("Не удалось открыть вкладку: {e}"));
                false
            }
        }
    }

    fn split(&mut self) {
        if self.second.take().is_some() {
            return;
        }
        let left = self.active;
        if self.new_tab() {
            self.second = Some(left);
        }
    }

    fn next(&mut self) {
        let next = (self.active + 1) % self.tabs.len();
        if self.second == Some(next) {
            self.second = Some(self.active);
        }
        self.active = next;
    }

    fn pane_at(&self, at: Position) -> Option<(usize, Position)> {
        self.panes
            .iter()
            .find(|(_, r)| r.contains(at))
            .map(|&(i, r)| (i, Position::new(at.x - r.x, at.y - r.y)))
    }
}

impl Applet for Tabs {
    fn title(&self) -> String {
        self.tabs
            .get(self.active)
            .map_or_else(String::new, |t| t.title())
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, active: bool, ctx: &mut Ctx) {
        let bar = u16::from(self.tabs.len() > 1);
        if bar == 1 {
            let accent = ctx.config.accent_color();
            let spans: Vec<Span> = (0..self.tabs.len())
                .map(|i| {
                    let s = if i == self.active {
                        selected(accent)
                    } else {
                        Style::new().bg(PANEL).fg(DIM)
                    };
                    Span::styled(format!(" {} ", i + 1), s)
                })
                .chain([Span::styled(" + ", Style::new().bg(PANEL))])
                .collect();
            let rect = Rect { height: 1, ..area };
            f.render_widget(
                Paragraph::new(Line::from(spans)).style(Style::new().bg(PANEL)),
                rect,
            );
        }
        let body = Rect::new(
            area.x,
            area.y + bar,
            area.width,
            area.height.saturating_sub(bar),
        );
        let mut panes = vec![(self.active, body)];
        if let Some(other) = self.second.filter(|&o| o != self.active && body.width > 10) {
            let half = body.width / 2;
            // Вкладка с меньшим номером всегда слева.
            let (a, b) = (self.active.min(other), self.active.max(other));
            let right = Rect {
                x: body.x + half + 1,
                width: body.width - half - 1,
                ..body
            };
            panes = vec![
                (
                    a,
                    Rect {
                        width: half,
                        ..body
                    },
                ),
                (b, right),
            ];
            for y in body.top()..body.bottom() {
                if let Some(cell) = f.buffer_mut().cell_mut((body.x + half, y)) {
                    cell.set_symbol("│").set_fg(DIM);
                }
            }
        }
        for &(i, rect) in &panes {
            if let Some(t) = self.tabs.get_mut(i)
                && !rect.is_empty()
            {
                t.draw(f, rect, active && i == self.active, ctx);
            }
        }
        self.panes = panes
            .into_iter()
            .map(|(i, r)| (i, Rect::new(r.x - area.x, r.y - area.y, r.width, r.height)))
            .collect();
    }

    fn key(&mut self, key: KeyEvent, ctx: &mut Ctx) -> Request {
        if key.modifiers.contains(KeyModifiers::ALT) {
            match key.code {
                KeyCode::Enter => {
                    self.new_tab();
                    return self.error.take().map_or(Request::None, Request::Notify);
                }
                KeyCode::Char('\\') => {
                    self.split();
                    return self.error.take().map_or(Request::None, Request::Notify);
                }
                KeyCode::PageDown => {
                    self.next();
                    return Request::None;
                }
                _ => {}
            }
        }
        match self.tabs.get_mut(self.active) {
            Some(t) => t.key(key, ctx),
            None => Request::None,
        }
    }

    fn raw_mouse(&mut self, event: MouseEvent, at: Position) -> bool {
        let down = matches!(event.kind, MouseEventKind::Down(_));
        if at.y == 0 && self.tabs.len() > 1 {
            if down {
                // Каждая кнопка вкладки занимает три колонки (до девяти вкладок).
                let mut x = 0;
                for i in 0..self.tabs.len() {
                    x += (i + 1).to_string().len() as u16 + 2;
                    if at.x < x {
                        if self.second == Some(i) {
                            self.second = Some(self.active);
                        }
                        self.active = i;
                        return true;
                    }
                }
                if at.x < x + 3 {
                    self.new_tab();
                }
            }
            return down;
        }
        let Some((i, local)) = self.pane_at(at) else {
            return false;
        };
        if down && i != self.active {
            self.second = Some(self.active);
            self.active = i;
        }
        self.tabs
            .get_mut(i)
            .is_some_and(|t| t.raw_mouse(event, local))
    }

    fn take_copied(&mut self) -> Option<String> {
        self.tabs.iter_mut().find_map(Applet::take_copied)
    }

    fn session(&self) -> Option<(&'static str, String)> {
        self.tabs.get(self.active)?.session()
    }

    fn scroll(&mut self, delta: isize) {
        if let Some(t) = self.tabs.get_mut(self.active) {
            t.scroll(delta);
        }
    }

    fn paste(&mut self, text: &str) {
        if let Some(t) = self.tabs.get_mut(self.active) {
            t.paste(text);
        }
    }

    fn tick(&mut self) {
        // Завершившиеся оболочки убираем, сохраняя активную вкладку.
        let mut i = 0;
        while i < self.tabs.len() {
            if !self.tabs[i].finished() {
                i += 1;
                continue;
            }
            self.tabs.remove(i);
            self.second = None;
            if self.active > i {
                self.active -= 1;
            }
        }
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
    }

    fn finished(&self) -> bool {
        self.tabs.is_empty()
    }
}
