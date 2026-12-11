use super::registry::{registry, Env, Root, Target};
use crate::error::{AppError, Result};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize)]
pub struct ScanResult {
    pub target_id: String,
    pub files: Vec<(PathBuf, u64)>,
    pub bytes: u64,
    /// The program that holds these files open is running. Nothing is listed.
    pub blocked_by: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct CleanReport {
    pub deleted: u64,
    pub bytes: u64,
    /// Files that could not be removed (in use, no permission). Never force-unlocked.
    pub skipped: u64,
}

fn glob_match(pat: &str, name: &str) -> bool {
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return pat.eq_ignore_ascii_case(name);
    }
    let name = name.to_lowercase();
    let mut pos = 0;
    for (i, p) in parts.iter().enumerate() {
        let p = p.to_lowercase();
        if p.is_empty() {
            continue;
        }
        match name[pos..].find(&p) {
            Some(at) if i > 0 || at == 0 => pos += at + p.len(),
            _ => return false,
        }
    }
    parts.last().is_none_or(|l| l.is_empty() || name.ends_with(&l.to_lowercase()))
}

fn collect(dir: &Path, glob: Option<&str>, out: &mut Vec<(PathBuf, u64)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        let ft = m.file_type();
        if ft.is_symlink() {
            continue; // never follow links
        }
        if ft.is_dir() {
            collect(&e.path(), glob, out);
        } else if glob.is_none_or(|g| glob_match(g, &e.file_name().to_string_lossy())) {
            out.push((e.path(), m.len()));
        }
    }
}

/// Dry run. Lists every file that `clean` would remove. `is_running` reports whether a process name is alive.
pub fn scan(t: &Target, is_running: &dyn Fn(&str) -> bool) -> ScanResult {
    let mut r = ScanResult { target_id: t.id.clone(), ..Default::default() };
    if let Some(p) = &t.blocking_process {
        if is_running(p) {
            r.blocked_by = Some(p.clone());
            return r;
        }
    }
    for Root { dir, file_glob } in &t.roots {
        collect(dir, file_glob.as_deref(), &mut r.files);
    }
    r.bytes = r.files.iter().map(|f| f.1).sum();
    r
}

fn inside(root: &Path, file: &Path) -> bool {
    match (fs::canonicalize(root), file.parent().and_then(|p| fs::canonicalize(p).ok())) {
        (Ok(r), Some(p)) => p.starts_with(r) && file.symlink_metadata().map(|m| !m.file_type().is_symlink()).unwrap_or(false),
        _ => false,
    }
}

fn prune_empty(dir: &Path) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                prune_empty(&e.path());
                let _ = fs::remove_dir(e.path()); // fails harmlessly when not empty
            }
        }
    }
}

/// Deletes the files from a prior `scan`. Every path is re-checked against the target's roots first.
pub fn clean(t: &Target, scanned: &ScanResult) -> Result<CleanReport> {
    if scanned.target_id != t.id {
        return Err(AppError::new("mismatch", "scan result belongs to another target"));
    }
    for (p, _) in &scanned.files {
        if !t.roots.iter().any(|r| inside(&r.dir, p)) {
            return Err(AppError::new("outside_root", "path is outside the cleanup target").at(p));
        }
    }
    let mut rep = CleanReport::default();
    for (p, size) in &scanned.files {
        match fs::remove_file(p) {
            Ok(()) => {
                rep.deleted += 1;
                rep.bytes += size;
            }
            Err(_) => rep.skipped += 1,
        }
    }
    for r in &t.roots {
        prune_empty(&r.dir);
    }
    Ok(rep)
}

const WU_SERVICES: [&str; 2] = ["wuauserv", "bits"];

/// Empties `<windir>/SoftwareDistribution/Download` while Windows Update is stopped, then restarts only the
/// services this call stopped. `service(name, start)` returns true when the change worked. Needs admin rights
/// on a real system, so it runs only in the elevated step.
pub fn clean_windows_update(windir: &Path, service: &dyn Fn(&str, bool) -> bool) -> Result<CleanReport> {
    let t = registry(&Env { windir: Some(windir.to_path_buf()), ..Default::default() })
        .into_iter()
        .find(|t| t.id == "win.update")
        .ok_or_else(|| AppError::new("no_target", "Windows Update target is not available"))?;
    let stopped: Vec<&str> = WU_SERVICES.iter().copied().filter(|s| service(s, false)).collect();
    let r = clean(&t, &scan(&t, &|_| false));
    for s in stopped {
        service(s, true);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaner::{registry, Env};

    fn target_with_files() -> (tempfile::TempDir, Target) {
        let d = tempfile::tempdir().unwrap();
        let ex = d.path().join("Microsoft/Windows/Explorer");
        fs::create_dir_all(&ex).unwrap();
        fs::write(ex.join("thumbcache_256.db"), vec![0; 100]).unwrap();
        fs::write(ex.join("thumbcache_idx.db"), vec![0; 50]).unwrap();
        fs::write(ex.join("iconcache_16.db"), vec![0; 999]).unwrap();
        let t = registry(&Env { local_app_data: Some(d.path().to_path_buf()), ..Default::default() })
            .into_iter()
            .find(|t| t.id == "win.thumbs")
            .unwrap();
        (d, t)
    }

    #[test]
    fn glob() {
        assert!(glob_match("thumbcache_*.db", "ThumbCache_96.DB"));
        assert!(!glob_match("thumbcache_*.db", "iconcache_96.db"));
        assert!(!glob_match("thumbcache_*.db", "thumbcache_96.dbx"));
        assert!(glob_match("*.log", "a.LOG"));
        assert!(glob_match("exact.txt", "EXACT.txt"));
    }

    #[test]
    fn scan_is_dry_run_and_filters_by_glob() {
        let (_d, t) = target_with_files();
        let s = scan(&t, &|_| false);
        assert_eq!((s.files.len(), s.bytes), (2, 150));
        assert!(t.roots[0].dir.join("thumbcache_256.db").exists(), "scan deletes nothing");
    }

    #[test]
    fn blocked_while_process_runs() {
        let (_d, t) = target_with_files();
        let s = scan(&t, &|p| p == "explorer.exe");
        assert_eq!(s.blocked_by.as_deref(), Some("explorer.exe"));
        assert!(s.files.is_empty());
    }

    #[test]
    fn clean_removes_only_matches() {
        let (_d, t) = target_with_files();
        let s = scan(&t, &|_| false);
        let rep = clean(&t, &s).unwrap();
        assert_eq!(rep, CleanReport { deleted: 2, bytes: 150, skipped: 0 });
        assert!(t.roots[0].dir.join("iconcache_16.db").exists(), "non-matching file survives");
    }

    #[test]
    fn clean_refuses_tampered_scan_result() {
        let (d, t) = target_with_files();
        let outside = d.path().join("precious.txt");
        fs::write(&outside, "keep").unwrap();
        let mut s = scan(&t, &|_| false);
        s.files.push((outside.clone(), 4));
        assert_eq!(clean(&t, &s).unwrap_err().code, "outside_root");
        assert!(outside.exists());
        assert!(t.roots[0].dir.join("thumbcache_256.db").exists(), "nothing deleted when any path is bad");
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_skipped_not_followed() {
        let d = tempfile::tempdir().unwrap();
        let keep = d.path().join("keep");
        fs::create_dir_all(&keep).unwrap();
        fs::write(keep.join("important.txt"), "x").unwrap();
        let tmp = d.path().join("tmp");
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join("junk.tmp"), "j").unwrap();
        std::os::unix::fs::symlink(&keep, tmp.join("link")).unwrap();
        let t = registry(&Env { temp: Some(tmp.clone()), ..Default::default() }).remove(0);
        let s = scan(&t, &|_| false);
        assert_eq!(s.files.len(), 1);
        clean(&t, &s).unwrap();
        assert!(keep.join("important.txt").exists());
    }

    #[test]
    fn mismatched_target_rejected() {
        let (_d, t) = target_with_files();
        let mut s = scan(&t, &|_| false);
        s.target_id = "other".into();
        assert_eq!(clean(&t, &s).unwrap_err().code, "mismatch");
    }

    #[test]
    fn windows_update_clean_empties_download_and_restarts_only_what_it_stopped() {
        let d = tempfile::tempdir().unwrap();
        let dl = d.path().join("SoftwareDistribution/Download/abc");
        fs::create_dir_all(&dl).unwrap();
        fs::write(dl.join("f.cab"), vec![0; 10]).unwrap();
        let log = std::cell::RefCell::new(Vec::new());
        let svc = |n: &str, start: bool| {
            log.borrow_mut().push(format!("{n}:{start}"));
            n == "wuauserv" // bits was not running, so it is neither stopped nor restarted
        };
        let r = clean_windows_update(d.path(), &svc).unwrap();
        assert_eq!((r.deleted, r.bytes, r.skipped), (1, 10, 0));
        assert!(!dl.join("f.cab").exists());
        assert_eq!(*log.borrow(), ["wuauserv:false", "bits:false", "wuauserv:true"]);
    }
}
