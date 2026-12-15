use super::{is_access_denied, norm, parse_program, reg_error_message, registry_key_deletable, Program, RegListing};
use crate::error::{AppError, Result};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::{RegKey, HKEY};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const UNINSTALL: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
const UNINSTALL_WOW: &str = "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
const STR_VALUES: [&str; 9] = ["DisplayName", "Publisher", "DisplayVersion", "InstallLocation", "InstallDate", "UninstallString", "QuietUninstallString", "ParentKeyName", "ReleaseType"];

fn hive(name: &str) -> Option<HKEY> {
    match name {
        "HKLM" => Some(HKEY_LOCAL_MACHINE),
        "HKCU" => Some(HKEY_CURRENT_USER),
        _ => None,
    }
}

fn open(key: &str) -> Option<RegKey> {
    let (h, rest) = key.split_once('\\')?;
    RegKey::predef(hive(&h.to_uppercase())?).open_subkey(rest).ok()
}

pub fn key_exists(key: &str) -> bool {
    open(key).is_some()
}

pub fn list_programs() -> Result<Vec<Program>> {
    let mut out: Vec<Program> = Vec::new();
    for (h, sub) in [("HKLM", UNINSTALL), ("HKLM", UNINSTALL_WOW), ("HKCU", UNINSTALL)] {
        let Some(root) = hive(h).and_then(|k| RegKey::predef(k).open_subkey(sub).ok()) else { continue };
        for name in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey(&name) else { continue };
            let strs: HashMap<String, String> = STR_VALUES.iter().filter_map(|v| k.get_value::<String, _>(v).ok().map(|s| (v.to_string(), s))).collect();
            let dwords: HashMap<String, u32> = ["SystemComponent", "EstimatedSize"].iter().filter_map(|v| k.get_value::<u32, _>(v).ok().map(|d| (v.to_string(), d))).collect();
            let id = format!("{h}\\{sub}\\{name}");
            if let Some(p) = parse_program(&id, &strs, &dwords) {
                // The same program is often listed in both the 64-bit and 32-bit views.
                if !out.iter().any(|o| o.name == p.name && o.version == p.version) {
                    out.push(p);
                }
            }
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    Ok(out)
}

fn subkeys(parent: &str) -> Vec<String> {
    open(parent).map(|k| k.enum_keys().flatten().collect()).unwrap_or_default()
}

/// Subkey names under the three `Software` locations, plus one level inside a key named after the publisher.
pub fn registry_listing(p: &Program) -> RegListing {
    let vendor = norm(&p.publisher);
    let mut out: RegListing = Vec::new();
    for parent in ["HKCU\\Software", "HKLM\\SOFTWARE", "HKLM\\SOFTWARE\\WOW6432Node"] {
        let subs = subkeys(parent);
        if vendor.len() >= 4 {
            for s in subs.iter().filter(|s| norm(s) == vendor) {
                let inner = format!("{parent}\\{s}");
                out.push((inner.clone(), subkeys(&inner)));
            }
        }
        out.push((parent.to_owned(), subs));
    }
    out
}

fn raw_hidden(cmd: &mut Command) -> &mut Command {
    cmd.creation_flags(CREATE_NO_WINDOW)
}

/// Runs the program's own uninstaller and waits for it. Some uninstallers hand off to a second process
/// and return at once, so a clean exit does not prove the program is gone: the caller scans afterwards.
pub fn run_uninstall(p: &Program, quiet: bool) -> Result<i32> {
    let args = super::uninstall_cmdline(p, quiet);
    match Command::new("cmd").raw_arg(&args).status() {
        Ok(st) => Ok(st.code().unwrap_or(-1)),
        // ERROR_ELEVATION_REQUIRED: the uninstaller's manifest demands admin, which CreateProcess cannot grant.
        // Retry through the Windows prompt, with the installer's window visible.
        Err(e) if e.raw_os_error() == Some(740) => shell_runas(Path::new("cmd.exe"), &args, true),
        Err(e) => Err(AppError::new("io", e.to_string())),
    }
}

/// Creates a System Restore point. Needs administrator rights and System Protection turned on.
pub fn create_restore_point(description: &str) -> Result<()> {
    let out = raw_hidden(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", "Checkpoint-Computer -Description $env:TIDYX_RP -RestorePointType MODIFY_SETTINGS"]).env("TIDYX_RP", description))
        .output()
        .map_err(|e| AppError::new("io", e.to_string()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(AppError::new("restore_point", String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("could not create a restore point").to_owned()))
    }
}

/// Exports the key to a `.reg` file in `backup_dir`, then deletes it. Refuses keys outside the allow list.
pub fn delete_registry_key(key: &str, backup_dir: &Path) -> Result<()> {
    if !registry_key_deletable(key) {
        return Err(AppError::new("refused", format!("TidyX will not delete registry key {key}")));
    }
    std::fs::create_dir_all(backup_dir)?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let file = backup_dir.join(format!("{stamp}-{}.reg", key.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect::<String>()));
    let run = |args: &[&str]| -> Result<()> {
        let o = raw_hidden(Command::new("reg").args(args)).output().map_err(|e| AppError::new("io", e.to_string()))?;
        if o.status.success() {
            Ok(())
        } else {
            let (err, out) = (String::from_utf8_lossy(&o.stderr), String::from_utf8_lossy(&o.stdout));
            Err(AppError::new(if is_access_denied(&err, &out) { "elevation" } else { "registry" }, reg_error_message(&err, &out)))
        }
    };
    run(&["export", key, &file.to_string_lossy(), "/y"])?;
    run(&["delete", key, "/f"])
}

/// Starts `exe args` with the Windows administrator prompt and waits for it. Returns its exit code.
/// Declining the prompt is an `cancelled` error. The window stays hidden.
pub fn launch_elevated(exe: &Path, args: &str) -> Result<i32> {
    shell_runas(exe, args, false)
}

fn shell_runas(exe: &Path, args: &str, show: bool) -> Result<i32> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let (verb, file, params) = (wide("runas"), wide(&exe.to_string_lossy()), wide(args));
    // SAFETY: all-zero is a valid SHELLEXECUTEINFOW; the wide strings outlive the call.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = i32::from(show); // SW_HIDE (0) or SW_SHOWNORMAL (1)
    // SAFETY: `info` is fully initialised above.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        // SAFETY: plain thread-local error read.
        let code = unsafe { GetLastError() };
        return Err(if code == ERROR_CANCELLED { AppError::new("cancelled", "The administrator prompt was cancelled.") } else { AppError::new("io", format!("could not start the elevated step (error {code})")) });
    }
    let mut exit = 0u32;
    // SAFETY: hProcess is valid because SEE_MASK_NOCLOSEPROCESS was set and the call succeeded.
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut exit);
        CloseHandle(info.hProcess);
    }
    Ok(exit as i32)
}
