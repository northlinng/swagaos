//! Отрисовка рабочего стола: обои, окна, верхняя панель, док, Spotlight.

use chrono::Datelike;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::app::{Action, App, BUILTIN, Hit};
use crate::apps::{Ctx, scroll_offset};
use crate::theme::{self, BG, DIM, FG, GREEN, PANEL, RED, YELLOW};
use crate::wallpaper::Wallpaper;
use crate::wm::WORKSPACES;

pub fn draw(f: &mut Frame, app: &mut App, paper: &mut Wallpaper) {
    let screen = f.area();
    app.hits.clear();
    let focused = app.wm.focused_id();
    let accent = app.config.accent_color();
    let paper_dir = app.wallpaper_dir();
    let mut ctx = Ctx {
        wallpapers: &app.wallpapers,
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
        paper.hide();
        f.render_widget(Block::new().style(Style::new().bg(BG).fg(FG)), screen);
        w.content.draw(f, screen, true, &mut ctx);
    } else {
        paper.paint(f.buffer_mut(), screen, &ctx.config.wallpaper, &paper_dir);
        if ctx.config.widget {
            desktop_clock(f, screen, accent, ctx.config.clock_24h);
        }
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

    toasts(f, screen, app);
    if app.picker.is_some() {
        picker(f, screen, app);
    }

    if app.config.theme != 0 {
        let theme = app.config.theme;
        for cell in &mut f.buffer_mut().content {
            cell.fg = theme::remap(cell.fg, theme);
            cell.bg = theme::remap(cell.bg, theme);
        }
    }
}

const DIGITS: [[&str; 5]; 11] = [
    ["███", "█ █", "█ █", "█ █", "███"],
    ["  █", "  █", "  █", "  █", "  █"],
    ["███", "  █", "███", "█  ", "███"],
    ["███", "  █", "███", "  █", "███"],
    ["█ █", "█ █", "███", "  █", "  █"],
    ["███", "█  ", "███", "  █", "███"],
    ["███", "█  ", "███", "█ █", "███"],
    ["███", "  █", "  █", "  █", "  █"],
    ["███", "█ █", "███", "█ █", "███"],
    ["███", "█ █", "███", "  █", "███"],
    [" ", "█", " ", "█", " "],
];

/// Крупные часы и дата в углу обоев. Окна рисуются поверх.
fn desktop_clock(f: &mut Frame, screen: Rect, accent: Color, h24: bool) {
    let now = chrono::Local::now();
    let text = now.format(if h24 { "%H:%M" } else { "%I:%M" }).to_string();
    let width: u16 = text.chars().map(|c| if c == ':' { 2 } else { 4 }).sum();
    if screen.width < width + 6 || screen.height < 14 {
        return;
    }
    let x0 = screen.right() - width - 3;
    let mut x = x0;
    for c in text.chars() {
        let glyph = &DIGITS[c.to_digit(10).map_or(10, |d| d as usize)];
        for (row, line) in glyph.iter().enumerate() {
            let rect = Rect::new(x, screen.y + 2 + row as u16, line.chars().count() as u16, 1);
            f.render_widget(Paragraph::new(*line).style(Style::new().fg(accent)), rect);
        }
        x += if c == ':' { 2 } else { 4 };
    }
    let months = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ];
    let days = [
        "понедельник",
        "вторник",
        "среда",
        "четверг",
        "пятница",
        "суббота",
        "воскресенье",
    ];
    let date = format!(
        "{}, {} {}",
        days[now.weekday().num_days_from_monday() as usize],
        now.day(),
        months[now.month0() as usize]
    );
    let dw = Line::from(date.as_str()).width() as u16;
    let rect = Rect::new(screen.right().saturating_sub(dw + 3), screen.y + 8, dw, 1);
    f.render_widget(Paragraph::new(date).style(Style::new().fg(FG)), rect);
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
        "◆ TuffOS",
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
    let right = {
        let clock = if app.config.clock_24h {
            "%H:%M"
        } else {
            "%I:%M %p"
        };
        let mut extra = String::new();
        if let Some(net) = &app.stats.net {
            extra.push_str(&format!("⇅ {net}  "));
        }
        if let Some((level, charging)) = app.stats.battery {
            let mark = if charging { "+" } else { "" };
            extra.push_str(&format!("BAT {level}%{mark}  "));
        }
        let text = format!(
            "{extra}CPU {:>3.0}%  RAM {:>3.0}%  {} ",
            app.stats.cpu * 100.0,
            app.stats.mem_ratio() * 100.0,
            chrono::Local::now().format(clock)
        );
        text
    };
    let width = (Line::from(right.as_str()).width() as u16).min(free);
    if width > 0 {
        let rect = Rect::new(screen.width - width, 0, width, 1);
        f.render_widget(Paragraph::new(right).style(style), rect);
        app.hits.push((rect, Hit::Run(Action::Quick)));
    }
}

fn dock(f: &mut Frame, screen: Rect, app: &mut App) {
    if screen.height < 5 {
        return;
    }
    let mut items: Vec<(String, Hit)> = app
        .config
        .dock
        .iter()
        .filter_map(|key| {
            if let Some(&(_, label, action)) = BUILTIN.iter().find(|b| b.0 == key) {
                return Some((format!(" {label} "), Hit::Run(action)));
            }
            let i = app.config.custom.iter().position(|c| c.0 == *key)?;
            Some((format!(" ◇ {key} "), Hit::Custom(i)))
        })
        .collect();
    items.push((" ⊞ ".into(), Hit::Run(Action::Apps)));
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

fn toasts(f: &mut Frame, screen: Rect, app: &App) {
    let mut y = 2;
    for (text, _) in app.toasts.iter().rev() {
        let width = (Line::from(text.as_str()).width() as u16 + 4).min(screen.width);
        let rect = Rect::new(screen.width - width, y, width, 3);
        if rect.bottom() > screen.height {
            break;
        }
        f.render_widget(Clear, rect);
        f.render_widget(
            Paragraph::new(format!(" {text}")).block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(app.config.accent_color()))
                    .style(Style::new().bg(PANEL).fg(FG)),
            ),
            rect,
        );
        y += 3;
    }
}

fn picker(f: &mut Frame, screen: Rect, app: &App) {
    let Some(s) = &app.picker else { return };
    let found = s.matches();
    let width = 60.min(screen.width);
    let height = (found.len() as u16 + 4).clamp(5, 24).min(screen.height);
    let rect = Rect::new(
        (screen.width - width) / 2,
        (screen.height - height) / 3,
        width,
        height,
    );
    let mut lines = vec![Line::from(format!(" ⌕ {}▏", s.query)), Line::from("")];
    let rows = usize::from(height.saturating_sub(4));
    let top = scroll_offset(0, s.selected, rows, found.len());
    for (i, item) in found.iter().enumerate().skip(top).take(rows) {
        let room =
            usize::from(width.saturating_sub(4)).saturating_sub(item.hint.chars().count() + 1);
        let label: String = item.label.chars().take(room).collect();
        let pad = room + 1 - label.chars().count();
        let line = Line::from(format!(" {label}{}{} ", " ".repeat(pad), item.hint));
        lines.push(if i == s.selected {
            line.style(theme::selected(app.config.accent_color()))
        } else {
            line
        });
    }
    let help = if s.title == "Приложения" {
        " Tab: закрепить  Enter на пустом поиске-команде: добавить "
    } else {
        ""
    };
    f.render_widget(Clear, rect);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .title(format!(" {} ", s.title))
                .title_bottom(help)
                .style(Style::new().bg(PANEL).fg(FG)),
        ),
        rect,
    );
}
