use crate::error::{AppError, Result};
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

fn overwrite(f: &mut fs::File, len: u64, passes: u32) -> std::io::Result<()> {
    let mut buf = vec![0u8; 1 << 16];
    let mut x: u64 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1;
    for pass in 0..passes.max(1) {
        f.seek(SeekFrom::Start(0))?;
        let mut left = len;
        while left > 0 {
            match pass % 3 {
                0 => buf.fill(0x00),
                1 => buf.fill(0xFF),
                _ => buf.iter_mut().for_each(|b| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    *b = x as u8;
                }),
            }
            let n = left.min(buf.len() as u64) as usize;
            f.write_all(&buf[..n])?;
            left -= n as u64;
        }
        f.sync_all()?;
    }
    Ok(())
}

/// Overwrites a regular file `passes` times (zeros, ones, then pseudo-random), truncates it, and deletes it.
/// Not reliable on SSDs or flash (wear levelling, TRIM). The UI must say so (SPEC §4.7).
pub fn shred(path: &Path, passes: u32) -> Result<()> {
    let m = fs::symlink_metadata(path)?;
    if !m.is_file() {
        return Err(AppError::new("not_a_file", "only regular files can be shredded").at(path));
    }
    let mut f = OpenOptions::new().write(true).open(path)?;
    overwrite(&mut f, m.len(), passes)?;
    f.set_len(0)?;
    drop(f);
    fs::remove_file(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overwritten(passes: u32) -> Vec<u8> {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f");
        fs::write(&p, vec![b'S'; 150_000]).unwrap();
        let mut f = OpenOptions::new().write(true).open(&p).unwrap();
        overwrite(&mut f, 150_000, passes).unwrap();
        fs::read(&p).unwrap()
    }

    #[test]
    fn passes_leave_expected_pattern_over_whole_file() {
        let one = overwritten(1);
        assert_eq!(one.len(), 150_000);
        assert!(one.iter().all(|&b| b == 0x00), "pass 1 is zeros");
        assert!(overwritten(2).iter().all(|&b| b == 0xFF), "pass 2 is ones");
        let rnd = overwritten(3);
        assert!(!rnd.contains(&b'S') || rnd.iter().filter(|&&b| b == b'S').count() < 1000, "pass 3 is random, original data gone");
    }

    #[test]
    fn deletes_file_and_rejects_non_files() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a");
        fs::write(&f, "x").unwrap();
        shred(&f, 3).unwrap();
        assert!(!f.exists());
        assert_eq!(shred(d.path(), 1).unwrap_err().code, "not_a_file");
        assert!(shred(&d.path().join("missing"), 1).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlink() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("target");
        fs::write(&t, "keep").unwrap();
        std::os::unix::fs::symlink(&t, d.path().join("l")).unwrap();
        assert_eq!(shred(&d.path().join("l"), 1).unwrap_err().code, "not_a_file");
        assert_eq!(fs::read_to_string(&t).unwrap(), "keep");
    }
}
