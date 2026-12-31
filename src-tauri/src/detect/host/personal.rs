//! Where Windows keeps the user's personal folders, whatever drive they were moved to, and a
//! path by its full names. Read-only.
#[cfg(windows)]
pub(super) use system::{folders, long_path};

#[cfg(not(windows))]
pub(super) fn folders() -> Vec<String> {
    Vec::new()
}

#[cfg(not(windows))]
pub(super) fn long_path(path: &str) -> String {
    path.into()
}

#[cfg(windows)]
mod system {
    use windows_sys::core::GUID;
    use windows_sys::Win32::Storage::FileSystem::GetLongPathNameW;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_Contacts, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads,
        FOLDERID_Favorites, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos,
        SHGetKnownFolderPath, KF_FLAG_DONT_VERIFY,
    };

    const PERSONAL: [GUID; 8] = [
        FOLDERID_Contacts,
        FOLDERID_Desktop,
        FOLDERID_Documents,
        FOLDERID_Downloads,
        FOLDERID_Favorites,
        FOLDERID_Music,
        FOLDERID_Pictures,
        FOLDERID_Videos,
    ];

    /// One that Windows does not know is left out.
    pub(in crate::detect::host) fn folders() -> Vec<String> {
        PERSONAL.iter().filter_map(folder).collect()
    }

    fn folder(id: &GUID) -> Option<String> {
        let mut found = std::ptr::null_mut();
        // SAFETY: `id` and `found` outlive the call and no token means the current user. Windows
        // sets `found` to null or to a NUL-terminated string, freed here once in either case. Not
        // verified: the folder may lie on a share that does not answer.
        unsafe {
            let flags = KF_FLAG_DONT_VERIFY as u32;
            let result = SHGetKnownFolderPath(id, flags, std::ptr::null_mut(), &mut found);
            let path = (result >= 0 && !found.is_null()).then(|| {
                let length = (0..).take_while(|at| *found.add(*at) != 0).count();
                String::from_utf16(std::slice::from_raw_parts(found, length)).ok()
            });
            CoTaskMemFree(found.cast());
            path.flatten()
        }
    }

    /// `C:\Users\MAX~1` as `C:\Users\max`; unchanged when Windows cannot tell. Every short name
    /// has a `~`: no other path is looked at, nor is a share, which may not answer.
    pub(in crate::detect::host) fn long_path(path: &str) -> String {
        if !path.contains('~') || path.starts_with(r"\\") {
            return path.into();
        }
        let short: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut long = vec![0; 32_768];
        // SAFETY: `short` is NUL-terminated and `long` is as long as the call is told.
        let length =
            unsafe { GetLongPathNameW(short.as_ptr(), long.as_mut_ptr(), long.len() as u32) };
        match length as usize {
            length if (1..long.len()).contains(&length) => String::from_utf16(&long[..length]).ok(),
            _ => None,
        }
        .unwrap_or_else(|| path.into())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn windows_names_the_personal_folders_and_the_full_path() {
            let desktop = folder(&FOLDERID_Desktop).unwrap();
            assert!(desktop.contains(r":\") || desktop.starts_with(r"\\"));
            assert!(folders().contains(&desktop));
            for same in [r"C:\Windows", r"C:\traygent-test-no-such-folder\X~1"] {
                assert_eq!(long_path(same), same);
            }
            // Short names can be off for a drive; the system's own folder has one where they are on.
            let short = r"C:\PROGRA~1";
            if std::path::Path::new(short).is_dir() {
                assert!(!long_path(short).contains('~'));
            }
        }
    }
}
