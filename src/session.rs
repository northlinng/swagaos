//! Сохранение раскладки окон между запусками. Процессы не восстанавливаются.

use ratatui::layout::Rect;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: String,
    pub workspace: usize,
    pub rect: Rect,
    pub minimized: bool,
    pub fullscreen: bool,
    pub arg: String,
}

/// Параметр идёт последним: в пути может быть табуляция.
pub fn serialize(entries: &[Entry]) -> String {
    entries
        .iter()
        .filter(|e| !e.arg.contains('\n'))
        .map(|e| {
            let r = e.rect;
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                e.kind,
                e.workspace,
                r.x,
                r.y,
                r.width,
                r.height,
                u8::from(e.minimized),
                u8::from(e.fullscreen),
                e.arg
            )
        })
        .collect()
}

pub fn parse(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.splitn(9, '\t').collect();
            if f.len() != 9 {
                return None;
            }
            let n = |i: usize| f[i].parse::<u16>().ok();
            Some(Entry {
                kind: f[0].to_string(),
                workspace: f[1].parse().ok()?,
                rect: Rect::new(n(2)?, n(3)?, n(4)?.min(2000), n(5)?.min(2000)),
                minimized: f[6] == "1",
                fullscreen: f[7] == "1",
                arg: f[8].to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let e = vec![Entry {
            kind: "files".into(),
            workspace: 2,
            rect: Rect::new(1, 2, 30, 10),
            minimized: true,
            fullscreen: false,
            arg: "/tmp/с пробелом".into(),
        }];
        assert_eq!(parse(&serialize(&e)), e);
        assert!(parse("мусор\n").is_empty());
    }
}
