//! Отрисовка рабочего стола: обои, окна, верхняя панель, док, Spotlight.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::app::{Action, App, Hit};
use crate::apps::{Ctx, scroll_offset};
use crate::theme::{self, BG, DIM, FG, GREEN, PANEL, RED, WALLPAPERS, YELLOW};
use crate::wm::WORKSPACES;

pub fn draw(f: &mut Frame, app: &mut App) {
    let screen = f.area();
    app.hits.clear();
    let focused = app.wm.focused_id();
    let accent = app.config.accent_color();
    let mut ctx = Ctx {
        config: &mut app.config,
        stats: &app.stats,
    };

    // Полный экран: только содержимое активного окна, без панелей.
    let full = app
        .wm
        .windows
        .iter_mut()
        .find(|w| Some(w.id) == focused && w.fullscreen);
    if let Some(w) = full {
        f.render_widget(Clear, screen);
        f.render_widget(Block::new().style(Style::new().bg(BG).fg(FG)), screen);
        w.content.draw(f, screen, true, &mut ctx);
    } else {
        wallpaper(f.buffer_mut(), screen, ctx.config.wallpaper);
        let ws = app.wm.workspace;
        for w in &mut app.wm.windows {
            if w.workspace != ws || w.minimized {
                continue;
            }
            let rect = w.rect.intersection(screen);
            let active = Some(w.id) == focused;
            let color = if active { accent } else { DIM };
            let block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(color))
                .style(Style::new().bg(BG).fg(FG))
                .title(Line::from(w.content.title()).centered());
            let inner = block.inner(rect);
            f.render_widget(Clear, rect);
            f.render_widget(block, rect);
            for (dx, c) in [(2, RED), (4, YELLOW), (6, GREEN)] {
                if dx < rect.width
                    && let Some(cell) = f.buffer_mut().cell_mut((rect.x + dx, rect.y))
                {
                    cell.set_symbol("●").set_fg(c);
                }
            }
            if !inner.is_empty() {
                w.content.draw(f, inner, active, &mut ctx);
            }
        }
        top_bar(f, screen, app);
        dock(f, screen, app);
    }

    if app.spotlight.is_some() {
        spotlight(f, screen, app);
    }
}

fn wallpaper(buf: &mut Buffer, area: Rect, which: usize) {
    let (_, a, b) = WALLPAPERS[which % WALLPAPERS.len()];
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

fn button(f: &mut Frame, app: &mut App, x: &mut u16, y: u16, label: &str, style: Style, hit: Hit) {
    let width = Line::from(label).width() as u16;
    let rect = Rect::new(*x, y, width, 1).intersection(f.area());
    if !rect.is_empty() {
        f.render_widget(Paragraph::new(label).style(style), rect);
        app.hits.push((rect, hit));
    }
    *x = x.saturating_add(width + 1);
}

fn top_bar(f: &mut Frame, screen: Rect, app: &mut App) {
    let bar = Rect {
        height: 1,
        ..screen
    };
    let style = Style::new().bg(PANEL).fg(FG);
    f.render_widget(Clear, bar);
    f.render_widget(Block::new().style(style), bar);

    let mut x = 1;
    let logo = style.add_modifier(Modifier::BOLD);
    button(
        f,
        app,
        &mut x,
        0,
        "◆ SwagaOS",
        logo,
        Hit::Run(Action::Spotlight),
    );
    x += 1;
    for ws in 0..WORKSPACES {
        let s = if ws == app.wm.workspace {
            theme::selected(app.config.accent_color())
        } else {
            style.fg(DIM)
        };
        button(
            f,
            app,
            &mut x,
            0,
            &format!(" {} ", ws + 1),
            s,
            Hit::Workspace(ws),
        );
    }

    let free = screen.width.saturating_sub(x);
    let (right, style) = match &app.notice {
        Some((text, _)) => (format!("{text} "), style.fg(YELLOW)),
        None => {
            let clock = if app.config.clock_24h {
                "%H:%M"
            } else {
                "%I:%M %p"
            };
            let text = format!(
                "CPU {:>3.0}%  RAM {:>3.0}%  {} ",
                app.stats.cpu * 100.0,
                app.stats.mem_ratio() * 100.0,
                chrono::Local::now().format(clock)
            );
            (text, style)
        }
    };
    let width = (Line::from(right.as_str()).width() as u16).min(free);
    if width > 0 {
        let rect = Rect::new(screen.width - width, 0, width, 1);
        f.render_widget(Paragraph::new(right).style(style), rect);
    }
}

fn dock(f: &mut Frame, screen: Rect, app: &mut App) {
    if screen.height < 5 {
        return;
    }
    let mut items: Vec<(String, Hit)> = [
        (" >_ Терминал ", Action::Terminal),
        (" ▸ Файлы ", Action::Files),
        (" ⎇ Git ", Action::Git),
        (" ✎ Заметки ", Action::Notes),
        (" ▤ Монитор ", Action::Monitor),
        (" ⚙ Настройки ", Action::Settings),
    ]
    .map(|(label, action)| (label.to_string(), Hit::Run(action)))
    .into();
    for w in app.wm.windows.iter().filter(|w| w.minimized) {
        items.push((format!(" ▁ {} ", w.content.title()), Hit::Window(w.id)));
    }
    let width_of = |s: &str| Line::from(s).width() as u16;
    // В узком терминале оставляем у кнопок только значки.
    let total: u16 = items.iter().map(|i| width_of(&i.0) + 1).sum();
    if total + 3 > screen.width {
        for (label, _) in &mut items {
            let icon = label.split_whitespace().next().unwrap_or("?");
            *label = format!(" {icon} ");
        }
    }
    let inner: u16 = items.iter().map(|i| width_of(&i.0) + 1).sum();
    let width = (inner + 3).min(screen.width);
    let rect = Rect::new((screen.width - width) / 2, screen.height - 3, width, 3);
    let style = Style::new().bg(PANEL).fg(FG);
    f.render_widget(Clear, rect);
    f.render_widget(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(DIM))
            .style(style),
        rect,
    );
    let mut x = rect.x + 2;
    for (label, hit) in items {
        button(f, app, &mut x, rect.y + 1, &label, style, hit);
    }
}

fn spotlight(f: &mut Frame, screen: Rect, app: &App) {
    let Some(s) = &app.spotlight else { return };
    let found = s.matches();
    let width = 50.min(screen.width);
    let height = (found.len() as u16 + 4).min(screen.height);
    let rect = Rect::new(
        (screen.width - width) / 2,
        (screen.height - height) / 3,
        width,
        height,
    );
    let mut lines = vec![Line::from(format!(" ⌕ {}▏", s.query)), Line::from("")];
    let rows = usize::from(height.saturating_sub(4));
    let top = scroll_offset(0, s.selected, rows, found.len());
    for (i, (_, name, keys)) in found.iter().enumerate().skip(top).take(rows) {
        let pad =
            usize::from(width.saturating_sub(4)).saturating_sub(name.chars().count() + keys.len());
        let line = Line::from(format!(" {name}{}{keys} ", " ".repeat(pad)));
        lines.push(if i == s.selected {
            line.style(theme::selected(app.config.accent_color()))
        } else {
            line
        });
    }
    f.render_widget(Clear, rect);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .title(" Spotlight ")
                .style(Style::new().bg(PANEL).fg(FG)),
        ),
        rect,
    );
}
