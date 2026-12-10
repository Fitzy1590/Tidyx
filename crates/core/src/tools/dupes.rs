use crate::error::Result;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct DupGroup {
    pub size: u64,
    pub sha256: String,
    pub paths: Vec<PathBuf>,
}

fn hash(path: &Path, limit: Option<u64>) -> Result<String> {
    let f = File::open(path)?;
    let mut r: Box<dyn Read> = match limit {
        Some(n) => Box::new(f.take(n)),
        None => Box::new(f),
    };
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 16]);
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(unix)]
fn file_id(m: &fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((m.dev(), m.ino()))
}
#[cfg(not(unix))]
fn file_id(_: &fs::Metadata) -> Option<(u64, u64)> {
    None
}

fn gather(dir: &Path, out: &mut Vec<(PathBuf, u64, Option<(u64, u64)>)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.file_type().is_symlink() {
            continue;
        }
        if m.is_dir() {
            gather(&e.path(), out);
        } else if m.len() > 0 {
            out.push((e.path(), m.len(), file_id(&m)));
        }
    }
}

/// Groups byte-identical files: size, then SHA-256 of the first 64 KiB, then SHA-256 of the whole file.
/// Hard links to the same data count once. Empty files are ignored.
pub fn find_duplicates(roots: &[&Path]) -> Result<Vec<DupGroup>> {
    let mut files = Vec::new();
    for r in roots {
        gather(r, &mut files);
    }
    let mut seen_ids = std::collections::HashSet::new();
    files.retain(|f| f.2.is_none_or(|id| seen_ids.insert(id)));
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (p, s, _) in files {
        by_size.entry(s).or_default().push(p);
    }
    let mut groups = Vec::new();
    for (size, ps) in by_size.into_iter().filter(|(_, v)| v.len() > 1) {
        let mut by_head: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for p in ps {
            by_head.entry(hash(&p, Some(65536))?).or_default().push(p);
        }
        for (_, hs) in by_head.into_iter().filter(|(_, v)| v.len() > 1) {
            let mut by_full: HashMap<String, Vec<PathBuf>> = HashMap::new();
            for p in hs {
                by_full.entry(hash(&p, None)?).or_default().push(p);
            }
            for (sha256, mut paths) in by_full.into_iter().filter(|(_, v)| v.len() > 1) {
                paths.sort();
                groups.push(DupGroup { size, sha256, paths });
            }
        }
    }
    groups.sort_by(|a, b| (b.size * b.paths.len() as u64).cmp(&(a.size * a.paths.len() as u64)));
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_exact_duplicates_only() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        fs::create_dir(p.join("sub")).unwrap();
        fs::write(p.join("a.bin"), vec![7u8; 200_000]).unwrap();
        fs::write(p.join("sub/a-copy.bin"), vec![7u8; 200_000]).unwrap();
        // same size and same first 64 KiB, different tail: must NOT group
        let mut tail = vec![7u8; 200_000];
        tail[199_999] = 8;
        fs::write(p.join("almost.bin"), tail).unwrap();
        fs::write(p.join("empty1"), "").unwrap();
        fs::write(p.join("empty2"), "").unwrap();
        let g = find_duplicates(&[p]).unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].paths.len(), 2);
        assert_eq!(g[0].size, 200_000);
    }

    #[cfg(unix)]
    #[test]
    fn hard_links_and_symlinks_are_not_duplicates() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        fs::write(p.join("x"), "data").unwrap();
        fs::hard_link(p.join("x"), p.join("x-hard")).unwrap();
        std::os::unix::fs::symlink(p.join("x"), p.join("x-soft")).unwrap();
        assert!(find_duplicates(&[p]).unwrap().is_empty());
    }
}
