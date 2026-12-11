use super::{registry_key_deletable, Program};
use crate::explorer::dir_size;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScanMode {
    /// Install folder and exact name matches only.
    Safe,
    /// Adds names that contain the program name, and a vendor folder or key nothing else uses.
    Moderate,
    /// Adds loose matches on distinctive words. Everything it adds needs a manual check.
    Advanced,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    File,
    Folder,
    Registry,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Pre-selected in the review list.
    Likely,
    /// Shown but not selected.
    Check,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Leftover {
    pub id: String,
    pub kind: Kind,
    pub path: String,
    pub size: u64,
    pub confidence: Confidence,
}

/// Registry subkey listing: `(parent key, subkey names)`. Collected by the Windows layer.
pub type RegListing = Vec<(String, Vec<String>)>;

/// Folder names that belong to Windows or are shared by many programs. Never a leftover.
const PROTECTED_NAMES: [&str; 22] = [
    "windows", "microsoft", "common files", "windowsapps", "windows nt", "windows defender", "windows mail", "windows media player", "windows photo viewer",
    "windowspowershell", "internet explorer", "dotnet", "msbuild", "reference assemblies", "users", "public", "default", "temp", "packages", "programs",
    "startup", "modifiablewindowsapps",
];
const STOP_WORDS: [&str; 30] = [
    "the", "for", "and", "with", "inc", "ltd", "llc", "corp", "corporation", "software", "tools", "tool", "build", "setup", "installer", "update", "runtime",
    "redistributable", "x64", "x86", "version", "windows", "microsoft", "visual", "studio", "app", "apps", "desktop", "client", "launcher",
];

/// Lowercase letters and digits only: "7-Zip" and "7 zip" compare equal.
pub fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Program name without trailing version words: "7-Zip 23.01" becomes "7zip".
fn name_core(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let keep = words.iter().rposition(|w| !w.chars().next().is_some_and(|c| c.is_ascii_digit())).map_or(0, |i| i + 1);
    norm(&words[..keep.max(1).min(words.len())].join(" "))
}

/// Distinctive words of a name for loose matching: long, not numeric, not a generic word.
fn tokens(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|t| t.len() >= 6 && !t.chars().all(|c| c.is_ascii_digit()) && !STOP_WORDS.contains(&t.as_str()))
        .collect()
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Hit {
    None,
    Loose,
    Contains,
    Exact,
}

fn hit(p: &Program, entry: &str, mode: ScanMode) -> Hit {
    let entry = entry.strip_suffix(".lnk").unwrap_or(entry);
    let e = norm(entry);
    if e.is_empty() || PROTECTED_NAMES.contains(&entry.to_lowercase().as_str()) {
        return Hit::None;
    }
    let core = name_core(&p.name);
    let full = norm(&p.name);
    if e == core || e == full || e == format!("{}{}", norm(&p.publisher), core) {
        return Hit::Exact;
    }
    if mode != ScanMode::Safe && core.len() >= 5 && e.contains(&core) {
        return Hit::Contains;
    }
    if mode == ScanMode::Advanced && tokens(&p.name).iter().any(|t| e.contains(t.as_str())) {
        return Hit::Loose;
    }
    Hit::None
}

fn confidence(h: Hit, p: &Program) -> Confidence {
    match h {
        Hit::Exact => Confidence::Likely,
        Hit::Contains if name_core(&p.name).len() >= 8 => Confidence::Likely,
        _ => Confidence::Check,
    }
}

fn size_of(path: &Path) -> (Kind, u64) {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => (Kind::Folder, dir_size(path, &|| false).unwrap_or(0)),
        Ok(m) => (Kind::File, m.len()),
        Err(_) => (Kind::File, 0),
    }
}

fn under(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|r| path.starts_with(r) && path != r)
}

fn is_dir_leaf_unsafe(path: &Path) -> bool {
    // A drive root or a single top-level folder such as `C:\Windows` has at most two components on Windows.
    path.components().count() < 2 || path.to_string_lossy().to_lowercase().contains("\\windows\\") || path.to_string_lossy().to_lowercase().contains("/windows/")
}

/// Folders programs write to. `get` reads an environment variable.
pub fn roots_from_env(get: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let var = |k: &str| get(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut v: Vec<PathBuf> = Vec::new();
    let mut add = |p: Option<PathBuf>| {
        if let Some(p) = p.filter(|p| !v.contains(p)) {
            v.push(p);
        }
    };
    for k in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "APPDATA", "LOCALAPPDATA"] {
        add(var(k));
    }
    add(var("LOCALAPPDATA").map(|p| p.join("Programs")));
    add(var("ProgramData").map(|p| p.join("Microsoft\\Windows\\Start Menu\\Programs")));
    add(var("APPDATA").map(|p| p.join("Microsoft\\Windows\\Start Menu\\Programs")));
    v
}

/// Files and folders left behind. `roots` are the places programs write to: Program Files, ProgramData,
/// AppData and the Start Menu. Only immediate children (and the children of a folder named after the
/// publisher) are examined, nothing is read outside `roots` and the program's own install folder.
/// `shared_publisher` is true when another installed program has the same publisher.
pub fn scan_files(p: &Program, mode: ScanMode, roots: &[PathBuf], shared_publisher: bool) -> Vec<Leftover> {
    let mut out: Vec<Leftover> = Vec::new();
    let mut push = |path: PathBuf, conf: Confidence| {
        let s = path.to_string_lossy().into_owned();
        if out.iter().any(|l| l.path == s) {
            return;
        }
        let (kind, size) = size_of(&path);
        out.push(Leftover { id: format!("f{}", out.len()), kind, path: s, size, confidence: conf });
    };
    if let Some(loc) = p.install_location.as_deref().map(PathBuf::from).filter(|l| l.exists() && !is_dir_leaf_unsafe(l)) {
        // An install folder inside a standard root is certain. A custom location may be a shared parent such as `D:\Games`.
        push(loc.clone(), if under(&loc, roots) { Confidence::Likely } else { Confidence::Check });
    }
    let vendor = norm(&p.publisher);
    for root in roots {
        let Ok(rd) = std::fs::read_dir(root) else { continue };
        for e in rd.flatten() {
            if e.file_type().is_ok_and(|t| t.is_symlink()) {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            let path = e.path();
            let h = hit(p, &name, mode);
            if h != Hit::None {
                push(path.clone(), confidence(h, p));
                continue;
            }
            if vendor.len() >= 4 && norm(&name) == vendor && path.is_dir() {
                let mut hit_inside = false;
                for c in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                    let cn = c.file_name().to_string_lossy().into_owned();
                    let ch = hit(p, &cn, mode);
                    if ch != Hit::None {
                        push(c.path(), confidence(ch, p));
                        hit_inside = true;
                    }
                }
                // The vendor folder itself only when nothing else uses it, and never pre-selected.
                if mode != ScanMode::Safe && !shared_publisher && !hit_inside && std::fs::read_dir(&path).is_ok_and(|mut d| d.next().is_none()) {
                    push(path, Confidence::Check);
                }
            }
        }
    }
    out.sort_by_key(|l| std::cmp::Reverse(l.size));
    for (i, l) in out.iter_mut().enumerate() {
        l.id = format!("f{i}");
    }
    out
}

/// Registry leftovers from a listing of `Software` subkeys. Also offers the program's own Uninstall
/// key when it still exists (`own_key_present`). Every result passes `registry_key_deletable`.
pub fn scan_registry(p: &Program, mode: ScanMode, listing: &RegListing, own_key_present: bool, shared_publisher: bool) -> Vec<Leftover> {
    let mut out: Vec<Leftover> = Vec::new();
    let mut push = |path: String, conf: Confidence| {
        if registry_key_deletable(&path) && !out.iter().any(|l| l.path == path) {
            out.push(Leftover { id: String::new(), kind: Kind::Registry, path, size: 0, confidence: conf });
        }
    };
    if own_key_present {
        push(p.id.clone(), Confidence::Likely);
    }
    let vendor = norm(&p.publisher);
    for (parent, subs) in listing {
        for s in subs {
            let h = hit(p, s, mode);
            if h != Hit::None {
                push(format!("{parent}\\{s}"), confidence(h, p));
            } else if mode != ScanMode::Safe && !shared_publisher && vendor.len() >= 4 && norm(s) == vendor && listing.iter().all(|(pp, _)| pp != &format!("{parent}\\{s}")) {
                push(format!("{parent}\\{s}"), Confidence::Check);
            }
        }
    }
    for (i, l) in out.iter_mut().enumerate() {
        l.id = format!("r{i}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn prog(name: &str, publisher: &str, loc: Option<&str>) -> Program {
        Program { id: "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\X".into(), name: name.into(), publisher: publisher.into(), version: String::new(), install_location: loc.map(Into::into), install_date: None, size: 0, uninstall_string: "u".into(), quiet_uninstall_string: None }
    }

    #[test]
    fn name_core_drops_trailing_versions() {
        assert_eq!(name_core("7-Zip 23.01"), "7zip");
        assert_eq!(name_core("Visual Studio Build Tools 2022"), "visualstudiobuildtools");
    }

    #[test]
    fn roots_come_from_the_environment_without_duplicates() {
        let env = |k: &str| match k {
            "ProgramFiles" | "ProgramW6432" => Some("C:\\PF".to_string()),
            "LOCALAPPDATA" => Some("C:\\L".to_string()),
            "ProgramData" => Some(String::new()),
            _ => None,
        };
        let r: Vec<String> = roots_from_env(env).iter().map(|p| p.to_string_lossy().into_owned()).collect();
        assert_eq!(r, ["C:\\PF", "C:\\L", "C:\\L/Programs"].map(|s| if cfg!(windows) { s.replace('/', "\\") } else { s.to_string() }));
    }

    #[test]
    fn shortcuts_match_by_stem() {
        let p = prog("Acme Render 4", "Acme", None);
        assert_eq!(hit(&p, "Acme Render.lnk", ScanMode::Safe), Hit::Exact);
    }

    #[test]
    fn modes_widen_the_match() {
        let p = prog("Acme Render Studio 4.2", "Acme Corp", None);
        assert_eq!(hit(&p, "Acme Render Studio", ScanMode::Safe), Hit::Exact);
        assert_eq!(hit(&p, "AcmeRenderStudio-cache", ScanMode::Safe), Hit::None);
        assert_eq!(hit(&p, "AcmeRenderStudio-cache", ScanMode::Moderate), Hit::Contains);
        assert_eq!(hit(&p, "render-plugin", ScanMode::Moderate), Hit::None);
        assert_eq!(hit(&p, "render-plugin", ScanMode::Advanced), Hit::Loose);
        assert_eq!(confidence(Hit::Loose, &p), Confidence::Check);
    }

    #[test]
    fn protected_and_generic_names_never_match() {
        let p = prog("Microsoft Visual Studio Build Tools", "Microsoft", None);
        for n in ["Microsoft", "Windows", "Common Files", "Temp", "build", "Tools"] {
            assert_eq!(hit(&p, n, ScanMode::Advanced), Hit::None, "{n}");
        }
        assert!(tokens("Visual Studio Build Tools 2022").is_empty(), "only generic words, nothing distinctive");
    }

    #[test]
    fn finds_install_folder_and_matching_appdata_but_leaves_others() {
        let d = tempfile::tempdir().unwrap();
        let pf = d.path().join("Program Files");
        let ad = d.path().join("AppData");
        for p in ["Program Files/Acme Render", "Program Files/Other App", "AppData/Acme Render", "AppData/AcmeRender-cache", "AppData/Acme/Render Settings", "AppData/Acme/Unrelated", "AppData/Microsoft"] {
            fs::create_dir_all(d.path().join(p)).unwrap();
        }
        fs::write(d.path().join("Program Files/Acme Render/a.bin"), vec![0u8; 100]).unwrap();
        let loc = pf.join("Acme Render");
        let p = prog("Acme Render 4", "Acme", Some(loc.to_str().unwrap()));
        let roots = vec![pf.clone(), ad.clone()];
        let names = |v: &[Leftover]| v.iter().map(|l| Path::new(&l.path).strip_prefix(d.path()).unwrap().to_string_lossy().replace('\\', "/")).collect::<Vec<_>>();

        let safe = scan_files(&p, ScanMode::Safe, &roots, false);
        let n = names(&safe);
        assert!(n.contains(&"Program Files/Acme Render".to_string()) && n.contains(&"AppData/Acme Render".to_string()));
        assert!(!n.iter().any(|x| x.contains("Other App") || x.contains("Microsoft") || x.contains("cache")));
        assert_eq!(safe.iter().filter(|l| l.path.ends_with("Acme Render") && l.path.contains("Program")).count(), 1, "install folder not listed twice");
        assert_eq!(safe[0].size, 100, "biggest first");

        let mod_ = names(&scan_files(&p, ScanMode::Moderate, &roots, false));
        assert!(mod_.contains(&"AppData/AcmeRender-cache".to_string()));
        assert!(!mod_.contains(&"AppData/Acme".to_string()), "vendor folder with other content stays");
    }

    #[test]
    fn custom_install_location_needs_a_check_and_system_paths_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let games = d.path().join("Games");
        fs::create_dir_all(games.join("Foo")).unwrap();
        let p = prog("Foo", "Bar", Some(games.join("Foo").to_str().unwrap()));
        let r = scan_files(&p, ScanMode::Safe, &[], false);
        assert_eq!((r.len(), r[0].confidence), (1, Confidence::Check));
        assert!(scan_files(&prog("Foo", "Bar", Some("/")), ScanMode::Safe, &[], false).is_empty());
    }

    #[test]
    fn empty_vendor_folder_only_offered_when_not_shared() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("AppData");
        fs::create_dir_all(root.join("Acme")).unwrap();
        let p = prog("Widget", "Acme", None);
        assert!(scan_files(&p, ScanMode::Moderate, &[root.clone()], true).is_empty());
        let r = scan_files(&p, ScanMode::Moderate, &[root.clone()], false);
        assert_eq!((r.len(), r[0].confidence), (1, Confidence::Check));
        assert!(scan_files(&p, ScanMode::Safe, &[root], false).is_empty());
    }

    #[test]
    fn registry_matches_are_filtered_through_the_allow_list() {
        let p = prog("Acme Render 4", "Acme", None);
        let listing: RegListing = vec![
            ("HKCU\\Software".into(), vec!["Acme Render".into(), "Acme".into(), "Microsoft".into(), "Other".into()]),
            ("HKLM\\SOFTWARE\\WOW6432Node".into(), vec!["AcmeRender".into()]),
        ];
        let r = scan_registry(&p, ScanMode::Safe, &listing, true, false);
        let paths: Vec<_> = r.iter().map(|l| l.path.as_str()).collect();
        assert!(paths.contains(&"HKCU\\Software\\Acme Render") && paths.contains(&"HKLM\\SOFTWARE\\WOW6432Node\\AcmeRender"));
        assert!(paths.contains(&p.id.as_str()), "own uninstall key");
        assert!(!paths.iter().any(|x| x.ends_with("Microsoft") || x.ends_with("Other") || x == &"HKCU\\Software\\Acme"), "vendor key only in moderate");
        let m = scan_registry(&p, ScanMode::Moderate, &listing, false, false);
        assert!(m.iter().any(|l| l.path == "HKCU\\Software\\Acme" && l.confidence == Confidence::Check));
        assert!(!scan_registry(&p, ScanMode::Moderate, &listing, false, true).iter().any(|l| l.path == "HKCU\\Software\\Acme"), "shared vendor key stays");
    }
}
