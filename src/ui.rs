//! Отрисовка: обои, окна, верхняя панель, док, Spotlight.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, BorderType, Clear, Gauge, Paragraph};

use crate::app::{Action, App, Content, Hit};
use crate::sys::Stats;
use crate::term::Term;
use crate::wm::WORKSPACES;

const BG: Color = Color::Rgb(18, 18, 22);
const PANEL: Color = Color::Rgb(34, 34, 40);
const FG: Color = Color::Rgb(232, 232, 237);
const DIM: Color = Color::Rgb(120, 120, 132);
const ACCENT: Color = Color::Rgb(10, 132, 255);

pub fn draw(f: &mut Frame, app: &mut App) {
    let screen = f.area();
    app.hits.clear();
    let focused = app.wm.focused_id();

    // Полный экран: только содержимое активного окна, без панелей.
    if let Some(w) = app
        .wm
        .windows
        .iter_mut()
        .find(|w| Some(w.id) == focused && w.fullscreen)
    {
        f.render_widget(Clear, screen);
        content(f, screen, &mut w.content, &app.stats, true);
    } else {
        wallpaper(f.buffer_mut(), screen, app.wallpaper);
        let ws = app.wm.workspace;
        for w in &mut app.wm.windows {
            if w.workspace != ws || w.minimized {
                continue;
            }
            let active = Some(w.id) == focused;
            let color = if active { ACCENT } else { DIM };
            let block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(color))
                .style(Style::new().bg(BG).fg(FG))
                .title(Line::from(w.content.title()).centered());
            let inner = block.inner(w.rect);
            f.render_widget(Clear, w.rect);
            f.render_widget(block, w.rect);
            for (dx, c) in [
                (2, Color::Rgb(255, 95, 87)),
                (4, Color::Rgb(254, 188, 46)),
                (6, Color::Rgb(40, 200, 64)),
            ] {
                if let Some(cell) = f.buffer_mut().cell_mut((w.rect.x + dx, w.rect.y)) {
                    cell.set_symbol("●").set_fg(c);
                }
            }
            content(f, inner, &mut w.content, &app.stats, active);
        }
        top_bar(f, screen, app);
        dock(f, screen, app);
    }

    if app.spotlight.is_some() {
        spotlight(f, screen, app);
    }
}

type Rgb = (u8, u8, u8);

fn wallpaper(buf: &mut Buffer, area: Rect, which: usize) {
    const THEMES: [(Rgb, Rgb); 4] = [
        ((24, 20, 52), (120, 52, 110)),
        ((8, 32, 50), (20, 110, 110)),
        ((12, 12, 14), (60, 60, 68)),
        ((50, 18, 20), (180, 96, 40)),
    ];
    let (a, b) = THEMES[which % THEMES.len()];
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
    f.render_widget(Paragraph::new(label).style(style), rect);
    app.hits.push((rect, hit));
    *x += width + 1;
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
            style.bg(ACCENT)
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

    if let Some(e) = &app.error {
        let rect = Rect::new(x + 1, 0, screen.width.saturating_sub(x + 1), 1);
        f.render_widget(Paragraph::new(e.as_str()).style(style.fg(Color::Red)), rect);
        return;
    }
    let right = format!(
        "CPU {:>3.0}%  RAM {:>3.0}%  {} ",
        app.stats.cpu * 100.0,
        app.stats.mem_ratio() * 100.0,
        chrono::Local::now().format("%H:%M")
    );
    let width = (right.len() as u16).min(screen.width.saturating_sub(x));
    let rect = Rect::new(screen.width - width, 0, width, 1);
    f.render_widget(Paragraph::new(right).style(style), rect);
}

fn dock(f: &mut Frame, screen: Rect, app: &mut App) {
    if screen.height < 5 {
        return;
    }
    let mut items: Vec<(String, Hit)> = vec![
        (" >_ Терминал ".into(), Hit::Run(Action::NewTerminal)),
        (" ▤ Монитор ".into(), Hit::Run(Action::OpenMonitor)),
        (" ⌕ Spotlight ".into(), Hit::Run(Action::Spotlight)),
    ];
    for w in app.wm.windows.iter().filter(|w| w.minimized) {
        items.push((format!(" ▁ {} ", w.content.title()), Hit::Window(w.id)));
    }
    let inner: u16 = items
        .iter()
        .map(|i| Line::from(i.0.as_str()).width() as u16 + 1)
        .sum();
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

fn content(f: &mut Frame, area: Rect, content: &mut Content, stats: &Stats, active: bool) {
    match content {
        Content::Terminal(t) => terminal(f, area, t, active),
        Content::Monitor => monitor(f, area, stats),
    }
}

fn terminal(f: &mut Frame, area: Rect, term: &mut Term, active: bool) {
    term.resize(area.height, area.width);
    let Ok(parser) = term.parser.lock() else {
        return;
    };
    let screen = parser.screen();
    for row in 0..area.height {
        for col in 0..area.width {
            let Some(src) = screen.cell(row, col) else {
                continue;
            };
            let Some(dst) = f.buffer_mut().cell_mut((area.x + col, area.y + row)) else {
                continue;
            };
            let mut m = Modifier::empty();
            m.set(Modifier::BOLD, src.bold());
            m.set(Modifier::ITALIC, src.italic());
            m.set(Modifier::UNDERLINED, src.underline());
            m.set(Modifier::REVERSED, src.inverse());
            let symbol = match src.contents() {
                "" if src.is_wide_continuation() => "",
                "" => " ",
                s => s,
            };
            dst.set_symbol(symbol);
            dst.set_style(
                Style::new()
                    .fg(color(src.fgcolor(), FG))
                    .bg(color(src.bgcolor(), BG)),
            );
            dst.modifier = m;
        }
    }
    if active && !screen.hide_cursor() && screen.scrollback() == 0 {
        let (row, col) = screen.cursor_position();
        if row < area.height && col < area.width {
            f.set_cursor_position((area.x + col, area.y + row));
        }
    }
}

fn color(c: vt100::Color, default: Color) -> Color {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) => Color::Indexed(i),
        vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}

fn monitor(f: &mut Frame, area: Rect, s: &Stats) {
    let [cpu, mem, info] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .areas(area);
    let gauge = |label: String, ratio: f64| {
        Gauge::default()
            .gauge_style(Style::new().fg(ACCENT).bg(PANEL))
            .ratio(ratio.clamp(0.0, 1.0))
            .label(label)
    };
    f.render_widget(
        gauge(format!("CPU {:.0}%", s.cpu * 100.0), s.cpu),
        Rect {
            height: cpu.height.min(1),
            ..cpu
        },
    );
    let gib = |kb: u64| kb as f64 / 1_048_576.0;
    f.render_widget(
        gauge(
            format!(
                "RAM {:.1} / {:.1} ГиБ",
                gib(s.mem_used_kb),
                gib(s.mem_total_kb)
            ),
            s.mem_ratio(),
        ),
        Rect {
            height: mem.height.min(1),
            ..mem
        },
    );
    let up = s.uptime_s;
    let text = format!(
        " Аптайм: {} д {} ч {} мин\n Нагрузка: {}",
        up / 86400,
        up % 86400 / 3600,
        up % 3600 / 60,
        s.load
    );
    f.render_widget(Paragraph::new(text), info);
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
    for (i, (_, name, keys)) in found.iter().enumerate() {
        let pad =
            usize::from(width.saturating_sub(4)).saturating_sub(name.chars().count() + keys.len());
        let line = Line::from(format!(" {name}{}{keys} ", " ".repeat(pad)));
        lines.push(if i == s.selected {
            line.style(Style::new().bg(ACCENT))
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
