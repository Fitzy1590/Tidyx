use super::fs::{remote_join, sanitize_name, RemoteFs};
use crate::error::{AppError, Result};
use serde::Serialize;
use std::cell::{Cell, RefCell};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub file: String,
    pub bytes_done: u64,
    /// Sum of listed sizes. Can be too low for files of 4 GiB or more (ADB sync v1).
    pub bytes_total: u64,
    pub bytes_per_sec: f64,
}

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct Summary {
    pub files: u64,
    pub bytes: u64,
    /// Remote names that cannot be created locally (reserved names, bad characters).
    pub skipped: Vec<String>,
}

struct Ctx<'a> {
    cancel: &'a AtomicBool,
    cb: RefCell<&'a mut dyn FnMut(Progress)>,
    done: Cell<u64>,
    total: u64,
    start: Instant,
    file: RefCell<String>,
}

impl Ctx<'_> {
    fn tick(&self, n: usize) -> io::Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("cancelled"));
        }
        self.done.set(self.done.get() + n as u64);
        let secs = self.start.elapsed().as_secs_f64().max(1e-6);
        (self.cb.borrow_mut())(Progress { file: self.file.borrow().clone(), bytes_done: self.done.get(), bytes_total: self.total, bytes_per_sec: self.done.get() as f64 / secs });
        Ok(())
    }
}

struct Meter<'a, 'b, T>(T, &'a Ctx<'b>);

impl<T: Read> Read for Meter<'_, '_, T> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(b)?;
        self.1.tick(n)?;
        Ok(n)
    }
}
impl<T: Write> Write for Meter<'_, '_, T> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.0.write(b)?;
        self.1.tick(n)?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

fn remote_total(fs: &dyn RemoteFs, dir: &str) -> Result<u64> {
    let mut t = 0;
    for e in fs.list(dir)? {
        t += if e.is_dir { remote_total(fs, &remote_join(dir, &e.name))? } else { e.size };
    }
    Ok(t)
}

fn pull_dir(fs: &dyn RemoteFs, remote: &str, local: &Path, cx: &Ctx, sum: &mut Summary) -> Result<()> {
    fs::create_dir_all(local)?;
    for e in fs.list(remote)? {
        let Some(name) = sanitize_name(&e.name) else {
            sum.skipped.push(remote_join(remote, &e.name));
            continue;
        };
        let (r, l) = (remote_join(remote, name), local.join(name));
        if e.is_dir {
            pull_dir(fs, &r, &l, cx, sum)?;
        } else {
            *cx.file.borrow_mut() = r.clone();
            let before = cx.done.get();
            let mut out = Meter(File::create(&l)?, cx);
            fs.pull(&r, &mut out)?;
            sum.files += 1;
            sum.bytes += cx.done.get() - before;
        }
    }
    Ok(())
}

/// Copies a remote folder (or file) into `local_dir`. Stops cleanly when `cancel` is set.
pub fn pull_tree(fs: &dyn RemoteFs, remote: &str, is_dir: bool, local_dir: &Path, cancel: &AtomicBool, mut on_progress: impl FnMut(Progress)) -> Result<Summary> {
    let name = remote.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    let name = sanitize_name(name).ok_or_else(|| AppError::new("bad_name", "remote name cannot be created locally"))?;
    let total = if is_dir { remote_total(fs, remote)? } else { 0 };
    let cx = Ctx { cancel, cb: RefCell::new(&mut on_progress), done: Cell::new(0), total, start: Instant::now(), file: RefCell::new(String::new()) };
    let mut sum = Summary::default();
    let res = if is_dir {
        pull_dir(fs, remote, &local_dir.join(name), &cx, &mut sum)
    } else {
        fs::create_dir_all(local_dir)?;
        *cx.file.borrow_mut() = remote.to_owned();
        let mut out = Meter(File::create(local_dir.join(name))?, &cx);
        fs.pull(remote, &mut out).map(|_| {
            sum.files = 1;
            sum.bytes = cx.done.get();
        })
    };
    match res {
        Err(_) if cancel.load(Ordering::Relaxed) => Err(AppError::new("cancelled", "transfer cancelled")),
        r => r.map(|_| sum),
    }
}

fn local_total(p: &Path) -> u64 {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => fs::read_dir(p).map(|rd| rd.flatten().map(|e| local_total(&e.path())).sum()).unwrap_or(0),
        Ok(m) if m.is_file() => m.len(),
        _ => 0,
    }
}

fn push_path(fs_: &dyn RemoteFs, local: &Path, remote: &str, cx: &Ctx, sum: &mut Summary) -> Result<()> {
    let m = fs::symlink_metadata(local)?;
    if m.file_type().is_symlink() {
        return Ok(()); // never follow links
    }
    if m.is_dir() {
        fs_.mkdir_p(remote)?;
        let mut kids: Vec<_> = fs::read_dir(local)?.flatten().collect();
        kids.sort_by_key(|e| e.file_name());
        for e in kids {
            push_path(fs_, &e.path(), &remote_join(remote, &e.file_name().to_string_lossy()), cx, sum)?;
        }
    } else {
        *cx.file.borrow_mut() = remote.to_owned();
        let before = cx.done.get();
        let mut inp = Meter(File::open(local)?, cx);
        fs_.push(&mut inp, remote)?;
        sum.files += 1;
        sum.bytes += cx.done.get() - before;
    }
    Ok(())
}

/// Copies a local file or folder into the remote folder `remote_dir`.
pub fn push_tree(fs_: &dyn RemoteFs, local: &Path, remote_dir: &str, cancel: &AtomicBool, mut on_progress: impl FnMut(Progress)) -> Result<Summary> {
    let name = local.file_name().map(|s| s.to_string_lossy().into_owned()).ok_or_else(|| AppError::new("bad_path", "no file name").at(local))?;
    let cx = Ctx { cancel, cb: RefCell::new(&mut on_progress), done: Cell::new(0), total: local_total(local), start: Instant::now(), file: RefCell::new(String::new()) };
    let mut sum = Summary::default();
    match push_path(fs_, local, &remote_join(remote_dir, &name), &cx, &mut sum) {
        Err(_) if cancel.load(Ordering::Relaxed) => Err(AppError::new("cancelled", "transfer cancelled")),
        r => r.map(|_| sum),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::RemoteEntry;
    use std::cell::RefCell as RC;
    use std::collections::BTreeMap;

    /// In-memory device filesystem.
    #[derive(Default)]
    struct Fake {
        files: RC<BTreeMap<String, Vec<u8>>>,
        dirs: RC<Vec<String>>,
    }
    impl RemoteFs for Fake {
        fn list(&self, path: &str) -> Result<Vec<RemoteEntry>> {
            let prefix = format!("{}/", path.trim_end_matches('/'));
            let mut out: BTreeMap<String, RemoteEntry> = BTreeMap::new();
            for (p, d) in self.files.borrow().iter() {
                if let Some(rest) = p.strip_prefix(&prefix) {
                    let (name, is_dir) = match rest.split_once('/') { Some((n, _)) => (n, true), None => (rest, false) };
                    out.entry(name.into()).or_insert(RemoteEntry { name: name.into(), is_dir, size: d.len() as u64, modified: 0 });
                }
            }
            Ok(out.into_values().collect())
        }
        fn pull(&self, path: &str, out: &mut dyn Write) -> Result<()> {
            let f = self.files.borrow();
            let d = f.get(path).ok_or_else(|| AppError::new("nf", "missing"))?;
            for c in d.chunks(1000) {
                out.write_all(c)?;
            }
            Ok(())
        }
        fn push(&self, input: &mut dyn Read, path: &str) -> Result<()> {
            let mut b = Vec::new();
            let mut buf = [0u8; 1000];
            loop {
                let n = input.read(&mut buf)?;
                if n == 0 { break; }
                b.extend_from_slice(&buf[..n]);
            }
            self.files.borrow_mut().insert(path.into(), b);
            Ok(())
        }
        fn mkdir_p(&self, path: &str) -> Result<()> {
            self.dirs.borrow_mut().push(path.into());
            Ok(())
        }
    }

    fn fake() -> Fake {
        let f = Fake::default();
        {
            let mut m = f.files.borrow_mut();
            m.insert("/sdcard/DCIM/a.jpg".into(), vec![1; 2500]);
            m.insert("/sdcard/DCIM/sub/b.jpg".into(), vec![2; 1500]);
            m.insert("/sdcard/DCIM/CON".into(), vec![3; 10]); // reserved on Windows
            m.insert("/sdcard/DCIM/bad:name.txt".into(), vec![3; 10]);
        }
        f
    }

    #[test]
    fn pull_folder_with_progress_and_skips_unsafe_names() {
        let (f, d) = (fake(), tempfile::tempdir().unwrap());
        let mut last = None;
        let s = pull_tree(&f, "/sdcard/DCIM", true, d.path(), &AtomicBool::new(false), |p| last = Some(p)).unwrap();
        assert_eq!((s.files, s.bytes), (2, 4000));
        assert_eq!(s.skipped.len(), 2);
        assert_eq!(fs::read(d.path().join("DCIM/sub/b.jpg")).unwrap(), vec![2; 1500]);
        let l = last.unwrap();
        assert_eq!(l.bytes_done, 4000);
        assert_eq!(l.bytes_total, 4020, "total counts listed files, including skipped ones");
        assert!(l.bytes_per_sec > 0.0);
    }

    #[test]
    fn push_folder_creates_dirs_and_skips_symlinks() {
        let (f, d) = (Fake::default(), tempfile::tempdir().unwrap());
        let src = d.path().join("Photos");
        fs::create_dir_all(src.join("x")).unwrap();
        fs::write(src.join("one.bin"), vec![9; 3000]).unwrap();
        fs::write(src.join("x/two.bin"), vec![8; 10]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&src, src.join("loop")).unwrap();
        let s = push_tree(&f, &src, "/sdcard/Download", &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!((s.files, s.bytes), (2, 3010));
        assert_eq!(f.files.borrow()["/sdcard/Download/Photos/x/two.bin"], vec![8; 10]);
        assert!(f.dirs.borrow().contains(&"/sdcard/Download/Photos/x".to_string()));
    }

    #[test]
    fn cancel_stops_mid_file() {
        let (f, d) = (fake(), tempfile::tempdir().unwrap());
        let cancel = AtomicBool::new(false);
        let e = pull_tree(&f, "/sdcard/DCIM", true, d.path(), &cancel, |p| {
            if p.bytes_done >= 1000 {
                cancel.store(true, Ordering::Relaxed);
            }
        })
        .unwrap_err();
        assert_eq!(e.code, "cancelled");
    }

    #[test]
    fn rejects_unsafe_remote_root_name() {
        let (f, d) = (fake(), tempfile::tempdir().unwrap());
        assert_eq!(pull_tree(&f, "/sdcard/DCIM/..", true, d.path(), &AtomicBool::new(false), |_| {}).unwrap_err().code, "bad_name");
    }
}
