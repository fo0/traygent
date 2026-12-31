//! The SQLite functions the sign-in database is read with. The C ABI is shared by WinSQLite
//! (included in Windows 10/11) and libsqlite3. Only opening, reading, limiting (size and time)
//! and releasing are available to production code.
//!
//! Windows loads its library with the first read and from System32 only: an import of the
//! executable would keep Traygent from starting where the DLL is missing, and would look in
//! the install folder first.
use std::ffi::{c_char, c_int, c_void};

/// Declares the functions: linked where the system's loader finds the library, looked up in
/// [`loaded`] on Windows.
macro_rules! sqlite {
    ($($(#[$meta:meta])* fn $name:ident($($arg:ident: $kind:ty),* $(,)?) $(-> $ret:ty)?;)*) => {
        #[cfg(not(windows))]
        #[cfg_attr(
            target_os = "linux",
            link(name = "libsqlite3.so.0", kind = "dylib", modifiers = "+verbatim")
        )]
        #[cfg_attr(not(target_os = "linux"), link(name = "sqlite3"))]
        unsafe extern "C" {
            $($(#[$meta])* pub(super) fn $name($($arg: $kind),*) $(-> $ret)?;)*
        }

        #[cfg(windows)]
        struct Loaded {
            $($(#[$meta])* $name: unsafe extern "C" fn($($kind),*) $(-> $ret)?,)*
        }

        #[cfg(windows)]
        impl Loaded {
            /// `None` without the library or one of its functions.
            fn from_system32() -> Option<Self> {
                use windows_sys::Win32::System::LibraryLoader as loader;
                let name = windows_sys::w!("winsqlite3.dll");
                // SAFETY: a static, NUL-terminated name; the module is never freed, so its
                // functions stay valid for the life of the process.
                let module = unsafe {
                    let flags = loader::LOAD_LIBRARY_SEARCH_SYSTEM32;
                    loader::LoadLibraryExW(name, std::ptr::null_mut(), flags)
                };
                if module.is_null() {
                    return None;
                }
                Some(Self {
                    $($(#[$meta])* $name: {
                        let name = concat!(stringify!($name), "\0");
                        // SAFETY: `module` is loaded and the name NUL-terminated. The
                        // function of that name has the declared signature in SQLite's API.
                        unsafe {
                            let found = loader::GetProcAddress(module, name.as_ptr())?;
                            std::mem::transmute::<
                                unsafe extern "system" fn() -> isize,
                                unsafe extern "C" fn($($kind),*) $(-> $ret)?,
                            >(found)
                        }
                    },)*
                })
            }
        }

        $($(#[$meta])*
        #[cfg(windows)]
        pub(super) unsafe fn $name($($arg: $kind),*) $(-> $ret)? {
            let sqlite = loaded().expect("`available` was asked first");
            // SAFETY: the caller keeps the contract of the SQLite function.
            unsafe { (sqlite.$name)($($arg),*) }
        })*
    };
}

#[cfg(windows)]
fn loaded() -> Option<&'static Loaded> {
    static LOADED: std::sync::OnceLock<Option<Loaded>> = std::sync::OnceLock::new();
    LOADED.get_or_init(Loaded::from_system32).as_ref()
}

/// Whether the functions can be called; to be asked before the first of them.
pub(super) fn available() -> bool {
    #[cfg(windows)]
    return loaded().is_some();
    #[cfg(not(windows))]
    true
}

sqlite! {
    fn sqlite3_open_v2(
        name: *const c_char,
        db: *mut *mut c_void,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut c_void) -> c_int;
    fn sqlite3_busy_timeout(db: *mut c_void, ms: c_int) -> c_int;
    fn sqlite3_limit(db: *mut c_void, category: c_int, limit: c_int) -> c_int;
    fn sqlite3_progress_handler(
        db: *mut c_void,
        ops: c_int,
        callback: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
        arg: *mut c_void,
    );
    fn sqlite3_prepare_v2(
        db: *mut c_void,
        sql: *const c_char,
        len: c_int,
        stmt: *mut *mut c_void,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_step(stmt: *mut c_void) -> c_int;
    fn sqlite3_column_type(stmt: *mut c_void, column: c_int) -> c_int;
    fn sqlite3_column_text(stmt: *mut c_void, column: c_int) -> *const u8;
    fn sqlite3_column_bytes(stmt: *mut c_void, column: c_int) -> c_int;
    fn sqlite3_finalize(stmt: *mut c_void) -> c_int;
    #[cfg(test)]
    fn sqlite3_exec(
        db: *mut c_void,
        sql: *const c_char,
        callback: Option<
            unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int,
        >,
        arg: *mut c_void,
        msg: *mut *mut c_char,
    ) -> c_int;
}
