//! Thin command layer. All logic lives in `tidyx-core`; this file only converts arguments and manages state.
use crate::AppState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};
use tidyx_core::archive::{self, ExtractMode};
use tidyx_core::cleaner::{self, Env, Target};
use tidyx_core::disk::{self, Child, ExtStat};
use tidyx_core::error::{AppError, Result};
use tidyx_core::explorer::{self, Conflict, Entry, Properties};
use tidyx_core::remote::{self, adb::AdbDevice, RemoteEntry, RemoteFs};
use tidyx_core::uninstall::{self, Kind, Leftover, Program, ScanMode};
use tidyx_core::tools::{self, DupGroup, RenamePlan, Rule};

fn paths(v: &[String]) -> Vec<PathBuf> {
    v.iter().map(PathBuf::from).collect()
}

fn policy(s: &str) -> Conflict {
    match s {
        "overwrite" => Conflict::Overwrite,
        "rename" => Conflict::Rename,
        _ => Conflict::Skip,
    }
}

fn journal_file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_local_data_dir().ok().map(|d| d.join("journal").join("ops.jsonl"))
}

fn log_op(app: &AppHandle, op: &str, items: &[PathBuf], ok: bool) {
    if let Some(f) = journal_file(app) {
        let refs: Vec<&Path> = items.iter().map(|p| p.as_path()).collect();
        let _ = explorer::journal(&f, op, &refs, ok);
    }
}

// ---------- explorer ----------

#[tauri::command]
pub fn home_dir() -> String {
    std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_else(|_| "/".into())
}

/// Runs blocking work off the UI thread. Plain `fn` commands run on it and freeze the window while disks are busy.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| AppError::new("join", e.to_string()))?
}

#[derive(Serialize)]
pub struct Place {
    name: String,
    path: String,
}

/// The user's standard folders that exist on disk (Desktop, Downloads, Documents, Music, Pictures, Videos).
#[tauri::command]
pub async fn known_folders() -> Result<Vec<Place>> {
    blocking(|| {
        let home = std::path::PathBuf::from(home_dir());
        Ok(["Desktop", "Downloads", "Documents", "Music", "Pictures", "Videos"]
            .iter()
            .map(|n| (n, home.join(n)))
            .filter(|(_, p)| p.is_dir())
            .map(|(n, p)| Place { name: (*n).into(), path: p.to_string_lossy().into_owned() })
            .collect())
    })
    .await
}

#[derive(Serialize)]
pub struct Volume {
    path: String,
    name: String,
    total: u64,
    free: u64,
}

#[tauri::command]
pub async fn volumes() -> Result<Vec<Volume>> {
    blocking(|| Ok(sysinfo::Disks::new_with_refreshed_list()
        .iter()
        .map(|d| Volume {
            path: d.mount_point().to_string_lossy().into_owned(),
            name: d.name().to_string_lossy().into_owned(),
            total: d.total_space(),
            free: d.available_space(),
        })
        .collect()))
    .await
}

#[tauri::command]
pub async fn list_dir(path: String) -> Result<Vec<Entry>> {
    blocking(move || {
        explorer::list_dir(Path::new(&path))
    })
    .await
}

/// Names that would collide if `srcs` went into `dst`.
#[tauri::command]
pub async fn fs_conflicts(srcs: Vec<String>, dst: String) -> Result<Vec<String>> {
    blocking(move || Ok(explorer::conflicts(&paths(&srcs), Path::new(&dst)))).await
}

/// Watches `path` for this pane group; an empty path stops the watch. Emits `fs://changed` with the path.
#[tauri::command]
pub fn watch_dir(app: AppHandle, state: State<'_, AppState>, group: String, path: String) {
    let mut w = state.watchers.lock().unwrap();
    w.remove(&group);
    if path.is_empty() || path.contains("://") {
        return;
    }
    let p = path.clone();
    if let Ok(h) = explorer::watch(Path::new(&path), std::time::Duration::from_millis(250), move || {
        let _ = app.emit("fs://changed", &p);
    }) {
        w.insert(group, h);
    }
}

#[tauri::command]
pub async fn fs_copy(app: AppHandle, srcs: Vec<String>, dst: String, policy_name: String) -> Result<Vec<(String, String)>> {
    blocking(move || {
        let items = paths(&srcs);
        let mut done = Vec::new();
        let mut res = Ok(());
        for s in &items {
            match explorer::copy(s, Path::new(&dst), policy(&policy_name)) {
                Ok(Some(d)) => done.push((s.to_string_lossy().into_owned(), d.to_string_lossy().into_owned())),
                Ok(None) => {}
                Err(e) => {
                    res = Err(e);
                    break;
                }
            }
        }
        log_op(&app, "copy", &items, res.is_ok());
        res.map(|_| done)
    })
    .await
}

#[tauri::command]
pub async fn fs_move(app: AppHandle, srcs: Vec<String>, dst: String, policy_name: String) -> Result<Vec<(String, String)>> {
    blocking(move || {
        let items = paths(&srcs);
        let mut done = Vec::new();
        let mut res = Ok(());
        for s in &items {
            match explorer::move_to(s, Path::new(&dst), policy(&policy_name)) {
                Ok(Some(d)) => done.push((s.to_string_lossy().into_owned(), d.to_string_lossy().into_owned())),
                Ok(None) => {}
                Err(e) => {
                    res = Err(e);
                    break;
                }
            }
        }
        log_op(&app, "move", &items, res.is_ok());
        res.map(|_| done)
    })
    .await
}

/// Undo of a move: `pairs` are (original path, current path).
#[tauri::command]
pub async fn fs_undo_move(app: AppHandle, pairs: Vec<(String, String)>) -> Result<()> {
    blocking(move || {
        let items: Vec<PathBuf> = pairs.iter().map(|p| PathBuf::from(&p.1)).collect();
        let r = pairs.iter().try_for_each(|(orig, cur)| explorer::move_exact(Path::new(cur), Path::new(orig)));
        log_op(&app, "undo_move", &items, r.is_ok());
        r
    })
    .await
}

#[tauri::command]
pub async fn fs_rename(app: AppHandle, path: String, new_name: String) -> Result<String> {
    blocking(move || {
        let r = explorer::rename(Path::new(&path), &new_name);
        log_op(&app, "rename", &[PathBuf::from(&path)], r.is_ok());
        r.map(|p| p.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
pub async fn fs_create(app: AppHandle, dir: String, name: String, is_dir: bool) -> Result<String> {
    blocking(move || {
        let r = explorer::create(Path::new(&dir), &name, is_dir);
        log_op(&app, "create", &[Path::new(&dir).join(&name)], r.is_ok());
        r.map(|p| p.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
pub async fn fs_trash(app: AppHandle, items: Vec<String>) -> Result<()> {
    blocking(move || {
        let ps = paths(&items);
        let r = explorer::trash_many(&ps);
        log_op(&app, "trash", &ps, r.is_ok());
        r
    })
    .await
}

/// Undo of a Recycle Bin delete: puts the items back where they were.
#[tauri::command]
pub async fn fs_restore(app: AppHandle, items: Vec<String>) -> Result<usize> {
    blocking(move || {
        let ps = paths(&items);
        let r = explorer::restore_trashed(&ps);
        log_op(&app, "restore", &ps, r.is_ok());
        r
    })
    .await
}

/// Permanent delete. The frontend must confirm first (SPEC §3.1).
#[tauri::command]
pub async fn fs_delete(app: AppHandle, items: Vec<String>) -> Result<()> {
    blocking(move || {
        let ps = paths(&items);
        let r = ps.iter().try_for_each(|p| explorer::delete_permanent(p));
        log_op(&app, "delete", &ps, r.is_ok());
        r
    })
    .await
}

/// Starts a new folder-size generation. Walks from older generations stop at their next check.
#[tauri::command]
pub fn dir_sizes_reset(state: State<'_, AppState>, group: String) -> u64 {
    let epoch = state.size_epochs.lock().unwrap().entry(group).or_default().clone();
    epoch.fetch_add(1, Ordering::SeqCst) + 1
}

/// Folder size in bytes, or null when a newer generation cancelled the walk.
#[tauri::command]
pub async fn dir_size(state: State<'_, AppState>, group: String, path: String, epoch: u64) -> Result<Option<u64>> {
    let cur = state.size_epochs.lock().unwrap().entry(group).or_default().clone();
    tauri::async_runtime::spawn_blocking(move || explorer::dir_size(Path::new(&path), &|| cur.load(Ordering::Relaxed) != epoch))
        .await
        .map_err(|e| AppError::new("join", e.to_string()))
}

// ---------- search ----------

/// Starts (or restarts) the background name index over every mounted drive.
#[tauri::command]
pub async fn search_start(state: State<'_, AppState>) -> Result<()> {
    let search = state.search.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Where programs live come first, so they are searchable within seconds; whole drives follow.
        let mut roots: Vec<std::path::PathBuf> = Vec::new();
        for var in ["ProgramData", "APPDATA"] {
            if let Ok(v) = std::env::var(var) {
                roots.push(Path::new(&v).join("Microsoft/Windows/Start Menu"));
            }
        }
        for var in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Ok(v) = std::env::var(var) {
                roots.push(v.into());
            }
        }
        if let Ok(v) = std::env::var("LOCALAPPDATA") {
            roots.push(Path::new(&v).join("Programs"));
        }
        roots.push(home_dir().into());
        roots.retain(|p| p.is_dir());
        // Warm the icon cache with Start Menu shortcuts so the first search already has icons.
        let menus: Vec<_> = roots.iter().filter(|p| p.ends_with("Start Menu")).cloned().collect();
        std::thread::spawn(move || tidyx_core::icons::prefetch(&menus));
        roots.extend(sysinfo::Disks::new_with_refreshed_list().iter().map(|d| d.mount_point().to_path_buf()));
        search.start(roots);
    })
    .await
    .map_err(|e| AppError::new("join", e.to_string()))
}

/// App icons (PNG data URLs) for shortcuts and executables, aligned with `paths`. Windows only.
#[tauri::command]
pub async fn file_icons(paths: Vec<String>) -> Result<Vec<Option<String>>> {
    blocking(move || Ok(tidyx_core::icons::file_icons(&paths))).await
}

#[tauri::command]
pub fn search_status(state: State<'_, AppState>) -> tidyx_core::search::Status {
    state.search.status()
}

#[tauri::command]
pub async fn search_query(state: State<'_, AppState>, q: String, limit: usize) -> Result<Vec<tidyx_core::search::Hit>> {
    let search = state.search.clone();
    tauri::async_runtime::spawn_blocking(move || search.query(&q, limit.min(200))).await.map_err(|e| AppError::new("join", e.to_string()))
}

/// Opens the Windows Properties dialog. Returns false when unavailable (the UI then shows its own panel).
#[tauri::command]
pub fn show_properties(path: String) -> bool {
    explorer::show_native_properties(Path::new(&path))
}

/// Opens a file with its default app. Local paths only.
#[tauri::command]
pub fn open_path(path: String) -> Result<()> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(AppError::new("not_found", "file no longer exists").at(p));
    }
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(p).spawn()?;
    Ok(())
}

#[tauri::command]
pub async fn fs_properties(path: String) -> Result<Properties> {
    blocking(move || {
        explorer::properties(Path::new(&path))
    })
    .await
}

// ---------- disk ----------

#[derive(Serialize)]
pub struct ScanInfo {
    id: u32,
    root: u32,
    size: u64,
    alloc: u64,
    nodes: usize,
    errors: u32,
    millis: u128,
}

#[tauri::command]
pub async fn disk_scan(state: State<'_, AppState>, path: String) -> Result<ScanInfo> {
    let t0 = std::time::Instant::now();
    let tree = tauri::async_runtime::spawn_blocking(move || disk::scan_dir(Path::new(&path)))
        .await
        .map_err(|e| AppError::new("join", e.to_string()))?;
    let id = state.next_scan.fetch_add(1, Ordering::Relaxed);
    let info = ScanInfo { id, root: 0, size: tree.nodes[0].size, alloc: tree.nodes[0].alloc, nodes: tree.nodes.len(), errors: tree.errors, millis: t0.elapsed().as_millis() };
    state.scans.lock().unwrap().insert(id, tree);
    Ok(info)
}

#[tauri::command]
pub fn disk_children(state: State<'_, AppState>, scan: u32, node: u32, limit: usize) -> Result<Vec<Child>> {
    let g = state.scans.lock().unwrap();
    let t = g.get(&scan).ok_or_else(|| AppError::new("no_scan", "unknown scan id"))?;
    Ok(t.top_children(node, limit))
}

#[tauri::command]
pub fn disk_top(state: State<'_, AppState>, scan: u32, per_cat: usize) -> Result<disk::TopReport> {
    let g = state.scans.lock().unwrap();
    let t = g.get(&scan).ok_or_else(|| AppError::new("no_scan", "unknown scan id"))?;
    Ok(t.top_report(if cfg!(windows) { '\\' } else { '/' }, per_cat))
}

#[tauri::command]
pub fn disk_ext(state: State<'_, AppState>, scan: u32) -> Result<std::collections::HashMap<String, ExtStat>> {
    let g = state.scans.lock().unwrap();
    Ok(g.get(&scan).ok_or_else(|| AppError::new("no_scan", "unknown scan id"))?.ext.clone())
}

// ---------- uninstall ----------

#[tauri::command]
pub async fn programs_list(state: State<'_, AppState>) -> Result<Vec<Program>> {
    let list = tauri::async_runtime::spawn_blocking(|| {
        let mut l = uninstall::list_programs()?;
        uninstall::fill_sizes(&mut l);
        Ok::<_, AppError>(l)
    })
    .await
    .map_err(|e| AppError::new("join", e.to_string()))??;
    *state.programs.lock().unwrap() = list.clone();
    Ok(list)
}

fn program_by_id(state: &AppState, id: &str) -> Result<Program> {
    state.programs.lock().unwrap().iter().find(|p| p.id == id).cloned().ok_or_else(|| AppError::new("no_program", "unknown program, reload the list"))
}

/// Optional restore point, then the program's own uninstaller. Returns its exit code.
#[tauri::command]
pub async fn program_uninstall(app: AppHandle, state: State<'_, AppState>, id: String, quiet: bool, restore_point: bool) -> Result<i32> {
    let p = program_by_id(&state, &id)?;
    let name = p.name.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        if restore_point {
            uninstall::create_restore_point(&format!("TidyX: before uninstalling {}", p.name))?;
        }
        uninstall::run_uninstall(&p, quiet)
    })
    .await
    .map_err(|e| AppError::new("join", e.to_string()))?;
    log_op(&app, "uninstall", &[PathBuf::from(name)], r.is_ok());
    r
}

#[derive(Serialize)]
pub struct ProgramLeftovers {
    program: String,
    name: String,
    items: Vec<Leftover>,
}

/// Leftover scan for one or more programs. Item ids are made unique across the whole scan (`<n>:<id>`),
/// and the whole result replaces the stored one, so a later delete can only name items from this scan.
#[tauri::command]
pub async fn leftovers_scan(state: State<'_, AppState>, ids: Vec<String>, mode: ScanMode) -> Result<Vec<ProgramLeftovers>> {
    let mut jobs: Vec<(Program, bool)> = Vec::new();
    for id in &ids {
        let p = program_by_id(&state, id)?;
        let shared = state.programs.lock().unwrap().iter().any(|o| o.id != p.id && !o.publisher.is_empty() && o.publisher.eq_ignore_ascii_case(&p.publisher));
        jobs.push((p, shared));
    }
    let found = tauri::async_runtime::spawn_blocking(move || {
        let roots = uninstall::roots_from_env(|k| std::env::var(k).ok());
        jobs.into_iter()
            .enumerate()
            .map(|(n, (p, shared))| {
                let mut v = uninstall::scan_files(&p, mode, &roots, shared);
                v.extend(uninstall::scan_registry(&p, mode, &uninstall::registry_listing(&p), uninstall::key_exists(&p.id), shared));
                for l in &mut v {
                    l.id = format!("{n}:{}", l.id);
                }
                ProgramLeftovers { program: p.id, name: p.name, items: v }
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| AppError::new("join", e.to_string()))?;
    *state.leftovers.lock().unwrap() = found.iter().flat_map(|g| g.items.iter()).map(|l| (l.id.clone(), l.clone())).collect();
    Ok(found)
}

#[derive(Serialize)]
pub struct LeftoverReport {
    deleted: Vec<String>,
    failed: Vec<(String, String)>,
    /// Registry keys that were refused for lack of rights. The UI may offer `leftovers_delete_elevated`.
    needs_admin: Vec<String>,
}

/// Files and folders go to the Recycle Bin. Registry keys are exported to a `.reg` backup first.
#[tauri::command]
pub fn leftovers_delete(app: AppHandle, state: State<'_, AppState>, ids: Vec<String>) -> Result<LeftoverReport> {
    let backup = app.path().app_local_data_dir().map_err(|e| AppError::new("path", e.to_string()))?.join("registry-backups");
    let mut rep = LeftoverReport { deleted: vec![], failed: vec![], needs_admin: vec![] };
    for id in ids {
        let Some(l) = state.leftovers.lock().unwrap().get(&id).cloned() else {
            rep.failed.push((id, "not in the last scan".into()));
            continue;
        };
        let r = match l.kind {
            Kind::Registry => uninstall::delete_registry_key(&l.path, &backup),
            _ => explorer::trash(Path::new(&l.path)),
        };
        log_op(&app, "leftover", &[PathBuf::from(&l.path)], r.is_ok());
        match r {
            Ok(()) => {
                state.leftovers.lock().unwrap().remove(&id);
                rep.deleted.push(id);
            }
            Err(e) if e.code == "elevation" && l.kind == Kind::Registry => rep.needs_admin.push(id),
            Err(e) => rep.failed.push((id, e.message)),
        }
    }
    Ok(rep)
}

/// Deletes registry leftovers through the elevated step: this exe relaunched with a Windows prompt.
/// Only keys from the last scan are sent, and the elevated side checks them against the allow list again.
#[tauri::command]
pub async fn leftovers_delete_elevated(app: AppHandle, state: State<'_, AppState>, ids: Vec<String>) -> Result<LeftoverReport> {
    use tidyx_core::elevated::{now_secs, Job, JobResult, Op};
    let picked: Vec<Leftover> = {
        let g = state.leftovers.lock().unwrap();
        ids.iter().filter_map(|i| g.get(i)).filter(|l| l.kind == Kind::Registry).cloned().collect()
    };
    if picked.is_empty() {
        return Err(AppError::new("nothing", "no registry keys from the last scan to delete"));
    }
    let dir = app.path().app_local_data_dir().map_err(|e| AppError::new("path", e.to_string()))?.join("jobs");
    std::fs::create_dir_all(&dir)?;
    let job_path = dir.join(format!("job-{}.json", now_secs()));
    let job = Job { created: now_secs(), ops: picked.iter().map(|l| Op::DeleteRegistryKey { key: l.path.clone() }).collect() };
    std::fs::write(&job_path, serde_json::to_string(&job).map_err(|e| AppError::new("json", e.to_string()))?)?;
    let exe = std::env::current_exe()?;
    let jp = job_path.clone();
    tauri::async_runtime::spawn_blocking(move || uninstall::launch_elevated(&exe, &format!("--elevated-job \"{}\"", jp.display())))
        .await
        .map_err(|e| AppError::new("join", e.to_string()))??;
    let result_path = job_path.with_extension("result.json");
    let res: JobResult = std::fs::read_to_string(&result_path).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| AppError::new("no_result", "the elevated step did not report back"))?;
    let _ = std::fs::remove_file(&result_path);
    let mut rep = LeftoverReport { deleted: vec![], failed: vec![], needs_admin: vec![] };
    for l in picked {
        if res.deleted.contains(&l.path) {
            state.leftovers.lock().unwrap().remove(&l.id);
            rep.deleted.push(l.id.clone());
        } else {
            let why = res.failed.iter().find(|(k, _)| *k == l.path || k == "job").map_or("not deleted".to_owned(), |(_, m)| m.clone());
            rep.failed.push((l.id.clone(), why));
        }
        log_op(&app, "leftover-elevated", &[PathBuf::from(&l.path)], res.deleted.contains(&l.path));
    }
    Ok(rep)
}

// ---------- archive ----------

fn recents_file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("recent_dests.json"))
}

#[tauri::command]
pub fn recent_dests(app: AppHandle) -> Vec<String> {
    recents_file(&app).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

#[derive(Serialize)]
pub struct ArchiveInfo {
    format: archive::Format,
    items: Vec<archive::Item>,
    total_bytes: u64,
}

#[tauri::command]
pub async fn archive_list(path: String, password: Option<String>) -> Result<ArchiveInfo> {
    blocking(move || {
        let (format, items) = archive::list(Path::new(&path), password.as_deref())?;
        let total_bytes = items.iter().map(|i| i.size).sum();
        Ok(ArchiveInfo { format, items, total_bytes })
    })
    .await
}

#[derive(Serialize)]
pub struct ExtractResult {
    dest: String,
    report: archive::Report,
}

#[tauri::command]
pub async fn archive_extract(app: AppHandle, path: String, base: String, mode: String, password: Option<String>) -> Result<ExtractResult> {
    blocking(move || {
        let (_, items) = archive::list(Path::new(&path), password.as_deref())?;
        let mode = match mode.as_str() {
            "here" => ExtractMode::Here,
            "folder" => ExtractMode::ToFolder,
            _ => ExtractMode::Smart,
        };
        let dest = archive::dest_dir(mode, Path::new(&path), Path::new(&base), &items);
        let report = archive::extract(Path::new(&path), &dest, password.as_deref())?;
        if let Some(f) = recents_file(&app) {
            let mut r = recent_dests(app.clone());
            r.retain(|x| x != &base);
            r.insert(0, base);
            r.truncate(10);
            if let Some(d) = f.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(f, serde_json::to_string(&r).unwrap_or_default());
        }
        Ok(ExtractResult { dest: dest.to_string_lossy().into_owned(), report })
    })
    .await
}

#[tauri::command]
pub async fn archive_compress(srcs: Vec<String>, dest: String, name: String) -> Result<ExtractResult> {
    blocking(move || {
        let (zip, report) = archive::compress_zip(&paths(&srcs), Path::new(&dest), &name)?;
        Ok(ExtractResult { dest: zip.to_string_lossy().into_owned(), report })
    })
    .await
}

// ---------- cleaner ----------

fn env() -> Env {
    let p = |k: &str| std::env::var_os(k).map(PathBuf::from);
    Env { temp: p("TEMP").or_else(|| p("TMPDIR")), local_app_data: p("LOCALAPPDATA"), app_data: p("APPDATA"), windir: p("WINDIR"), android_shared: None }
}

fn running(name: &str) -> bool {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let found = sys.processes().values().any(|p| p.name().to_string_lossy().eq_ignore_ascii_case(name));
    found
}

#[derive(Serialize)]
pub struct TargetInfo {
    #[serde(flatten)]
    target: Target,
    default_on: bool,
    needs_second_confirm: bool,
}

#[tauri::command]
pub fn cleaner_targets() -> Vec<TargetInfo> {
    cleaner::registry(&env()).into_iter().map(|t| TargetInfo { default_on: t.default_on(), needs_second_confirm: t.needs_second_confirm(), target: t }).collect()
}

#[tauri::command]
pub fn cleaner_scan(state: State<'_, AppState>, ids: Vec<String>) -> Vec<(String, u64, usize, Option<String>)> {
    let mut out = Vec::new();
    for t in cleaner::registry(&env()).into_iter().filter(|t| ids.contains(&t.id)) {
        let r = cleaner::scan(&t, &running);
        out.push((t.id.clone(), r.bytes, r.files.len(), r.blocked_by.clone()));
        state.clean_scans.lock().unwrap().insert(t.id.clone(), r);
    }
    out
}

/// Cleans only targets that were scanned first (dry-run before delete, SPEC §3.2).
#[tauri::command]
pub fn cleaner_clean(app: AppHandle, state: State<'_, AppState>, ids: Vec<String>) -> Result<cleaner::CleanReport> {
    let mut total = cleaner::CleanReport::default();
    for t in cleaner::registry(&env()).into_iter().filter(|t| ids.contains(&t.id)) {
        let scanned = state.clean_scans.lock().unwrap().remove(&t.id).ok_or_else(|| AppError::new("not_scanned", "scan this target before cleaning"))?;
        let files: Vec<PathBuf> = scanned.files.iter().map(|f| f.0.clone()).collect();
        let r = cleaner::clean(&t, &scanned);
        log_op(&app, "clean", &files, r.is_ok());
        let r = r?;
        total.deleted += r.deleted;
        total.bytes += r.bytes;
        total.skipped += r.skipped;
    }
    Ok(total)
}

/// Empties the Windows Update download folder through the elevated step (Windows asks for permission).
/// The elevated side takes the folder from `SystemRoot`; nothing here chooses a path for it.
#[tauri::command]
pub async fn cleaner_clean_elevated(app: AppHandle, state: State<'_, AppState>) -> Result<cleaner::CleanReport> {
    use tidyx_core::elevated::{now_secs, Job, JobResult, Op};
    let dir = app.path().app_local_data_dir().map_err(|e| AppError::new("path", e.to_string()))?.join("jobs");
    std::fs::create_dir_all(&dir)?;
    let job_path = dir.join(format!("job-{}.json", now_secs()));
    let job = Job { created: now_secs(), ops: vec![Op::CleanWindowsUpdate] };
    std::fs::write(&job_path, serde_json::to_string(&job).map_err(|e| AppError::new("json", e.to_string()))?)?;
    let exe = std::env::current_exe()?;
    let jp = job_path.clone();
    tauri::async_runtime::spawn_blocking(move || uninstall::launch_elevated(&exe, &format!("--elevated-job \"{}\"", jp.display())))
        .await
        .map_err(|e| AppError::new("join", e.to_string()))??;
    let result_path = job_path.with_extension("result.json");
    let res: JobResult = std::fs::read_to_string(&result_path).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| AppError::new("no_result", "the elevated step did not report back"))?;
    let _ = std::fs::remove_file(&result_path);
    state.clean_scans.lock().unwrap().remove("win.update");
    let ok = res.cleaned.is_some();
    log_op(&app, "clean-elevated", &[env().windir.unwrap_or_default().join("SoftwareDistribution/Download")], ok);
    res.cleaned.ok_or_else(|| AppError::new("clean_failed", res.failed.first().map_or("nothing was cleaned".to_owned(), |f| f.1.clone())))
}

// ---------- tools ----------

#[tauri::command]
pub fn rename_plan(files: Vec<String>, find: Option<String>, replace: String) -> Result<Vec<RenamePlan>> {
    tools::plan(&paths(&files), &Rule { find: find.filter(|f| !f.is_empty()), replace })
}

#[tauri::command]
pub async fn rename_apply(app: AppHandle, plans: Vec<RenamePlan>) -> Result<usize> {
    blocking(move || {
        let r = tools::apply(&plans);
        let from: Vec<PathBuf> = plans.iter().map(|p| p.from.clone()).collect();
        log_op(&app, "batch_rename", &from, r.is_ok());
        r
    })
    .await
}

#[tauri::command]
pub async fn find_dupes(roots: Vec<String>) -> Result<Vec<DupGroup>> {
    tauri::async_runtime::spawn_blocking(move || {
        let rs = paths(&roots);
        let refs: Vec<&Path> = rs.iter().map(|p| p.as_path()).collect();
        tools::find_duplicates(&refs)
    })
    .await
    .map_err(|e| AppError::new("join", e.to_string()))?
}

/// Irreversible. The frontend must confirm and show the SSD warning first.
#[tauri::command]
pub async fn shred_files(app: AppHandle, items: Vec<String>, passes: u32) -> Result<()> {
    blocking(move || {
        let ps = paths(&items);
        let r = ps.iter().try_for_each(|p| tools::shred(p, passes));
        log_op(&app, "shred", &ps, r.is_ok());
        r
    })
    .await
}

#[tauri::command]
pub async fn speed_bench(dir: String, size_mb: u64, ops: u32) -> Result<tools::Bench> {
    tauri::async_runtime::spawn_blocking(move || tools::bench(Path::new(&dir), size_mb, ops))
        .await
        .map_err(|e| AppError::new("join", e.to_string()))?
}

#[derive(Serialize)]
pub struct DiskReport {
    facts: tools::Facts,
    bench: Option<tools::Bench>,
    recs: Vec<tools::Rec>,
}

/// Device facts, an optional speed test and plain advice for one volume. The test writes a scratch file that is removed
/// afterwards: in the temp folder for the system drive (its root is not writable), otherwise in the volume root.
#[tauri::command]
pub async fn disk_report(volume: String, free_pct: Option<f64>, run_test: bool) -> Result<DiskReport> {
    blocking(move || {
        let facts = tools::facts(&volume, free_pct);
        let sys = std::env::var("SystemDrive").unwrap_or_default();
        let dir = if !sys.is_empty() && volume.to_lowercase().starts_with(&sys.to_lowercase()) { std::env::temp_dir() } else { PathBuf::from(&volume) };
        let bench = if run_test { Some(tools::bench(&dir, 256, 2000)?) } else { None };
        let recs = tools::recommend(&facts, bench.as_ref());
        Ok(DiskReport { facts, bench, recs })
    })
    .await
}

/// Opens a Windows tool that a recommendation points at. A fixed list, nothing the caller can choose.
#[tauri::command]
pub fn open_tool(action: tools::Action) -> Result<()> {
    #[cfg(windows)]
    {
        use tools::Action::*;
        let r = match action {
            OptimizeDrives => std::process::Command::new("dfrgui.exe").spawn(),
            StorageSettings => std::process::Command::new("explorer.exe").arg("ms-settings:storagesense").spawn(),
            Cleaner => return Ok(()),
        };
        r.map(|_| ()).map_err(|e| AppError::new("open_tool", e.to_string()))
    }
    #[cfg(not(windows))]
    {
        let _ = action;
        Err(AppError::new("unsupported", "this tool is only on Windows"))
    }
}

// ---------- remote ----------

#[derive(Serialize)]
pub struct Found {
    name: String,
    addr: String,
}

#[tauri::command]
pub async fn remote_discover(timeout_ms: u64) -> Result<Vec<Found>> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut svc = adb_client::mdns::MDNSDiscoveryService::new().map_err(|e| AppError::new("mdns", e.to_string()))?;
        let (tx, rx) = std::sync::mpsc::channel();
        svc.start(tx).map_err(|e| AppError::new("mdns", e.to_string()))?;
        let end = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
        let mut out: Vec<Found> = Vec::new();
        while let Some(left) = end.checked_duration_since(std::time::Instant::now()) {
            let Ok(d) = rx.recv_timeout(left) else { break };
            for ip in d.addresses() {
                let addr = format!("{ip}:{}", d.port());
                if !out.iter().any(|f| f.addr == addr) {
                    out.push(Found { name: d.fullname.clone(), addr });
                }
            }
        }
        let _ = svc.shutdown();
        Ok(out)
    })
    .await
    .map_err(|e| AppError::new("join", e.to_string()))?
}

/// Needs an `adb` server running on this PC (adb_client cannot pair natively).
#[tauri::command]
pub fn remote_pair(pairing_addr: String, code: String) -> Result<()> {
    let adb = "127.0.0.1:5037".parse().map_err(|_| AppError::new("addr", "bad adb server address"))?;
    let dev = pairing_addr.parse().map_err(|_| AppError::new("addr", "pairing address must look like 192.168.1.5:41029"))?;
    remote::adb::pair_via_server(adb, dev, &code)
}

fn dev(state: &State<'_, AppState>) -> Result<std::sync::Arc<AdbDevice>> {
    state.device.lock().unwrap().clone().ok_or_else(|| AppError::new("not_connected", "no device connected"))
}

#[tauri::command]
pub async fn remote_connect(state: State<'_, AppState>, addr: String) -> Result<()> {
    let a: std::net::SocketAddr = addr.parse().map_err(|_| AppError::new("addr", "address must look like 192.168.1.5:5555"))?;
    let d = tauri::async_runtime::spawn_blocking(move || AdbDevice::connect(a)).await.map_err(|e| AppError::new("join", e.to_string()))??;
    *state.device.lock().unwrap() = Some(std::sync::Arc::new(d));
    Ok(())
}

#[tauri::command]
pub async fn remote_list(state: State<'_, AppState>, path: String) -> Result<Vec<RemoteEntry>> {
    let d = dev(&state)?;
    tauri::async_runtime::spawn_blocking(move || d.list(&path)).await.map_err(|e| AppError::new("join", e.to_string()))?
}

#[tauri::command]
pub async fn remote_pull(app: AppHandle, state: State<'_, AppState>, remote_path: String, is_dir: bool, local_dir: String) -> Result<remote::Summary> {
    let d = dev(&state)?;
    state.cancel.store(false, Ordering::Relaxed);
    let cancel = state.cancel.clone();
    tauri::async_runtime::spawn_blocking(move || {
        remote::pull_tree(&*d, &remote_path, is_dir, Path::new(&local_dir), &cancel, |p| {
            let _ = app.emit("transfer://progress", p);
        })
    })
    .await
    .map_err(|e| AppError::new("join", e.to_string()))?
}

#[tauri::command]
pub async fn remote_push(app: AppHandle, state: State<'_, AppState>, local: String, remote_dir: String) -> Result<remote::Summary> {
    let d = dev(&state)?;
    state.cancel.store(false, Ordering::Relaxed);
    let cancel = state.cancel.clone();
    tauri::async_runtime::spawn_blocking(move || {
        remote::push_tree(&*d, Path::new(&local), &remote_dir, &cancel, |p| {
            let _ = app.emit("transfer://progress", p);
        })
    })
    .await
    .map_err(|e| AppError::new("join", e.to_string()))?
}

#[tauri::command]
pub fn transfer_cancel(state: State<'_, AppState>) {
    state.cancel.store(true, Ordering::Relaxed);
}

// ---------- preview ----------

/// Lets the asset protocol serve exactly this file (no blanket scope).
#[tauri::command]
pub fn preview_allow(app: AppHandle, path: String) -> Result<()> {
    app.asset_protocol_scope().allow_file(&path).map_err(|e| AppError::new("scope", e.to_string()))
}

#[tauri::command]
pub async fn preview_text(path: String, max_bytes: usize) -> Result<String> {
    blocking(move || {
        use std::io::Read;
        let mut buf = Vec::new();
        std::fs::File::open(&path)?.take(max_bytes as u64).read_to_end(&mut buf)?;
        if buf.contains(&0) {
            return Err(AppError::new("binary", "file looks binary"));
        }
        Ok(String::from_utf8_lossy(&buf).into_owned())
    })
    .await
}

// ---------- diagnostics ----------

#[tauri::command]
pub fn diag_set(state: State<'_, AppState>, on: bool) {
    state.diag.set_enabled(on);
}

/// Current state, so the UI can show it after the view is remounted.
#[tauri::command]
pub fn diag_get(state: State<'_, AppState>) -> bool {
    state.diag.enabled()
}

/// Writes the redacted report to the user's Downloads folder (home when there is none) and returns the full path.
#[tauri::command]
pub fn diag_export(state: State<'_, AppState>, settings: serde_json::Value) -> Result<String> {
    let os = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    let text = state.diag.export(&[("app", concat!("TidyX ", env!("CARGO_PKG_VERSION"))), ("os", &os)], &settings);
    let home = PathBuf::from(home_dir());
    let dir = if home.join("Downloads").is_dir() { home.join("Downloads") } else { home };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let file = dir.join(format!("tidyx-diagnostics-{stamp}.txt"));
    std::fs::write(&file, text)?;
    Ok(file.to_string_lossy().into_owned())
}

/// Shows a file selected in Explorer (Windows) or opens its folder elsewhere.
#[tauri::command]
pub fn reveal_path(path: String) -> Result<()> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(AppError::new("not_found", "file no longer exists").at(p));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer").raw_arg(format!("/select,\"{path}\"")).spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    open_path(p.parent().unwrap_or(p).to_string_lossy().into_owned())
}
