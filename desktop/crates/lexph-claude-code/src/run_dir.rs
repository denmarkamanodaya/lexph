//! One private folder per run: the tool socket and an empty working folder, removed at the end.

use crate::local;
use lexph_core::error::AppResult;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A folder only this user can enter; dropping it deletes it.
pub(crate) struct RunDir(PathBuf);

impl RunDir {
    /// Creates it under `parent`. `stamp` (epoch ms) keeps the name unlike one a crashed run left.
    pub(crate) fn create(parent: &Path, stamp: i64) -> AppResult<Self> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        // Short on purpose: a socket path holds at most 103 bytes on macOS.
        let dir = parent.join(format!("lexph-{:x}-{stamp:x}-{n:x}", std::process::id()));
        let mut private = std::fs::DirBuilder::new();
        private.mode(0o700);
        private
            .create(&dir)
            .and_then(|()| private.create(dir.join("cwd")))
            .map_err(|e| local("run folder", &e))?;
        Ok(Self(dir))
    }

    /// The empty working folder.
    pub(crate) fn work_dir(&self) -> PathBuf {
        self.0.join("cwd")
    }

    /// Where the tool socket goes.
    pub(crate) fn socket(&self) -> PathBuf {
        self.0.join("s")
    }
}

impl Drop for RunDir {
    fn drop(&mut self) {
        // Recovery: a folder that cannot be deleted holds no user text, and macOS clears $TMPDIR.
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}
