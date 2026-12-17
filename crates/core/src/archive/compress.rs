//! ZIP creation. Never follows symlinks; never overwrites an existing archive.
use super::Report;
use crate::error::{AppError, Result};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use zip::{write::SimpleFileOptions, ZipWriter};

/// `<base>.zip` inside `dest_dir`, or `<base> (2).zip` and so on if taken.
pub fn free_zip_path(dest_dir: &Path, base: &str) -> PathBuf {
    let mut p = dest_dir.join(format!("{base}.zip"));
    let mut n = 2;
    while p.exists() {
        p = dest_dir.join(format!("{base} ({n}).zip"));
        n += 1;
    }
    p
}

fn add(w: &mut ZipWriter<File>, path: &Path, name: &str, out: &Path, rep: &mut Report) -> Result<()> {
    let m = std::fs::symlink_metadata(path)?;
    let o = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    if m.file_type().is_symlink() {
        rep.skipped_links += 1;
    } else if m.is_dir() {
        w.add_directory(format!("{name}/"), o).map_err(|e| AppError::new("zip", e.to_string()))?;
        for e in std::fs::read_dir(path)? {
            let e = e?;
            add(w, &e.path(), &format!("{name}/{}", e.file_name().to_string_lossy()), out, rep)?;
        }
    } else if path != out {
        w.start_file(name, o).map_err(|e| AppError::new("zip", e.to_string()))?;
        rep.bytes += std::io::copy(&mut File::open(path)?, w)?;
        rep.files += 1;
    }
    Ok(())
}

/// Zips `srcs` (files or folders) into `dest_dir/<base>.zip`. Returns the archive path.
pub fn compress_zip(srcs: &[PathBuf], dest_dir: &Path, base: &str) -> Result<(PathBuf, Report)> {
    std::fs::create_dir_all(dest_dir)?;
    let out = free_zip_path(dest_dir, base);
    let mut w = ZipWriter::new(File::create_new(&out)?);
    let mut rep = Report { files: 0, bytes: 0, skipped_links: 0 };
    let res = srcs.iter().try_for_each(|s| {
        let name = s.file_name().ok_or_else(|| AppError::new("path", "no file name").at(s))?.to_string_lossy().into_owned();
        add(&mut w, s, &name, &out, &mut rep)
    });
    let res = res.and_then(|_| w.finish().map(|mut f| f.flush()).map_err(|e| AppError::new("zip", e.to_string())).map(|_| ()));
    if res.is_err() {
        let _ = std::fs::remove_file(&out); // no half-written archive
    }
    res.map(|_| (out, rep))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn zips_to_chosen_dest_and_roundtrips() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("proj");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("a.txt"), "hello").unwrap();
        fs::write(src.join("sub/b.txt"), "world").unwrap();
        let dest = d.path().join("out/here");
        let (zip, rep) = compress_zip(&[src], &dest, "proj").unwrap();
        assert_eq!(zip, dest.join("proj.zip"));
        assert_eq!((rep.files, rep.bytes), (2, 10));
        let (_, items) = super::super::list(&zip, None).unwrap();
        assert!(items.iter().any(|i| i.path.ends_with("sub/b.txt")));
    }

    #[test]
    fn never_overwrites() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f.txt");
        fs::write(&f, "x").unwrap();
        let (a, _) = compress_zip(&[f.clone()], d.path(), "f").unwrap();
        let (b, _) = compress_zip(&[f], d.path(), "f").unwrap();
        assert_ne!(a, b);
        assert!(b.ends_with("f (2).zip"));
    }
}
