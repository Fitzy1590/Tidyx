//! The elevated step. TidyX relaunches itself with `--elevated-job <file>` through a Windows prompt.
//! That process runs a fixed command set and exits. It never opens a window and trusts nothing in the
//! job file: every key is checked against the allow list again, and stale jobs are refused.
use crate::error::{AppError, Result};
use crate::uninstall::registry_key_deletable;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A job older than this is refused, so a leftover file cannot be replayed later.
pub const MAX_AGE_SECS: u64 = 300;
pub const MAX_OPS: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    DeleteRegistryKey { key: String },
    /// Empties the Windows Update download folder. Takes no path: the folder comes from `SystemRoot`.
    CleanWindowsUpdate,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Job {
    /// Unix seconds when the job was written.
    pub created: u64,
    pub ops: Vec<Op>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobResult {
    pub deleted: Vec<String>,
    pub failed: Vec<(String, String)>,
    #[serde(default)]
    pub cleaned: Option<crate::cleaner::CleanReport>,
}

pub fn parse_job(text: &str) -> Result<Job> {
    serde_json::from_str(text).map_err(|e| AppError::new("bad_job", e.to_string()))
}

/// Where registry backups go. Derived here from the environment, never taken from the job file, so the
/// elevated process cannot be pointed at another folder.
pub fn backup_dir_from_env(get: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    get("LOCALAPPDATA").filter(|v| !v.is_empty()).map(|v| PathBuf::from(v).join("app.tidyx.desktop").join("registry-backups"))
}

/// Runs every op through `delete`. Refuses the whole job when it is stale, too large or empty; refuses a
/// single op when its key is outside the allow list.
pub fn run_job(job: &Job, now: u64, backup_dir: &Path, delete: &dyn Fn(&str, &Path) -> Result<()>, clean_wu: &dyn Fn() -> Result<crate::cleaner::CleanReport>) -> Result<JobResult> {
    if now.saturating_sub(job.created) > MAX_AGE_SECS || job.created > now + 60 {
        return Err(AppError::new("stale_job", "the request is too old or from the future, start it again"));
    }
    if job.ops.is_empty() || job.ops.len() > MAX_OPS {
        return Err(AppError::new("bad_job", format!("a job needs between 1 and {MAX_OPS} operations")));
    }
    let mut res = JobResult::default();
    for op in &job.ops {
        match op {
            Op::DeleteRegistryKey { key } => {
                let r = if registry_key_deletable(key) { delete(key, backup_dir) } else { Err(AppError::new("refused", format!("TidyX will not delete registry key {key}"))) };
                match r {
                    Ok(()) => res.deleted.push(key.clone()),
                    Err(e) => res.failed.push((key.clone(), e.message)),
                }
            }
            Op::CleanWindowsUpdate => match clean_wu() {
                Ok(r) => res.cleaned = Some(r),
                Err(e) => res.failed.push(("win.update".into(), e.message)),
            },
        }
    }
    Ok(res)
}

/// Starts or stops a Windows service through `net`. True when the command worked.
#[cfg(windows)]
fn net_service(name: &str, start: bool) -> bool {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new("net");
    c.args(if start { vec!["start", name] } else { vec!["stop", name, "/y"] }).creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c.status().is_ok_and(|s| s.success())
}

#[cfg(not(windows))]
fn net_service(_: &str, _: bool) -> bool {
    false
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Entry point of the elevated process. Returns its exit code: 0 when the result file was written.
pub fn elevated_main(job_path: &Path) -> i32 {
    let result_path = job_path.with_extension("result.json");
    let run = || -> Result<JobResult> {
        let job = parse_job(&std::fs::read_to_string(job_path)?)?;
        let dir = backup_dir_from_env(|k| std::env::var(k).ok()).ok_or_else(|| AppError::new("no_env", "LOCALAPPDATA is not set"))?;
        let clean_wu = || {
            let w = std::env::var_os("SystemRoot").map(PathBuf::from).ok_or_else(|| AppError::new("no_env", "SystemRoot is not set"))?;
            crate::cleaner::clean_windows_update(&w, &net_service)
        };
        run_job(&job, now_secs(), &dir, &crate::uninstall::delete_registry_key, &clean_wu)
    };
    let out = match run() {
        Ok(r) => r,
        Err(e) => JobResult { deleted: vec![], failed: vec![("job".into(), e.message)], cleaned: None },
    };
    let _ = std::fs::remove_file(job_path);
    if std::fs::write(&result_path, serde_json::to_string(&out).unwrap_or_default()).is_ok() {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn noclean() -> Result<crate::cleaner::CleanReport> {
        Ok(Default::default())
    }

    fn job(created: u64, keys: &[&str]) -> Job {
        Job { created, ops: keys.iter().map(|k| Op::DeleteRegistryKey { key: (*k).into() }).collect() }
    }

    #[test]
    fn runs_allowed_keys_and_refuses_others_without_calling_delete() {
        let seen = RefCell::new(Vec::new());
        let del = |k: &str, _: &Path| {
            seen.borrow_mut().push(k.to_owned());
            Ok(())
        };
        let r = run_job(&job(1000, &["HKLM\\SOFTWARE\\Acme", "HKLM\\SOFTWARE\\Microsoft", "HKLM\\SYSTEM\\X"]), 1010, Path::new("b"), &del, &noclean).unwrap();
        assert_eq!(r.deleted, ["HKLM\\SOFTWARE\\Acme"]);
        assert_eq!(r.failed.len(), 2);
        assert_eq!(*seen.borrow(), ["HKLM\\SOFTWARE\\Acme"], "refused keys never reach the deleter");
    }

    #[test]
    fn clean_windows_update_op_runs_the_cleaner_and_reports_it() {
        let j = parse_job(r#"{"created":5,"ops":[{"op":"clean_windows_update"}]}"#).unwrap();
        let r = run_job(&j, 6, Path::new("b"), &|_: &str, _: &Path| Ok(()), &|| Ok(crate::cleaner::CleanReport { deleted: 3, bytes: 9, skipped: 1 })).unwrap();
        assert_eq!(r.cleaned.map(|c| (c.deleted, c.bytes, c.skipped)), Some((3, 9, 1)));
    }

    #[test]
    fn delete_failures_are_reported_per_key() {
        let del = |k: &str, _: &Path| if k.ends_with("Bad") { Err(AppError::new("registry", "nope")) } else { Ok(()) };
        let r = run_job(&job(5, &["HKCU\\Software\\Good", "HKCU\\Software\\Bad"]), 6, Path::new("b"), &del, &noclean).unwrap();
        assert_eq!((r.deleted.len(), r.failed), (1, vec![("HKCU\\Software\\Bad".to_string(), "nope".to_string())]));
    }

    #[test]
    fn stale_future_empty_and_oversized_jobs_are_refused() {
        let del = |_: &str, _: &Path| Ok(());
        let b = Path::new("b");
        assert_eq!(run_job(&job(0, &["HKCU\\Software\\A"]), MAX_AGE_SECS + 1, b, &del, &noclean).unwrap_err().code, "stale_job");
        assert_eq!(run_job(&job(10_000, &["HKCU\\Software\\A"]), 100, b, &del, &noclean).unwrap_err().code, "stale_job");
        assert_eq!(run_job(&job(100, &[]), 100, b, &del, &noclean).unwrap_err().code, "bad_job");
        let many: Vec<String> = (0..=MAX_OPS).map(|i| format!("HKCU\\Software\\K{i}")).collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        assert_eq!(run_job(&job(100, &refs), 100, b, &del, &noclean).unwrap_err().code, "bad_job");
    }

    #[test]
    fn job_file_rejects_unknown_ops_and_fields() {
        assert!(parse_job(r#"{"created":1,"ops":[{"op":"delete_registry_key","key":"HKCU\\Software\\A"}]}"#).is_ok());
        assert!(parse_job(r#"{"created":1,"ops":[{"op":"run_program","path":"cmd.exe"}]}"#).is_err());
        assert!(parse_job(r#"{"created":1,"ops":[],"backup_dir":"C:\\x"}"#).is_err(), "no caller-chosen backup folder");
    }

    #[test]
    fn backup_dir_comes_only_from_localappdata() {
        let d = backup_dir_from_env(|k| (k == "LOCALAPPDATA").then(|| "C:\\L".to_string())).unwrap();
        assert!(d.ends_with("registry-backups") && d.to_string_lossy().contains("app.tidyx.desktop"));
        assert!(backup_dir_from_env(|_| None).is_none());
    }

    #[test]
    fn main_writes_a_result_file_and_removes_the_job() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("j.json");
        std::fs::write(&p, "{ not json").unwrap();
        assert_eq!(elevated_main(&p), 0);
        let res: JobResult = serde_json::from_str(&std::fs::read_to_string(d.path().join("j.result.json")).unwrap()).unwrap();
        assert_eq!(res.failed[0].0, "job");
        assert!(!p.exists(), "job file removed after use");
    }
}
