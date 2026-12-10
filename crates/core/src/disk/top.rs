use super::tree::{Tree, NO_PARENT};
use serde::Serialize;
use std::collections::HashMap;

/// Files with less allocated space than this are never "largest files": keeps path building off the hot path.
pub const MIN_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Games,
    Movies,
    Music,
    Photos,
    Archives,
    VirtualMachines,
    Documents,
    Apps,
    System,
    Other,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TopFile {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub size: u64,
    /// Allocated bytes: ranking, totals and the default display use this.
    pub alloc: u64,
    pub category: Category,
    /// System files: the UI must not offer delete.
    pub protected: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CategoryTotal {
    pub category: Category,
    pub bytes: u64,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TopReport {
    pub totals: Vec<CategoryTotal>,
    pub files: Vec<TopFile>,
}

const GAME_DIRS: [&str; 8] = ["/steamapps/", "/epic games/", "/gog galaxy/", "/gog games/", "/riot games/", "/games/", "/battle.net/", "/xboxgames/"];
const SYSTEM_NAMES: [&str; 3] = ["hiberfil.sys", "pagefile.sys", "swapfile.sys"];
const SYSTEM_DIRS: [&str; 3] = ["/windows/", "/system volume information/", "/$recycle.bin/"];

/// Category from path and size. Path hints (game launchers, system folders) beat the extension.
pub fn categorize(path: &str) -> Category {
    let lower = path.replace('\\', "/").to_lowercase();
    let name = lower.rsplit('/').next().unwrap_or("");
    // Drive root files such as C:/hiberfil.sys have no trailing folder, so test the bare name too.
    if SYSTEM_NAMES.contains(&name) || SYSTEM_DIRS.iter().any(|d| lower.contains(d)) {
        return Category::System;
    }
    if GAME_DIRS.iter().any(|d| lower.contains(d)) {
        return Category::Games;
    }
    match name.rsplit_once('.').map(|(_, e)| e).unwrap_or("") {
        "pak" | "vpk" | "bsa" | "ba2" | "uasset" | "uexp" | "forge" => Category::Games,
        "vhd" | "vhdx" | "vmdk" | "vdi" | "qcow2" | "ova" => Category::VirtualMachines,
        "mkv" | "mp4" | "avi" | "mov" | "wmv" | "m4v" | "webm" | "mpg" | "mpeg" | "m2ts" => Category::Movies,
        "mp3" | "flac" | "wav" | "m4a" | "aac" | "ogg" | "opus" | "wma" | "aiff" => Category::Music,
        "jpg" | "jpeg" | "png" | "heic" | "webp" | "tif" | "tiff" | "psd" | "raw" | "cr2" | "cr3" | "nef" | "arw" | "dng" => Category::Photos,
        "zip" | "7z" | "rar" | "iso" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "img" | "cab" | "msi" => Category::Archives,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "epub" => Category::Documents,
        "exe" | "dll" | "apk" | "so" => Category::Apps,
        _ => Category::Other,
    }
}

fn join(tree: &Tree, mut id: u32, sep: char) -> String {
    let mut parts = Vec::new();
    loop {
        parts.push(tree.name(id));
        let p = tree.nodes[id as usize].parent;
        if p == NO_PARENT {
            break;
        }
        id = p;
    }
    parts.reverse();
    let mut out = String::from(parts[0]);
    for p in &parts[1..] {
        if !out.ends_with(sep) {
            out.push(sep);
        }
        out.push_str(p);
    }
    out
}

impl Tree {
    /// Largest files grouped by type. Totals cover every file at least `MIN_BYTES`; `files` keeps the
    /// `per_cat` largest of each category, sorted by size.
    pub fn top_report(&self, sep: char, per_cat: usize) -> TopReport {
        let mut by: HashMap<Category, Vec<TopFile>> = HashMap::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if n.is_dir || n.alloc < MIN_BYTES {
                continue;
            }
            let id = i as u32;
            let path = join(self, id, sep);
            let category = categorize(&path);
            by.entry(category).or_default().push(TopFile { id, name: self.name(id).to_owned(), path, size: n.size, alloc: n.alloc, category, protected: category == Category::System });
        }
        let mut totals: Vec<CategoryTotal> = by
            .iter()
            .map(|(c, v)| CategoryTotal { category: *c, bytes: v.iter().map(|f| f.alloc).sum(), count: v.len() as u32 })
            .collect();
        totals.sort_by_key(|t| std::cmp::Reverse(t.bytes));
        let mut files: Vec<TopFile> = by
            .into_values()
            .flat_map(|mut v| {
                v.sort_by_key(|f| std::cmp::Reverse(f.alloc));
                v.truncate(per_cat);
                v
            })
            .collect();
        files.sort_by_key(|f| std::cmp::Reverse(f.alloc));
        TopReport { totals, files }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::TreeBuilder;

    const GB: u64 = 1 << 30;

    #[test]
    fn categorizes_by_extension_and_path_hints() {
        assert_eq!(categorize("D:\\Media\\Movies\\Dune.mkv"), Category::Movies);
        assert_eq!(categorize("D:\\Music\\album.FLAC"), Category::Music);
        assert_eq!(categorize("D:\\VMs\\u.vhdx"), Category::VirtualMachines);
        assert_eq!(categorize("D:\\Downloads\\win.iso"), Category::Archives);
        // path beats extension: a .mkv or .bin inside a game folder belongs to the game
        assert_eq!(categorize("C:\\Program Files (x86)\\Steam\\steamapps\\common\\X\\intro.mkv"), Category::Games);
        assert_eq!(categorize("D:\\Games\\BG3\\Data\\Textures_1.pak"), Category::Games);
        assert_eq!(categorize("D:\\stuff\\thing.pak"), Category::Games);
        assert_eq!(categorize("D:\\Uni\\talk.wav"), Category::Music);
        assert_eq!(categorize("D:\\x\\notes.unknown"), Category::Other);
    }

    #[test]
    fn system_files_are_system_wherever_games_or_media_hint() {
        assert_eq!(categorize("C:\\hiberfil.sys"), Category::System);
        assert_eq!(categorize("C:\\Windows\\Installer\\big.msi"), Category::System);
        assert_eq!(categorize("C:\\Windows\\Games\\x.pak"), Category::System, "system wins over game");
        assert_eq!(categorize("/mnt/c/PAGEFILE.SYS"), Category::System);
    }

    fn tree() -> Tree {
        let mut b = TreeBuilder::new();
        let r = b.add(NO_PARENT, "D:\\", 0, 0, true);
        let g = b.add(r, "Games", 0, 0, true);
        b.add(g, "big.pak", 10 * GB, 10 * GB, false);
        b.add(g, "small.pak", 1024, 4096, false); // below MIN_BYTES
        let m = b.add(r, "Movies", 0, 0, true);
        b.add(m, "a.mkv", 4 * GB, 4 * GB, false);
        b.add(m, "b.mkv", 6 * GB, 6 * GB, false);
        b.add(m, "c.mkv", 2 * GB, 2 * GB, false);
        b.add(m, "sparse.vhd", 100 * GB, 1024, false); // huge logical size, almost nothing on disk
        b.finish()
    }

    #[test]
    fn report_totals_cover_all_big_files_and_files_are_capped_per_category() {
        let rep = tree().top_report('\\', 2);
        assert_eq!((rep.totals[0].category, rep.totals[0].bytes, rep.totals[0].count), (Category::Movies, 12 * GB, 3));
        assert_eq!((rep.totals[1].category, rep.totals[1].count), (Category::Games, 1));
        let movies: Vec<_> = rep.files.iter().filter(|f| f.category == Category::Movies).map(|f| f.name.as_str()).collect();
        assert_eq!(movies, ["b.mkv", "a.mkv"], "capped to 2, largest first");
        assert!(rep.files.iter().all(|f| f.name != "small.pak" && f.name != "sparse.vhd"), "ranked by allocated size, so tiny and sparse files never listed");
        assert!(rep.files.windows(2).all(|w| w[0].alloc >= w[1].alloc));
    }

    #[test]
    fn paths_do_not_double_the_separator_after_a_drive_root() {
        let rep = tree().top_report('\\', 5);
        assert_eq!(rep.files.iter().find(|f| f.name == "big.pak").unwrap().path, "D:\\Games\\big.pak");
    }

    #[test]
    fn system_category_is_protected() {
        let mut b = TreeBuilder::new();
        let r = b.add(NO_PARENT, "C:\\", 0, 0, true);
        b.add(r, "hiberfil.sys", 8 * GB, 8 * GB, false);
        let rep = b.finish().top_report('\\', 5);
        assert!(rep.files[0].protected);
    }
}
