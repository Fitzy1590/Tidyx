use std::path::{Path, PathBuf};

/// Total bytes of all files under `dir`. Never follows symlinks or junctions. Unreadable entries count as 0.
/// `stop` is polled every 256 entries; when it returns true the walk ends and the result is `None`.
pub fn dir_size(dir: &Path, stop: &dyn Fn() -> bool) -> Option<u64> {
    let mut total = 0u64;
    let mut seen = 0u32;
    let mut todo: Vec<PathBuf> = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen % 256 == 0 && stop() {
                return None;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                todo.push(e.path());
            } else if let Ok(m) = e.metadata() {
                total += m.len();
            }
        }
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn sums_nested_files() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("a/b")).unwrap();
        fs::write(d.path().join("x"), [0u8; 10]).unwrap();
        fs::write(d.path().join("a/y"), [0u8; 20]).unwrap();
        fs::write(d.path().join("a/b/z"), [0u8; 30]).unwrap();
        assert_eq!(dir_size(d.path(), &|| false), Some(60));
    }

    #[test]
    fn missing_dir_is_zero() {
        assert_eq!(dir_size(Path::new("/definitely/not/here"), &|| false), Some(0));
    }

    #[test]
    fn stop_aborts_with_none() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..600 {
            fs::write(d.path().join(format!("f{i}")), "x").unwrap();
        }
        assert_eq!(dir_size(d.path(), &|| true), None);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_dir_not_counted() {
        let d = tempfile::tempdir().unwrap();
        let big = tempfile::tempdir().unwrap();
        fs::write(big.path().join("huge"), [0u8; 1000]).unwrap();
        fs::write(d.path().join("f"), [0u8; 5]).unwrap();
        std::os::unix::fs::symlink(big.path(), d.path().join("link")).unwrap();
        assert_eq!(dir_size(d.path(), &|| false), Some(5));
    }
}
