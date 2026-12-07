//! Монитор системы: нагрузка и список процессов с завершением.

use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Gauge, Paragraph};

use super::{Applet, Ctx, Request, draw_list, step};
use crate::theme::{DIM, PANEL};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub rss_kb: u64,
    pub name: String,
}

/// Слушающие TCP-порты из /proc/net/tcp и tcp6.
fn parse_ports(table: &str) -> Vec<u16> {
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut f = line.split_whitespace().skip(1);
            let local = f.next()?;
            // Состояние 0A означает LISTEN.
            if f.nth(1)? != "0A" {
                return None;
            }
            u16::from_str_radix(local.rsplit(':').next()?, 16).ok()
        })
        .collect()
}

fn listening_ports() -> Vec<u16> {
    let mut ports: Vec<u16> = ["/proc/net/tcp", "/proc/net/tcp6"]
        .iter()
        .filter_map(|p| fs::read_to_string(p).ok())
        .flat_map(|t| parse_ports(&t))
        .collect();
    ports.sort_unstable();
    ports.dedup();
    ports
}

#[derive(Default)]
pub struct Monitor {
    ports: Vec<u16>,
    processes: Vec<Process>,
    selected: usize,
    offset: usize,
    confirm: Option<Process>,
    last: Option<Instant>,
}

/// Разбирает /proc/<pid>/status. У потоков ядра памяти нет, их пропускаем.
fn parse_status(pid: u32, text: &str) -> Option<Process> {
    let field = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name))
            .map(str::trim)
    };
    Some(Process {
        pid,
        name: field("Name:")?.to_string(),
        rss_kb: field("VmRSS:")?.split_whitespace().next()?.parse().ok()?,
    })
}

fn read_processes() -> Vec<Process> {
    let Ok(dir) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut list: Vec<Process> = dir
        .filter_map(|e| {
            let e = e.ok()?;
            let pid = e.file_name().to_str()?.parse().ok()?;
            parse_status(pid, &fs::read_to_string(e.path().join("status")).ok()?)
        })
        .collect();
    list.sort_by_key(|p| std::cmp::Reverse(p.rss_kb));
    list
}

impl Applet for Monitor {
    fn title(&self) -> String {
        "Монитор".into()
    }

    fn tick(&mut self) {
        if self
            .last
            .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
        {
            return;
        }
        self.last = Some(Instant::now());
        // Выделение держится за процесс, а не за номер строки.
        let pid = self.processes.get(self.selected).map(|p| p.pid);
        self.processes = read_processes();
        self.ports = listening_ports();
        self.selected = pid
            .and_then(|pid| self.processes.iter().position(|p| p.pid == pid))
            .unwrap_or_else(|| step(self.selected, 0, self.processes.len()));
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("monitor", String::new()))
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let [cpu, mem, info, ports, head, list] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(area);
        let s = ctx.stats;
        let accent = ctx.config.accent_color();
        let gauge = |label: String, ratio: f64| {
            Gauge::default()
                .gauge_style(Style::new().fg(accent).bg(PANEL))
                .ratio(ratio.clamp(0.0, 1.0))
                .label(label)
        };
        let gib = |kb: u64| kb as f64 / 1_048_576.0;
        f.render_widget(gauge(format!("CPU {:.0}%", s.cpu * 100.0), s.cpu), cpu);
        let ram = format!(
            "RAM {:.1} / {:.1} ГиБ",
            gib(s.mem_used_kb),
            gib(s.mem_total_kb)
        );
        f.render_widget(gauge(ram, s.mem_ratio()), mem);
        let up = s.uptime_s;
        let text = format!(
            " Аптайм {}д {}ч {}м   Нагрузка {}",
            up / 86400,
            up % 86400 / 3600,
            up % 3600 / 60,
            s.load
        );
        f.render_widget(Paragraph::new(text), info);
        let listed: Vec<String> = self.ports.iter().map(u16::to_string).collect();
        f.render_widget(
            Paragraph::new(format!(" Порты TCP: {}", listed.join(" "))),
            ports,
        );

        let header = match &self.confirm {
            Some(p) => format!(" Завершить {} (PID {})? y / n", p.name, p.pid),
            None => "     PID      ПАМЯТЬ  ИМЯ            k: завершить".into(),
        };
        f.render_widget(Paragraph::new(header).style(Style::new().fg(DIM)), head);
        let lines = self
            .processes
            .iter()
            .map(|p| {
                Line::from(format!(
                    "{:>8} {:>7} МиБ  {}",
                    p.pid,
                    p.rss_kb / 1024,
                    p.name
                ))
            })
            .collect();
        self.offset = draw_list(f, list, lines, self.selected, self.offset, accent);
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        if let Some(p) = self.confirm.take() {
            if key.code != KeyCode::Char('y') {
                return Request::None;
            }
            self.last = None;
            let ok = Command::new("kill")
                .arg(p.pid.to_string())
                .output()
                .is_ok_and(|o| o.status.success());
            let verb = if ok {
                "Отправлен сигнал"
            } else {
                "Не удалось завершить"
            };
            return Request::Notify(format!("{verb}: {} ({})", p.name, p.pid));
        }
        match key.code {
            KeyCode::Up => self.scroll(1),
            KeyCode::Down => self.scroll(-1),
            KeyCode::Char('k') => self.confirm = self.processes.get(self.selected).cloned(),
            _ => {}
        }
        Request::None
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        if at.y >= 5 {
            let row = self.offset + usize::from(at.y - 5);
            if row < self.processes.len() {
                self.selected = row;
            }
        }
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        self.selected = step(self.selected, -delta, self.processes.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listening_ports() {
        let t =
            "header\n 0: 00000000:0016 00000000:0000 0A x\n 1: 0100007F:1F90 0100007F:0001 01 x\n";
        assert_eq!(parse_ports(t), [22]);
    }

    #[test]
    fn status_is_parsed() {
        let p = parse_status(7, "Name:\tbash\nState:\tS\nVmRSS:\t  4120 kB\n");
        assert_eq!(p.map(|p| (p.name, p.rss_kb)), Some(("bash".into(), 4120)));
        assert_eq!(parse_status(2, "Name:\tkthreadd\n"), None);
    }
}
