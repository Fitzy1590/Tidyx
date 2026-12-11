use super::Item;
use std::path::{Path, PathBuf};

/// Joins an archive entry path onto `dest`. Rejects `..`, absolute paths, drive letters and UNC prefixes (zip-slip).
pub fn safe_join(dest: &Path, entry: &str) -> Option<PathBuf> {
    if entry.starts_with(['/', '\\']) {
        return None;
    }
    let mut out = dest.to_path_buf();
    for part in entry.split(['/', '\\']) {
        match part {
            "" | "." => continue,
            ".." => return None,
            p if p.contains(':') || p.contains('\0') => return None, // drive letters, NTFS streams
            p => out.push(p),
        }
    }
    Some(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractMode {
    /// Extract Here
    Here,
    /// Extract to `<ArchiveName>\`
    ToFolder,
    /// Single top-level folder: extract as-is. Otherwise wrap in `<ArchiveName>\`.
    Smart,
}

fn stem(archive: &Path) -> String {
    let n = archive.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    for suf in [".tar.gz", ".tgz", ".tar.bz2", ".tar.xz"] {
        if let Some(s) = n.strip_suffix(suf) {
            return s.to_owned();
        }
    }
    archive.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(n)
}

fn single_root(items: &[Item]) -> bool {
    let mut root: Option<&str> = None;
    for it in items {
        let p = it.path.trim_start_matches(['/', '\\']);
        let Some(first) = p.split(['/', '\\']).find(|s| !s.is_empty() && *s != ".") else { continue };
        let nested = p.trim_end_matches(['/', '\\']).contains(['/', '\\']) || it.is_dir;
        if !nested {
            return false; // a loose file at the top level
        }
        match root {
            None => root = Some(first),
            Some(r) if r == first => {}
            Some(_) => return false,
        }
    }
    root.is_some()
}

/// Where files land for a given mode. `base` is the folder the user picked.
pub fn dest_dir(mode: ExtractMode, archive: &Path, base: &Path, items: &[Item]) -> PathBuf {
    match mode {
        ExtractMode::Here => base.to_path_buf(),
        ExtractMode::ToFolder => base.join(stem(archive)),
        ExtractMode::Smart if single_root(items) => base.to_path_buf(),
        ExtractMode::Smart => base.join(stem(archive)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_and_absolute() {
        let d = Path::new("/out");
        for bad in ["../x", "a/../../x", "/etc/passwd", "\\\\server\\share\\x", "C:\\x", "C:/x", "a/b:stream", "a\\..\\..\\x"] {
            assert!(safe_join(d, bad).is_none(), "{bad}");
        }
        assert_eq!(safe_join(d, "a/./b//c.txt").unwrap(), Path::new("/out/a/b/c.txt"));
        assert_eq!(safe_join(d, "a\\b.txt").unwrap(), Path::new("/out/a/b.txt"));
    }

    fn it(p: &str, dir: bool) -> Item {
        Item { path: p.into(), size: 1, is_dir: dir }
    }

    #[test]
    fn smart_mode() {
        let a = Path::new("/dl/photos.tar.gz");
        let base = Path::new("/out");
        let one = [it("proj/", true), it("proj/a.txt", false), it("proj/src/b.rs", false)];
        assert_eq!(dest_dir(ExtractMode::Smart, a, base, &one), base);
        let loose = [it("a.txt", false), it("proj/b.txt", false)];
        assert_eq!(dest_dir(ExtractMode::Smart, a, base, &loose), Path::new("/out/photos"));
        let two = [it("x/a", false), it("y/b", false)];
        assert_eq!(dest_dir(ExtractMode::Smart, a, base, &two), Path::new("/out/photos"));
        assert_eq!(dest_dir(ExtractMode::ToFolder, Path::new("/dl/a.zip"), base, &one), Path::new("/out/a"));
        assert_eq!(dest_dir(ExtractMode::Here, a, base, &one), base);
    }
}
