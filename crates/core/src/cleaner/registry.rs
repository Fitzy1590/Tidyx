use serde::Serialize;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Platform {
    Windows,
    Android,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Risk {
    Safe,
    Caution,
    Advanced,
}

/// A folder to sweep, optionally limited to file names matching a `*` glob.
#[derive(Debug, Clone, Serialize)]
pub struct Root {
    pub dir: PathBuf,
    pub file_glob: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Target {
    pub id: String,
    pub label: String,
    pub platform: Platform,
    pub risk: Risk,
    pub needs_admin: bool,
    /// Left unticked by default. The user opts in.
    pub opt_in: bool,
    /// Process that holds these files open. Scan reports the target as blocked while it runs.
    pub blocking_process: Option<String>,
    pub note: Option<String>,
    pub roots: Vec<Root>,
}

impl Target {
    /// Ticked by default. Advanced and opt-in targets are never ticked by default.
    pub fn default_on(&self) -> bool {
        self.risk != Risk::Advanced && !self.opt_in
    }
    /// Advanced targets need a second confirmation.
    pub fn needs_second_confirm(&self) -> bool {
        self.risk == Risk::Advanced
    }
}

/// Resolved locations. Injected so tests never touch the real machine.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub temp: Option<PathBuf>,
    pub local_app_data: Option<PathBuf>,
    pub windir: Option<PathBuf>,
    /// Roaming app data, e.g. %APPDATA%
    pub app_data: Option<PathBuf>,
    /// Android shared storage root, e.g. /storage/emulated/0
    pub android_shared: Option<PathBuf>,
}

fn root(dir: PathBuf) -> Root {
    Root { dir, file_glob: None }
}

fn subdirs(dir: &PathBuf, keep: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<_> = rd.flatten().filter(|e| e.path().is_dir() && keep(&e.file_name().to_string_lossy())).map(|e| e.path()).collect();
    v.sort();
    v
}

fn chromium(env: &Env, id: &str, label: &str, exe: &str, rel: &[&str]) -> Option<Target> {
    let mut base = env.local_app_data.clone()?;
    base.extend(rel);
    let roots: Vec<Root> = subdirs(&base, |n| n == "Default" || n.starts_with("Profile "))
        .into_iter()
        .flat_map(|p| ["Cache", "Code Cache", "GPUCache"].map(|c| p.join(c)))
        .filter(|p| p.is_dir())
        .map(root)
        .collect();
    (!roots.is_empty()).then(|| Target {
        id: id.into(),
        label: label.into(),
        platform: Platform::Windows,
        risk: Risk::Safe,
        needs_admin: false,
        opt_in: id == "browser.chrome",
        blocking_process: Some(exe.into()),
        note: None,
        roots,
    })
}

/// Builds the list of cleanup targets that exist for this environment.
pub fn registry(env: &Env) -> Vec<Target> {
    let mut v = Vec::new();
    let win = |id: &str, label: &str, risk, admin, proc: Option<&str>, note: Option<&str>, roots: Vec<Root>| Target {
        id: id.into(),
        label: label.into(),
        platform: Platform::Windows,
        risk,
        needs_admin: admin,
        opt_in: false,
        blocking_process: proc.map(Into::into),
        note: note.map(Into::into),
        roots,
    };
    let mut temps = Vec::new();
    temps.extend(env.temp.clone().map(root));
    temps.extend(env.windir.as_ref().map(|w| root(w.join("Temp"))));
    if !temps.is_empty() {
        v.push(win("win.temp", "Temporary files", Risk::Safe, false, None, None, temps));
    }
    if let Some(l) = &env.local_app_data {
        v.push(win(
            "win.thumbs",
            "Thumbnail cache",
            Risk::Caution,
            false,
            Some("explorer.exe"),
            Some("Explorer restarts afterwards"),
            vec![Root { dir: l.join("Microsoft/Windows/Explorer"), file_glob: Some("thumbcache_*.db".into()) }],
        ));
        v.push(win("win.crash", "Crash dumps", Risk::Caution, false, None, None, vec![root(l.join("CrashDumps"))]));
        v.extend(chromium(env, "browser.chrome", "Chrome cache", "chrome.exe", &["Google", "Chrome", "User Data"]));
        v.extend(chromium(env, "browser.edge", "Edge cache", "msedge.exe", &["Microsoft", "Edge", "User Data"]));
        v.extend(chromium(env, "browser.brave", "Brave cache", "brave.exe", &["BraveSoftware", "Brave-Browser", "User Data"]));
        v.push(win(
            "win.wer",
            "Windows error reports",
            Risk::Safe,
            false,
            None,
            None,
            vec![root(l.join("Microsoft/Windows/WER/ReportArchive")), root(l.join("Microsoft/Windows/WER/ReportQueue"))],
        ));
        let ff: Vec<Root> = subdirs(&l.join("Mozilla/Firefox/Profiles"), |_| true).into_iter().map(|p| p.join("cache2")).filter(|p| p.is_dir()).map(root).collect();
        if !ff.is_empty() {
            v.push(win("browser.firefox", "Firefox cache", Risk::Safe, false, Some("firefox.exe"), None, ff));
        }
    }
    if let Some(a) = &env.app_data {
        let dc: Vec<Root> = ["Cache", "Code Cache", "GPUCache"].map(|c| a.join("discord").join(c)).into_iter().filter(|p| p.is_dir()).map(root).collect();
        if !dc.is_empty() {
            let mut t = win("app.discord", "Discord cache", Risk::Safe, false, Some("Discord.exe"), None, dc);
            t.opt_in = true;
            v.push(t);
        }
    }
    if let Some(w) = &env.windir {
        v.push(win(
            "win.update",
            "Windows Update downloads",
            Risk::Advanced,
            true,
            None,
            Some("Needs administrator. Windows Update is stopped briefly, then restarted"),
            vec![root(w.join("SoftwareDistribution/Download"))],
        ));
    }
    if let Some(s) = &env.android_shared {
        let and = |id: &str, label: &str, dir: PathBuf| Target {
            id: id.into(),
            label: label.into(),
            platform: Platform::Android,
            risk: Risk::Safe,
            needs_admin: false,
            opt_in: false,
            blocking_process: None,
            note: None,
            roots: vec![root(dir)],
        };
        v.push(and("android.thumbs", "Gallery thumbnails", s.join("DCIM/.thumbnails")));
        v.push(and("android.cache", "Shared cache folder", s.join(".cache")));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_profiles_and_skips_missing_browsers() {
        let d = tempfile::tempdir().unwrap();
        let l = d.path().to_path_buf();
        for p in ["Google/Chrome/User Data/Default/Cache", "Google/Chrome/User Data/Profile 1/Code Cache", "Google/Chrome/User Data/Crashpad/Cache"] {
            fs::create_dir_all(l.join(p)).unwrap();
        }
        let env = Env { local_app_data: Some(l.clone()), ..Default::default() };
        let t = registry(&env);
        let chrome = t.iter().find(|t| t.id == "browser.chrome").unwrap();
        assert_eq!(chrome.roots.len(), 2, "Default/Cache and Profile 1/Code Cache only, not Crashpad");
        assert!(t.iter().all(|t| t.id != "browser.edge"));
        assert_eq!(chrome.blocking_process.as_deref(), Some("chrome.exe"));
    }

    #[test]
    fn advanced_is_off_by_default_and_needs_confirm() {
        let env = Env { windir: Some("/w".into()), ..Default::default() };
        let t = registry(&env);
        let wu = t.iter().find(|t| t.id == "win.update").unwrap();
        assert!(!wu.default_on() && wu.needs_second_confirm() && wu.needs_admin);
    }

    #[test]
    fn chrome_cache_is_off_by_default_and_others_stay_on() {
        let d = tempfile::tempdir().unwrap();
        let l = d.path().to_path_buf();
        fs::create_dir_all(l.join("Google/Chrome/User Data/Default/Cache")).unwrap();
        fs::create_dir_all(l.join("Microsoft/Edge/User Data/Default/Cache")).unwrap();
        let env = Env { local_app_data: Some(l), ..Default::default() };
        let t = registry(&env);
        let chrome = t.iter().find(|t| t.id == "browser.chrome").unwrap();
        let edge = t.iter().find(|t| t.id == "browser.edge").unwrap();
        assert!(!chrome.default_on(), "Chrome cache off by default");
        assert!(edge.default_on());
    }

    #[test]
    fn adds_error_reports_and_discord_cache() {
        let d = tempfile::tempdir().unwrap();
        let l = d.path().to_path_buf();
        fs::create_dir_all(l.join("Microsoft/Windows/WER/ReportQueue")).unwrap();
        fs::create_dir_all(l.join("Microsoft/Windows/WER/ReportArchive")).unwrap();
        fs::create_dir_all(l.join("discord/Cache")).unwrap();
        let env = Env { local_app_data: Some(l.clone()), app_data: Some(l), ..Default::default() };
        let t = registry(&env);
        let wer = t.iter().find(|t| t.id == "win.wer").unwrap();
        assert_eq!(wer.roots.len(), 2);
        assert!(wer.default_on());
        let dc = t.iter().find(|t| t.id == "app.discord").unwrap();
        assert_eq!(dc.blocking_process.as_deref(), Some("Discord.exe"));
        assert!(!dc.default_on(), "app caches off by default");
    }

    #[test]
    fn android_targets() {
        let env = Env { android_shared: Some("/sdcard".into()), ..Default::default() };
        let t = registry(&env);
        assert!(t.iter().all(|t| t.platform == Platform::Android && t.default_on()));
    }
}
