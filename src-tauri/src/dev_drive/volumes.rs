//! The volumes of this PC, read without administrator rights. A Dev Drive is told by the
//! flag its file system keeps (`FSCTL_QUERY_PERSISTENT_VOLUME_STATE`), never by the text of a
//! command, which Windows translates.
use super::{DriveKind, Volume};

#[cfg(windows)]
pub(super) use system::{fixed, is_network, used_letters, windows_build};

#[cfg(not(windows))]
pub(super) fn fixed() -> Vec<Volume> {
    Vec::new()
}

#[cfg(not(windows))]
pub(super) fn is_network(_: char) -> bool {
    false
}

#[cfg(not(windows))]
pub(super) fn used_letters() -> u32 {
    0
}

#[cfg(not(windows))]
pub(super) fn windows_build() -> u32 {
    0
}

/// What the drive letter stands for right now.
pub(crate) fn kind(letter: char) -> DriveKind {
    if !std::path::Path::new(&format!(r"{letter}:\")).is_dir() {
        return DriveKind::Missing;
    }
    #[cfg(windows)]
    if system::is_network(letter) {
        return DriveKind::Network;
    }
    #[cfg(windows)]
    if system::is_dev_drive(letter) {
        return DriveKind::DevDrive;
    }
    DriveKind::Other
}

#[cfg(windows)]
mod system {
    use super::Volume;
    use crate::dev_drive::wide;
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES,
    };
    use windows_sys::Win32::Storage::Vhd::{
        GetStorageDependencyInformation, GET_STORAGE_DEPENDENCY_FLAG_HOST_VOLUMES,
        STORAGE_DEPENDENCY_INFO, STORAGE_DEPENDENCY_INFO_TYPE_2, STORAGE_DEPENDENCY_INFO_VERSION_2,
    };
    use windows_sys::Win32::System::Ioctl::{
        FILE_FS_PERSISTENT_VOLUME_INFORMATION, FSCTL_QUERY_PERSISTENT_VOLUME_STATE,
        PERSISTENT_VOLUME_STATE_DEV_VOLUME, PERSISTENT_VOLUME_STATE_TRUSTED_VOLUME,
    };
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOTE};
    use windows_sys::Win32::System::IO::DeviceIoControl;

    /// Bit 0 = A. Mapped network drives of this session count too.
    pub(crate) fn used_letters() -> u32 {
        // SAFETY: no arguments, no memory.
        unsafe { GetLogicalDrives() }
    }

    pub(crate) fn windows_build() -> u32 {
        let mut info = OSVERSIONINFOW {
            dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` is a valid, sized structure that outlives the call.
        match unsafe { RtlGetVersion(&mut info) } {
            0 => info.dwBuildNumber,
            _ => 0,
        }
    }

    /// Every built-in drive with a letter. Removable and network drives are left out before
    /// anything opens them: they may be slow, and none can be a Dev Drive.
    pub(crate) fn fixed() -> Vec<Volume> {
        let used = used_letters();
        ('A'..='Z')
            .filter(|letter| super::super::has(used, *letter))
            .filter(|letter| drive_type(*letter) == DRIVE_FIXED)
            .filter_map(volume)
            .collect()
    }

    pub(crate) fn is_network(letter: char) -> bool {
        drive_type(letter) == DRIVE_REMOTE
    }

    fn drive_type(letter: char) -> u32 {
        // SAFETY: a NUL-terminated string that outlives the call.
        unsafe { GetDriveTypeW(root(letter).as_ptr()) }
    }

    fn root(letter: char) -> Vec<u16> {
        wide(format!(r"{letter}:\"))
    }

    fn volume(letter: char) -> Option<Volume> {
        let path = root(letter);
        let (free, size) = space(&path)?;
        let mut label = [0u16; 64];
        // SAFETY: the path is NUL-terminated, the buffer has the length passed with it, and
        // every other output may be null.
        let named = unsafe {
            GetVolumeInformationW(
                path.as_ptr(),
                label.as_mut_ptr(),
                label.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            )
        } != 0;
        let end = label.iter().position(|unit| *unit == 0).unwrap_or(0);
        let dev_drive = is_dev_drive(letter);
        Some(Volume {
            letter,
            dev_drive,
            label: match named {
                true => String::from_utf16_lossy(&label[..end]),
                false => String::new(),
            },
            free: match dev_drive.then(|| growth(letter)).flatten() {
                // A dynamic file has room inside that nothing on the outer volume pays for.
                Some(Growth { file, host_free }) => {
                    free.min(host_free.saturating_add(file.saturating_sub(size - free.min(size))))
                }
                None => free,
            },
            size,
        })
    }

    /// Free and total bytes for this user.
    fn space(path: &[u16]) -> Option<(u64, u64)> {
        let (mut free, mut size) = (0, 0);
        // SAFETY: the path is NUL-terminated; both outputs outlive the call, the third may be null.
        let read = unsafe {
            GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut size, std::ptr::null_mut())
        };
        (read != 0).then_some((free, size))
    }

    /// The root folder, opened for its attributes only: no right a normal user lacks.
    fn open_root(letter: char) -> Option<std::fs::File> {
        open(&format!(r"{letter}:\"), FILE_READ_ATTRIBUTES)
    }

    fn open(path: &str, access: u32) -> Option<std::fs::File> {
        std::fs::OpenOptions::new()
            .access_mode(access)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .ok()
    }

    /// NTFS and older systems do not know the question and answer with an error: no Dev Drive.
    pub(crate) fn is_dev_drive(letter: char) -> bool {
        let Some(root) = open_root(letter) else {
            return false;
        };
        let mut state = FILE_FS_PERSISTENT_VOLUME_INFORMATION {
            VolumeFlags: 0,
            FlagMask: PERSISTENT_VOLUME_STATE_DEV_VOLUME | PERSISTENT_VOLUME_STATE_TRUSTED_VOLUME,
            Version: 1,
            Reserved: 0,
        };
        let size = size_of_val(&state) as u32;
        let state: *mut FILE_FS_PERSISTENT_VOLUME_INFORMATION = &mut state;
        let mut returned = 0;
        // SAFETY: the handle is open; input and output are the same live structure of the
        // size passed, which this control code allows.
        unsafe {
            DeviceIoControl(
                root.as_raw_handle() as HANDLE,
                FSCTL_QUERY_PERSISTENT_VOLUME_STATE,
                state.cast_const().cast(),
                size,
                state.cast(),
                size,
                &mut returned,
                std::ptr::null_mut(),
            ) != 0
                && (*state).VolumeFlags & PERSISTENT_VOLUME_STATE_DEV_VOLUME != 0
        }
    }

    struct Growth {
        /// The virtual disk file's length.
        file: u64,
        /// What its own volume still has free.
        host_free: u64,
    }

    /// For a volume in a virtual disk file: how far that file can grow. None for a real
    /// partition, or when Windows does not say.
    fn growth(letter: char) -> Option<Growth> {
        // The volume itself: Windows refuses this question for the root folder. Without any
        // access right a normal user may open it.
        let device = open(&format!(r"\\.\{letter}:"), 0)?;
        // The entries are followed by the strings they point to; u64 for their alignment.
        let mut buffer = vec![0u64; 1024];
        let bytes = (buffer.len() * size_of::<u64>()) as u32;
        let info = buffer.as_mut_ptr().cast::<STORAGE_DEPENDENCY_INFO>();
        let mut used = 0;
        // SAFETY: the buffer is live, aligned, zeroed and as long as passed; the version asks
        // for the entries read below, and `NumberEntries` guards the first one. Its strings
        // are NUL-terminated inside the same buffer.
        let (volume, relative) = unsafe {
            (*info).Version = STORAGE_DEPENDENCY_INFO_VERSION_2;
            let read = GetStorageDependencyInformation(
                device.as_raw_handle() as HANDLE,
                GET_STORAGE_DEPENDENCY_FLAG_HOST_VOLUMES,
                bytes,
                info,
                &mut used,
            );
            if read != 0 || (*info).NumberEntries == 0 {
                return None;
            }
            let entry = (&raw const (*info).Anonymous).cast::<STORAGE_DEPENDENCY_INFO_TYPE_2>();
            (
                text((*entry).HostVolumeName)?,
                text((*entry).DependentVolumeRelativePath)?,
            )
        };
        let volume = volume.trim_end_matches('\\');
        let relative = relative.trim_start_matches('\\');
        let (host_free, _) = space(&wide(format!(r"{volume}\")))?;
        let file = std::fs::metadata(format!(r"{volume}\{relative}")).ok()?;
        Some(Growth {
            file: file.len(),
            host_free,
        })
    }

    /// # Safety
    /// `start` is null or points to a NUL-terminated UTF-16 string.
    unsafe fn text(start: *const u16) -> Option<String> {
        if start.is_null() {
            return None;
        }
        let mut length = 0;
        while *start.add(length) != 0 {
            length += 1;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(
            start, length,
        )))
    }
}
