use crate::error::Result;
use serde::Serialize;
use std::io::{Read, Write};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RemoteEntry {
    pub name: String,
    pub is_dir: bool,
    /// ADB sync v1 reports 32-bit sizes: files of 4 GiB or more show a truncated value.
    pub size: u64,
    pub modified: u32,
}

pub trait RemoteFs {
    /// Entries of one folder, without `.` and `..`.
    fn list(&self, path: &str) -> Result<Vec<RemoteEntry>>;
    fn pull(&self, path: &str, out: &mut dyn Write) -> Result<()>;
    fn push(&self, input: &mut dyn Read, path: &str) -> Result<()>;
    fn mkdir_p(&self, path: &str) -> Result<()>;
}

pub fn remote_join(dir: &str, name: &str) -> String {
    format!("{}/{}", dir.trim_end_matches('/'), name)
}

/// Remote names are untrusted. Returns None when the name cannot be created safely on Windows or Unix.
pub fn sanitize_name(name: &str) -> Option<&str> {
    let bad_char = |c: char| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    let ok = !name.is_empty() && name != "." && name != ".." && !name.chars().any(bad_char) && !name.ends_with([' ', '.']) && !reserved;
    ok.then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for bad in ["", ".", "..", "a/b", "a\\b", "x:y", "con", "NUL.txt", "com1", "LPT9.log", "trail.", "trail ", "a\0b", "q?"] {
            assert!(sanitize_name(bad).is_none(), "{bad:?}");
        }
        for ok in ["IMG_0001.jpg", "Movie (2024).mkv", "日本語.txt", ".hidden", "com10"] {
            assert!(sanitize_name(ok).is_some(), "{ok:?}");
        }
        assert_eq!(remote_join("/sdcard/", "a"), "/sdcard/a");
    }
}
