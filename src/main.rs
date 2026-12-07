mod app;
mod apps;
mod config;
mod fsops;
mod sys;
mod theme;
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
    let screen = Rect::new(0, 0, size.width, size.height);
    let mut app = app::App::new(screen, config::config_dir());
    app.run(app::Action::Terminal);
    while !app.quit {
        app.tick();
        terminal.draw(|f| ui::draw(f, &mut app))?;
        if event::poll(Duration::from_millis(30))? {
            loop {
                let size = terminal.size()?;
                let screen = Rect::new(0, 0, size.width, size.height);
                app.handle(event::read()?, screen);
                if app.quit || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
    }
    Ok(())
}
