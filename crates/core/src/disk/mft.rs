//! NTFS $MFT reader. Parses records from any `Read + Seek` (a raw volume on Windows, or a test image).
//! Opening `\\.\C:` needs Administrator; that happens only in the elevated helper (see ARCHITECTURE §1).
use super::tree::{Tree, TreeBuilder, NO_PARENT};
use crate::error::{AppError, Result};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};

const ROOT_RECORD: u64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MftEntry {
    pub record: u64,
    pub parent: u64,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub alloc: u64,
}

fn u16le(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64le(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

/// Applies the update-sequence fixup in place. Returns false if the record is torn or malformed.
fn fixup(rec: &mut [u8], sector: usize) -> bool {
    let (off, count) = (u16le(rec, 4) as usize, u16le(rec, 6) as usize);
    if count < 2 || off + count * 2 > rec.len() || (count - 1) * sector != rec.len() {
        return false;
    }
    let usn = [rec[off], rec[off + 1]];
    for i in 1..count {
        let end = i * sector;
        if end > rec.len() || rec[end - 2..end] != usn {
            return false;
        }
        let orig = [rec[off + i * 2], rec[off + i * 2 + 1]];
        rec[end - 2..end].copy_from_slice(&orig);
    }
    true
}

/// A decoded `$DATA` attribute location, for reading the MFT's own extents.
struct Data {
    real: u64,
    alloc: u64,
    runs: Vec<(u64, u64)>, // (start cluster, cluster count)
}

fn parse_runs(b: &[u8]) -> Vec<(u64, u64)> {
    let (mut out, mut i, mut lcn) = (Vec::new(), 0usize, 0i64);
    while i < b.len() && b[i] != 0 {
        let (ls, os) = ((b[i] & 0x0F) as usize, (b[i] >> 4) as usize);
        i += 1;
        if ls == 0 || i + ls + os > b.len() {
            break;
        }
        let len = b[i..i + ls].iter().rev().fold(0u64, |a, &x| (a << 8) | x as u64);
        i += ls;
        if os == 0 {
            // sparse run: no clusters on disk
            out.push((u64::MAX, len));
            continue;
        }
        let mut delta = b[i..i + os].iter().rev().fold(0i64, |a, &x| (a << 8) | x as i64);
        if b[i + os - 1] & 0x80 != 0 {
            delta -= 1i64 << (8 * os); // sign-extend
        }
        i += os;
        lcn += delta;
        out.push((lcn as u64, len));
    }
    out
}

fn attrs(rec: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    let mut off = u16le(rec, 0x14) as usize;
    std::iter::from_fn(move || {
        if off + 8 > rec.len() {
            return None;
        }
        let (ty, len) = (u32le(rec, off), u32le(rec, off + 4) as usize);
        if ty == 0xFFFF_FFFF || len < 0x10 || off + len > rec.len() {
            return None;
        }
        let a = &rec[off..off + len];
        off += len;
        Some((ty, a))
    })
}

fn unnamed_data(a: &[u8]) -> Option<Data> {
    if a[9] != 0 {
        return None; // named stream
    }
    if a[8] == 0 {
        let n = u32le(a, 0x10) as u64;
        return Some(Data { real: n, alloc: n, runs: vec![] });
    }
    let ro = u16le(a, 0x20) as usize;
    Some(Data { real: u64le(a, 0x30), alloc: u64le(a, 0x28), runs: parse_runs(a.get(ro..)?) })
}

/// Parses one fixed-up FILE record. Returns None for unused, extension or malformed records.
pub fn parse_record(rec: &mut [u8], record: u64, sector: usize) -> Option<MftEntry> {
    parse_inner(rec, record, sector).map(|(e, _)| e)
}

fn parse_inner(rec: &mut [u8], record: u64, sector: usize) -> Option<(MftEntry, Option<Data>)> {
    if rec.len() < 0x38 || &rec[0..4] != b"FILE" || !fixup(rec, sector) {
        return None;
    }
    let flags = u16le(rec, 0x16);
    if flags & 1 == 0 || u64le(rec, 0x20) != 0 {
        return None; // deleted, or an extension record of another file
    }
    let (mut name, mut parent, mut ns_rank, mut data) = (None, 0u64, 0u8, None);
    for (ty, a) in attrs(rec) {
        match ty {
            0x30 if a[8] == 0 => {
                let c = &a[u16le(a, 0x14) as usize..];
                if c.len() < 0x42 {
                    continue;
                }
                let (nlen, ns) = (c[0x40] as usize, c[0x41]);
                let rank = match ns { 1 | 3 => 3, 0 => 2, _ => 1 }; // prefer Win32, then POSIX, then DOS 8.3
                if rank > ns_rank && c.len() >= 0x42 + nlen * 2 {
                    let u: Vec<u16> = (0..nlen).map(|i| u16le(c, 0x42 + i * 2)).collect();
                    name = Some(String::from_utf16_lossy(&u));
                    parent = u64le(c, 0) & 0x0000_FFFF_FFFF_FFFF;
                    ns_rank = rank;
                }
            }
            0x80 if data.is_none() => data = unnamed_data(a),
            _ => {}
        }
    }
    let is_dir = flags & 2 != 0;
    let (size, alloc) = if is_dir { (0, 0) } else { data.as_ref().map_or((0, 0), |d| (d.real, d.alloc)) };
    Some((MftEntry { record, parent, name: name?, is_dir, size, alloc }, data))
}

/// Reads the whole MFT of an NTFS volume image and builds a size tree.
pub fn read_volume<R: Read + Seek>(r: &mut R) -> Result<Tree> {
    let mut boot = [0u8; 512];
    r.seek(SeekFrom::Start(0))?;
    r.read_exact(&mut boot)?;
    if &boot[3..11] != b"NTFS    " {
        return Err(AppError::new("not_ntfs", "volume is not NTFS"));
    }
    let sector = u16le(&boot, 0x0B) as usize;
    let cluster = sector as u64 * boot[0x0D] as u64;
    let rec_size = match boot[0x40] as i8 {
        n if n > 0 => n as u64 * cluster,
        n => 1u64 << (-(n as i32)),
    } as usize;
    if sector == 0 || cluster == 0 || rec_size < 0x38 || rec_size > 1 << 16 {
        return Err(AppError::new("bad_boot", "unusable NTFS boot sector"));
    }
    let mft_off = u64le(&boot, 0x30) * cluster;

    let mut rec0 = vec![0u8; rec_size];
    r.seek(SeekFrom::Start(mft_off))?;
    r.read_exact(&mut rec0)?;
    let (_, data) = parse_inner(&mut rec0, 0, sector)
        .ok_or_else(|| AppError::new("bad_mft", "cannot parse $MFT record"))?;
    let data = data.ok_or_else(|| AppError::new("bad_mft", "$MFT has no $DATA"))?;

    let mut entries = HashMap::new();
    let (mut record_no, mut remaining) = (0u64, data.real);
    let mut buf = vec![0u8; rec_size];
    'runs: for (lcn, clusters) in data.runs {
        if lcn == u64::MAX {
            record_no += clusters * cluster / rec_size as u64;
            continue;
        }
        r.seek(SeekFrom::Start(lcn * cluster))?;
        for _ in 0..(clusters * cluster / rec_size as u64) {
            if remaining < rec_size as u64 {
                break 'runs;
            }
            r.read_exact(&mut buf)?;
            if let Some(e) = parse_record(&mut buf, record_no, sector) {
                entries.insert(record_no, e);
            }
            record_no += 1;
            remaining -= rec_size as u64;
        }
    }
    Ok(build_tree(entries))
}

/// Builds the tree from parsed entries by walking down from the root record. Orphans are dropped.
pub fn build_tree(entries: HashMap<u64, MftEntry>) -> Tree {
    let mut kids: HashMap<u64, Vec<u64>> = HashMap::new();
    for e in entries.values() {
        if e.record > 15 {
            // records 0-15 are NTFS metafiles
            kids.entry(e.parent).or_default().push(e.record);
        }
    }
    for v in kids.values_mut() {
        v.sort_unstable();
    }
    let mut b = TreeBuilder::new();
    if !entries.contains_key(&ROOT_RECORD) {
        return b.finish();
    }
    let root_id = b.add(NO_PARENT, "\\", 0, 0, true);
    let mut stack = vec![(ROOT_RECORD, root_id)];
    while let Some((rec, id)) = stack.pop() {
        for &k in kids.get(&rec).into_iter().flatten() {
            let e = &entries[&k];
            let nid = b.add(id, &e.name, e.size, e.alloc, e.is_dir);
            if e.is_dir {
                stack.push((k, nid));
            }
        }
    }
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const SECTOR: usize = 512;
    const REC: usize = 1024;

    fn pad8(v: &mut Vec<u8>) {
        while v.len() % 8 != 0 {
            v.push(0);
        }
    }
    fn attr_header(ty: u32, non_res: u8) -> Vec<u8> {
        let mut a = vec![0u8; 0x10];
        a[0..4].copy_from_slice(&ty.to_le_bytes());
        a[8] = non_res;
        a
    }
    fn filename(parent: u64, name: &str, ns: u8) -> Vec<u8> {
        let u: Vec<u8> = name.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        let mut c = vec![0u8; 0x42];
        c[0..8].copy_from_slice(&parent.to_le_bytes());
        c[0x40] = name.encode_utf16().count() as u8;
        c[0x41] = ns;
        c.extend(u);
        let mut a = attr_header(0x30, 0);
        a.extend([0u8; 8]);
        a[0x10..0x14].copy_from_slice(&(c.len() as u32).to_le_bytes());
        a[0x14..0x16].copy_from_slice(&0x18u16.to_le_bytes());
        a.extend(c);
        pad8(&mut a);
        let l = a.len() as u32;
        a[4..8].copy_from_slice(&l.to_le_bytes());
        a
    }
    fn data_resident(bytes: &[u8]) -> Vec<u8> {
        let mut a = attr_header(0x80, 0);
        a.extend([0u8; 8]);
        a[0x10..0x14].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        a[0x14..0x16].copy_from_slice(&0x18u16.to_le_bytes());
        a.extend(bytes);
        pad8(&mut a);
        let l = a.len() as u32;
        a[4..8].copy_from_slice(&l.to_le_bytes());
        a
    }
    fn data_nonres(real: u64, alloc: u64, runs: &[u8]) -> Vec<u8> {
        let mut a = attr_header(0x80, 1);
        a.resize(0x40, 0);
        a[0x20..0x22].copy_from_slice(&0x40u16.to_le_bytes());
        a[0x28..0x30].copy_from_slice(&alloc.to_le_bytes());
        a[0x30..0x38].copy_from_slice(&real.to_le_bytes());
        a.extend(runs);
        pad8(&mut a);
        let l = a.len() as u32;
        a[4..8].copy_from_slice(&l.to_le_bytes());
        a
    }
    /// Builds a 1024-byte FILE record with a valid update sequence array.
    fn record(flags: u16, base: u64, attrs: &[Vec<u8>]) -> Vec<u8> {
        let mut r = vec![0u8; REC];
        r[0..4].copy_from_slice(b"FILE");
        r[4..6].copy_from_slice(&0x30u16.to_le_bytes());
        r[6..8].copy_from_slice(&3u16.to_le_bytes());
        r[0x14..0x16].copy_from_slice(&0x38u16.to_le_bytes());
        r[0x16..0x18].copy_from_slice(&flags.to_le_bytes());
        r[0x20..0x28].copy_from_slice(&base.to_le_bytes());
        let mut off = 0x38;
        for a in attrs {
            r[off..off + a.len()].copy_from_slice(a);
            off += a.len();
        }
        r[off..off + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        let usn = [0x01, 0x00];
        r[0x30..0x32].copy_from_slice(&usn);
        for i in 1..3 {
            let end = i * SECTOR;
            let (a, b) = (r[end - 2], r[end - 1]);
            r[0x30 + i * 2] = a;
            r[0x30 + i * 2 + 1] = b;
            r[end - 2..end].copy_from_slice(&usn);
        }
        r
    }

    #[test]
    fn decodes_run_lists_with_negative_delta() {
        // run 1: 2 clusters at LCN 0x10; run 2: 3 clusters at delta -4 => LCN 0x0C; then a sparse run of 5
        let runs = [0x11, 0x02, 0x10, 0x11, 0x03, 0xFC, 0x01, 0x05, 0x00];
        assert_eq!(parse_runs(&runs), vec![(0x10, 2), (0x0C, 3), (u64::MAX, 5)]);
    }

    #[test]
    fn parses_file_record_and_prefers_win32_name() {
        let mut r = record(1, 0, &[filename(5, "LONGNA~1.TXT", 2), filename(5, "long name.txt", 1), data_resident(&[7u8; 24])]);
        let e = parse_record(&mut r, 9, SECTOR).unwrap();
        assert_eq!((e.name.as_str(), e.parent, e.size, e.is_dir), ("long name.txt", 5, 24, false));
    }

    #[test]
    fn rejects_unused_extension_and_torn_records() {
        let mut dead = record(0, 0, &[filename(5, "x", 1)]);
        assert!(parse_record(&mut dead, 1, SECTOR).is_none());
        let mut ext = record(1, 99, &[filename(5, "x", 1)]);
        assert!(parse_record(&mut ext, 1, SECTOR).is_none());
        let mut torn = record(1, 0, &[filename(5, "x", 1)]);
        torn[SECTOR - 2] = 0xEE;
        assert!(parse_record(&mut torn, 1, SECTOR).is_none());
        assert!(parse_record(&mut vec![0u8; REC], 1, SECTOR).is_none());
    }

    #[test]
    fn reads_synthetic_volume() {
        // boot sector, MFT at cluster 4 (cluster = 4096 bytes), 24 records = 6 clusters
        let mut img = vec![0u8; 4096 * 12];
        img[3..11].copy_from_slice(b"NTFS    ");
        img[0x0B..0x0D].copy_from_slice(&(SECTOR as u16).to_le_bytes());
        img[0x0D] = 8;
        img[0x30..0x38].copy_from_slice(&4u64.to_le_bytes());
        img[0x40] = 0xF6; // -10 => 1024-byte records
        let mut recs: Vec<Vec<u8>> = vec![vec![0u8; REC]; 24];
        recs[0] = record(1, 0, &[filename(5, "$MFT", 3), data_nonres(24 * 1024, 6 * 4096, &[0x11, 0x06, 0x04, 0x00])]);
        recs[5] = record(3, 0, &[filename(5, ".", 3)]); // root
        recs[16] = record(3, 0, &[filename(5, "Users", 3)]);
        recs[17] = record(1, 0, &[filename(16, "a.bin", 3), data_nonres(1000, 4096, &[0x11, 0x01, 0x20, 0x00])]);
        recs[18] = record(1, 0, &[filename(16, "b.txt", 3), data_resident(&[1u8; 24])]);
        recs[19] = record(0, 0, &[filename(16, "deleted.tmp", 3)]);
        recs[20] = record(1, 0, &[filename(5, "big.iso", 3), data_nonres(5000, 8192, &[0x11, 0x02, 0x30, 0x00])]);
        recs[21] = record(1, 0, &[filename(77, "orphan.dat", 3), data_resident(&[1u8; 9])]);
        for (i, r) in recs.iter().enumerate() {
            img[4 * 4096 + i * REC..4 * 4096 + (i + 1) * REC].copy_from_slice(r);
        }
        let t = read_volume(&mut Cursor::new(img)).unwrap();
        assert_eq!(t.nodes[0].size, 1000 + 24 + 5000, "orphan and deleted files excluded");
        assert_eq!(t.nodes[0].alloc, 4096 + 24 + 8192);
        assert_eq!(t.ext["iso"].bytes, 5000);
        let users = t.children(0).find(|&i| t.name(i) == "Users").unwrap();
        assert_eq!(t.nodes[users as usize].size, 1024);
    }

    #[test]
    fn rejects_non_ntfs() {
        assert_eq!(read_volume(&mut Cursor::new(vec![0u8; 4096])).unwrap_err().code, "not_ntfs");
    }
}
