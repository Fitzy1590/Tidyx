//! Program uninstaller: list installed programs, run their own uninstaller, then find leftovers.
//! Parsing and matching are pure so they run on Linux; registry and process code lives in `win`.
mod leftovers;
#[cfg(windows)]
mod win;

pub use leftovers::*;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Program {
    /// Full registry key of the Uninstall entry. Stable for one machine, used to look the program up.
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub install_location: Option<String>,
    /// YYYY-MM-DD when the program recorded one.
    pub install_date: Option<String>,
    /// Bytes. Registry `EstimatedSize` (KB) when present, otherwise 0 until measured.
    pub size: u64,
    pub uninstall_string: String,
    pub quiet_uninstall_string: Option<String>,
}

const UPDATE_RELEASES: [&str; 4] = ["security update", "update rollup", "hotfix", "update"];

/// Builds a `Program` from one Uninstall key's values. Returns `None` for entries that are not
/// user-visible programs: no name, no uninstall command, system components, and updates or patches.
pub fn parse_program(key: &str, strs: &HashMap<String, String>, dwords: &HashMap<String, u32>) -> Option<Program> {
    let s = |k: &str| strs.get(k).map(|v| v.trim()).filter(|v| !v.is_empty());
    let name = s("DisplayName")?;
    let uninstall = s("UninstallString").or_else(|| s("QuietUninstallString"))?;
    if dwords.get("SystemComponent") == Some(&1) || s("ParentKeyName").is_some() {
        return None;
    }
    if s("ReleaseType").is_some_and(|r| UPDATE_RELEASES.contains(&r.to_lowercase().as_str())) {
        return None;
    }
    let date = s("InstallDate").filter(|d| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit())).map(|d| format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]));
    Some(Program {
        id: key.to_owned(),
        name: name.to_owned(),
        publisher: s("Publisher").unwrap_or("").to_owned(),
        version: s("DisplayVersion").unwrap_or("").to_owned(),
        install_location: s("InstallLocation").map(|v| v.trim_matches('"').to_owned()),
        install_date: date,
        size: dwords.get("EstimatedSize").map_or(0, |kb| u64::from(*kb) * 1024),
        uninstall_string: uninstall.to_owned(),
        quiet_uninstall_string: s("QuietUninstallString").map(str::to_owned),
    })
}

/// Arguments for `cmd.exe` that run the program's own uninstall command.
pub fn uninstall_cmdline(p: &Program, quiet: bool) -> String {
    let cmd = if quiet { p.quiet_uninstall_string.as_deref().unwrap_or(&p.uninstall_string) } else { &p.uninstall_string };
    format!("/C \"{cmd}\"")
}

/// Fills in `size` for programs that did not record one, by measuring the install folder.
pub fn fill_sizes(progs: &mut [Program]) {
    use rayon::prelude::*;
    progs.par_iter_mut().filter(|p| p.size == 0).for_each(|p| {
        if let Some(loc) = p.install_location.as_deref().filter(|l| std::path::Path::new(l).is_dir()) {
            p.size = crate::explorer::dir_size(std::path::Path::new(loc), &|| false).unwrap_or(0);
        }
    });
}

/// True when `reg.exe` refused for lack of rights. The caller can then offer the elevated step.
pub fn is_access_denied(stderr: &str, stdout: &str) -> bool {
    stderr.to_lowercase().contains("denied") || stdout.to_lowercase().contains("denied")
}

/// Message for a failed `reg.exe` call. It writes errors to stderr, not stdout.
pub fn reg_error_message(stderr: &str, stdout: &str) -> String {
    let text = [stderr, stdout].iter().map(|t| t.trim()).find(|t| !t.is_empty()).unwrap_or("reg.exe failed without a message");
    if text.to_lowercase().contains("denied") {
        "Access denied. Deleting this registry key needs administrator rights. Start TidyX as administrator and try again.".to_owned()
    } else {
        text.lines().next().unwrap_or(text).to_owned()
    }
}

/// Registry hives the program list reads, and the only places leftovers may be deleted from.
const SOFTWARE_ROOTS: [&str; 2] = ["HKCU\\SOFTWARE\\", "HKLM\\SOFTWARE\\"];
/// Top-level keys under SOFTWARE that belong to Windows or are shared by many programs.
const PROTECTED_KEYS: [&str; 14] = [
    "microsoft", "classes", "policies", "wow6432node", "clients", "registeredapplications", "odbc", "javasoft", "mozilla", "google", "apple",
    "intel", "nvidia corporation", "python",
];

/// True when `key` may be deleted as a leftover. Allows an Uninstall entry or a vendor or product key
/// under `HKCU\Software` or `HKLM\SOFTWARE` (also under `WOW6432Node`). Refuses hive roots, shared
/// vendor keys and everything outside those two trees.
pub fn registry_key_deletable(key: &str) -> bool {
    let k = key.trim_end_matches('\\');
    if k.contains("..") || k.contains('*') || k.contains('\0') {
        return false;
    }
    let up = k.to_uppercase();
    let Some(prefix) = SOFTWARE_ROOTS.iter().find(|p| up.starts_with(*p)) else { return false };
    let mut rest: Vec<&str> = k[prefix.len()..].split('\\').collect();
    if rest.iter().any(|p| p.is_empty()) {
        return false;
    }
    if rest[0].eq_ignore_ascii_case("wow6432node") {
        rest.remove(0);
    }
    let lower: Vec<String> = rest.iter().map(|p| p.to_lowercase()).collect();
    if lower.len() == 5 && lower[..4] == ["microsoft", "windows", "currentversion", "uninstall"] {
        return true;
    }
    !lower.is_empty() && !PROTECTED_KEYS.contains(&lower[0].as_str())
}

#[cfg(windows)]
pub use win::{create_restore_point, launch_elevated, delete_registry_key, key_exists, list_programs, registry_listing, run_uninstall};

#[cfg(not(windows))]
mod stub {
    use super::{Program, RegListing};
    use crate::error::{AppError, Result};
    use std::path::Path;

    fn no<T>() -> Result<T> {
        Err(AppError::new("unsupported", "Program uninstall is only available on Windows"))
    }
    pub fn list_programs() -> Result<Vec<Program>> {
        no()
    }
    pub fn registry_listing(_: &Program) -> RegListing {
        Vec::new()
    }
    pub fn key_exists(_: &str) -> bool {
        false
    }
    pub fn run_uninstall(_: &Program, _: bool) -> Result<i32> {
        no()
    }
    pub fn create_restore_point(_: &str) -> Result<()> {
        no()
    }
    pub fn delete_registry_key(_: &str, _: &Path) -> Result<()> {
        no()
    }
    pub fn launch_elevated(_: &Path, _: &str) -> Result<i32> {
        no()
    }
}
#[cfg(not(windows))]
pub use stub::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn m(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn parses_a_normal_program() {
        let s = m(&[("DisplayName", " 7-Zip 23.01 "), ("Publisher", "Igor Pavlov"), ("UninstallString", "\"C:\\7z\\Uninstall.exe\""), ("InstallDate", "20240211"), ("InstallLocation", "\"C:\\Program Files\\7-Zip\"")]);
        let d = HashMap::from([("EstimatedSize".to_string(), 5u32)]);
        let p = parse_program("HKLM\\X\\7-Zip", &s, &d).unwrap();
        assert_eq!((p.name.as_str(), p.install_date.as_deref(), p.size), ("7-Zip 23.01", Some("2024-02-11"), 5120));
        assert_eq!(p.install_location.as_deref(), Some("C:\\Program Files\\7-Zip"));
    }

    #[test]
    fn skips_system_components_updates_and_nameless_entries() {
        let base = [("DisplayName", "X"), ("UninstallString", "u")];
        assert!(parse_program("k", &m(&base), &HashMap::new()).is_some());
        assert!(parse_program("k", &m(&base), &HashMap::from([("SystemComponent".to_string(), 1)])).is_none());
        assert!(parse_program("k", &m(&[("DisplayName", "KB1"), ("UninstallString", "u"), ("ParentKeyName", "OS")]), &HashMap::new()).is_none());
        assert!(parse_program("k", &m(&[("DisplayName", "X"), ("UninstallString", "u"), ("ReleaseType", "Security Update")]), &HashMap::new()).is_none());
        assert!(parse_program("k", &m(&[("UninstallString", "u")]), &HashMap::new()).is_none());
        assert!(parse_program("k", &m(&[("DisplayName", "X")]), &HashMap::new()).is_none(), "no way to uninstall it");
        assert!(parse_program("k", &m(&[("DisplayName", "X"), ("UninstallString", "u"), ("InstallDate", "2024-2")]), &HashMap::new()).unwrap().install_date.is_none());
    }

    #[test]
    fn fill_sizes_measures_only_programs_without_a_recorded_size() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.bin"), vec![0u8; 300]).unwrap();
        let mk = |size| Program { id: "k".into(), name: "n".into(), publisher: String::new(), version: String::new(), install_location: Some(d.path().to_string_lossy().into_owned()), install_date: None, size, uninstall_string: "u".into(), quiet_uninstall_string: None };
        let mut v = vec![mk(0), mk(7)];
        fill_sizes(&mut v);
        assert_eq!((v[0].size, v[1].size), (300, 7));
    }

    #[test]
    fn uninstall_cmdline_wraps_command_and_prefers_quiet_only_when_asked() {
        let p = Program { id: "k".into(), name: "n".into(), publisher: String::new(), version: String::new(), install_location: None, install_date: None, size: 0, uninstall_string: "\"C:\\a b\\u.exe\" /x".into(), quiet_uninstall_string: Some("u.exe /S".into()) };
        assert_eq!(uninstall_cmdline(&p, false), "/C \"\"C:\\a b\\u.exe\" /x\"");
        assert_eq!(uninstall_cmdline(&p, true), "/C \"u.exe /S\"");
    }

    #[test]
    fn detects_access_denied_on_either_stream() {
        assert!(is_access_denied("ERROR: Access is denied.", ""));
        assert!(is_access_denied("", "Access is denied"));
        assert!(!is_access_denied("ERROR: The system was unable to find the specified registry key", ""));
    }

    #[test]
    fn reg_errors_read_stderr_and_explain_access_denied() {
        assert!(reg_error_message("ERROR: Access is denied.\r\n", "").contains("administrator"));
        assert_eq!(reg_error_message("", "The system was unable to find the specified registry key or value.\n"), "The system was unable to find the specified registry key or value.");
        assert_eq!(reg_error_message(" ", ""), "reg.exe failed without a message");
    }

    #[test]
    fn registry_deletion_allow_list() {
        assert!(registry_key_deletable("HKCU\\Software\\Acme\\Widget"));
        assert!(registry_key_deletable("HKLM\\SOFTWARE\\WOW6432Node\\Acme"));
        assert!(registry_key_deletable("HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Acme"));
        assert!(registry_key_deletable("HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{GUID}"));
        for bad in [
            "HKCU\\Software", "HKCU\\Software\\", "HKLM\\SOFTWARE\\Microsoft", "HKLM\\SOFTWARE\\Microsoft\\Windows", "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            "HKLM\\SYSTEM\\CurrentControlSet", "HKCR\\*", "HKCU\\Software\\Classes\\x", "HKCU\\Software\\..\\Evil", "HKLM\\SOFTWARE\\Policies\\X", "HKLM\\SOFTWARE\\WOW6432Node",
            "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "HKCU\\Software\\\\Acme",
        ] {
            assert!(!registry_key_deletable(bad), "{bad} must be refused");
        }
    }
}
