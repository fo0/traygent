//! Everything a hidden CLI read starts, held by a Windows job that ends with the read:
//! `taskkill /T` follows parent ids and misses a process whose parent has already exited, a job
//! does not. Windows closes the job as well when Traygent itself is killed or crashes.
//!
//! Only for the reads: a sign-in opens the browser, which would belong to its job and be ended
//! with it.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::Child;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

/// Dropping it ends every process in the job.
pub(super) struct Job {
    _handle: OwnedHandle,
}

impl Job {
    /// A job around the just started `child`; none when Windows refuses. What the child starts
    /// from here on belongs to it. The shell takes far longer to start its first process than
    /// this call takes to return.
    pub(super) fn holding(child: &Child) -> Option<Self> {
        // SAFETY: both pointers may be null (default security, no name); a handle that is not
        // null is new and owned by nobody else.
        let job = unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            (!handle.is_null()).then(|| OwnedHandle::from_raw_handle(handle))?
        };
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: `job` is open and `limits` is the structure this class takes, with its size.
        let limited = unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )
        };
        if limited == 0 {
            return None;
        }
        // SAFETY: both handles are open: `job` is owned here, the child's by `child`.
        let held = unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) };
        (held != 0).then_some(Self { _handle: job })
    }
}
