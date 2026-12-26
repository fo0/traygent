//! Starts this executable once more with administrator rights and waits for it.
use crate::dev_drive::wide;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE,
    SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

pub(super) enum Error {
    /// The user said no in the Windows prompt.
    Declined,
    Failed,
}

/// The exit code of `traygent.exe <parameters>`, run as administrator. `owner` is a window
/// handle or 0.
pub(super) fn run_self(parameters: &str, owner: isize) -> Result<i32, Error> {
    let exe = std::env::current_exe().map_err(|_| Error::Failed)?;
    let (verb, exe, parameters) = (wide("runas"), wide(exe), wide(parameters));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_NO_CONSOLE,
        hwnd: owner as _,
        lpVerb: verb.as_ptr(),
        lpFile: exe.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: every pointer in `info` is null or a NUL-terminated string that outlives the
    // call; COM is left only when this call entered it. The process handle is ours to wait on
    // and is closed once.
    unsafe {
        let com = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let started = ShellExecuteExW(&mut info) != 0;
        let error = GetLastError();
        if com >= 0 {
            CoUninitialize();
        }
        if !started {
            return Err(match error {
                ERROR_CANCELLED => Error::Declined,
                _ => Error::Failed,
            });
        }
        if info.hProcess.is_null() {
            return Err(Error::Failed);
        }
        let mut code = 0;
        let ended = WaitForSingleObject(info.hProcess, INFINITE) == WAIT_OBJECT_0
            && GetExitCodeProcess(info.hProcess, &mut code) != 0;
        CloseHandle(info.hProcess);
        match ended {
            true => Ok(code as i32),
            false => Err(Error::Failed),
        }
    }
}
