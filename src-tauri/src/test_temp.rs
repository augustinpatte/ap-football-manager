//! Names for the temporary files of the command tests.
//!
//! A clock reading alone is not unique: tests run side by side, macOS reports the time to the
//! microsecond, and two tests that shared a directory failed each other's "nothing was written" and
//! deleted each other's files. The process id separates test runs, the counter the tests of one run.

use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) fn unique() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}
