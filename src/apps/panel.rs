//! Панели управления: службы systemd, контейнеры Docker и SSH-серверы.
//! Все три показывают список из системы и запускают действия в окне терминала.

use std::path::PathBuf;
use std::process::Command;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Wrap};

use super::{Applet, Ctx, Request, draw_list, step};
use crate::catalog;
use crate::theme::{DIM, PANEL};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Services,
    Docker,
    Ssh,
    Ports,
    Logs,
}

/// Действие над строкой: клавиша, подпись, нужен ли вопрос «точно?» и сборка команды.
struct Action {
    key: char,
    label: &'static str,
    ask: bool,
    build: fn(id: &str, sudo: &str) -> String,
}

const SERVICES: &[Action] = &[
    Action {
        key: 'l',
        label: "журнал",
        ask: false,
        build: |id, _| format!("journalctl -u {id} -e --no-pager | tail -n 200"),
    },
    Action {
        key: 's',
        label: "старт",
        ask: false,
        build: |id, sudo| format!("{sudo}systemctl start {id}; systemctl status {id} --no-pager"),
    },
    Action {
        key: 'x',
        label: "стоп",
        ask: true,
        build: |id, sudo| format!("{sudo}systemctl stop {id}; systemctl status {id} --no-pager"),
    },
    Action {
        key: 'r',
        label: "перезапуск",
        ask: true,
        build: |id, sudo| format!("{sudo}systemctl restart {id}; systemctl status {id} --no-pager"),
    },
    Action {
        key: 'e',
        label: "автозапуск",
        ask: true,
        build: |id, sudo| format!("{sudo}systemctl enable {id}"),
    },
];

const DOCKER: &[Action] = &[
    Action {
        key: 'l',
        label: "логи",
        ask: false,
        build: |id, _| format!("docker logs --tail 200 -f {id}"),
    },
    Action {
        key: 'h',
        label: "оболочка",
        ask: false,
        build: |id, _| format!("docker exec -it {id} sh"),
    },
    Action {
        key: 's',
        label: "старт",
        ask: false,
        build: |id, _| format!("docker start {id}"),
    },
    Action {
        key: 'x',
        label: "стоп",
        ask: true,
        build: |id, _| format!("docker stop {id}"),
    },
    Action {
        key: 'r',
        label: "перезапуск",
        ask: true,
        build: |id, _| format!("docker restart {id}"),
    },
    Action {
        key: 'd',
        label: "удалить",
        ask: true,
        build: |id, _| format!("docker rm -f {id}"),
    },
];

const PORTS: &[Action] = &[Action {
    key: 'x',
    label: "завершить процесс",
    ask: true,
    build: |id, sudo| format!("{sudo}kill {id}"),
}];

const LOGS: &[Action] = &[Action {
    key: 'f',
    label: "следить",
    ask: false,
    build: |id, _| match id {
        "@journal" => "journalctl -f".into(),
        "@errors" => "journalctl -p err -b -f".into(),
        "@boot" => "journalctl -b --no-pager | tail -n 300".into(),
        file => format!("tail -n 200 -f /var/log/{file}"),
    },
}];

const SSH: &[Action] = &[Action {
    key: 'c',
    label: "подключиться",
    ask: false,
    build: |id, _| format!("ssh {id}"),
}];

impl Kind {
    fn actions(self) -> &'static [Action] {
        match self {
            Kind::Services => SERVICES,
            Kind::Docker => DOCKER,
            Kind::Ssh => SSH,
            Kind::Ports => PORTS,
            Kind::Logs => LOGS,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Services => "Службы",
            Kind::Docker => "Docker",
            Kind::Ssh => "SSH",
            Kind::Ports => "Порты",
            Kind::Logs => "Журналы",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Kind::Services => "services",
            Kind::Docker => "docker",
            Kind::Ssh => "ssh",
            Kind::Ports => "ports",
            Kind::Logs => "logs",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [
            Kind::Services,
            Kind::Docker,
            Kind::Ssh,
            Kind::Ports,
            Kind::Logs,
        ]
        .into_iter()
        .find(|k| k.key() == key)
    }
}

/// Идентификатор уходит в команду оболочки, поэтому пускаем только безопасные символы.
fn safe(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@' | ':' | '\\'))
}

struct Row {
    id: String,
    text: String,
}

fn output(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|_| format!("Нет программы {cmd}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().next().unwrap_or("ошибка").to_string())
    }
}

fn parse_services(text: &str) -> Vec<Row> {
    let mut rows: Vec<(u8, Row)> = text
        .lines()
        .filter_map(|line| {
            let mut f = line.split_whitespace();
            let unit = f.next()?;
            let (_load, active, sub) = (f.next()?, f.next()?, f.next()?);
            let desc: Vec<&str> = f.collect();
            let mark = match active {
                "active" => "●",
                "failed" => "✗",
                _ => "○",
            };
            let order = u8::from(active != "failed") + u8::from(active == "inactive");
            Some((
                order,
                Row {
                    id: unit.to_string(),
                    text: format!(" {mark} {unit:<34} {sub:<9} {}", desc.join(" ")),
                },
            ))
        })
        .collect();
    // Упавшие службы наверх, дальше работающие, потом остановленные.
    rows.sort_by_key(|r| r.0);
    rows.into_iter().map(|r| r.1).collect()
}

fn parse_docker(text: &str) -> Vec<Row> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let (name, status, image) = (f.next()?, f.next()?, f.next()?);
            let mark = if status.starts_with("Up") {
                "●"
            } else {
                "○"
            };
            Some(Row {
                id: name.to_string(),
                text: format!(" {mark} {name:<24} {image:<28} {status}"),
            })
        })
        .collect()
}

/// `ss -tulpnH`: протокол, адрес, процесс. Без прав root процессы чужих сокетов не видны.
fn parse_ports(text: &str) -> Vec<Row> {
    let mut rows: Vec<(u32, Row)> = text
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let (proto, local) = (*f.first()?, *f.get(4)?);
            let proc = f
                .iter()
                .find(|w| w.starts_with("users:"))
                .copied()
                .unwrap_or("");
            let name = proc.split('"').nth(1).unwrap_or("-");
            let pid = proc
                .split("pid=")
                .nth(1)
                .map(|p| {
                    p.chars()
                        .take_while(char::is_ascii_digit)
                        .collect::<String>()
                })
                .unwrap_or_default();
            let port: u32 = local.rsplit(':').next()?.parse().unwrap_or(0);
            Some((
                port,
                Row {
                    id: pid.clone(),
                    text: format!(" ◉ {local:<26} {proto:<5} {name:<18} {pid}"),
                },
            ))
        })
        .collect();
    rows.sort_by_key(|r| r.0);
    rows.into_iter().map(|r| r.1).collect()
}

fn logs() -> Vec<Row> {
    let mut rows = vec![
        Row {
            id: "@journal".into(),
            text: " ≡ журнал системы (живой)".into(),
        },
        Row {
            id: "@errors".into(),
            text: " ✗ только ошибки с загрузки".into(),
        },
        Row {
            id: "@boot".into(),
            text: " ▸ всё с последней загрузки".into(),
        },
    ];
    let mut files: Vec<String> = std::fs::read_dir("/var/log")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file() && std::fs::File::open(e.path()).is_ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| safe(n) && !n.ends_with(".gz") && !n.ends_with(".xz"))
        // Двоичные журналы входов не читаются глазами.
        .filter(|n| !matches!(n.as_str(), "btmp" | "wtmp" | "lastlog" | "faillog"))
        .collect();
    files.sort();
    rows.extend(files.into_iter().map(|n| Row {
        text: format!(" ▤ /var/log/{n}"),
        id: n,
    }));
    rows
}

fn parse_ssh(text: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        if !words.next().is_some_and(|w| w.eq_ignore_ascii_case("host")) {
            continue;
        }
        for host in words.filter(|h| !h.contains(['*', '?', '!'])) {
            rows.push(Row {
                id: host.to_string(),
                text: format!(" ⇄ {host}"),
            });
        }
    }
    rows
}

pub struct Panel {
    kind: Kind,
    rows: Vec<Row>,
    error: Option<String>,
    selected: usize,
    offset: usize,
    ticks: u32,
    confirm: Option<(String, String)>,
    ssh_config: PathBuf,
}

impl Panel {
    pub fn new(kind: Kind) -> Self {
        let mut panel = Self {
            kind,
            rows: Vec::new(),
            error: None,
            selected: 0,
            offset: 0,
            ticks: 0,
            confirm: None,
            ssh_config: crate::config::home_dir().join(".ssh/config"),
        };
        panel.reload();
        panel
    }

    fn reload(&mut self) {
        let loaded = match self.kind {
            Kind::Services => output(
                "systemctl",
                &[
                    "list-units",
                    "--type=service",
                    "--all",
                    "--no-legend",
                    "--no-pager",
                    "--plain",
                ],
            )
            .map(|t| parse_services(&t)),
            Kind::Docker => output(
                "docker",
                &[
                    "ps",
                    "-a",
                    "--format",
                    "{{.Names}}\t{{.Status}}\t{{.Image}}",
                ],
            )
            .map(|t| parse_docker(&t)),
            Kind::Ports => output("ss", &["-tulpnH"]).map(|t| parse_ports(&t)),
            Kind::Logs => Ok(logs()),
            Kind::Ssh => std::fs::read_to_string(&self.ssh_config)
                .map(|t| parse_ssh(&t))
                .map_err(|_| "Нет ~/.ssh/config. Добавьте туда строки Host".to_string()),
        };
        match loaded {
            Ok(rows) => {
                self.rows = rows;
                self.error = None;
                self.selected = step(self.selected, 0, self.rows.len());
            }
            Err(e) => {
                self.rows.clear();
                self.error = Some(e);
            }
        }
    }

    fn act(&mut self, index: usize) -> Request {
        let Some(row) = self.rows.get(self.selected) else {
            return Request::None;
        };
        let action = &self.kind.actions()[index];
        if row.id.is_empty() {
            return Request::Notify("Для этой строки нет процесса (нужен root)".into());
        }
        if !safe(&row.id) {
            return Request::Notify("Имя содержит странные символы, действие отключено".into());
        }
        let sudo = if matches!(self.kind, Kind::Services | Kind::Ports) && !catalog::is_root() {
            "sudo "
        } else {
            ""
        };
        let script = (action.build)(&row.id, sudo);
        let title = format!("{} {}", action.label, row.id);
        if action.ask {
            self.confirm = Some((title, script));
            return Request::None;
        }
        Request::Run {
            title,
            script,
            dir: None,
        }
    }
}

impl Applet for Panel {
    fn title(&self) -> String {
        self.kind.name().into()
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some((self.kind.key(), String::new()))
    }

    fn tick(&mut self) {
        self.ticks += 1;
        if self.confirm.is_none() && self.ticks.is_multiple_of(150) {
            self.reload();
        }
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let hint = match &self.confirm {
            Some((what, cmd)) => format!(" {what}? y / n\n {cmd}"),
            None => {
                let keys: Vec<String> = self
                    .kind
                    .actions()
                    .iter()
                    .map(|a| format!("{} {}", a.key.to_uppercase(), a.label))
                    .collect();
                format!(
                    " Enter {}  {}  F5 обновить",
                    self.kind.actions()[0].label,
                    keys[1..].join("  ")
                )
            }
        };
        let rows = if self.confirm.is_some() { 2 } else { 1 };
        let [list, status] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(rows)]).areas(area);
        let lines: Vec<Line> = match &self.error {
            Some(e) => vec![Line::from(format!(" {e}"))],
            None if self.rows.is_empty() => vec![Line::from(" Пусто")],
            None => self
                .rows
                .iter()
                .map(|r| Line::from(r.text.as_str()))
                .collect(),
        };
        let accent = ctx.config.accent_color();
        self.offset = draw_list(f, list, lines, self.selected, self.offset, accent);
        f.render_widget(
            Paragraph::new(hint)
                .wrap(Wrap { trim: false })
                .style(Style::new().bg(PANEL).fg(DIM)),
            status,
        );
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        if let Some((what, script)) = self.confirm.take() {
            if key.code == KeyCode::Char('y') {
                return Request::Run {
                    title: what,
                    script,
                    dir: None,
                };
            }
            return Request::None;
        }
        let len = self.rows.len();
        match key.code {
            KeyCode::Up => self.selected = step(self.selected, -1, len),
            KeyCode::Down => self.selected = step(self.selected, 1, len),
            KeyCode::F(5) => self.reload(),
            KeyCode::Enter => return self.act(0),
            KeyCode::Char(c) => {
                if let Some(i) = self.kind.actions().iter().position(|a| a.key == c) {
                    return self.act(i);
                }
            }
            _ => {}
        }
        Request::None
    }

    fn click(&mut self, at: Position, _ctx: &mut Ctx) -> Request {
        let row = self.offset + usize::from(at.y);
        if row < self.rows.len() {
            self.selected = row;
        }
        Request::None
    }

    fn scroll(&mut self, delta: isize) {
        self.selected = step(self.selected, -delta, self.rows.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_services_come_first() {
        let text = "a.service loaded active running Alpha\n\
                    b.service loaded failed failed Beta\n\
                    c.service loaded inactive dead Gamma\n";
        let rows = parse_services(text);
        assert_eq!(rows[0].id, "b.service");
        assert_eq!(rows[2].id, "c.service");
    }

    #[test]
    fn docker_rows_show_state() {
        let rows = parse_docker("web\tUp 2 hours\tnginx\ndb\tExited (0) 1 day ago\tpostgres\n");
        assert!(rows[0].text.contains('●'));
        assert!(rows[1].text.contains('○'));
    }

    #[test]
    fn ssh_skips_wildcards() {
        let rows = parse_ssh("Host *\n  User x\nHost vps home\n  HostName 1.2.3.4\nhost !bad\n");
        let ids: Vec<_> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["vps", "home"]);
    }

    #[test]
    fn ports_show_process_and_sort_by_port() {
        let text = "tcp LISTEN 0 511 0.0.0.0:80 0.0.0.0:* users:((\"nginx\",pid=812,fd=6))\n\
                    tcp LISTEN 0 128 0.0.0.0:22 0.0.0.0:*\n";
        let rows = parse_ports(text);
        assert_eq!(rows[0].id, "");
        assert_eq!(rows[1].id, "812");
        assert!(rows[1].text.contains("nginx"));
    }

    #[test]
    fn dangerous_ids_are_rejected() {
        assert!(safe("nginx.service"));
        assert!(safe("user@host"));
        assert!(!safe("a; rm -rf /"));
        assert!(!safe("$(x)"));
        assert!(!safe("-oProxyCommand=x"));
        assert!(!safe(""));
    }
}
