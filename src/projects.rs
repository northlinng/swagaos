//! Поиск git-проектов для переключателя.

use std::fs;
use std::path::{Path, PathBuf};

/// Каталоги с `.git` не глубже двух уровней от `root`. Скрытые каталоги пропускаются.
pub fn find(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
        if dir.join(".git").exists() {
            out.push(dir.to_path_buf());
            return;
        }
        if depth == 0 || out.len() >= 200 {
            return;
        }
        let Ok(list) = fs::read_dir(dir) else { return };
        for e in list.filter_map(Result::ok) {
            let hidden = e.file_name().to_string_lossy().starts_with('.');
            if !hidden && e.file_type().is_ok_and(|t| t.is_dir()) {
                walk(&e.path(), depth - 1, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, 2, &mut out);
    out.sort();
    out
}
