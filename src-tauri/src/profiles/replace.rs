//! The one way a rule replaces a file a running session may write as well. The new content
//! is complete beside the file, and the copy of what it replaces in the backup, before the
//! last look: is the file still what the rule read? Only the rename follows that look, so
//! what a session writes meanwhile stays, is reported and merged by the next sync.
//!
//! What is left is the moment between that look and the rename: the std library has no
//! "replace it only if it is unchanged".
use super::files::{unchanged, Backup, Loaded, Temp, CHANGED_MEANWHILE};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[cfg(test)]
type Session = Box<dyn Fn(&Path)>;

#[cfg(test)]
thread_local! {
    /// Runs before every look at a file: a test's stand-in for a session writing meanwhile.
    pub(super) static AT_LOOK: std::cell::RefCell<Option<Session>> =
        const { std::cell::RefCell::new(None) };
}

/// A copy in the backup that is taken back unless its original was really replaced.
struct Kept<'a> {
    backup: &'a mut Backup,
    slot: Option<PathBuf>,
}

impl Drop for Kept<'_> {
    fn drop(&mut self) {
        if let Some(slot) = self.slot.take() {
            self.backup.take_back(&slot);
        }
    }
}

/// New content for `path`, ready beside it. Dropped without having taken its place it
/// leaves nothing behind.
pub(super) struct Replacement<'a> {
    path: &'a Path,
    /// The file as the rule read it; `None`: there was none.
    seen: Option<&'a Loaded>,
    temp: Temp,
    kept: Option<Kept<'a>>,
}

impl<'a> Replacement<'a> {
    /// Writes `bytes` with the file time `modified` beside `path`; a link at `path` is refused.
    pub fn prepare(
        path: &'a Path,
        seen: Option<&'a Loaded>,
        bytes: &[u8],
        modified: Option<SystemTime>,
    ) -> Result<Self, &'static str> {
        Ok(Self {
            path,
            seen,
            temp: Temp::write(path, bytes, modified)?,
            kept: None,
        })
    }

    /// Copies what is replaced into `backup` as `name`.
    pub fn back_up(&mut self, name: &str, backup: &'a mut Backup) -> Result<(), &'static str> {
        if let Some(seen) = self.seen {
            let slot = Some(backup.keep(name, seen)?);
            self.kept = Some(Kept { backup, slot });
        }
        Ok(())
    }

    /// From here on the backup stays, whether or not the file is replaced.
    pub fn hold_backup(&mut self) {
        if let Some(kept) = &mut self.kept {
            kept.slot = None;
        }
    }

    /// Whether the file still is what the rule read.
    pub fn is_current(&self) -> bool {
        #[cfg(test)]
        AT_LOOK.with(|hook| {
            if let Some(hook) = hook.borrow().as_ref() {
                hook(self.path);
            }
        });
        unchanged(self.path, self.seen)
    }

    /// Puts the new content in place of a file that still is what the rule read; one that is
    /// not is left alone and is the error.
    pub fn finish(self) -> Result<(), &'static str> {
        match self.finish_if_current()? {
            true => Ok(()),
            false => Err(CHANGED_MEANWHILE.get()),
        }
    }

    /// [`Replacement::finish`] for a rule that goes on then: `false` for a file left alone.
    pub fn finish_if_current(mut self) -> Result<bool, &'static str> {
        if !self.is_current() {
            return Ok(false);
        }
        self.temp.put(self.path)?;
        self.hold_backup();
        Ok(true)
    }
}
