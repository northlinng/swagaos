//! Операции с файлами. Ничего не перезаписывают и не ходят по символическим ссылкам.

use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

/// Свободное имя в каталоге: `имя`, `имя (2)`, `имя (3)` и так далее.
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if first.symlink_metadata().is_err() {
        return first;
    }
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| p.symlink_metadata().is_err())
        .unwrap_or(first)
}

pub fn copy(from: &Path, into: &Path) -> io::Result<PathBuf> {
    let name = from
        .file_name()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "нет имени файла"))?;
    let meta = from.symlink_metadata()?;
    if meta.is_dir() && into.canonicalize()?.starts_with(from.canonicalize()?) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "нельзя скопировать папку внутрь самой себя",
        ));
    }
    let to = free_name(into, &name.to_string_lossy());
    copy_tree(from, &to)?;
    Ok(to)
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let meta = from.symlink_metadata()?;
    if meta.is_symlink() {
        symlink(fs::read_link(from)?, to)
    } else if meta.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        fs::set_permissions(to, meta.permissions())
    } else if meta.is_file() {
        fs::copy(from, to).map(drop)
    } else {
        // Каналы и устройства при чтении могут зависнуть навсегда.
        Err(io::Error::new(
            ErrorKind::Unsupported,
            "специальные файлы не копируются",
        ))
    }
}

pub fn relocate(from: &Path, into: &Path) -> io::Result<PathBuf> {
    if from.parent() == Some(into) {
        return Ok(from.to_path_buf());
    }
    let name = from
        .file_name()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "нет имени файла"))?;
    let to = free_name(into, &name.to_string_lossy());
    match fs::rename(from, &to) {
        Ok(()) => Ok(to),
        // Другой раздел диска: копируем и только после успеха удаляем оригинал.
        Err(e) if e.kind() == ErrorKind::CrossesDevices => {
            let copied = copy(from, into)?;
            remove(from)?;
            Ok(copied)
        }
        Err(e) => Err(e),
    }
}

pub fn remove(path: &Path) -> io::Result<()> {
    if path.symlink_metadata()?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Имя для новой папки или переименования: без разделителей и без `.`/`..`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\0'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("swagaos-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copy_never_overwrites() {
        let d = sandbox("copy");
        fs::write(d.join("a.txt"), "1").unwrap();
        let copy = copy(&d.join("a.txt"), &d).unwrap();
        assert_eq!(copy, d.join("a (2).txt"));
        assert_eq!(fs::read_to_string(copy).unwrap(), "1");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn copy_into_itself_is_refused() {
        let d = sandbox("self");
        fs::create_dir_all(d.join("x/y")).unwrap();
        assert!(copy(&d.join("x"), &d.join("x/y")).is_err());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn removing_a_link_keeps_the_target() {
        let d = sandbox("link");
        fs::create_dir(d.join("real")).unwrap();
        fs::write(d.join("real/keep"), "").unwrap();
        symlink(d.join("real"), d.join("link")).unwrap();
        remove(&d.join("link")).unwrap();
        assert!(d.join("real/keep").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn names_are_validated() {
        assert!(valid_name("отчёт.txt"));
        assert!(!valid_name("../x"));
        assert!(!valid_name(".."));
    }
}
