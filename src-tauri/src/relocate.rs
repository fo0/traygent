//! Moves a project folder to a new [`Place`] without ever risking it: a Dev Drive
//! ([`drive`], ADR-0023) or a WSL distribution ([`wsl`], ADR-0024). The folder is copied next
//! to its new place, every file written out to the disk, then taken aside under a new name —
//! which fails while a program still uses it — and compared with the copy. Only then does the
//! copy get its name, and only after that is the old folder deleted. Until the last step the
//! original is complete.
use crate::i18n::Text;
use links::{plain, Link};
use serde::Serialize;
use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

pub mod drive;
mod leftovers;
mod links;
mod meter;
mod record;
mod worktrees;
pub mod wsl;

pub use leftovers::{Leftover, Search, State};
pub use record::Record;

const IN_USE: Text = Text::new(
    "The folder is in use. End the sessions and programs that work in it. Nothing was moved.",
    "Der Ordner ist in Gebrauch. Beende Sessions und Programme, die darin arbeiten. Es wurde nichts verschoben.",
);
const CHANGED: Text = Text::new(
    "The folder changed while it was copied. Nothing was moved.",
    "Der Ordner hat sich beim Kopieren verändert. Es wurde nichts verschoben.",
);
const CANCELLED: Text = Text::new(
    "Cancelled. Nothing was moved.",
    "Abgebrochen. Es wurde nichts verschoben.",
);
const EXISTS: Text = Text::new(
    "The new folder already exists. Nothing was moved.",
    "Den neuen Ordner gibt es schon. Es wurde nichts verschoben.",
);
const NOT_RENAMED: Text = Text::new(
    "The folder could not be renamed. Nothing was moved.",
    "Der Ordner ließ sich nicht umbenennen. Es wurde nichts verschoben.",
);
const SUBMODULE: Text = Text::new(
    "Git submodules tie this folder to one outside it. Nothing was moved.",
    "Git-Submodule verbinden diesen Ordner mit einem außerhalb. Es wurde nichts verschoben.",
);
const NO_ROOM: Text = Text::new(
    "There is no room left at the new place. Nothing was moved.",
    "Am neuen Ort ist kein Platz mehr. Es wurde nichts verschoben.",
);
/// The mark in the name of a copy that is not finished and of an old folder not yet deleted.
const MARK: &str = "traygent-move";
/// Left free on the target besides the project itself.
const RESERVE: u64 = 256 * 1024 * 1024;
/// What a small file takes at either place.
const CLUSTER: u64 = 4096;
/// A folder in use stays in use; one an indexer looks into for a moment does not.
const IN_USE_PATIENCE: Duration = Duration::from_millis(500);
/// A virus scanner or indexer that looks into a folder just renamed lets go of it again.
const BACK_PATIENCE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Counts what is there.
    Reading,
    Copying,
    /// Compares, switches over and deletes the old folder.
    Finishing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: Phase,
    pub copied: u64,
    pub total: u64,
}

pub struct Move<'a> {
    pub from: &'a Path,
    /// Tells this move's temporary names from an earlier one's.
    pub nonce: &'a str,
    /// Why the folder must stay although Windows would rename it: a container uses it.
    pub kept: &'a (dyn Fn() -> Option<String> + Sync),
    pub cancel: &'a AtomicBool,
    pub progress: &'a (dyn Fn(Progress) + Sync),
}

/// Where a project goes. Every message it answers with ends in „nothing was moved“.
pub trait Place {
    /// Whether something is there already.
    fn taken(&self) -> Result<bool, String>;
    /// Refuses a project that would not work there.
    fn accepts(&self, job: &Move, project: &Project) -> Result<(), String>;
    /// Bytes free there.
    fn free(&self) -> Result<u64, String>;
    /// Copies the project next to its new place, all of it written out to the disk.
    fn copy(&self, job: &Move, project: &Project) -> Result<(), String>;
    /// Whether the copy still is what lies in `old`, the project under its temporary name.
    fn same(&self, job: &Move, project: &Project, old: &Path) -> Result<(), String>;
    /// Gives the copy its name, unless something took the place meanwhile.
    fn switch(&self, job: &Move) -> Result<(), String>;
    /// After `error` ended the move, a switch without a clear answer included: makes sure that
    /// nothing was moved, or adds to the message what is left.
    fn take_back(&self, error: String) -> String {
        error
    }
    /// What is left to do once the project is there; best effort.
    fn settle(&self, project: &Project);
    /// Deletes the unfinished copy.
    fn discard(&self);
    /// Whether a copy is or may be left after a move that failed.
    fn left(&self) -> bool;
}

/// What there is to move.
pub struct Project {
    /// Everything in it, a folder before its content.
    entries: Vec<Entry>,
    /// Bytes.
    total: u64,
    /// Its paths: as given, and last the one with every link on the way to it resolved. Its
    /// own links may name either.
    origins: Vec<PathBuf>,
}

impl Project {
    fn read(job: &Move) -> Result<Self, String> {
        let entries = read(job.from, job.cancel)?;
        let mut origins = vec![job.from.to_path_buf()];
        origins.extend(fs::canonicalize(job.from).ok().map(|path| plain(&path)));
        Ok(Self {
            total: entries.iter().map(Entry::size).sum(),
            entries,
            origins,
        })
    }

    fn files(&self) -> impl Iterator<Item = &Path> {
        let is_file = |entry: &&Entry| matches!(entry.kind, Kind::File { .. });
        self.entries
            .iter()
            .filter(is_file)
            .map(|entry| entry.path.as_path())
    }
}

/// The project is at its new place; [`Moved::clean_up`] deletes the old folder.
#[derive(Debug)]
#[must_use]
pub struct Moved {
    old: PathBuf,
    pub files: usize,
    pub bytes: u64,
}

impl Moved {
    /// Deletes the old folder; its path when something of it stays.
    pub fn clean_up(self) -> Result<(), PathBuf> {
        match fs::remove_dir_all(&self.old) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(self.old),
        }
    }
}

#[derive(Debug)]
struct Entry {
    /// Relative to the project.
    path: PathBuf,
    kind: Kind,
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Folder,
    File { size: u64, modified: SystemTime },
    Link(Link),
}

/// The path that could not be read or written, as the user knows it.
struct Trouble {
    path: PathBuf,
    error: io::Error,
}

impl Trouble {
    fn at(path: &Path) -> impl FnOnce(io::Error) -> Self + '_ {
        move |error| Self {
            path: path.into(),
            error,
        }
    }

    fn message(&self) -> String {
        let path = self.path.display();
        match self.error.kind() {
            io::ErrorKind::StorageFull => NO_ROOM.into(),
            _ => crate::tr!(
                en: "“{path}” could not be copied. Nothing was moved.",
                de: "„{path}“ konnte nicht kopiert werden. Es wurde nichts verschoben."
            ),
        }
    }
}

/// Whether [`run`] ended because the user cancelled it, not because something went wrong.
pub fn cancelled(error: &str) -> bool {
    CANCELLED == error
}

/// Everything up to the switch-over. On an error the project is where it was and the copy is
/// gone.
pub fn run(job: &Move, place: &dyn Place) -> Result<Moved, String> {
    (job.progress)(Progress {
        phase: Phase::Reading,
        copied: 0,
        total: 0,
    });
    if place.taken()? {
        return Err(EXISTS.into());
    }
    let old = aside(job.from, job.nonce);
    // A folder in use is told before minutes of copying, not after.
    let take_aside = || {
        if let Some(reason) = (job.kept)() {
            return Err(reason);
        }
        let renamed = patiently(IN_USE_PATIENCE, job.cancel, || fs::rename(job.from, &old));
        renamed.map_err(|error| {
            let cancelled = stop_if_cancelled(job).err();
            cancelled.unwrap_or_else(|| in_use(error).into())
        })
    };
    take_aside()?;
    rename_back(&old, job.from)?;

    let project = Project::read(job)?;
    if worktrees::submodule(job.from, project.files()) {
        return Err(SUBMODULE.into());
    }
    place.accepts(job, &project)?;
    let needed: u64 = project.entries.iter().map(Entry::footprint).sum();
    let free = place.free()?;
    if needed.saturating_add(RESERVE) > free {
        return Err(too_little_room(needed, free));
    }
    let mut copy = Unfinished(Some(place));
    place.copy(job, &project)?;
    stop_if_cancelled(job)?;

    (job.progress)(Progress {
        phase: Phase::Finishing,
        copied: project.total,
        total: project.total,
    });
    take_aside()?;
    let switched = place
        .same(job, &project, &old)
        .and_then(|()| stop_if_cancelled(job))
        .and_then(|()| place.switch(job));
    if let Err(error) = switched {
        // The project first: that needs nobody's answer.
        let back = rename_back(&old, job.from);
        let error = place.take_back(error);
        return back.and(Err(error));
    }
    copy.0 = None;
    place.settle(&project);
    Ok(Moved {
        old,
        files: project.entries.len(),
        bytes: project.total,
    })
}

/// Checked until the last step, so whoever cancelled in time finds the project where it was.
fn stop_if_cancelled(job: &Move) -> Result<(), String> {
    match job.cancel.load(Ordering::Relaxed) {
        true => Err(CANCELLED.into()),
        false => Ok(()),
    }
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Certainly not there: a path that cannot be read may be.
fn gone(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

/// `<name>.traygent-move-<nonce>` next to `path`.
fn aside(path: &Path, nonce: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{MARK}-{nonce}"));
    path.with_file_name(name)
}

/// Deletes an unfinished copy when dropped, on every way out.
struct Unfinished<'a>(Option<&'a dyn Place>);

impl Drop for Unfinished<'_> {
    fn drop(&mut self) {
        if let Some(place) = self.0 {
            place.discard();
        }
    }
}

/// Whether a program holds the folder or something in it.
fn held(error: &io::Error) -> bool {
    /// `ERROR_SHARING_VIOLATION` and `ERROR_LOCK_VIOLATION`.
    const SHARED: [i32; 2] = [32, 33];
    error.kind() == io::ErrorKind::PermissionDenied
        || cfg!(windows)
            && error
                .raw_os_error()
                .is_some_and(|code| SHARED.contains(&code))
}

fn in_use(error: io::Error) -> Text {
    match held(&error) {
        true => IN_USE,
        false => NOT_RENAMED,
    }
}

/// Tries again for `patience`, or until `stop`, while a program holds what it is about.
fn patiently<T>(
    patience: Duration,
    stop: &AtomicBool,
    attempt: impl Fn() -> io::Result<T>,
) -> io::Result<T> {
    let started = Instant::now();
    loop {
        match attempt() {
            Err(error)
                if held(&error)
                    && started.elapsed() < patience
                    && !stop.load(Ordering::Relaxed) =>
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// Gives the project its name back; the one step whose failure the user has to know about.
fn rename_back(old: &Path, from: &Path) -> Result<(), String> {
    let started = Instant::now();
    while let Err(error) = fs::rename(old, from) {
        if started.elapsed() > BACK_PATIENCE {
            crate::app_log::info(&format!("move: rename back failed: {error}"));
            let old = old.display();
            return Err(crate::tr!(
                en: "Nothing was moved, but the folder could not get its name back. It is complete at “{old}”.",
                de: "Es wurde nichts verschoben, aber der Ordner hat seinen Namen nicht zurückbekommen. Er liegt vollständig unter „{old}“."
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn too_little_room(needed: u64, free: u64) -> String {
    let (needed, free) = (gigabytes(needed + RESERVE), gigabytes(free));
    crate::tr!(
        en: "The project needs {needed} GB, the new place has {free} GB free. Nothing was moved.",
        de: "Das Projekt braucht {needed} GB, am neuen Ort sind {free} GB frei. Es wurde nichts verschoben."
    )
}

/// One decimal, in the app language's writing.
fn gigabytes(bytes: u64) -> String {
    let number = format!("{:.1}", bytes as f64 / f64::from(1 << 30));
    match crate::i18n::current() {
        crate::i18n::Lang::En => number,
        crate::i18n::Lang::De => number.replace('.', ","),
    }
}

impl Entry {
    fn size(&self) -> u64 {
        match self.kind {
            Kind::File { size, .. } => size,
            _ => 0,
        }
    }

    /// Its content in whole clusters and one more for its place in the folder.
    fn footprint(&self) -> u64 {
        (self.size().div_ceil(CLUSTER) + 1) * CLUSTER
    }
}

/// Everything below `root`, a folder before its content. Links are not followed; pipes and
/// sockets hold nothing and are left out.
fn read(root: &Path, cancel: &AtomicBool) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(folder) = folders.pop() {
        let place = root.join(&folder);
        let list = fs::read_dir(&place)
            .map_err(Trouble::at(&place))
            .map_err(|trouble| trouble.message())?;
        for entry in list {
            if cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.into());
            }
            let entry = entry
                .map_err(Trouble::at(&place))
                .map_err(|trouble| trouble.message())?;
            let name = entry.file_name();
            let found = || {
                if cfg!(windows) && loses_its_end(&name) {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                let kind = kind(&entry.path(), &entry.metadata()?)?;
                let path = folder.join(&name);
                Ok(kind.map(|kind| Entry { path, kind }))
            };
            let found = found()
                .map_err(Trouble::at(&entry.path()))
                .map_err(|trouble| trouble.message())?;
            let Some(entry) = found else {
                continue;
            };
            if entry.kind == Kind::Folder {
                folders.push(entry.path.clone());
            }
            entries.push(entry);
        }
    }
    Ok(entries)
}

/// Windows drops a dot or blank at the end of a name on the way to a file, so `shop.` would
/// open `shop`: the wrong content, and nobody would notice.
fn loses_its_end(name: &OsStr) -> bool {
    name.to_string_lossy().ends_with(['.', ' '])
}

/// None for a pipe or a socket.
fn kind(path: &Path, meta: &Metadata) -> io::Result<Option<Kind>> {
    let file_type = meta.file_type();
    if file_type.is_symlink() {
        return links::read(path).map(|link| Some(Kind::Link(link)));
    }
    if file_type.is_dir() {
        return Ok(Some(Kind::Folder));
    }
    if !file_type.is_file() || links::is_pipe_or_socket(path, meta)? {
        return Ok(None);
    }
    Ok(Some(Kind::File {
        size: meta.len(),
        modified: meta.modified()?,
    }))
}

/// [`read`] sorted by path, for a comparison; its messages would name a path the project has
/// only now.
fn read_again(root: &Path, cancel: &AtomicBool) -> Result<Vec<Entry>, String> {
    match read(root, cancel) {
        Ok(mut entries) => {
            entries.sort_by(|a, b| a.path.cmp(&b.path));
            Ok(entries)
        }
        Err(error) if cancelled(&error) => Err(error),
        Err(_) => Err(CHANGED.into()),
    }
}

fn stat(path: &Path) -> io::Result<Option<Kind>> {
    kind(path, &fs::symlink_metadata(path)?)
}

#[cfg(test)]
mod tests;
