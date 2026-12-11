//! App icons for search results. Windows only: PowerShell asks the shell for each file's icon.
//! Nothing here runs a program; shortcuts are only read for their target path.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Pairs "index<TAB>base64" lines with the requested paths. Bad or missing lines stay `None`.
pub fn parse_icon_lines(out: &str, n: usize) -> Vec<Option<String>> {
    let mut v = vec![None; n];
    for line in out.lines() {
        let Some((i, b64)) = line.trim().split_once('\t') else { continue };
        let Ok(i) = i.parse::<usize>() else { continue };
        if i < n && !b64.is_empty() && b64.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=')) {
            v[i] = Some(format!("data:image/png;base64,{b64}"));
        }
    }
    v
}

fn allowed(p: &str) -> bool {
    let path = Path::new(p);
    matches!(path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(), Some("lnk" | "exe" | "msi")) && path.is_file()
}

fn cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    static C: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

fn key(p: &str) -> String {
    p.replace('/', "\\").to_lowercase()
}

/// One data URL per path (PNG), or `None` where no icon could be read.
/// Results are kept for the life of the process, so each path costs one PowerShell run at most.
pub fn file_icons(paths: &[String]) -> Vec<Option<String>> {
    let miss: Vec<String> = {
        let c = cache().lock().unwrap();
        let mut seen = std::collections::HashSet::new();
        paths.iter().filter(|p| !c.contains_key(&key(p)) && seen.insert(key(p))).cloned().collect()
    };
    if !miss.is_empty() {
        let got = extract(&miss);
        let mut c = cache().lock().unwrap();
        for (p, g) in miss.iter().zip(got) {
            c.insert(key(p), g);
        }
    }
    let c = cache().lock().unwrap();
    paths.iter().map(|p| c.get(&key(p)).cloned().flatten()).collect()
}

/// Start Menu shortcuts under `roots` (at most `cap`), for warming the cache before the first search.
pub fn start_menu_shortcuts(roots: &[PathBuf], cap: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = roots.to_vec();
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let p = e.path();
            if t.is_dir() {
                stack.push(p);
            } else if t.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                out.push(p.to_string_lossy().into_owned());
                if out.len() >= cap {
                    return out;
                }
            }
        }
    }
    out
}

/// Reads icons for the Start Menu shortcuts into the cache. Slow; run it on a background thread.
pub fn prefetch(roots: &[PathBuf]) {
    for chunk in start_menu_shortcuts(roots, 400).chunks(100) {
        file_icons(chunk);
    }
}

#[cfg(windows)]
fn extract(paths: &[String]) -> Vec<Option<String>> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    // Only paths that pass `allowed` are sent. A blank line keeps the indexes aligned for the rest.
    let list: Vec<&str> = paths.iter().map(|p| if allowed(p) { p.as_str() } else { "" }).collect();
    if list.iter().all(|p| p.is_empty()) {
        return vec![None; paths.len()];
    }
    const SCRIPT: &str = r#"$ErrorActionPreference='SilentlyContinue'
Add-Type -AssemblyName System.Drawing
$sh = New-Object -ComObject WScript.Shell
$i = 0
foreach ($p in ($env:TIDYX_ICON_PATHS -split "`n")) {
  if ($p) {
    $src = $p
    if ($p -like '*.lnk') { $t = $sh.CreateShortcut($p).TargetPath; if ($t -and (Test-Path -LiteralPath $t -PathType Leaf)) { $src = $t } }
    $ic = [System.Drawing.Icon]::ExtractAssociatedIcon($src)
    if ($ic) { $ms = New-Object System.IO.MemoryStream; $ic.ToBitmap().Save($ms, [System.Drawing.Imaging.ImageFormat]::Png); Write-Output ("$i`t" + [Convert]::ToBase64String($ms.ToArray())) }
  }
  $i++
}"#;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("TIDYX_ICON_PATHS", list.join("\n"))
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output();
    match out {
        Ok(o) => parse_icon_lines(&String::from_utf8_lossy(&o.stdout), paths.len()),
        Err(_) => vec![None; paths.len()],
    }
}

#[cfg(not(windows))]
fn extract(paths: &[String]) -> Vec<Option<String>> {
    let _ = allowed;
    vec![None; paths.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_indexed_lines_and_ignores_junk() {
        let out = "0\tAAAA\nnoise\n2\tBB==\n9\tCC\nx\tDD\n1\t<script>\n";
        let v = parse_icon_lines(out, 3);
        assert_eq!(v[0].as_deref(), Some("data:image/png;base64,AAAA"));
        assert_eq!(v[1], None);
        assert_eq!(v[2].as_deref(), Some("data:image/png;base64,BB=="));
    }

    #[test]
    fn cached_icons_are_returned_without_extracting_and_ignore_case() {
        cache().lock().unwrap().insert(key("C:\\X\\App.lnk"), Some("data:image/png;base64,QQ==".into()));
        let v = file_icons(&["c:/x/app.LNK".to_string()]);
        assert_eq!(v[0].as_deref(), Some("data:image/png;base64,QQ=="));
    }

    #[test]
    fn finds_shortcuts_in_subfolders_up_to_the_cap() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir(t.path().join("Sub")).unwrap();
        for f in ["a.lnk", "Sub/b.LNK", "Sub/c.txt"] {
            std::fs::write(t.path().join(f), b"").unwrap();
        }
        assert_eq!(start_menu_shortcuts(&[t.path().to_path_buf()], 10).len(), 2);
        assert_eq!(start_menu_shortcuts(&[t.path().to_path_buf()], 1).len(), 1);
    }

    #[test]
    fn only_shortcuts_and_executables_that_exist_are_allowed() {
        let t = tempfile::tempdir().unwrap();
        let ok = t.path().join("a.lnk");
        std::fs::write(&ok, b"").unwrap();
        std::fs::write(t.path().join("b.txt"), b"").unwrap();
        assert!(allowed(ok.to_str().unwrap()));
        assert!(!allowed(t.path().join("b.txt").to_str().unwrap()));
        assert!(!allowed(t.path().join("missing.exe").to_str().unwrap()));
    }
}
