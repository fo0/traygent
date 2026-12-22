//! File primitives of the profile sync: atomic writes, the backup folder and the synced
//! files (the newest wins, the default home on the first sync).
use super::replace::Replacement;
use crate::i18n::Text;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A synced file beyond this is left alone.
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
pub const BACKUP_DIR: &str = ".traygent-backup";
const TOO_LARGE: Text = Text::new("is too large", "ist zu groß");
const NOT_A_FILE: Text = Text::new("is not a file", "ist keine Datei");
const IS_A_LINK: Text = Text::new(
    "is a link and is not overwritten",
    "ist eine Verknüpfung und wird nicht überschrieben",
);
pub(crate) const ACCESS_FAILED: Text = Text::new("access failed", "Zugriff fehlgeschlagen");

/// Which side of a pair a rule wrote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub default: bool,
    pub profile: bool,
}

impl Change {
    pub fn any(self) -> bool {
        self.default || self.profile
    }

    pub fn merge(&mut self, other: Change) {
        self.default |= other.default;
        self.profile |= other.profile;
    }
}

/// `<name>: <problem>` — one entry of a profile's `syncError`.
pub(crate) fn problem(name: &str, what: &str) -> String {
    format!("{name}: {what}")
}

/// A regular file's content and time; `None` when nothing is there.
pub(crate) struct Loaded {
    pub bytes: Vec<u8>,
    pub modified: SystemTime,
}

/// The content of a side, when there is one.
pub(crate) fn bytes(side: &Option<Loaded>) -> Option<&[u8]> {
    side.as_ref().map(|loaded| loaded.bytes.as_slice())
}

/// The text without a UTF-8 byte order mark (Windows PowerShell and some editors write
/// one; a JSON parser stops at it).
pub(crate) fn without_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)
}

pub(crate) const CHANGED_MEANWHILE: Text = Text::new(
    "was just changed, next attempt at the next sync",
    "wurde gerade geändert, nächster Versuch beim nächsten Abgleich",
);

/// Whether `path` still is what `seen` was read from: size, file time and content; missing
/// stays missing. The CLI writes its files while a session runs: a rule that merged an older
/// read must not replace what arrived since. The content counts because a rewrite of the
/// same length can carry the same file time (the clock of a file system ticks in
/// milliseconds, and Windows may set the time only once the writer closes the file). Size
/// and time are looked at again after the content: reading it takes the longest.
/// A link that took the file's place is a change, too: the rename would replace the link.
pub(crate) fn unchanged(path: &Path, seen: Option<&Loaded>) -> bool {
    let Some(seen) = seen else {
        let missing = |error: io::Error| error.kind() == io::ErrorKind::NotFound;
        return std::fs::symlink_metadata(path).is_err_and(missing);
    };
    let same_stamp = || {
        std::fs::symlink_metadata(path).is_ok_and(|meta| {
            meta.len() == seen.bytes.len() as u64
                && meta.modified().unwrap_or(SystemTime::UNIX_EPOCH) == seen.modified
        })
    };
    same_stamp() && std::fs::read(path).is_ok_and(|bytes| bytes == seen.bytes) && same_stamp()
}

/// Reads `path` when it is a file of at most `cap` bytes. A link is followed (a `CLAUDE.md`
/// kept in a dotfiles folder still syncs out); anything else that is no file is an error.
pub(crate) fn load(path: &Path, cap: u64) -> Result<Option<Loaded>, &'static str> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // A dangling link is something, not nothing: never replace it.
            return match std::fs::symlink_metadata(path) {
                Ok(_) => Err(IS_A_LINK.get()),
                Err(_) => Ok(None),
            };
        }
        Err(_) => return Err(ACCESS_FAILED.get()),
    };
    if !meta.is_file() {
        return Err(NOT_A_FILE.get());
    }
    if meta.len() > cap {
        return Err(TOO_LARGE.get());
    }
    let bytes = std::fs::read(path).map_err(|_| ACCESS_FAILED.get())?;
    let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    Ok(Some(Loaded { bytes, modified }))
}

/// A link is never written through ([`write_atomic`]).
pub(crate) fn writable(path: &Path) -> Result<(), &'static str> {
    if is_link(path) {
        return Err(IS_A_LINK.get());
    }
    Ok(())
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

/// New content for a file, complete and on disk in a temp file beside it. Dropped without
/// [`Temp::put`] it is removed.
pub(super) struct Temp(PathBuf);

impl Temp {
    /// Writes the temp file for `path` and stamps it with the file time `modified` right
    /// away, so whatever a session writes after the rename keeps its own, newer time. A link
    /// at `path` is refused: the rename would replace the link, not the file behind it.
    pub fn write(
        path: &Path,
        bytes: &[u8],
        modified: Option<SystemTime>,
    ) -> Result<Self, &'static str> {
        use std::io::Write;
        writable(path)?;
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(ACCESS_FAILED.get());
        };
        let mut temp_name = std::ffi::OsString::from(".traygent-tmp-");
        temp_name.push(std::process::id().to_string());
        temp_name.push("-");
        temp_name.push(name);
        let temp = Self(dir.join(temp_name));
        std::fs::File::create(&temp.0)
            .and_then(|mut file| {
                file.write_all(bytes)?;
                if let Some(modified) = modified {
                    let _ = file.set_modified(modified);
                }
                file.sync_all()
            })
            .map_err(|_| ACCESS_FAILED.get())?;
        Ok(temp)
    }

    /// The temp file takes the place of `path`, so a reader never sees half a file.
    pub fn put(&self, path: &Path) -> Result<(), &'static str> {
        std::fs::rename(&self.0, path).map_err(|_| ACCESS_FAILED.get())
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        // After the rename there is nothing by that name.
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Writes a file only Traygent writes (the marker, a base, a backup) through a [`Temp`]. A
/// file the CLI writes too goes through [`Replacement`].
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), &'static str> {
    Temp::write(path, bytes, None)?.put(path)
}

/// The folder one sync run moves replaced data into:
/// `<profile dir>\.traygent-backup\<UTC yyyymmddThhmmssZ>`, created on first use.
pub struct Backup {
    root: PathBuf,
    stamp: String,
    dir: Option<PathBuf>,
}

impl Backup {
    /// The backup folder inside `home`: a profile's directory or the default home. What a
    /// rule replaces stays in the home it came from, so no identity crosses profiles.
    pub fn new(home: &Path, now: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            root: home.join(BACKUP_DIR),
            stamp: now.format("%Y%m%dT%H%M%SZ").to_string(),
            dir: None,
        }
    }

    /// Where `name` goes; the run's folder is new, so nothing in it is ever replaced.
    pub(crate) fn slot(&mut self, name: &str) -> io::Result<PathBuf> {
        if self.dir.is_none() {
            std::fs::create_dir_all(&self.root)?;
            let mut dir = self.root.join(&self.stamp);
            let mut counter = 1;
            // A second run in the same second gets its own folder.
            while std::fs::create_dir(&dir).is_err() {
                counter += 1;
                if counter > 100 {
                    return Err(io::ErrorKind::AlreadyExists.into());
                }
                dir = self.root.join(format!("{}-{counter}", self.stamp));
            }
            self.dir = Some(dir);
        }
        let dir = self.dir.as_ref().ok_or(io::ErrorKind::NotFound)?;
        // Two losers of one name in one run (two profiles replacing the default home's
        // file) each keep their own slot.
        let mut slot = dir.join(name);
        let mut counter = 1;
        while std::fs::symlink_metadata(&slot).is_ok() {
            counter += 1;
            if counter > 100 {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            slot = dir.join(format!("{name}.{counter}"));
        }
        Ok(slot)
    }

    /// Copies `loser` into a slot before a rule replaces it, with its file time.
    pub(super) fn keep(&mut self, name: &str, loser: &Loaded) -> Result<PathBuf, &'static str> {
        let slot = self.slot(name).map_err(|_| ACCESS_FAILED.get())?;
        Temp::write(&slot, &loser.bytes, Some(loser.modified))?.put(&slot)?;
        Ok(slot)
    }

    /// Removes a copy [`Backup::keep`] just made of a file that was not replaced after all.
    pub(super) fn take_back(&mut self, slot: &Path) {
        let _ = std::fs::remove_file(slot);
        self.drop_empty();
    }

    /// Hands a moved directory back to `home`.
    pub(crate) fn give_back(&mut self, slot: &Path, home: &Path) -> io::Result<()> {
        std::fs::rename(slot, home)?;
        self.drop_empty();
        Ok(())
    }

    /// Drops the run's folder when nothing is left in it (`remove_dir` only ever removes an
    /// empty directory).
    fn drop_empty(&mut self) {
        if let Some(dir) = self.dir.take() {
            if std::fs::remove_dir(&dir).is_err() {
                self.dir = Some(dir);
            } else {
                let _ = std::fs::remove_dir(&self.root);
            }
        }
    }
}

/// The backup folders of a pair: what a rule replaces goes to its own side's folder.
pub struct Backups<'a> {
    pub default: &'a mut Backup,
    pub profile: &'a mut Backup,
}

/// Puts `source`'s content in the place of the file `seen` was read from, which goes to its
/// side's backup first. The copy gets the source's file time: the time says how old the
/// content is, not when it arrived, so the copy never looks newer than a third profile's own
/// edit.
fn copy_over(
    name: &str,
    path: &Path,
    seen: Option<&Loaded>,
    source: &Loaded,
    backup: &mut Backup,
) -> Result<(), &'static str> {
    let mut new = Replacement::prepare(path, seen, &source.bytes, Some(source.modified))?;
    new.back_up(name, backup)?;
    new.finish()
}

/// One synced file of a pair. Until the rule's first sync succeeded (`first`) the default
/// home's file wins; later the newer one wins in either direction. The file that loses is
/// copied to its side's backup first, whichever side it is. Equal content writes nothing; a
/// file on one side only is copied to the other. A file a session wrote (or removed, or
/// created) since it was read is left alone for the next sync.
pub fn sync_file(
    name: &str,
    default: &Path,
    profile: &Path,
    first: bool,
    backups: &mut Backups,
) -> Result<Change, String> {
    let fail = |what: &str| problem(name, what);
    let ours = load(default, MAX_FILE_BYTES).map_err(fail)?;
    let theirs = load(profile, MAX_FILE_BYTES).map_err(fail)?;
    let to_profile = Change {
        profile: true,
        ..Change::default()
    };
    let to_default = Change {
        default: true,
        ..Change::default()
    };
    match (&ours, &theirs) {
        (None, None) => Ok(Change::default()),
        (Some(ours), Some(theirs)) if ours.bytes == theirs.bytes => Ok(Change::default()),
        (Some(source), None) => {
            copy_over(name, profile, None, source, backups.profile).map_err(fail)?;
            Ok(to_profile)
        }
        (None, Some(source)) => {
            copy_over(name, default, None, source, backups.default).map_err(fail)?;
            Ok(to_default)
        }
        // A tie goes to the default home.
        (Some(ours), Some(theirs)) if first || ours.modified >= theirs.modified => {
            copy_over(name, profile, Some(theirs), ours, backups.profile).map_err(fail)?;
            Ok(to_profile)
        }
        (Some(ours), Some(theirs)) => {
            copy_over(name, default, Some(ours), theirs, backups.default).map_err(fail)?;
            Ok(to_default)
        }
    }
}
