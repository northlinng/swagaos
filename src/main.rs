mod app;
mod apps;
mod catalog;
mod clipboard;
mod config;
mod fsops;
mod picker;
mod projects;
mod session;
mod sys;
mod theme;
mod ui;
mod update;
mod wallpaper;
mod wm;

use std::io::{Write, stdout};
use std::time::Duration;
use std::time::Instant;

use anyhow::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;

fn main() -> Result<()> {
    let mut fresh = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-V" | "--version" => {
                println!("TuffOS {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-h" | "--help" => {
                println!(
                    "TuffOS: рабочий стол в терминале\n\n  tuffos            запуск\n  tuffos --fresh    не восстанавливать окна\n  tuffos --version  версия"
                );
                return Ok(());
            }
            "--fresh" => fresh = true,
            other => anyhow::bail!("неизвестный параметр: {other} (см. --help)"),
        }
    }
    // ratatui::init сам восстанавливает терминал при панике.
    let mut terminal = ratatui::init();
    let result = execute!(stdout(), EnableMouseCapture, EnableBracketedPaste)
        .map_err(Into::into)
        .and_then(|_| run(&mut terminal, fresh));
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal, fresh: bool) -> Result<()> {
    let size = terminal.size()?;
    let screen = Rect::new(0, 0, size.width, size.height);
    let mut app = app::App::new(screen, config::config_dir());
    app.refresh_wallpapers();
    if fresh || !app.restore_session() {
        app.run(app::Action::Terminal);
    }
    let mut paper = wallpaper::Wallpaper::default();
    paper.kitty = wallpaper::kitty_supported(|k| std::env::var(k).ok());
    let mut saved = Instant::now();
    while !app.quit {
        app.tick();
        terminal.draw(|f| ui::draw(f, &mut app, &mut paper))?;
        app.outbox.push_str(&std::mem::take(&mut paper.outbox));
        if !app.outbox.is_empty() {
            let mut out = stdout();
            out.write_all(std::mem::take(&mut app.outbox).as_bytes())?;
            out.flush()?;
        }
        if saved.elapsed() > Duration::from_secs(5) {
            app.save_session();
            saved = Instant::now();
        }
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
    app.save_session();
    paper.hide();
    stdout().write_all(paper.outbox.as_bytes())?;
    Ok(())
}
