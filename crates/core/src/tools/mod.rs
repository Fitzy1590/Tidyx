mod dupes;
mod renamer;
mod shred;
mod speed;
pub use dupes::{find_duplicates, DupGroup};
pub use renamer::{apply, plan, Conflict, RenamePlan, Rule};
pub use shred::shred;
pub use speed::{bench, Bench};
