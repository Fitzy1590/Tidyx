//! Whole-computer name search. A background walk fills an in-memory index; queries scan it.
//! Never follows symlinks or junctions. Names only: no file contents are read.
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Folders skipped entirely: noise or unreadable, and they would dominate the index.
const SKIP_DIRS: &[&str] = &["$recycle.bin", "system volume information", "node_modules", ".git", "$windows.~bt", "windowsapps", "winsxs", "$patchcache$"];

struct Item {
    name: Box<str>,
    lc: Box<str>,
    parent: u32,
    dir: bool,
    /// A shortcut inside a Start Menu folder: what the Start menu lists as an app.
    app: bool,
}

#[derive(Default)]
struct Data {
    /// Full path of every indexed directory (and every root). `Item::parent` points here.
    dirs: Vec<Box<str>>,
    items: Vec<Item>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    /// "app" (Start Menu shortcut), "folder", "program" (other exe, msi, lnk) or "file".
    pub kind: &'static str,
}

#[derive(Serialize, Debug, Clone, Copy)]
pub struct Status {
    pub indexed: u64,
    pub running: bool,
}

#[derive(Default)]
pub struct SearchIndex {
    data: Mutex<Data>,
    count: AtomicU64,
    running: AtomicBool,
    /// Bumped to stop an older walk when a rebuild starts.
    epoch: AtomicU64,
}

/// Path identity for the already-walked set. Windows paths compare without case.
fn key(p: &Path) -> String {
    p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase()
}

/// Background mode lowers this thread's CPU and disk priority so the walk does not stall other apps.
#[cfg(windows)]
fn lower_priority() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
    // SAFETY: the pseudo-handle from GetCurrentThread is always valid for the calling thread.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}

#[cfg(not(windows))]
fn lower_priority() {}

fn kind_of(name: &str, dir: bool) -> &'static str {
    if dir {
        return "folder";
    }
    match name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).as_deref() {
        Some("exe" | "msi" | "lnk") => "program",
        _ => "file",
    }
}

/// Added to the score of Start Menu shortcuts so apps list first.
const APP_BONUS: u32 = 5000;

/// 0 means no match. Higher is better: exact name, then prefix, then word start, then substring.
fn score(lc: &str, tokens: &[String], dir: bool) -> u32 {
    let mut total = 0;
    for t in tokens {
        let Some(pos) = lc.find(t.as_str()) else { return 0 };
        let at_word = pos == 0 || !lc.as_bytes()[pos - 1].is_ascii_alphanumeric();
        total += if lc == t { 1000 } else if pos == 0 { 600 } else if at_word { 300 } else { 100 };
    }
    // Shorter names are closer to the query; folders edge out files on a tie.
    total + 50u32.saturating_sub(lc.len().min(50) as u32) + u32::from(dir) * 5
}

impl SearchIndex {
    pub fn status(&self) -> Status {
        Status { indexed: self.count.load(Ordering::Relaxed), running: self.running.load(Ordering::Relaxed) }
    }

    /// Starts a background walk of `roots`, replacing any earlier index. Returns at once.
    pub fn start(self: &Arc<Self>, roots: Vec<PathBuf>) {
        let me = self.clone();
        let epoch = me.epoch.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut d = me.data.lock().unwrap();
            *d = Data::default();
            me.count.store(0, Ordering::Relaxed);
        }
        me.running.store(true, Ordering::Relaxed);
        std::thread::spawn(move || {
            lower_priority();
            // Roots are walked in order. Folders that an earlier root already covered are skipped later.
            let mut done: HashSet<String> = HashSet::new();
            for r in roots {
                me.walk(&r, epoch, &done);
                done.insert(key(&r));
            }
            if me.epoch.load(Ordering::SeqCst) == epoch {
                me.running.store(false, Ordering::Relaxed);
            }
        });
    }

    /// Synchronous walk, for tests.
    pub fn build(self: &Arc<Self>, roots: &[PathBuf]) {
        let epoch = self.epoch.fetch_add(1, Ordering::SeqCst) + 1;
        *self.data.lock().unwrap() = Data::default();
        self.count.store(0, Ordering::Relaxed);
        let mut done: HashSet<String> = HashSet::new();
        for r in roots {
            self.walk(r, epoch, &done);
            done.insert(key(r));
        }
    }

    fn walk(&self, root: &Path, epoch: u64, done: &HashSet<String>) {
        let mut todo: Vec<(PathBuf, u32)> = Vec::new();
        {
            let mut d = self.data.lock().unwrap();
            d.dirs.push(root.to_string_lossy().into());
            todo.push((root.to_path_buf(), (d.dirs.len() - 1) as u32));
        }
        while let Some((dir, id)) = todo.pop() {
            if self.epoch.load(Ordering::Relaxed) != epoch {
                return;
            }
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            let in_start = dir.to_string_lossy().to_ascii_lowercase().contains("start menu");
            let mut batch: Vec<(String, bool)> = Vec::new();
            for e in rd.flatten() {
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_symlink() {
                    continue;
                }
                let name = e.file_name().to_string_lossy().into_owned();
                if ft.is_dir() && SKIP_DIRS.contains(&name.to_ascii_lowercase().as_str()) {
                    continue;
                }
                batch.push((name, ft.is_dir()));
            }
            // One lock per directory keeps queries responsive while the walk runs.
            let mut d = self.data.lock().unwrap();
            for (name, is_dir) in batch {
                if is_dir {
                    let p = dir.join(&name);
                    if done.contains(&key(&p)) {
                        continue;
                    }
                    d.dirs.push(p.to_string_lossy().into());
                    todo.push((p, (d.dirs.len() - 1) as u32));
                }
                let lc = name.to_lowercase().into_boxed_str();
                let app = in_start && !is_dir && lc.ends_with(".lnk");
                d.items.push(Item { name: name.into_boxed_str(), lc, parent: id, dir: is_dir, app });
            }
            self.count.store(d.items.len() as u64, Ordering::Relaxed);
        }
    }

    /// Names that contain every whitespace-separated word of `q`, best first.
    pub fn query(&self, q: &str, limit: usize) -> Vec<Hit> {
        let tokens: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
        if tokens.is_empty() || limit == 0 {
            return vec![];
        }
        let d = self.data.lock().unwrap();
        // Scan in parallel chunks: a 1M-name index takes tens of ms on one thread.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let chunk = d.items.len().div_ceil(threads).max(1);
        let mut hits: Vec<(u32, usize)> = std::thread::scope(|s| {
            let workers: Vec<_> = d
                .items
                .chunks(chunk)
                .enumerate()
                .map(|(c, items)| {
                    let tokens = &tokens;
                    s.spawn(move || {
                        items
                            .iter()
                            .enumerate()
                            .filter_map(|(j, it)| {
                                let sc = score(&it.lc, tokens, it.dir);
                                (sc > 0).then_some((sc + if it.app { APP_BONUS } else { 0 }, c * chunk + j))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
        });
        // Take extra so that dropping duplicate app names (all-users and per-user Start Menus) still fills `limit`.
        let n = (limit * 2).min(hits.len());
        if n == 0 {
            return vec![];
        }
        hits.select_nth_unstable_by(n - 1, |a, b| b.0.cmp(&a.0));
        hits.truncate(n);
        hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut seen_apps: HashSet<&str> = HashSet::new();
        hits.into_iter()
            .filter(|&(_, i)| {
                let it = &d.items[i];
                !it.app || seen_apps.insert(&it.lc)
            })
            .take(limit)
            .map(|(_, i)| {
                let it = &d.items[i];
                let path = Path::new(&*d.dirs[it.parent as usize]).join(&*it.name);
                let kind = if it.app { "app" } else { kind_of(&it.name, it.dir) };
                Hit { name: it.name.to_string(), path: path.to_string_lossy().into_owned(), is_dir: it.dir, kind }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn idx(root: &Path) -> Arc<SearchIndex> {
        let i = Arc::new(SearchIndex::default());
        i.build(&[root.to_path_buf()]);
        i
    }

    #[test]
    fn finds_files_and_folders_with_kinds() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("Games/Steam")).unwrap();
        fs::write(t.path().join("Games/Steam/steam.exe"), b"").unwrap();
        fs::write(t.path().join("notes.txt"), b"").unwrap();
        let i = idx(t.path());
        let h = i.query("steam", 10);
        assert_eq!(h.len(), 2);
        assert!(h.iter().any(|x| x.kind == "folder" && x.name == "Steam"));
        assert!(h.iter().any(|x| x.kind == "program" && x.path.ends_with("steam.exe")));
        assert_eq!(i.query("NOTES", 10)[0].kind, "file");
    }

    #[test]
    fn all_words_must_match_and_prefix_ranks_first() {
        let t = tempfile::tempdir().unwrap();
        for n in ["report final.docx", "final report.docx", "my report final.docx", "report.docx"] {
            fs::write(t.path().join(n), b"").unwrap();
        }
        let i = idx(t.path());
        assert_eq!(i.query("report final", 10).len(), 3);
        assert_eq!(i.query("report", 10)[0].name, "report.docx");
        assert!(i.query("zzz", 10).is_empty());
        assert!(i.query("   ", 10).is_empty());
    }

    #[test]
    fn limit_keeps_the_best_hits() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("a-photo.jpg"), b"").unwrap();
        fs::write(t.path().join("photo.jpg"), b"").unwrap();
        fs::write(t.path().join("zz photo.jpg"), b"").unwrap();
        let h = idx(t.path()).query("photo", 1);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].name, "photo.jpg");
    }

    #[test]
    fn skips_noise_folders_and_symlinks() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("node_modules/pkg")).unwrap();
        fs::write(t.path().join("node_modules/pkg/needle.js"), b"").unwrap();
        fs::create_dir(t.path().join("real")).unwrap();
        fs::write(t.path().join("real/needle.txt"), b"").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(t.path().join("real"), t.path().join("link")).unwrap();
        let h = idx(t.path()).query("needle", 10);
        assert_eq!(h.len(), 1);
        assert!(h[0].path.contains("real"));
    }

    #[test]
    fn a_folder_covered_by_an_earlier_root_is_not_indexed_twice() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join("apps")).unwrap();
        fs::write(t.path().join("apps/tool.exe"), b"").unwrap();
        let i = Arc::new(SearchIndex::default());
        i.build(&[t.path().join("apps"), t.path().to_path_buf()]);
        assert_eq!(i.query("tool", 10).len(), 1);
    }

    #[test]
    fn start_menu_shortcuts_list_first_as_apps_without_duplicates() {
        let t = tempfile::tempdir().unwrap();
        for sm in ["ProgramData/Microsoft/Windows/Start Menu/Programs", "Users/me/AppData/Roaming/Microsoft/Windows/Start Menu/Programs"] {
            fs::create_dir_all(t.path().join(sm)).unwrap();
            fs::write(t.path().join(sm).join("Google Chrome.lnk"), b"").unwrap();
        }
        fs::create_dir_all(t.path().join("chrome")).unwrap();
        fs::write(t.path().join("chrome/chrome.exe"), b"").unwrap();
        fs::write(t.path().join("notes.lnk"), b"").unwrap();
        let h = idx(t.path()).query("chrome", 10);
        assert_eq!(h[0].kind, "app");
        assert_eq!(h[0].name, "Google Chrome.lnk");
        assert_eq!(h.iter().filter(|x| x.kind == "app").count(), 1);
        assert!(h.iter().any(|x| x.kind == "folder") && h.iter().any(|x| x.kind == "program"));
        // A shortcut outside a Start Menu folder is only a program.
        assert_eq!(idx(t.path()).query("notes", 5)[0].kind, "program");
    }

    #[test]
    fn rebuild_replaces_old_entries() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("old.txt"), b"").unwrap();
        let i = idx(t.path());
        fs::remove_file(t.path().join("old.txt")).unwrap();
        fs::write(t.path().join("new.txt"), b"").unwrap();
        i.build(&[t.path().to_path_buf()]);
        assert!(i.query("old", 5).is_empty());
        assert_eq!(i.query("new", 5).len(), 1);
        assert_eq!(i.status().indexed, 1);
    }
}
