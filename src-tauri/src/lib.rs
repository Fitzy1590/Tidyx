mod cmds;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};
use std::sync::{Arc, Mutex};
use tidyx_core::cleaner::ScanResult;
use tidyx_core::diag::Diag;
use tidyx_core::disk::Tree;
use tidyx_core::remote::adb::AdbDevice;
use tidyx_core::search::SearchIndex;
use tidyx_core::uninstall::{Leftover, Program};

pub struct AppState {
    pub scans: Mutex<HashMap<u32, Tree>>,
    pub next_scan: AtomicU32,
    pub clean_scans: Mutex<HashMap<String, ScanResult>>,
    pub device: Mutex<Option<Arc<AdbDevice>>>,
    pub cancel: Arc<AtomicBool>,
    /// Per pane group: bumped on every folder change so stale folder-size walks stop early.
    pub size_epochs: Mutex<HashMap<String, Arc<AtomicU64>>>,
    /// Last program list and last leftover scan. Deletes take ids from these, never paths from the UI.
    pub programs: Mutex<Vec<Program>>,
    pub leftovers: Mutex<HashMap<String, Leftover>>,
    pub search: Arc<SearchIndex>,
    pub diag: Diag,
    /// One folder watcher per pane group. Replaced on every navigation, dropped to stop.
    pub watchers: Mutex<HashMap<String, tidyx_core::explorer::Watch>>,
}

pub fn run() {
    let mut builder = tauri::Builder::default();
    // Desktop only: the updater has no Android build.
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    builder
        .manage(AppState {
            scans: Default::default(),
            next_scan: AtomicU32::new(1),
            clean_scans: Default::default(),
            device: Default::default(),
            cancel: Arc::new(AtomicBool::new(false)),
            size_epochs: Default::default(),
            programs: Default::default(),
            leftovers: Default::default(),
            search: Default::default(),
            diag: Diag::new(2000),
            watchers: Default::default(),
        })
        .invoke_handler(tauri::generate_handler![
            cmds::home_dir,
            cmds::volumes,
            cmds::list_dir,
            cmds::fs_copy,
            cmds::fs_move,
            cmds::fs_undo_move,
            cmds::dir_size,
            cmds::dir_sizes_reset,
            cmds::known_folders,
            cmds::search_start,
            cmds::search_status,
            cmds::search_query,
            cmds::file_icons,
            cmds::open_path,
            cmds::show_properties,
            cmds::fs_rename,
            cmds::fs_create,
            cmds::fs_trash,
            cmds::fs_delete,
            cmds::fs_properties,
            cmds::disk_scan,
            cmds::disk_children,
            cmds::disk_ext,
            cmds::disk_top,
            cmds::programs_list,
            cmds::program_uninstall,
            cmds::leftovers_scan,
            cmds::leftovers_delete,
            cmds::leftovers_delete_elevated,
            cmds::archive_list,
            cmds::archive_extract,
            cmds::archive_compress,
            cmds::fs_conflicts,
            cmds::watch_dir,
            cmds::fs_restore,
            cmds::recent_dests,
            cmds::cleaner_targets,
            cmds::cleaner_scan,
            cmds::cleaner_clean,
            cmds::cleaner_clean_elevated,
            cmds::rename_plan,
            cmds::rename_apply,
            cmds::find_dupes,
            cmds::shred_files,
            cmds::speed_bench,
            cmds::disk_report,
            cmds::open_tool,
            cmds::remote_discover,
            cmds::remote_pair,
            cmds::remote_connect,
            cmds::remote_list,
            cmds::remote_pull,
            cmds::remote_push,
            cmds::transfer_cancel,
            cmds::preview_allow,
            cmds::preview_text,
            cmds::diag_set,
            cmds::diag_get,
            cmds::diag_export,
            cmds::reveal_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TidyX");
}
