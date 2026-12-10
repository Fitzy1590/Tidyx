//! Remote device filesystems over ADB. The transfer engine works on the `RemoteFs` trait so it is testable
//! without a device. `adb` holds the real implementation (compile-checked only, see FEATURE_PROGRESS.md).
pub mod adb;
mod fs;
mod transfer;
pub use fs::{remote_join, sanitize_name, RemoteEntry, RemoteFs};
pub use transfer::{pull_tree, push_tree, Progress, Summary};
