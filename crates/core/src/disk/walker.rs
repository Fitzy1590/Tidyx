use super::tree::{Tree, TreeBuilder, NO_PARENT};
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

struct DirNode {
    name: String,
    files: Vec<(String, u64, u64)>,
    dirs: Vec<DirNode>,
    errors: u32,
}

type Seen = Mutex<HashSet<(u64, u64)>>;

#[cfg(unix)]
fn file_ids(m: &fs::Metadata) -> (u64, u64, u64, u64) {
    use std::os::unix::fs::MetadataExt;
    (m.dev(), m.ino(), m.nlink(), m.blocks() * 512)
}
#[cfg(not(unix))]
fn file_ids(m: &fs::Metadata) -> (u64, u64, u64, u64) {
    (0, 0, 1, m.len()) // no hard-link detection or allocated size without Win32 calls
}

fn walk(path: &Path, name: String, seen: &Seen) -> DirNode {
    let mut node = DirNode { name, files: vec![], dirs: vec![], errors: 0 };
    let rd = match fs::read_dir(path) {
        Ok(r) => r,
        Err(_) => {
            node.errors = 1;
            return node;
        }
    };
    let mut subdirs = Vec::new();
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else {
            node.errors += 1;
            continue;
        };
        let ft = m.file_type();
        if ft.is_symlink() {
            continue; // never follow links or junctions
        }
        let fname = e.file_name().to_string_lossy().into_owned();
        if ft.is_dir() {
            subdirs.push((e.path(), fname));
        } else {
            let (dev, ino, nlink, alloc) = file_ids(&m);
            if nlink > 1 && !seen.lock().unwrap().insert((dev, ino)) {
                continue; // hard link already counted
            }
            node.files.push((fname, m.len(), alloc));
        }
    }
    let kids: Vec<DirNode> = subdirs.par_iter().map(|(p, n)| walk(p, n.clone(), seen)).collect();
    node.dirs = kids;
    node
}

fn flatten(b: &mut TreeBuilder, parent: u32, d: DirNode) {
    let id = b.add(parent, &d.name, 0, 0, true);
    for _ in 0..d.errors {
        b.error();
    }
    for (n, s, a) in d.files {
        b.add(id, &n, s, a, false);
    }
    for sub in d.dirs {
        flatten(b, id, sub);
    }
}

/// Multi-threaded directory walk. Skips symlinks, counts hard links once (unix), tolerates unreadable folders.
pub fn scan_dir(root: &Path) -> Tree {
    let seen: Seen = Mutex::new(HashSet::new());
    let label = root.to_string_lossy().into_owned();
    let tree = walk(root, label, &seen);
    let mut b = TreeBuilder::new();
    flatten(&mut b, NO_PARENT, tree);
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("a/b")).unwrap();
        fs::write(d.path().join("a/x.bin"), vec![0u8; 1000]).unwrap();
        fs::write(d.path().join("a/b/y.txt"), vec![0u8; 24]).unwrap();
        fs::write(d.path().join("top.txt"), vec![0u8; 6]).unwrap();
        d
    }

    #[test]
    fn sums_sizes() {
        let d = fixture();
        let t = scan_dir(d.path());
        assert_eq!(t.nodes[0].size, 1030);
        assert_eq!(t.ext["txt"].count, 2);
        assert_eq!(t.ext["bin"].bytes, 1000);
    }

    #[cfg(unix)]
    #[test]
    fn skips_symlinks_and_counts_hardlinks_once() {
        let d = fixture();
        std::os::unix::fs::symlink(d.path().join("a"), d.path().join("loop")).unwrap();
        fs::hard_link(d.path().join("a/x.bin"), d.path().join("hl.bin")).unwrap();
        let t = scan_dir(d.path());
        assert_eq!(t.nodes[0].size, 1030, "symlink skipped, hard link not double counted");
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_folder_counts_error() {
        use std::os::unix::fs::PermissionsExt;
        let d = fixture();
        let locked = d.path().join("locked");
        fs::create_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let t = scan_dir(d.path());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        // root user can read anything, so only assert when the dir was really unreadable
        if t.errors > 0 {
            assert_eq!(t.errors, 1);
        }
        assert_eq!(t.nodes[0].size, 1030);
    }
}
