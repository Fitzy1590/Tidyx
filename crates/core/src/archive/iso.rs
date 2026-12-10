//! Minimal ISO 9660 reader (primary volume descriptor, no Joliet or Rock Ridge: names are the 8.3 uppercase form).
use crate::error::{AppError, Result};
use std::io::{Read, Seek, SeekFrom};

const SECTOR: u64 = 2048;

pub struct IsoEntry {
    pub path: String,
    pub lba: u32,
    pub size: u32,
    pub is_dir: bool,
}

fn rd<R: Read + Seek>(r: &mut R, off: u64, len: usize) -> Result<Vec<u8>> {
    let mut b = vec![0u8; len];
    r.seek(SeekFrom::Start(off))?;
    r.read_exact(&mut b)?;
    Ok(b)
}

pub fn is_iso<R: Read + Seek>(r: &mut R) -> bool {
    rd(r, 16 * SECTOR, 7).map(|b| &b[1..6] == b"CD001").unwrap_or(false)
}

pub fn entries<R: Read + Seek>(r: &mut R) -> Result<Vec<IsoEntry>> {
    let pvd = rd(r, 16 * SECTOR, SECTOR as usize)?;
    if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
        return Err(AppError::new("bad_iso", "no primary volume descriptor"));
    }
    let root = &pvd[156..190];
    let mut out = Vec::new();
    walk(r, u32::from_le_bytes(root[2..6].try_into().unwrap()), u32::from_le_bytes(root[10..14].try_into().unwrap()), "", &mut out, 0)?;
    Ok(out)
}

fn walk<R: Read + Seek>(r: &mut R, lba: u32, size: u32, prefix: &str, out: &mut Vec<IsoEntry>, depth: u32) -> Result<()> {
    if depth > 32 {
        return Err(AppError::new("bad_iso", "directory nesting too deep"));
    }
    let data = rd(r, lba as u64 * SECTOR, size as usize)?;
    let mut i = 0usize;
    while i < data.len() {
        let len = data[i] as usize;
        if len == 0 {
            i = (i / SECTOR as usize + 1) * SECTOR as usize; // records never span sectors
            continue;
        }
        if i + len > data.len() || len < 34 {
            return Err(AppError::new("bad_iso", "corrupt directory record"));
        }
        let rec = &data[i..i + len];
        i += len;
        let nlen = rec[32] as usize;
        if 33 + nlen > len {
            return Err(AppError::new("bad_iso", "corrupt directory record"));
        }
        let raw = &rec[33..33 + nlen];
        if raw == [0] || raw == [1] {
            continue; // "." and ".."
        }
        let mut name = String::from_utf8_lossy(raw).into_owned();
        if let Some((n, _ver)) = name.rsplit_once(';') {
            name = n.to_owned();
        }
        let name = name.trim_end_matches('.').to_owned();
        let is_dir = rec[25] & 2 != 0;
        let (elba, esize) = (u32::from_le_bytes(rec[2..6].try_into().unwrap()), u32::from_le_bytes(rec[10..14].try_into().unwrap()));
        let path = format!("{prefix}{name}");
        out.push(IsoEntry { path: path.clone(), lba: elba, size: esize, is_dir });
        if is_dir {
            walk(r, elba, esize, &format!("{path}/"), out, depth + 1)?;
        }
    }
    Ok(())
}

pub fn copy_entry<R: Read + Seek, W: std::io::Write>(r: &mut R, e: &IsoEntry, w: &mut W) -> Result<u64> {
    r.seek(SeekFrom::Start(e.lba as u64 * SECTOR))?;
    Ok(std::io::copy(&mut r.take(e.size as u64), w)?)
}
