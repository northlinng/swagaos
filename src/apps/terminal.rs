//! Терминал внутри окна: PTY плюс эмулятор vt100.

use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use anyhow::Result;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use ratatui::Frame;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use std::path::Path;

use super::{Applet, Ctx, Request};
use crate::theme::{BG, FG};

pub struct Term {
    /// Начало и конец выделения (строка, колонка).
    selection: Option<((u16, u16), (u16, u16))>,
    copied: Option<String>,
    dir: std::path::PathBuf,
    shell: bool,
    title: String,
    parser: Arc<Mutex<vt100::Parser>>,
    exited: Arc<AtomicBool>,
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    size: (u16, u16),
}

pub enum Program<'a> {
    Shell,
    Edit(&'a str, &'a Path),
    Script(&'a str, &'a str),
}

fn nz(v: u16) -> NonZeroU16 {
    NonZeroU16::new(v).unwrap_or(NonZeroU16::MIN)
}

fn pty_size(rows: u16, cols: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

impl Term {
    /// Запускает в каталоге `dir` оболочку, редактор или команду.
    pub fn spawn(dir: &Path, program: Program) -> Result<Self> {
        let (rows, cols) = (24, 80);
        let pair = native_pty_system().openpty(pty_size(rows, cols))?;
        let shell = matches!(program, Program::Shell);
        let (mut cmd, title) = match program {
            // Путь передаётся отдельным аргументом, оболочка его не разбирает.
            Program::Edit(editor, file) => {
                let mut cmd = CommandBuilder::new(editor);
                cmd.arg(file);
                let shown = file.file_name().unwrap_or_default().to_string_lossy();
                (cmd, format!("{editor}: {shown}"))
            }
            Program::Script(title, script) => {
                let mut cmd = CommandBuilder::new("/bin/sh");
                // Окно остаётся открытым, чтобы был виден результат.
                cmd.arg("-c");
                cmd.arg(format!(
                    "{script}\nprintf '\\n[Код выхода %s. Enter закроет окно]' $?; read _"
                ));
                (cmd, title.to_string())
            }
            Program::Shell => {
                let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
                (CommandBuilder::new(shell), "Терминал".to_string())
            }
        };
        cmd.env("TERM", "xterm-256color");
        // Окна рисуют полный цвет: без этой подсказки n.ui и многие TUI берут 256.
        cmd.env("COLORTERM", "truecolor");
        cmd.cwd(dir);
        let child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);

        let parser = Arc::new(Mutex::new(vt100::Parser::new(nz(rows), nz(cols), 2000)));
        let exited = Arc::new(AtomicBool::new(false));
        let mut reader = pair.master.try_clone_reader()?;
        let (p, e) = (parser.clone(), exited.clone());
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                if let Ok(mut parser) = p.lock() {
                    parser.process(&buf[..n]);
                }
            }
            e.store(true, Ordering::Relaxed);
        });

        Ok(Self {
            selection: None,
            copied: None,
            dir: dir.to_path_buf(),
            shell,
            title,
            parser,
            exited,
            writer: pair.master.take_writer()?,
            master: pair.master,
            child,
            size: (rows, cols),
        })
    }

    fn exited(&self) -> bool {
        self.exited.load(Ordering::Relaxed)
    }

    fn send(&mut self, bytes: &[u8]) {
        self.scroll_to_bottom();
        // Ошибка записи означает, что оболочка уже завершилась: окно закроется само.
        let _ = self
            .writer
            .write_all(bytes)
            .and_then(|_| self.writer.flush());
    }

    fn resize(&mut self, rows: u16, cols: u16) {
        if (rows, cols) == self.size || rows == 0 || cols == 0 {
            return;
        }
        self.size = (rows, cols);
        let _ = self.master.resize(pty_size(rows, cols));
        if let Ok(mut p) = self.parser.lock() {
            p.screen_mut().set_size(nz(rows), nz(cols));
        }
    }

    fn scroll_back(&mut self, delta: isize) {
        if let Ok(mut p) = self.parser.lock() {
            let now = p.screen().scrollback();
            p.screen_mut()
                .set_scrollback(now.saturating_add_signed(delta));
        }
    }

    /// Текущий каталог запущенной программы.
    pub fn cwd(&self) -> Option<std::path::PathBuf> {
        std::fs::read_link(format!("/proc/{}/cwd", self.child.process_id()?)).ok()
    }

    fn finish_selection(&mut self) {
        let Some((from, to)) = self.selection.map(ordered) else {
            return;
        };
        if from == to {
            self.selection = None;
            return;
        }
        if let Ok(p) = self.parser.lock() {
            let text = p.screen().contents_between(from.0, from.1, to.0, to.1 + 1);
            self.copied = Some(text);
        }
    }

    fn scroll_to_bottom(&mut self) {
        if let Ok(mut p) = self.parser.lock() {
            p.screen_mut().set_scrollback(0);
        }
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Applet for Term {
    fn title(&self) -> String {
        self.title.clone()
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, active: bool, _ctx: &mut Ctx) {
        self.resize(area.height, area.width);
        let Ok(parser) = self.parser.lock() else {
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
        if let Some((from, to)) = self.selection.map(ordered) {
            for row in from.0..=to.0.min(area.height.saturating_sub(1)) {
                let start = if row == from.0 { from.1 } else { 0 };
                let end = if row == to.0 { to.1 + 1 } else { area.width };
                for col in start..end.min(area.width) {
                    if let Some(cell) = f.buffer_mut().cell_mut((area.x + col, area.y + row)) {
                        cell.modifier.toggle(Modifier::REVERSED);
                    }
                }
            }
        }
        if active && !screen.hide_cursor() && screen.scrollback() == 0 {
            let (row, col) = screen.cursor_position();
            if row < area.height && col < area.width {
                f.set_cursor_position((area.x + col, area.y + row));
            }
        }
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        self.selection = None;
        let app_cursor = self
            .parser
            .lock()
            .is_ok_and(|p| p.screen().application_cursor());
        if let Some(bytes) = encode_key(key, app_cursor) {
            self.send(&bytes);
        }
        Request::None
    }

    fn raw_mouse(&mut self, event: MouseEvent, at: Position) -> bool {
        let Ok((mode, sgr)) = self.parser.lock().map(|p| {
            let s = p.screen();
            let sgr = s.mouse_protocol_encoding() == vt100::MouseProtocolEncoding::Sgr;
            (s.mouse_protocol_mode(), sgr)
        }) else {
            return false;
        };
        // Программа мышь не просила: левой кнопкой выделяем текст сами.
        if mode == vt100::MouseProtocolMode::None {
            let here = (at.y, at.x);
            match event.kind {
                MouseEventKind::Down(MouseButton::Left) => self.selection = Some((here, here)),
                MouseEventKind::Drag(MouseButton::Left) => {
                    if let Some(s) = &mut self.selection {
                        s.1 = here;
                    }
                }
                MouseEventKind::Up(MouseButton::Left) => self.finish_selection(),
                _ => return false,
            }
            return true;
        }
        let drag_wanted = matches!(
            mode,
            vt100::MouseProtocolMode::ButtonMotion | vt100::MouseProtocolMode::AnyMotion
        );
        if matches!(event.kind, MouseEventKind::Drag(_)) && !drag_wanted {
            return true;
        }
        if let Some(bytes) = encode_mouse(event.kind, at, sgr) {
            self.send(&bytes);
        }
        true
    }

    fn take_copied(&mut self) -> Option<String> {
        self.copied.take()
    }

    fn session(&self) -> Option<(&'static str, String)> {
        // Редакторы и установщики не перезапускаем.
        let dir = self.cwd().unwrap_or_else(|| self.dir.clone());
        self.shell
            .then(|| ("terminal", dir.to_string_lossy().into_owned()))
    }

    fn scroll(&mut self, delta: isize) {
        self.selection = None;
        self.scroll_back(delta);
    }

    fn paste(&mut self, text: &str) {
        let bracketed = self
            .parser
            .lock()
            .is_ok_and(|p| p.screen().bracketed_paste());
        if bracketed {
            self.send(format!("\x1b[200~{text}\x1b[201~").as_bytes());
        } else {
            self.send(text.as_bytes());
        }
    }

    fn finished(&self) -> bool {
        self.exited()
    }
}

type Point = (u16, u16);

fn ordered((a, b): (Point, Point)) -> (Point, Point) {
    if a <= b { (a, b) } else { (b, a) }
}

fn color(c: vt100::Color, default: Color) -> Color {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) => Color::Indexed(i),
        vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}

/// Кодирует событие мыши для программы, которая сама просила мышь.
fn encode_mouse(kind: MouseEventKind, at: Position, sgr: bool) -> Option<Vec<u8>> {
    let button = |b: MouseButton| match b {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
    };
    let (code, release) = match kind {
        MouseEventKind::Down(b) => (button(b), false),
        MouseEventKind::Up(b) => (button(b), true),
        MouseEventKind::Drag(b) => (button(b) + 32, false),
        MouseEventKind::ScrollUp => (64, false),
        MouseEventKind::ScrollDown => (65, false),
        _ => return None,
    };
    let (x, y) = (u32::from(at.x) + 1, u32::from(at.y) + 1);
    if sgr {
        let end = if release { 'm' } else { 'M' };
        return Some(format!("\x1b[<{code};{x};{y}{end}").into_bytes());
    }
    // Старый протокол не умеет координаты больше 223.
    if x > 223 || y > 223 {
        return None;
    }
    let code = if release { 3 } else { code };
    Some(vec![
        0x1b,
        b'[',
        b'M',
        32 + code,
        32 + x as u8,
        32 + y as u8,
    ])
}

/// Переводит нажатие в байты, которые ждёт программа в терминале.
fn encode_key(k: KeyEvent, app_cursor: bool) -> Option<Vec<u8>> {
    let arrow = |c: char| {
        let prefix = if app_cursor { "\x1bO" } else { "\x1b[" };
        format!("{prefix}{c}").into_bytes()
    };
    let mut out = match k.code {
        KeyCode::Char(c) if k.modifiers.contains(KeyModifiers::CONTROL) => match c {
            'a'..='z' | 'A'..='Z' => vec![c.to_ascii_lowercase() as u8 - b'a' + 1],
            ' ' => vec![0],
            _ => return None,
        },
        KeyCode::Char(c) => c.to_string().into_bytes(),
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Backspace => vec![0x7f],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Esc => vec![0x1b],
        KeyCode::Up => arrow('A'),
        KeyCode::Down => arrow('B'),
        KeyCode::Right => arrow('C'),
        KeyCode::Left => arrow('D'),
        KeyCode::Home => arrow('H'),
        KeyCode::End => arrow('F'),
        KeyCode::Insert => b"\x1b[2~".to_vec(),
        KeyCode::Delete => b"\x1b[3~".to_vec(),
        KeyCode::PageUp => b"\x1b[5~".to_vec(),
        KeyCode::PageDown => b"\x1b[6~".to_vec(),
        KeyCode::F(n @ 1..=4) => vec![0x1b, b'O', b'P' + n - 1],
        KeyCode::F(n @ 5..=12) => {
            let code = [15, 17, 18, 19, 20, 21, 23, 24][usize::from(n - 5)];
            format!("\x1b[{code}~").into_bytes()
        }
        _ => return None,
    };
    if k.modifiers.contains(KeyModifiers::ALT) {
        out.insert(0, 0x1b);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_encoded() {
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(encode_key(ctrl_c, false), Some(vec![3]));
        let up = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(encode_key(up, true), Some(b"\x1bOA".to_vec()));
    }

    #[test]
    fn mouse_is_encoded_one_based() {
        let down = MouseEventKind::Down(MouseButton::Left);
        let bytes = encode_mouse(down, Position::new(4, 2), true);
        assert_eq!(bytes, Some(b"\x1b[<0;5;3M".to_vec()));
    }
}
