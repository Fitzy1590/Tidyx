use super::{iso, safe_join};
use crate::error::{AppError, Result};
use flate2::read::GzDecoder;
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Format {
    Zip,
    SevenZ,
    Rar,
    Tar,
    TarGz,
    Gz,
    Iso,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Item {
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct Report {
    pub files: u64,
    pub bytes: u64,
    /// Symlink and hard-link entries are never extracted.
    pub skipped_links: u64,
}

/// Identifies a format from file content, not the extension.
pub fn detect(path: &Path) -> Result<Format> {
    let mut f = File::open(path)?;
    let mut h = [0u8; 8];
    let n = f.read(&mut h)?;
    let h = &h[..n];
    if h.starts_with(b"PK\x03\x04") || h.starts_with(b"PK\x05\x06") {
        return Ok(Format::Zip);
    }
    if h.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        return Ok(Format::SevenZ);
    }
    if h.starts_with(b"Rar!\x1A\x07") {
        return Ok(Format::Rar);
    }
    if h.starts_with(&[0x1F, 0x8B]) {
        let mut first = [0u8; 512];
        let got = GzDecoder::new(File::open(path)?).read(&mut first).unwrap_or(0);
        return Ok(if got == 512 && &first[257..262] == b"ustar" { Format::TarGz } else { Format::Gz });
    }
    f.seek(SeekFrom::Start(257))?;
    let mut m = [0u8; 5];
    if f.read_exact(&mut m).is_ok() && &m == b"ustar" {
        return Ok(Format::Tar);
    }
    if iso::is_iso(&mut f) {
        return Ok(Format::Iso);
    }
    Err(AppError::new("unsupported", "not a supported archive").at(path))
}

fn err(code: &'static str, e: impl std::fmt::Display, p: &Path) -> AppError {
    AppError::new(code, e.to_string()).at(p)
}

fn tar_list(r: &mut dyn Read) -> Result<Vec<Item>> {
    let mut out = Vec::new();
    for e in tar::Archive::new(r).entries()? {
        let e = e?;
        out.push(Item { path: e.path()?.to_string_lossy().into_owned(), size: e.size(), is_dir: e.header().entry_type().is_dir() });
    }
    Ok(out)
}

fn gz_name(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into())
}

fn sevenz_pw(pw: Option<&str>) -> sevenz_rust::Password {
    pw.map(sevenz_rust::Password::from).unwrap_or_else(sevenz_rust::Password::empty)
}

/// Lists entries without extracting.
pub fn list(path: &Path, password: Option<&str>) -> Result<(Format, Vec<Item>)> {
    let fmt = detect(path)?;
    let mut out = Vec::new();
    match fmt {
        Format::Zip => {
            let mut z = zip::ZipArchive::new(BufReader::new(File::open(path)?)).map_err(|e| err("zip", e, path))?;
            for i in 0..z.len() {
                let f = z.by_index_raw(i).map_err(|e| err("zip", e, path))?;
                out.push(Item { path: f.name().to_owned(), size: f.size(), is_dir: f.is_dir() });
            }
        }
        Format::SevenZ => {
            let r = sevenz_rust::SevenZReader::open(path, sevenz_pw(password)).map_err(|e| err("7z", e, path))?;
            for f in &r.archive().files {
                out.push(Item { path: f.name().to_owned(), size: f.size(), is_dir: f.is_directory() });
            }
        }
        Format::Rar => {
            let ar = match password {
                Some(p) => unrar::Archive::with_password(path, p),
                None => unrar::Archive::new(path),
            };
            for h in ar.open_for_listing().map_err(|e| err("rar", e, path))? {
                let h = h.map_err(|e| err("rar", e, path))?;
                out.push(Item { path: h.filename.to_string_lossy().into_owned(), size: h.unpacked_size, is_dir: h.is_directory() });
            }
        }
        Format::Tar | Format::TarGz => {
            let f = BufReader::new(File::open(path)?);
            out = if fmt == Format::Tar { tar_list(&mut { f })? } else { tar_list(&mut GzDecoder::new(f))? };
        }
        Format::Gz => {
            // ISIZE trailer: uncompressed size mod 2^32
            let mut f = File::open(path)?;
            f.seek(SeekFrom::End(-4))?;
            let mut b = [0u8; 4];
            f.read_exact(&mut b)?;
            out.push(Item { path: gz_name(path), size: u32::from_le_bytes(b) as u64, is_dir: false });
        }
        Format::Iso => {
            let mut f = File::open(path)?;
            for e in iso::entries(&mut f)? {
                out.push(Item { path: e.path, size: e.size as u64, is_dir: e.is_dir });
            }
        }
    }
    Ok((fmt, out))
}

fn write_file(target: &Path, src: &mut dyn Read, rep: &mut Report) -> Result<()> {
    if let Some(p) = target.parent() {
        fs::create_dir_all(p)?;
    }
    if fs::symlink_metadata(target).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
        return Err(AppError::new("unsafe_path", "refusing to write through a symlink").at(target));
    }
    let n = io::copy(src, &mut File::create(target)?)?;
    rep.files += 1;
    rep.bytes += n;
    Ok(())
}

/// Extracts into `dest`. Aborts before writing anything if any entry path is unsafe.
pub fn extract(path: &Path, dest: &Path, password: Option<&str>) -> Result<Report> {
    let (fmt, items) = list(path, password)?;
    for it in &items {
        if safe_join(dest, &it.path).is_none() {
            return Err(AppError::new("unsafe_path", format!("entry escapes destination: {}", it.path)).at(path));
        }
    }
    fs::create_dir_all(dest)?;
    let mut rep = Report::default();
    let target = |p: &str| safe_join(dest, p).expect("validated above");
    match fmt {
        Format::Zip => {
            let mut z = zip::ZipArchive::new(BufReader::new(File::open(path)?)).map_err(|e| err("zip", e, path))?;
            for i in 0..z.len() {
                let mut f = match password {
                    Some(p) => z.by_index_decrypt(i, p.as_bytes()).map_err(|e| err("zip", e, path))?,
                    None => z.by_index(i).map_err(|e| err("zip", e, path))?,
                };
                let t = target(f.name());
                if f.is_dir() {
                    fs::create_dir_all(&t)?;
                } else if f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
                    rep.skipped_links += 1;
                } else {
                    write_file(&t, &mut f, &mut rep)?;
                }
            }
        }
        Format::SevenZ => {
            let mut r = sevenz_rust::SevenZReader::open(path, sevenz_pw(password)).map_err(|e| err("7z", e, path))?;
            r.for_each_entries(|e, rd| {
                let t = target(e.name());
                if e.is_directory() {
                    fs::create_dir_all(&t)?;
                } else {
                    write_file(&t, rd, &mut rep).map_err(|x| sevenz_rust::Error::other(x.to_string()))?;
                }
                Ok(true)
            })
            .map_err(|e| err("7z", e, path))?;
        }
        Format::Rar => {
            let ar = match password {
                Some(p) => unrar::Archive::with_password(path, p),
                None => unrar::Archive::new(path),
            };
            let mut cur = ar.open_for_processing().map_err(|e| err("rar", e, path))?;
            while let Some(h) = cur.read_header().map_err(|e| err("rar", e, path))? {
                let name = h.entry().filename.to_string_lossy().into_owned();
                let t = target(&name);
                cur = if h.entry().is_directory() {
                    fs::create_dir_all(&t)?;
                    h.skip().map_err(|e| err("rar", e, path))?
                } else {
                    if let Some(p) = t.parent() {
                        fs::create_dir_all(p)?;
                    }
                    let size = h.entry().unpacked_size;
                    let next = h.extract_to(&t).map_err(|e| err("rar", e, path))?;
                    rep.files += 1;
                    rep.bytes += size;
                    next
                };
            }
        }
        Format::Tar | Format::TarGz => {
            let f = BufReader::new(File::open(path)?);
            let mut go = |r: &mut dyn Read| -> Result<()> {
                let mut a = tar::Archive::new(r);
                for e in a.entries()? {
                    let mut e = e?;
                    let ty = e.header().entry_type();
                    let t = target(&e.path()?.to_string_lossy());
                    if ty.is_dir() {
                        fs::create_dir_all(&t)?;
                    } else if ty.is_symlink() || ty.is_hard_link() {
                        rep.skipped_links += 1;
                    } else if ty.is_file() {
                        write_file(&t, &mut e, &mut rep)?;
                    }
                }
                Ok(())
            };
            if fmt == Format::Tar { go(&mut { f })? } else { go(&mut GzDecoder::new(f))? }
        }
        Format::Gz => {
            let t = target(&gz_name(path));
            write_file(&t, &mut GzDecoder::new(BufReader::new(File::open(path)?)), &mut rep)?;
        }
        Format::Iso => {
            let mut f = File::open(path)?;
            for e in iso::entries(&mut f)? {
                let t = target(&e.path);
                if e.is_dir {
                    fs::create_dir_all(&t)?;
                } else {
                    if let Some(p) = t.parent() {
                        fs::create_dir_all(p)?;
                    }
                    let n = iso::copy_entry(&mut f, &e, &mut File::create(&t)?)?;
                    rep.files += 1;
                    rep.bytes += n;
                }
            }
        }
    }
    Ok(rep)
}
