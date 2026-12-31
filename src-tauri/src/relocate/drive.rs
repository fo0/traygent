//! A folder on another drive as the new place: every entry copied on a few threads, each file
//! written out to the disk before it counts.
use super::meter::{each, Meter};
use super::{
    aside, exists, gone, held, patiently, read_again, stat, stop_if_cancelled, worktrees, Entry,
    Kind, Move, Place, Project, Trouble, BACK_PATIENCE, CANCELLED, CHANGED, EXISTS, NOT_RENAMED,
};
use crate::i18n::Text;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const COPY_HELD: Text = Text::new(
    "A program holds the copy, often a virus scanner. Nothing was moved.",
    "Ein Programm hält die Kopie fest, oft ein Virenscanner. Es wurde nichts verschoben.",
);
/// A virus scanner looks into the files just written, which takes it a while.
const COPY_PATIENCE: Duration = Duration::from_secs(30);

pub struct Drive<'a> {
    to: &'a Path,
    staging: PathBuf,
    free: u64,
}

impl<'a> Drive<'a> {
    /// `to` is the project's new folder, `free` the bytes free on its drive.
    pub fn new(to: &'a Path, free: u64, nonce: &str) -> Self {
        Self {
            to,
            staging: aside(to, nonce),
            free,
        }
    }
}

impl Place for Drive<'_> {
    fn taken(&self) -> Result<bool, String> {
        Ok(exists(self.to))
    }

    fn accepts(&self, _: &Move, _: &Project) -> Result<(), String> {
        Ok(())
    }

    fn free(&self) -> Result<u64, String> {
        Ok(self.free)
    }

    fn copy(&self, job: &Move, project: &Project) -> Result<(), String> {
        copy(job, project, self.to, &self.staging)
    }

    /// The same names, kinds, sizes and times of the last change, and links as they were
    /// meant to become.
    fn same(&self, job: &Move, project: &Project, old: &Path) -> Result<(), String> {
        let equal = |left: Entry, right: Entry| {
            left.path == right.path
                && match (left.kind, right.kind) {
                    (Kind::Link(link), Kind::Link(copied)) => {
                        link.moved(&left.path, &project.origins, self.to) == copied
                    }
                    // Asked by its own name: the listing of a folder lags behind for a file
                    // that was written through a hard link elsewhere.
                    (Kind::File { .. }, copied @ Kind::File { .. }) => {
                        let stat = |root: &Path| stat(&root.join(&left.path)).ok().flatten();
                        let now = stat(old);
                        now.is_some()
                            && (now.as_ref() == Some(&copied) || now == stat(&self.staging))
                    }
                    (one, other) => one == other,
                }
        };
        let left = read_again(old, job.cancel)?;
        let right = read_again(&self.staging, job.cancel)?;
        if left.len() != right.len() {
            return Err(CHANGED.into());
        }
        for (left, right) in left.into_iter().zip(right) {
            stop_if_cancelled(job)?;
            if !equal(left, right) {
                return Err(CHANGED.into());
            }
        }
        Ok(())
    }

    fn switch(&self, job: &Move) -> Result<(), String> {
        let into_place = || match exists(self.to) {
            // Windows would put the folder in the place of a file.
            true => Err(io::ErrorKind::AlreadyExists.into()),
            false => fs::rename(&self.staging, self.to),
        };
        patiently(COPY_PATIENCE, job.cancel, into_place).map_err(|error| {
            let reason = match () {
                () if job.cancel.load(Ordering::Relaxed) => CANCELLED,
                () if error.kind() == io::ErrorKind::AlreadyExists => EXISTS,
                () if held(&error) => COPY_HELD,
                () => NOT_RENAMED,
            };
            reason.to_string()
        })
    }

    fn settle(&self, project: &Project) {
        let moved = worktrees::Moved {
            root: self.to,
            from: &project.origins,
        };
        worktrees::repair(&moved, project.files());
    }

    fn discard(&self) {
        let remove = || match fs::remove_dir_all(&self.staging) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
        if let Err(error) = patiently(BACK_PATIENCE, &AtomicBool::new(false), remove) {
            crate::app_log::info(&format!("move: unfinished copy not deleted: {error}"));
        }
    }

    fn left(&self) -> bool {
        // On a drive that went away it cannot be told.
        let drive = self.staging.ancestors().last();
        !gone(&self.staging) || drive.is_some_and(gone)
    }
}

/// Copies every entry into `staging`: folders first, then files and links on a few threads.
fn copy(job: &Move, project: &Project, to: &Path, staging: &Path) -> Result<(), String> {
    let message = |trouble: Trouble| trouble.message();
    fs::create_dir_all(staging)
        .map_err(Trouble::at(staging))
        .map_err(message)?;
    attributes::copy(job.from, staging);
    let (folders, rest): (Vec<&Entry>, Vec<&Entry>) = project
        .entries
        .iter()
        .partition(|entry| entry.kind == Kind::Folder);
    for folder in &folders {
        let place = staging.join(&folder.path);
        fs::create_dir(&place)
            .map_err(Trouble::at(&place))
            .map_err(message)?;
    }
    let meter = Meter::new(job, project.total);
    each(job, &rest, |entry| {
        copy_one(job, project, entry, to, staging).map_err(|trouble| {
            let cancelled = stop_if_cancelled(job).err();
            cancelled.unwrap_or_else(|| trouble.message())
        })?;
        meter.add(entry.size());
        Ok(())
    })?;
    // Last: a read-only or hidden folder must not get in the way of its content.
    for folder in &folders {
        attributes::copy(&job.from.join(&folder.path), &staging.join(&folder.path));
    }
    // One file is enough: the names of all of them and the disk's own cache go with it.
    let is_file = |entry: &&&Entry| matches!(entry.kind, Kind::File { .. });
    if let Some(file) = rest.iter().rev().find(is_file) {
        let place = staging.join(&file.path);
        opened(&place, job.cancel, fs::File::sync_all)
            .map_err(Trouble::at(&place))
            .map_err(message)?;
    }
    Ok(())
}

fn copy_one(
    job: &Move,
    project: &Project,
    entry: &Entry,
    to: &Path,
    staging: &Path,
) -> Result<(), Trouble> {
    let (from, copied) = (job.from.join(&entry.path), staging.join(&entry.path));
    let done = match &entry.kind {
        Kind::Link(link) => {
            let link = link.clone().moved(&entry.path, &project.origins, to);
            link.create(&copied)
        }
        _ => copy_file(&from, &copied, job.cancel),
    };
    done.map_err(Trouble::at(&from))
}

/// A copy lands in the cache of Windows first: a disk that fills up later would lose the file
/// without a word, after the old folder is gone. So the content of each file is written out at
/// once, and an error of the disk shows here.
fn copy_file(from: &Path, to: &Path, stop: &AtomicBool) -> io::Result<()> {
    fs::copy(from, to)?;
    // Windows did that with the copy.
    #[cfg(not(windows))]
    fs::File::open(to)?.set_modified(fs::metadata(from)?.modified()?)?;
    opened(to, stop, write_out)
}

/// Hands the file to `action` with the right to write, also a read-only one.
fn opened(
    path: &Path,
    stop: &AtomicBool,
    action: fn(&fs::File) -> io::Result<()>,
) -> io::Result<()> {
    let rights = fs::metadata(path)?.permissions();
    let sealed = rights.readonly();
    if sealed {
        let mut open = rights.clone();
        #[allow(clippy::permissions_set_readonly_false)]
        open.set_readonly(false);
        fs::set_permissions(path, open)?;
    }
    // A virus scanner looks at new files.
    let open = || fs::OpenOptions::new().write(true).open(path);
    action(&patiently(COPY_PATIENCE, stop, open)?)?;
    match sealed {
        true => fs::set_permissions(path, rights),
        false => Ok(()),
    }
}

/// The content alone. `sync_all` also has the disk empty its own cache, which made 4000 small
/// files take 52 s instead of 8; [`copy`] does that once, at the end. Microsoft does not name
/// ReFS for this flag, so the test with a real Dev Drive counts what reaches the disk.
#[cfg(windows)]
pub(crate) fn write_out(file: &fs::File) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Wdk::Storage::FileSystem::NtFlushBuffersFileEx;
    use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;
    /// `FLUSH_FLAGS_FILE_DATA_ONLY` of `ntifs.h`.
    const DATA_ONLY: u32 = 1;
    let mut outcome = IO_STATUS_BLOCK::default();
    // SAFETY: the handle and the block outlive the call, and no parameters are passed.
    let status = unsafe {
        NtFlushBuffersFileEx(
            file.as_raw_handle(),
            DATA_ONLY,
            std::ptr::null(),
            0,
            &mut outcome,
        )
    };
    match status {
        0 => Ok(()),
        // Slower, but known to every file system, and with an error that says what it is.
        _ => file.sync_all(),
    }
}

#[cfg(not(windows))]
pub(crate) fn write_out(file: &fs::File) -> io::Result<()> {
    file.sync_data()
}

/// A folder's own attributes: Git hides `.git` on Windows.
mod attributes {
    use std::path::Path;

    #[cfg(windows)]
    pub(super) fn copy(from: &Path, to: &Path) {
        use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
        use windows_sys::Win32::Storage::FileSystem::{
            SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_READONLY,
            FILE_ATTRIBUTE_SYSTEM,
        };
        const KEPT: u32 = FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_SYSTEM;
        let Ok(meta) = std::fs::metadata(from) else {
            return;
        };
        let kept = meta.file_attributes() & KEPT;
        if kept == 0 {
            return;
        }
        // The prefix lifts the length limit of old Windows calls.
        let path: Vec<u16> = r"\\?\"
            .encode_utf16()
            .chain(to.as_os_str().encode_wide())
            .chain([0])
            .collect();
        // SAFETY: a NUL-terminated string that outlives the call.
        unsafe { SetFileAttributesW(path.as_ptr(), kept) };
    }

    #[cfg(not(windows))]
    pub(super) fn copy(_: &Path, _: &Path) {}
}
