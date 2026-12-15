//! Progress reporting lives in `smbcloud-process`, so crates that only run
//! commands can report without depending on the deploy engine. Re-exported here
//! so existing paths keep working.

pub use smbcloud_process::{NoopReporter, Reporter};
