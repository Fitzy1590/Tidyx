use crate::error::Result;
use serde::Serialize;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Serialize, serde::Deserialize)]
pub struct Bench {
    pub seq_write_mbps: f64,
    pub seq_read_mbps: f64,
    pub rand4k_read_iops: f64,
    pub rand4k_write_iops: f64,
    /// Reads may be served from the OS page cache. Treat results as approximate.
    pub approximate: bool,
}

fn rate(bytes: f64, t: Instant) -> f64 {
    bytes / t.elapsed().as_secs_f64().max(1e-9)
}

/// Sequential 1 MiB blocks plus random 4 KiB operations on a scratch file in `dir` (removed afterwards).
pub fn bench(dir: &Path, size_mb: u64, rand_ops: u32) -> Result<Bench> {
    let path = dir.join(".tidyx-speedtest.tmp");
    let r = run(&path, size_mb.max(1), rand_ops.max(1));
    let _ = std::fs::remove_file(&path);
    r
}

fn run(path: &Path, size_mb: u64, ops: u32) -> Result<Bench> {
    let block = vec![0xA5u8; 1 << 20];
    let t = Instant::now();
    let mut f = File::create(path)?;
    for _ in 0..size_mb {
        f.write_all(&block)?;
    }
    f.sync_all()?;
    let seq_write = rate((size_mb << 20) as f64, t) / 1e6;
    let t = Instant::now();
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; 1 << 20];
    while f.read(&mut buf)? > 0 {}
    let seq_read = rate((size_mb << 20) as f64, t) / 1e6;
    let span = (size_mb << 20) / 4096;
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % span) * 4096
    };
    let mut small = [0u8; 4096];
    let t = Instant::now();
    let mut f = File::open(path)?;
    for _ in 0..ops {
        f.seek(SeekFrom::Start(next()))?;
        f.read_exact(&mut small)?;
    }
    let rr = rate(ops as f64, t);
    let t = Instant::now();
    let mut f = OpenOptions::new().write(true).open(path)?;
    for _ in 0..ops {
        f.seek(SeekFrom::Start(next()))?;
        f.write_all(&small)?;
    }
    f.sync_all()?;
    let rw = rate(ops as f64, t);
    Ok(Bench { seq_write_mbps: seq_write, seq_read_mbps: seq_read, rand4k_read_iops: rr, rand4k_write_iops: rw, approximate: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_positive_numbers_and_cleans_up() {
        let d = tempfile::tempdir().unwrap();
        let b = bench(d.path(), 2, 50).unwrap();
        assert!(b.seq_write_mbps > 0.0 && b.seq_read_mbps > 0.0 && b.rand4k_read_iops > 0.0 && b.rand4k_write_iops > 0.0);
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0, "scratch file removed");
    }
}
