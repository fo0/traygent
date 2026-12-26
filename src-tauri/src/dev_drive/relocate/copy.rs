//! The copying itself: every entry of a project into the unfinished copy, on a few threads,
//! each file written out to the disk before it counts.
use super::{
    patiently, stop_if_cancelled, Entry, Kind, Move, Phase, Progress, Trouble, COPY_PATIENCE,
};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const PROGRESS_EVERY: Duration = Duration::from_millis(100);

/// Copies every entry into `staging`: folders first, then files and links on a few threads.
pub(super) fn copy(
    job: &Move,
    entries: &[Entry],
    total: u64,
    staging: &Path,
    origins: &[PathBuf],
) -> Result<(), String> {
    let message = |trouble: Trouble| trouble.message();
    let show = |copied| {
        (job.progress)(Progress {
            phase: Phase::Copying,
            copied,
            total,
        });
    };
    fs::create_dir_all(staging)
        .map_err(Trouble::at(staging))
        .map_err(message)?;
    attributes::copy(job.from, staging);
    let (folders, rest): (Vec<&Entry>, Vec<&Entry>) =
        entries.iter().partition(|entry| entry.kind == Kind::Folder);
    for folder in &folders {
        let place = staging.join(&folder.path);
        fs::create_dir(&place)
            .map_err(Trouble::at(&place))
            .map_err(message)?;
    }
    show(0);
    let next = AtomicUsize::new(0);
    let copied = AtomicU64::new(0);
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let stopped = AtomicBool::new(false);
    let shown = Mutex::new(Instant::now());
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get().clamp(2, 8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while !stopped.load(Ordering::Relaxed) {
                    let Some(entry) = rest.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        return;
                    };
                    let result = stop_if_cancelled(job).and_then(|()| {
                        copy_one(job, entry, staging, origins).map_err(|trouble| {
                            let cancelled = stop_if_cancelled(job).err();
                            cancelled.unwrap_or_else(|| trouble.message())
                        })
                    });
                    if let Err(error) = result {
                        stopped.store(true, Ordering::Relaxed);
                        failed
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .get_or_insert(error);
                        return;
                    }
                    let copied = copied.fetch_add(entry.size(), Ordering::Relaxed) + entry.size();
                    if let Ok(mut shown) = shown.try_lock() {
                        if shown.elapsed() >= PROGRESS_EVERY {
                            *shown = Instant::now();
                            show(copied);
                        }
                    }
                }
            });
        }
    });
    if let Some(error) = failed.into_inner().unwrap_or_else(PoisonError::into_inner) {
        return Err(error);
    }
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

fn copy_one(job: &Move, entry: &Entry, staging: &Path, origins: &[PathBuf]) -> Result<(), Trouble> {
    let (from, to) = (job.from.join(&entry.path), staging.join(&entry.path));
    let done = match &entry.kind {
        Kind::Link(link) => link.clone().moved(&entry.path, origins, job.to).create(&to),
        _ => copy_file(&from, &to, job.cancel),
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
/// files take 52 s instead of 8; [`copy`] does that once, at the end.
#[cfg(windows)]
pub(in crate::dev_drive) fn write_out(file: &fs::File) -> io::Result<()> {
    if std::env::var_os("NO_FLUSH").is_some() { return Ok(()); }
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
    if status != 0 {
        static N: AtomicUsize = AtomicUsize::new(0);
        if N.fetch_add(1, Ordering::Relaxed) < 5 { println!("PROBE flush status {status:#x} info {}", outcome.Information); }
    }
    match status {
        0 => Ok(()),
        // Slower, but known to every file system, and with an error that says what it is.
        _ => file.sync_all(),
    }
}

#[cfg(not(windows))]
fn write_out(file: &fs::File) -> io::Result<()> {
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
