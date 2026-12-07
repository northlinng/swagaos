//! История буфера обмена и передача текста в буфер внешнего терминала.

const LIMIT: usize = 30;

#[derive(Default)]
pub struct History(pub Vec<String>);

impl History {
    pub fn push(&mut self, text: String) {
        // Огромные вставки в истории не держим.
        if text.trim().is_empty() || text.len() > 100_000 {
            return;
        }
        self.0.retain(|t| *t != text);
        self.0.insert(0, text);
        self.0.truncate(LIMIT);
    }
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Последовательность OSC 52: работает и через SSH, если терминал это разрешает.
pub fn osc52(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", base64(text.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_padding() {
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
    }

    #[test]
    fn history_deduplicates() {
        let mut h = History::default();
        h.push("a".into());
        h.push("b".into());
        h.push("a".into());
        assert_eq!(h.0, ["a", "b"]);
    }
}
