//! Junk cleaner: target registry, dry-run scan, guarded delete (SPEC §4.5).
mod registry;
mod run;
pub use registry::{registry, Env, Platform, Risk, Root, Target};
pub use run::{clean, clean_windows_update, scan, CleanReport, ScanResult};
