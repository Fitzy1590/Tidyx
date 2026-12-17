//! Archive listing and extraction. Every format is pre-scanned: one unsafe path aborts before any write (SPEC §4.4).
mod compress;
mod formats;
mod iso;
mod safe;
pub use compress::{compress_zip, free_zip_path};
pub use formats::{detect, extract, list, Format, Item, Report};
pub use safe::{dest_dir, safe_join, ExtractMode};
