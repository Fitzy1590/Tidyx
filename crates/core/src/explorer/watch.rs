//! Folder watcher. Bursts of events collapse into one callback after the folder goes quiet.
use crate::error::{AppError, Result};
use notify::{RecursiveMode, Watcher as _};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

/// Dropping this stops the watch and ends its thread.
pub struct Watch {
    _w: notify::RecommendedWatcher,
}

/// Watches one folder level (not subfolders). `on_change` runs on a helper thread.
pub fn watch(path: &Path, quiet: Duration, on_change: impl Fn() + Send + 'static) -> Result<Watch> {
    let (tx, rx) = mpsc::channel::<()>();
    let mut w = notify::recommended_watcher(move |r: notify::Result<notify::Event>| {
        if r.is_ok() {
            let _ = tx.send(());
        }
    })
    .map_err(|e| AppError::new("watch", e.to_string()).at(path))?;
    w.watch(path, RecursiveMode::NonRecursive).map_err(|e| AppError::new("watch", e.to_string()).at(path))?;
    std::thread::spawn(move || {
        // recv fails when the watcher (and its sender) is dropped
        while rx.recv().is_ok() {
            while rx.recv_timeout(quiet).is_ok() {}
            on_change();
        }
    });
    Ok(Watch { _w: w })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn burst_of_changes_fires_once_after_quiet() {
        let d = tempfile::tempdir().unwrap();
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        let _w = watch(d.path(), Duration::from_millis(150), move || {
            n2.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        for i in 0..20 {
            std::fs::write(d.path().join(format!("f{i}")), "x").unwrap();
        }
        std::thread::sleep(Duration::from_millis(800));
        let c = n.load(Ordering::SeqCst);
        assert!((1..=3).contains(&c), "fired {c} times");
    }
}
