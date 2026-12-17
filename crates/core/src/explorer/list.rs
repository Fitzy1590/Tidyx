use crate::error::Result;
use serde::Serialize;
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub modified: Option<i64>,
}

/// Lists one directory level. Never follows symlinks. Folders sort first, then by name (case-insensitive).
pub fn list_dir(path: &Path) -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(path)? {
        // One unreadable entry must not fail the whole folder.
        let Ok(e) = e else { continue };
        let Ok(m) = e.metadata() else { continue }; // DirEntry::metadata does not follow symlinks
        out.push(Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            size: if m.is_dir() { 0 } else { m.len() },
            is_dir: m.is_dir(),
            is_symlink: m.file_type().is_symlink(),
            modified: m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64),
        });
    }
    out.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn folders_first_then_name() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("b.txt"), "hi").unwrap();
        fs::write(d.path().join("A.txt"), "hello").unwrap();
        fs::create_dir(d.path().join("zdir")).unwrap();
        let names: Vec<_> = list_dir(d.path()).unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["zdir", "A.txt", "b.txt"]);
    }

    #[test]
    fn reports_size_and_does_not_follow_symlink() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("f"), "12345").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(d.path(), d.path().join("loop")).unwrap();
            let l = list_dir(d.path()).unwrap();
            let s = l.iter().find(|e| e.name == "loop").unwrap();
            assert!(s.is_symlink && !s.is_dir);
        }
        let l = list_dir(d.path()).unwrap();
        assert_eq!(l.iter().find(|e| e.name == "f").unwrap().size, 5);
    }

    #[test]
    fn broken_entry_does_not_fail_folder() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("ok"), "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/nonexistent/target", d.path().join("dangling")).unwrap();
        let l = list_dir(d.path()).unwrap();
        assert!(l.iter().any(|e| e.name == "ok"));
    }

    #[test]
    fn missing_dir_is_error() {
        assert!(list_dir(Path::new("/definitely/not/here")).is_err());
    }

    /// Run with `cargo test -p tidyx-core --release bench_100k -- --ignored --nocapture`. Linux timing only.
    #[test]
    #[ignore]
    fn bench_100k() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..100_000 {
            fs::write(d.path().join(format!("file_{i:06}.txt")), "x").unwrap();
        }
        let t = std::time::Instant::now();
        let l = list_dir(d.path()).unwrap();
        eprintln!("list_dir 100k entries: {:?}", t.elapsed());
        assert_eq!(l.len(), 100_000);
    }
}
