//! TuffOS updater.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::{Applet, Ctx, Request};
use crate::theme::{DIM, PANEL};

#[derive(Default)]
pub struct Update {
    button_y: u16,
}

impl Applet for Update {
    fn title(&self) -> String {
        "Update Center".into()
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("update", String::new()))
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let [header, body, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .areas(area);
        self.button_y = footer.y;
        let accent = ctx.config.accent_color();
        f.render_widget(
            Paragraph::new("  TUFFOS UPDATE CENTER").style(Style::new().bg(PANEL).fg(accent)),
            header,
        );
        let lines = vec![
            Line::from(""),
            Line::from(format!(
                "  Installed version   {}",
                env!("CARGO_PKG_VERSION")
            )),
            Line::from("  Source               github.com/northlinng/tuffos"),
            Line::from(""),
            Line::from("  Update TuffOS to the latest available build."),
            Line::from("  The updater checks the release checksum before replacing"),
            Line::from("  the current binary. Your settings and files stay untouched."),
            Line::from(""),
            Line::from("  No root access is needed."),
        ];
        f.render_widget(Paragraph::new(lines), body);
        f.render_widget(
            Paragraph::new(vec![
                Line::from("  [ Enter ]  Check and install updates"),
                Line::from("  Esc        Close this window"),
            ])
            .style(Style::new().bg(PANEL).fg(DIM)),
            footer,
        );
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        if key.code == KeyCode::Enter || key.code == KeyCode::Char('u') {
            return Request::Run {
                title: "Update TuffOS".into(),
                script: "curl -fsSL https://raw.githubusercontent.com/northlinng/tuffos/main/update.sh | sh".into(),
                dir: None,
            };
        }
        Request::None
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        if at.y >= self.button_y {
            return Request::Run {
                title: "Update TuffOS".into(),
                script: "curl -fsSL https://raw.githubusercontent.com/northlinng/tuffos/main/update.sh | sh".into(),
                dir: None,
            };
        }
        Request::None
    }
}
