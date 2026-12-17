use crate::error::{AppError, Result};
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    Skip,
    Overwrite,
    Rename,
}

/// Picks a destination path inside `dir` for `name`, honouring the conflict policy.
/// Returns None when the item must be skipped.
fn resolve(dir: &Path, name: &std::ffi::OsStr, policy: Conflict) -> Option<PathBuf> {
    let p = dir.join(name);
    if !p.exists() && p.symlink_metadata().is_err() {
        return Some(p);
    }
    match policy {
        Conflict::Skip => None,
        Conflict::Overwrite => Some(p),
        Conflict::Rename => {
            let stem = Path::new(name).file_stem().unwrap_or(name).to_string_lossy().into_owned();
            let ext = Path::new(name).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            (2..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|c| c.symlink_metadata().is_err())
        }
    }
}

/// Names from `srcs` that already exist in `dst_dir`. Items already inside `dst_dir` are left out:
/// copying one onto itself is a duplicate, which always gets a new name.
pub fn conflicts(srcs: &[PathBuf], dst_dir: &Path) -> Vec<String> {
    srcs.iter()
        .filter(|s| s.parent() != Some(dst_dir))
        .filter_map(|s| s.file_name())
        .filter(|n| dst_dir.join(n).symlink_metadata().is_ok())
        .map(|n| n.to_string_lossy().into_owned())
        .collect()
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    let m = fs::symlink_metadata(src)?;
    if m.file_type().is_symlink() {
        // Never follow links while copying; skip them.
        return Ok(());
    }
    if m.is_dir() {
        fs::create_dir_all(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy_tree(&e.path(), &dst.join(e.file_name()))?;
        }
    } else {
        fs::copy(src, dst)?;
    }
    Ok(())
}

/// Copies `src` into directory `dst_dir`. Returns the created path, or None if skipped.
pub fn copy(src: &Path, dst_dir: &Path, policy: Conflict) -> Result<Option<PathBuf>> {
    let name = src.file_name().ok_or_else(|| AppError::new("bad_path", "no file name").at(src))?;
    if dst_dir.starts_with(src) {
        return Err(AppError::new("into_self", "cannot copy a folder into itself").at(src));
    }
    let Some(dst) = resolve(dst_dir, name, policy) else { return Ok(None) };
    if dst.is_dir() && policy == Conflict::Overwrite {
        fs::remove_dir_all(&dst)?;
    }
    copy_tree(src, &dst)?;
    Ok(Some(dst))
}

/// Moves `src` into `dst_dir`. Falls back to copy + delete across volumes.
pub fn move_to(src: &Path, dst_dir: &Path, policy: Conflict) -> Result<Option<PathBuf>> {
    let name = src.file_name().ok_or_else(|| AppError::new("bad_path", "no file name").at(src))?;
    if dst_dir.starts_with(src) {
        return Err(AppError::new("into_self", "cannot move a folder into itself").at(src));
    }
    let Some(dst) = resolve(dst_dir, name, policy) else { return Ok(None) };
    if fs::rename(src, &dst).is_ok() {
        return Ok(Some(dst));
    }
    copy_tree(src, &dst)?;
    delete_permanent(src)?;
    Ok(Some(dst))
}

/// Moves `from` to exactly `to`. Used to undo a move. Never overwrites.
pub fn move_exact(from: &Path, to: &Path) -> Result<()> {
    if to.symlink_metadata().is_ok() {
        return Err(AppError::new("exists", "the original location is occupied").at(to));
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_tree(from, to)?;
    delete_permanent(from)
}

/// Renames within the same folder. Fails if the target exists.
pub fn rename(path: &Path, new_name: &str) -> Result<PathBuf> {
    if new_name.is_empty() || new_name.contains(['/', '\\']) || new_name == "." || new_name == ".." {
        return Err(AppError::new("bad_name", "invalid file name").at(path));
    }
    let dst = path.with_file_name(new_name);
    if dst.symlink_metadata().is_ok() {
        return Err(AppError::new("exists", "target already exists").at(&dst));
    }
    fs::rename(path, &dst)?;
    Ok(dst)
}

/// Creates an empty folder or file `name` inside `dir`. Never overwrites: an existing name is an error.
pub fn create(dir: &Path, name: &str, is_dir: bool) -> Result<PathBuf> {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
        return Err(AppError::new("bad_name", "invalid name").at(dir));
    }
    let dst = dir.join(name);
    if dst.symlink_metadata().is_ok() {
        return Err(AppError::new("exists", "an item with that name already exists").at(&dst));
    }
    if is_dir {
        fs::create_dir(&dst)?;
    } else {
        fs::OpenOptions::new().write(true).create_new(true).open(&dst)?;
    }
    Ok(dst)
}

/// Permanent delete. Symlinks are unlinked, never followed.
pub fn delete_permanent(path: &Path) -> Result<()> {
    let m = fs::symlink_metadata(path)?;
    if m.is_dir() && !m.file_type().is_symlink() {
        for e in fs::read_dir(path)? {
            delete_permanent(&e?.path())?;
        }
        fs::remove_dir(path)?;
    } else {
        // File or symlink (a Windows directory symlink needs remove_dir).
        fs::remove_file(path).or_else(|_| fs::remove_dir(path))?;
    }
    Ok(())
}

pub fn trash(path: &Path) -> Result<()> {
    trash::delete(path).map_err(|e| AppError::new("trash", e.to_string()).at(path))
}

/// Sends many items to the Recycle Bin in one shell call (one batch, not one call per item).
pub fn trash_many(paths: &[PathBuf]) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    trash::delete_all(paths).map_err(|e| AppError::new("trash", e.to_string()))
}

/// Restores items from the Recycle Bin to where they were. Matches by original path; the newest copy wins.
#[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"), not(target_os = "ios"), not(target_os = "android"))))]
pub fn restore_trashed(paths: &[PathBuf]) -> Result<usize> {
    use trash::os_limited::{list, restore_all};
    let all = list().map_err(|e| AppError::new("trash", e.to_string()))?;
    // Windows paths are case-insensitive and may mix `/` and `\`.
    let key = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    let mut pick = Vec::new();
    for p in paths {
        let best = all.iter().filter(|i| key(&i.original_path()) == key(p)).max_by_key(|i| i.time_deleted);
        if let Some(i) = best {
            pick.push(i.clone());
        }
    }
    let n = pick.len();
    restore_all(pick).map_err(|e| AppError::new("trash", e.to_string()))?;
    Ok(n)
}

#[derive(Debug, Serialize)]
pub struct Properties {
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub files: u64,
    pub folders: u64,
    pub readonly: bool,
}

/// Recursive size and counts. Does not follow symlinks.
pub fn properties(path: &Path) -> Result<Properties> {
    fn walk(p: &Path, size: &mut u64, files: &mut u64, folders: &mut u64) -> Result<()> {
        let m = fs::symlink_metadata(p)?;
        if m.is_dir() && !m.file_type().is_symlink() {
            *folders += 1;
            for e in fs::read_dir(p)? {
                walk(&e?.path(), size, files, folders)?;
            }
        } else {
            *files += 1;
            *size += m.len();
        }
        Ok(())
    }
    let m = fs::symlink_metadata(path)?;
    let (mut size, mut files, mut folders) = (0, 0, 0);
    walk(path, &mut size, &mut files, &mut folders)?;
    if m.is_dir() {
        folders -= 1; // do not count the root itself
    }
    Ok(Properties {
        path: path.to_string_lossy().into_owned(),
        is_dir: m.is_dir(),
        size,
        files,
        folders,
        readonly: m.permissions().readonly(),
    })
}

/// Appends one JSON line per destructive operation (SPEC §3.3).
pub fn journal(file: &Path, op: &str, paths: &[&Path], ok: bool) -> Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    let line = serde_json::json!({
        "ts": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        "op": op,
        "paths": paths.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
        "ok": ok,
    });
    let mut f = fs::OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(f, "{line}")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("a/sub")).unwrap();
        fs::write(d.path().join("a/f1.txt"), "one").unwrap();
        fs::write(d.path().join("a/sub/f2.txt"), "three").unwrap();
        fs::create_dir(d.path().join("dest")).unwrap();
        d
    }

    #[test]
    fn create_makes_folder_and_file_and_refuses_overwrite() {
        let d = tempfile::tempdir().unwrap();
        let f = create(d.path(), "New folder", true).unwrap();
        assert!(f.is_dir());
        let t = create(d.path(), " notes.txt ", false).unwrap();
        assert_eq!(t.file_name().unwrap(), "notes.txt");
        assert!(t.is_file());
        assert_eq!(create(d.path(), "New folder", true).unwrap_err().code, "exists");
        assert_eq!(create(d.path(), "a/b", true).unwrap_err().code, "bad_name");
        assert_eq!(create(d.path(), "  ", false).unwrap_err().code, "bad_name");
    }

    #[test]
    fn copy_dir_recursive() {
        let d = tree();
        let out = copy(&d.path().join("a"), &d.path().join("dest"), Conflict::Skip).unwrap().unwrap();
        assert_eq!(fs::read_to_string(out.join("sub/f2.txt")).unwrap(), "three");
        assert!(d.path().join("a/f1.txt").exists());
    }

    #[test]
    fn copy_conflict_policies() {
        let d = tree();
        let (a, dest) = (d.path().join("a/f1.txt"), d.path().join("dest"));
        copy(&a, &dest, Conflict::Skip).unwrap();
        assert!(copy(&a, &dest, Conflict::Skip).unwrap().is_none());
        let r = copy(&a, &dest, Conflict::Rename).unwrap().unwrap();
        assert_eq!(r.file_name().unwrap(), "f1 (2).txt");
        fs::write(&a, "new").unwrap();
        copy(&a, &dest, Conflict::Overwrite).unwrap();
        assert_eq!(fs::read_to_string(dest.join("f1.txt")).unwrap(), "new");
    }

    #[test]
    fn refuse_copy_into_self() {
        let d = tree();
        let e = copy(&d.path().join("a"), &d.path().join("a/sub"), Conflict::Rename).unwrap_err();
        assert_eq!(e.code, "into_self");
    }

    #[test]
    fn move_removes_source() {
        let d = tree();
        move_to(&d.path().join("a"), &d.path().join("dest"), Conflict::Skip).unwrap();
        assert!(!d.path().join("a").exists());
        assert!(d.path().join("dest/a/sub/f2.txt").exists());
    }

    #[test]
    fn move_exact_restores_original_path() {
        let d = tree();
        let src = d.path().join("a");
        let dst = move_to(&src, &d.path().join("dest"), Conflict::Rename).unwrap().unwrap();
        move_exact(&dst, &src).unwrap();
        assert!(src.join("sub/f2.txt").exists());
        assert!(!dst.exists());
    }

    #[test]
    fn move_exact_refuses_occupied_target() {
        let d = tree();
        let a = d.path().join("a/f1.txt");
        let b = d.path().join("a/sub/f2.txt");
        assert_eq!(move_exact(&b, &a).unwrap_err().code, "exists");
        assert!(b.exists(), "source must be untouched");
    }

    #[test]
    fn rename_rejects_separators_and_existing() {
        let d = tree();
        let f = d.path().join("a/f1.txt");
        assert_eq!(rename(&f, "../x").unwrap_err().code, "bad_name");
        fs::write(d.path().join("a/other.txt"), "").unwrap();
        assert_eq!(rename(&f, "other.txt").unwrap_err().code, "exists");
        assert!(rename(&f, "g.txt").unwrap().exists());
    }

    #[cfg(unix)]
    #[test]
    fn delete_never_follows_symlink() {
        let d = tree();
        let victim = d.path().join("a");
        let doomed = d.path().join("doomed");
        fs::create_dir(&doomed).unwrap();
        std::os::unix::fs::symlink(&victim, doomed.join("link")).unwrap();
        delete_permanent(&doomed).unwrap();
        assert!(!doomed.exists());
        assert!(victim.join("sub/f2.txt").exists(), "symlink target must survive");
    }

    #[test]
    fn properties_counts() {
        let d = tree();
        let p = properties(&d.path().join("a")).unwrap();
        assert_eq!((p.size, p.files, p.folders), (8, 2, 1));
    }

    #[test]
    fn journal_appends_lines() {
        let d = tempfile::tempdir().unwrap();
        let j = d.path().join("j/ops.jsonl");
        journal(&j, "delete", &[Path::new("/x")], true).unwrap();
        journal(&j, "move", &[Path::new("/y")], false).unwrap();
        assert_eq!(fs::read_to_string(&j).unwrap().lines().count(), 2);
    }

    #[test]
    fn conflicts_lists_existing_names_only() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("x.txt"), "1").unwrap();
        fs::write(a.join("y.txt"), "1").unwrap();
        fs::write(b.join("x.txt"), "2").unwrap();
        let srcs = [a.join("x.txt"), a.join("y.txt")];
        assert_eq!(conflicts(&srcs, &b), ["x.txt"]);
        assert!(conflicts(&srcs, &a).is_empty()); // same folder: duplicate, not a conflict
    }
}
