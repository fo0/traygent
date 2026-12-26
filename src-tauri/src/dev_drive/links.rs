//! Links inside a project that moves: junctions (`node_modules` of pnpm is full of them) and
//! symbolic links. One that points into the project by its full path is written anew for the
//! new place, and a relative one that leaves the project gets the full path of its target;
//! every other one stays as it is.
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Link {
    pub target: PathBuf,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Kind {
    /// Windows tells a link to a folder from one to a file.
    Symbolic {
        folder: bool,
    },
    Junction,
}

/// Reads the link at `path`, for which `is_symlink` was true.
pub(super) fn read(path: &Path) -> io::Result<Link> {
    Ok(Link {
        target: plain(&std::fs::read_link(path)?),
        kind: kind(path)?,
    })
}

impl Link {
    /// The link for a project that moves to `to` from any of `from`: its path as given, and
    /// last the one with every link on the way to it resolved. `at` is the link's own path in
    /// the project.
    pub(super) fn moved(self, at: &Path, from: &[PathBuf], to: &Path) -> Self {
        let old = from.last().map(|from| from.join(at));
        let base = old.as_deref().and_then(Path::parent).unwrap_or(at);
        let resolved = resolve(base, &self.target);
        let inside = from.iter().find_map(|from| rest(&resolved, from));
        let target = match inside {
            Some(_) if stays_inside(at, &self.target) => self.target,
            Some(rest) if rest.as_os_str().is_empty() => to.to_path_buf(),
            Some(rest) => to.join(rest),
            None if self.target.is_absolute() => self.target,
            None => resolved,
        };
        Self { target, ..self }
    }

    pub(super) fn create(&self, path: &Path) -> io::Result<()> {
        #[cfg(unix)]
        return std::os::unix::fs::symlink(&self.target, path);
        #[cfg(windows)]
        match self.kind {
            Kind::Symbolic { folder: true } => {
                std::os::windows::fs::symlink_dir(long(&self.target), path)
            }
            Kind::Symbolic { folder: false } => {
                std::os::windows::fs::symlink_file(long(&self.target), path)
            }
            Kind::Junction => junction::create(path, &self.target),
        }
    }
}

/// `\\?\C:\…`, as Windows writes a long path, without its prefix.
pub(super) fn plain(path: &Path) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(text) if text.as_bytes().get(1) == Some(&b':') => text.into(),
        _ => path.into(),
    }
}

/// With it again: the target of a new link may be longer than old Windows calls allow.
#[cfg(windows)]
fn long(path: &Path) -> PathBuf {
    const OLD_LIMIT: usize = 248;
    match path.to_str() {
        Some(text) if text.len() >= OLD_LIMIT && text.as_bytes()[1] == b':' => {
            format!(r"\\?\{text}").into()
        }
        _ => path.into(),
    }
}

/// Whether the relative `path`, written in the project's file `at`, reaches its target without
/// leaving the project: `../shop/src` in a folder `shop` holds only while that is its name.
pub(super) fn stays_inside(at: &Path, path: &Path) -> bool {
    let mut depth = at.components().count().saturating_sub(1);
    path.components().all(|part| match part {
        Component::CurDir => true,
        Component::Normal(_) => {
            depth += 1;
            true
        }
        Component::ParentDir if depth > 0 => {
            depth -= 1;
            true
        }
        _ => false,
    })
}

/// `path` as seen from `base`, without `.` and `..`.
pub(super) fn resolve(base: &Path, path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for part in base.join(path).components() {
        match part {
            Component::CurDir => {}
            // At the root it stays there, as everywhere.
            Component::ParentDir => {
                resolved.pop();
            }
            part => resolved.push(part),
        }
    }
    resolved
}

/// What follows `base` in `path`; none when `path` lies elsewhere. Windows ignores case.
pub(super) fn rest(path: &Path, base: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    for wanted in base.components() {
        if !same(parts.next()?, wanted) {
            return None;
        }
    }
    Some(parts.collect())
}

fn same(one: Component, other: Component) -> bool {
    if !cfg!(windows) {
        return one == other;
    }
    let lower = |part: Component| part.as_os_str().to_string_lossy().to_lowercase();
    lower(one) == lower(other)
}

#[cfg(unix)]
fn kind(path: &Path) -> io::Result<Kind> {
    Ok(Kind::Symbolic {
        folder: path.is_dir(),
    })
}

#[cfg(windows)]
fn kind(path: &Path) -> io::Result<Kind> {
    use std::os::windows::fs::FileTypeExt;
    use windows_sys::Win32::System::SystemServices::{
        IO_REPARSE_TAG_MOUNT_POINT, IO_REPARSE_TAG_SYMLINK,
    };
    match junction::tag(path)? {
        IO_REPARSE_TAG_MOUNT_POINT => Ok(Kind::Junction),
        IO_REPARSE_TAG_SYMLINK => Ok(Kind::Symbolic {
            folder: std::fs::symlink_metadata(path)?
                .file_type()
                .is_symlink_dir(),
        }),
        // Linux links of WSL and the like: nothing Windows could write again.
        _ => Err(io::ErrorKind::Unsupported.into()),
    }
}

/// Junctions, which std can follow but neither tell nor create.
#[cfg(windows)]
mod junction {
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
    use std::path::Path;
    use windows_sys::Win32::Foundation::{GENERIC_WRITE, HANDLE};
    use windows_sys::Win32::Storage::FileSystem::{
        FileAttributeTagInfo, GetFileInformationByHandleEx, FILE_ATTRIBUTE_TAG_INFO,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    };
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_REPARSE_POINT;
    use windows_sys::Win32::System::SystemServices::IO_REPARSE_TAG_MOUNT_POINT;
    use windows_sys::Win32::System::IO::DeviceIoControl;

    /// The link itself, not what it points to.
    fn open(path: &Path, access: u32) -> io::Result<File> {
        OpenOptions::new()
            .access_mode(access)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
    }

    pub(super) fn tag(path: &Path) -> io::Result<u32> {
        let file = open(path, FILE_READ_ATTRIBUTES)?;
        let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
        // SAFETY: the handle is open; the structure is the one this class fills, with its size.
        let read = unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle() as HANDLE,
                FileAttributeTagInfo,
                (&raw mut info).cast(),
                size_of_val(&info) as u32,
            )
        };
        match read {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(info.ReparseTag),
        }
    }

    /// `REPARSE_DATA_BUFFER` of a mount point: tag, data length, reserved; then offset and
    /// length of the two names, and the names, each NUL-terminated.
    fn buffer(target: &Path) -> io::Result<Vec<u8>> {
        let shown: Vec<u16> = target.as_os_str().encode_wide().collect();
        // A volume without a letter reads as `\\?\Volume{…}`; the kernel's prefix replaces that.
        let verbatim: Vec<u16> = r"\\?\".encode_utf16().collect();
        let bare = shown.strip_prefix(&verbatim[..]).unwrap_or(&shown);
        let real: Vec<u16> = r"\??\".encode_utf16().chain(bare.iter().copied()).collect();
        let too_long = || io::Error::from(io::ErrorKind::InvalidInput);
        let bytes = |units: usize| u16::try_from(units * 2).map_err(|_| too_long());
        let (real_len, shown_len) = (bytes(real.len())?, bytes(shown.len())?);
        let data_len = bytes(real.len() + shown.len() + 2 + 4)?;
        let head = [data_len, 0, 0, real_len, real_len + 2, shown_len];
        Ok(IO_REPARSE_TAG_MOUNT_POINT
            .to_le_bytes()
            .into_iter()
            .chain(
                head.into_iter()
                    .chain(real)
                    .chain([0])
                    .chain(shown)
                    .chain([0])
                    .flat_map(u16::to_le_bytes),
            )
            .collect())
    }

    pub(super) fn create(path: &Path, target: &Path) -> io::Result<()> {
        let buffer = buffer(target)?;
        std::fs::create_dir(path)?;
        let folder = open(path, GENERIC_WRITE)?;
        let mut returned = 0;
        // SAFETY: the handle is open for writing; the input buffer is as long as passed and
        // this control code has no output.
        let written = unsafe {
            DeviceIoControl(
                folder.as_raw_handle() as HANDLE,
                FSCTL_SET_REPARSE_POINT,
                buffer.as_ptr().cast(),
                buffer.len() as u32,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        match written {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
