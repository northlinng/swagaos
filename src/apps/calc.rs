//! Калькулятор: выражения со скобками, функциями и историей.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::{Applet, Ctx, Request};
use crate::theme::{DIM, PANEL};

struct Parser<'a> {
    chars: Vec<char>,
    pos: usize,
    ans: f64,
    _src: &'a str,
}

impl Parser<'_> {
    fn peek(&mut self) -> Option<char> {
        while self.chars.get(self.pos).is_some_and(|c| c.is_whitespace()) {
            self.pos += 1;
        }
        self.chars.get(self.pos).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn sum(&mut self) -> Result<f64, String> {
        let mut v = self.product()?;
        loop {
            if self.eat('+') {
                v += self.product()?;
            } else if self.eat('-') {
                v -= self.product()?;
            } else {
                return Ok(v);
            }
        }
    }

    fn product(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        loop {
            if self.eat('*') || self.eat('×') {
                v *= self.unary()?;
            } else if self.eat('/') || self.eat('÷') {
                let d = self.unary()?;
                if d == 0.0 {
                    return Err("деление на ноль".into());
                }
                v /= d;
            } else if self.eat('%') {
                let d = self.unary()?;
                if d == 0.0 {
                    return Err("деление на ноль".into());
                }
                v %= d;
            } else {
                return Ok(v);
            }
        }
    }

    fn unary(&mut self) -> Result<f64, String> {
        if self.eat('-') {
            return Ok(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        self.power()
    }

    fn power(&mut self) -> Result<f64, String> {
        let base = self.atom()?;
        if self.eat('^') {
            // Степень правоассоциативна: 2^3^2 = 2^9.
            return Ok(base.powf(self.unary()?));
        }
        Ok(base)
    }

    fn atom(&mut self) -> Result<f64, String> {
        if self.eat('(') {
            let v = self.sum()?;
            return if self.eat(')') {
                Ok(v)
            } else {
                Err("нет закрывающей скобки".into())
            };
        }
        let start = self.pos;
        match self.peek() {
            Some(c) if c.is_ascii_digit() || c == '.' || c == ',' => {
                while self
                    .chars
                    .get(self.pos)
                    .is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
                {
                    self.pos += 1;
                }
                let text: String = self.chars[start..self.pos]
                    .iter()
                    .map(|&c| if c == ',' { '.' } else { c })
                    .collect();
                text.parse().map_err(|_| format!("число «{text}»"))
            }
            Some(c) if c.is_alphabetic() => {
                while self
                    .chars
                    .get(self.pos)
                    .is_some_and(|c| c.is_alphanumeric())
                {
                    self.pos += 1;
                }
                let name: String = self.chars[start..self.pos].iter().collect();
                self.named(&name.to_lowercase())
            }
            Some(c) => Err(format!("неожиданно «{c}»")),
            None => Err("выражение оборвано".into()),
        }
    }

    fn named(&mut self, name: &str) -> Result<f64, String> {
        match name {
            "pi" | "пи" => return Ok(std::f64::consts::PI),
            "e" => return Ok(std::f64::consts::E),
            "ans" => return Ok(self.ans),
            _ => {}
        }
        if !self.eat('(') {
            return Err(format!("неизвестно «{name}»"));
        }
        let x = self.sum()?;
        if !self.eat(')') {
            return Err("нет закрывающей скобки".into());
        }
        let v = match name {
            "sqrt" => x.sqrt(),
            "sin" => x.sin(),
            "cos" => x.cos(),
            "tan" => x.tan(),
            "ln" => x.ln(),
            "log" => x.log10(),
            "abs" => x.abs(),
            "round" => x.round(),
            "floor" => x.floor(),
            "ceil" => x.ceil(),
            _ => return Err(format!("нет функции «{name}»")),
        };
        Ok(v)
    }
}

/// Считает выражение. `ans` подставляется вместо слова ans.
pub fn eval(src: &str, ans: f64) -> Result<f64, String> {
    let mut p = Parser {
        chars: src.chars().collect(),
        pos: 0,
        ans,
        _src: src,
    };
    let v = p.sum()?;
    if let Some(c) = p.peek() {
        return Err(format!("неожиданно «{c}»"));
    }
    if v.is_finite() {
        Ok(v)
    } else {
        Err("результат не число".into())
    }
}

pub fn show(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{v:.0}");
    }
    let s = format!("{v:.10}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[derive(Default)]
pub struct Calc {
    input: String,
    history: Vec<(String, String)>,
    ans: f64,
}

impl Applet for Calc {
    fn title(&self) -> String {
        "Калькулятор".into()
    }

    fn session(&self) -> Option<(&'static str, String)> {
        Some(("calc", String::new()))
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, _active: bool, ctx: &mut Ctx) {
        let [list, input, hint] = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        let height = usize::from(list.height);
        let skip = self.history.len().saturating_sub(height);
        let lines: Vec<Line> = self.history[skip..]
            .iter()
            .flat_map(|(q, a)| [Line::from(format!(" {q}")), Line::from(format!("   = {a}"))])
            .collect();
        let extra = lines.len().saturating_sub(height);
        f.render_widget(Paragraph::new(lines).scroll((extra as u16, 0)), list);
        let accent = ctx.config.accent_color();
        f.render_widget(
            Paragraph::new(format!(" › {}▏", self.input)).style(Style::new().fg(accent)),
            input,
        );
        f.render_widget(
            Paragraph::new(" + - * / % ^ ( )  sqrt sin cos ln log abs pi e ans  Esc очистить")
                .style(Style::new().bg(PANEL).fg(DIM)),
            hint,
        );
    }

    fn key(&mut self, key: KeyEvent, _ctx: &mut Ctx) -> Request {
        match key.code {
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::ALT) => self.input.push(c),
            KeyCode::Backspace => drop(self.input.pop()),
            KeyCode::Esc => self.input.clear(),
            KeyCode::Enter if !self.input.trim().is_empty() => {
                let q = std::mem::take(&mut self.input);
                let a = match eval(&q, self.ans) {
                    Ok(v) => {
                        self.ans = v;
                        show(v)
                    }
                    Err(e) => format!("ошибка: {e}"),
                };
                self.history.push((q, a));
            }
            _ => {}
        }
        Request::None
    }

    fn paste(&mut self, text: &str) {
        self.input.push_str(text.lines().next().unwrap_or(""));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_and_power() {
        assert_eq!(eval("2+3*4", 0.0), Ok(14.0));
        assert_eq!(eval("(2+3)*4", 0.0), Ok(20.0));
        assert_eq!(eval("2^3^2", 0.0), Ok(512.0));
        assert_eq!(eval("-2^2", 0.0), Ok(-4.0));
        assert_eq!(eval("10 % 4", 0.0), Ok(2.0));
    }

    #[test]
    fn functions_and_answer() {
        assert_eq!(eval("sqrt(16)+abs(-1)", 0.0), Ok(5.0));
        assert_eq!(eval("ans*2", 21.0), Ok(42.0));
        assert_eq!(eval("1,5+1", 0.0), Ok(2.5));
    }

    #[test]
    fn errors_are_reported() {
        assert!(eval("1/0", 0.0).is_err());
        assert!(eval("2+", 0.0).is_err());
        assert!(eval("(1", 0.0).is_err());
        assert!(eval("foo", 0.0).is_err());
        assert!(eval("1 2", 0.0).is_err());
    }

    #[test]
    fn numbers_print_without_noise() {
        assert_eq!(show(14.0), "14");
        assert_eq!(show(0.1 + 0.2), "0.3");
    }
}
