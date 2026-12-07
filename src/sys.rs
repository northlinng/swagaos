//! Показатели системы из /proc (только Linux).

use std::fs;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Stats {
    pub cpu: f64,
    pub mem_used_kb: u64,
    pub mem_total_kb: u64,
    pub uptime_s: u64,
    pub load: String,
    /// Интерфейс маршрута по умолчанию.
    pub net: Option<String>,
    /// Заряд в процентах и признак зарядки.
    pub battery: Option<(u8, bool)>,
    prev: (u64, u64),
    last: Option<Instant>,
}

impl Stats {
    pub fn mem_ratio(&self) -> f64 {
        if self.mem_total_kb == 0 {
            0.0
        } else {
            self.mem_used_kb as f64 / self.mem_total_kb as f64
        }
    }

    pub fn refresh(&mut self) {
        if self
            .last
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        self.last = Some(Instant::now());

        if let Some((total, idle)) = fs::read_to_string("/proc/stat")
            .ok()
            .and_then(|s| parse_cpu(&s))
        {
            let dt = total.saturating_sub(self.prev.0);
            let di = idle.saturating_sub(self.prev.1);
            if dt > 0 {
                self.cpu = 1.0 - (di as f64 / dt as f64).min(1.0);
            }
            self.prev = (total, idle);
        }
        if let Ok(s) = fs::read_to_string("/proc/meminfo") {
            self.mem_total_kb = field(&s, "MemTotal:");
            self.mem_used_kb = self.mem_total_kb.saturating_sub(field(&s, "MemAvailable:"));
        }
        if let Ok(s) = fs::read_to_string("/proc/uptime") {
            self.uptime_s = s
                .split('.')
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
        if let Ok(s) = fs::read_to_string("/proc/loadavg") {
            self.load = s.split_whitespace().take(3).collect::<Vec<_>>().join(" ");
        }
        self.net = fs::read_to_string("/proc/net/route")
            .ok()
            .and_then(|s| default_iface(&s));
        self.battery = battery();
    }
}

fn default_iface(route: &str) -> Option<String> {
    route.lines().skip(1).find_map(|l| {
        let mut f = l.split_whitespace();
        let iface = f.next()?;
        (f.next()? == "00000000").then(|| iface.to_string())
    })
}

fn battery() -> Option<(u8, bool)> {
    fs::read_dir("/sys/class/power_supply")
        .ok()?
        .filter_map(Result::ok)
        .find_map(|e| {
            if !e.file_name().to_string_lossy().starts_with("BAT") {
                return None;
            }
            let read = |name: &str| fs::read_to_string(e.path().join(name)).ok();
            let level = read("capacity")?.trim().parse().ok()?;
            Some((
                level,
                read("status").is_some_and(|s| s.trim() == "Charging"),
            ))
        })
}

fn parse_cpu(stat: &str) -> Option<(u64, u64)> {
    let v: Vec<u64> = stat
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|x| x.parse().ok())
        .collect();
    (v.len() >= 5).then(|| (v.iter().sum(), v[3] + v[4]))
}

fn field(meminfo: &str, name: &str) -> u64 {
    meminfo
        .lines()
        .find_map(|l| l.strip_prefix(name))
        .and_then(|r| r.split_whitespace().next())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}
