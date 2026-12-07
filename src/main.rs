mod app;
mod sys;
mod term;
mod ui;
mod wm;

use std::io::stdout;
use std::time::Duration;

use anyhow::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;

fn main() -> Result<()> {
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("SwagaOS {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    // ratatui::init сам восстанавливает терминал при панике.
    let mut terminal = ratatui::init();
    let result = execute!(stdout(), EnableMouseCapture, EnableBracketedPaste)
        .map_err(Into::into)
        .and_then(|_| run(&mut terminal));
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal) -> Result<()> {
    let size = terminal.size()?;
    let mut app = app::App::new(Rect::new(0, 0, size.width, size.height));
    app.run(app::Action::NewTerminal);
    while !app.quit {
        app.tick();
        terminal.draw(|f| ui::draw(f, &mut app))?;
        if event::poll(Duration::from_millis(30))? {
            app.handle(event::read()?);
            while event::poll(Duration::ZERO)? {
                app.handle(event::read()?);
            }
        }
    }
    Ok(())
}
