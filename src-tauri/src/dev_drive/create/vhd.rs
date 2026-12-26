//! The elevated side: creates the virtual disk file, attaches it and has Windows format it.
use super::{partition_script, Failure, Job};
use crate::dev_drive::{wide, GB};
use crate::launch::quote::hidden_script_args;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Storage::Vhd::{
    AttachVirtualDisk, CreateVirtualDisk, DetachVirtualDisk, GetVirtualDiskPhysicalPath,
    ATTACH_VIRTUAL_DISK_FLAG_AT_BOOT, ATTACH_VIRTUAL_DISK_FLAG_PERMANENT_LIFETIME,
    ATTACH_VIRTUAL_DISK_PARAMETERS, ATTACH_VIRTUAL_DISK_VERSION_1, CREATE_VIRTUAL_DISK_FLAG_NONE,
    CREATE_VIRTUAL_DISK_PARAMETERS, CREATE_VIRTUAL_DISK_VERSION_1, DETACH_VIRTUAL_DISK_FLAG_NONE,
    VIRTUAL_DISK_ACCESS_ALL, VIRTUAL_STORAGE_TYPE, VIRTUAL_STORAGE_TYPE_DEVICE_VHDX,
    VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
};
use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A virtual disk this process created. Dropped before [`Disk::keep`], it is detached and its
/// file deleted.
struct Disk {
    handle: HANDLE,
    file: String,
    kept: bool,
}

impl Disk {
    /// A dynamic file: it starts small and grows with its content.
    fn create(file: &str, bytes: u64) -> Option<Self> {
        let kind = VIRTUAL_STORAGE_TYPE {
            DeviceId: VIRTUAL_STORAGE_TYPE_DEVICE_VHDX,
            VendorId: VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
        };
        let mut wanted = CREATE_VIRTUAL_DISK_PARAMETERS {
            Version: CREATE_VIRTUAL_DISK_VERSION_1,
            ..Default::default()
        };
        wanted.Anonymous.Version1.MaximumSize = bytes;
        let path = wide(file);
        let mut handle: HANDLE = std::ptr::null_mut();
        // SAFETY: the structures and the NUL-terminated path outlive the call; no overlapped
        // operation is started. An existing file is refused by Windows, never replaced.
        let created = unsafe {
            CreateVirtualDisk(
                &kind,
                path.as_ptr(),
                VIRTUAL_DISK_ACCESS_ALL,
                std::ptr::null_mut(),
                CREATE_VIRTUAL_DISK_FLAG_NONE,
                0,
                &wanted,
                std::ptr::null(),
                &mut handle,
            )
        };
        (created == 0).then(|| Self {
            handle,
            file: file.into(),
            kept: false,
        })
    }

    /// Attached until someone ejects it, and again at every Windows start.
    fn attach(&self) -> bool {
        let how = ATTACH_VIRTUAL_DISK_PARAMETERS {
            Version: ATTACH_VIRTUAL_DISK_VERSION_1,
            ..Default::default()
        };
        // SAFETY: the handle is open, the structure outlives the call.
        unsafe {
            AttachVirtualDisk(
                self.handle,
                std::ptr::null_mut(),
                ATTACH_VIRTUAL_DISK_FLAG_PERMANENT_LIFETIME | ATTACH_VIRTUAL_DISK_FLAG_AT_BOOT,
                0,
                &how,
                std::ptr::null(),
            ) == 0
        }
    }

    /// The number Windows gave the attached disk (`\\.\PhysicalDrive<n>`).
    fn number(&self) -> Option<u32> {
        let mut path = [0u16; 260];
        let mut bytes = size_of_val(&path) as u32;
        // SAFETY: the handle is open; the buffer is as long as passed.
        let read =
            unsafe { GetVirtualDiskPhysicalPath(self.handle, &mut bytes, path.as_mut_ptr()) };
        let end = path.iter().position(|unit| *unit == 0)?;
        let path = String::from_utf16_lossy(&path[..end]);
        (read == 0)
            .then(|| path.strip_prefix(r"\\.\PhysicalDrive")?.parse().ok())
            .flatten()
    }

    fn keep(mut self) {
        self.kept = true;
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        // SAFETY: the handle is open and closed only here; detaching a disk that is not
        // attached fails without effect.
        unsafe {
            if !self.kept {
                DetachVirtualDisk(self.handle, DETACH_VIRTUAL_DISK_FLAG_NONE, 0);
            }
            CloseHandle(self.handle);
        }
        if !self.kept {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

pub(super) fn make(job: &Job) -> Result<(), Failure> {
    let file = Path::new(&job.file);
    if file.exists() {
        return Err(Failure::FileExists);
    }
    if Path::new(&format!(r"{}:\", job.letter)).exists() {
        return Err(Failure::LetterTaken);
    }
    let folder = file.parent().ok_or(Failure::Arguments)?;
    std::fs::create_dir_all(folder).map_err(|_| Failure::Create)?;
    let disk = Disk::create(&job.file, job.size_gb * GB).ok_or(Failure::Create)?;
    if !disk.attach() {
        return Err(Failure::Attach);
    }
    let number = disk.number().ok_or(Failure::Attach)?;
    format(number, job)?;
    disk.keep();
    Ok(())
}

/// Runs [`partition_script`]. Its environment is built from Windows' own answers only: the
/// variables of the user's account must not decide what runs as administrator.
fn format(disk: u32, job: &Job) -> Result<(), Failure> {
    let windows = windows_dir().ok_or(Failure::Partition)?;
    let system = windows.join("System32");
    let home = system.join(r"WindowsPowerShell\v1.0");
    let temp = windows.join("Temp");
    let status = std::process::Command::new(home.join("powershell.exe"))
        // Windows' own signed module, whatever the PC allows for scripts.
        .args(["-ExecutionPolicy", "Bypass"])
        .args(hidden_script_args(&partition_script(disk, job)))
        .env_clear()
        .env("SystemRoot", &windows)
        .env("windir", &windows)
        .env("PATH", &system)
        .env("PSModulePath", home.join("Modules"))
        .env("TEMP", &temp)
        .env("TMP", &temp)
        .current_dir(&system)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|_| Failure::Partition)?;
    match status.code() {
        Some(0) => Ok(()),
        Some(code) if code == Failure::Format as i32 => Err(Failure::Format),
        Some(code) if code == Failure::Letter as i32 => Err(Failure::Letter),
        _ => Err(Failure::Partition),
    }
}

fn windows_dir() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut path = [0u16; 260];
    // SAFETY: the buffer is as long as passed.
    let length = unsafe { GetSystemWindowsDirectoryW(path.as_mut_ptr(), path.len() as u32) };
    let path = path
        .get(..length as usize)
        .filter(|path| !path.is_empty())?;
    Some(std::ffi::OsString::from_wide(path).into())
}
