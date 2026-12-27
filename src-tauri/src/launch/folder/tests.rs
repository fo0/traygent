use super::*;

#[test]
fn folders_are_absolute_windows_paths_without_trailing_separator() {
    assert_eq!(
        normalize_folder(r"C:\Code\demo\"),
        Ok(r"C:\Code\demo".into())
    );
    assert_eq!(
        normalize_folder(" C:/Code/demo// "),
        Ok(r"C:\Code\demo".into())
    );
    assert_eq!(normalize_folder(r"C:\"), Ok(r"C:\".into()));
    assert_eq!(normalize_folder("d:/"), Ok(r"d:\".into()));
    assert_eq!(
        normalize_folder(r"\\server\share\x\"),
        Ok(r"\\server\share\x".into())
    );
    for bad in ["", "Code\\demo", "C:", "C:demo", "/home/x", r"\\"] {
        assert_eq!(
            normalize_folder(bad),
            Err("Bitte einen absoluten Ordnerpfad wählen.".into()),
            "{bad}"
        );
    }
    assert_eq!(
        normalize_folder("C:\\a\u{0}b"),
        Err("Der Ordnerpfad enthält Steuerzeichen.".into())
    );
    assert!(normalize_folder(&format!("C:\\{}", "a".repeat(1100))).is_err());
}

#[test]
fn device_stream_and_reserved_folder_forms_are_refused() {
    for device in [
        r"\\?\C:\Code",
        r"\\.\C:\Code",
        "//?/C:/Code",
        r"\\.\PhysicalDrive0",
    ] {
        assert_eq!(
            normalize_folder(device),
            Err(DEVICE_PATH.into()),
            "{device}"
        );
    }
    let invalid = [
        r"C:\a:b",
        r"C:\Code\repo::$INDEX_ALLOCATION",
        r"C:\Code:stream\x",
        r"\\server\share:x",
        r"C:\a<b",
        r"C:\a>b",
        r#"C:\a"b"#,
        r"C:\a|b",
        r"C:\a?b",
        r"C:\a*",
    ];
    for folder in invalid {
        assert_eq!(
            normalize_folder(folder),
            Err(INVALID_CHARS.into()),
            "{folder}"
        );
    }
    let reserved = [
        r"C:\CON",
        r"C:\Code\nul",
        r"C:\Code\Aux.txt",
        r"C:\prn.tar.gz\x",
        r"C:\COM1",
        r"C:\Code\lpt9.log",
        "C:\\com\u{00B9}",
        r"C:\NUL \x",
        r"C:\conout$",
        r"C:\con.d",
    ];
    for folder in reserved {
        assert_eq!(
            normalize_folder(folder),
            Err(RESERVED_NAME.into()),
            "{folder}"
        );
    }
    for fine in [
        r"C:\Console",
        r"C:\Code\nully",
        r"C:\COM10",
        r"C:\LPT",
        r"C:\Code\aux-tools",
        r"C:\COM",
        r"\\server\share\x",
        r"C:\Max's Projekt; & Co (1) 100%",
    ] {
        assert!(normalize_folder(fine).is_ok(), "{fine}");
    }
}

/// Windows strips a trailing `.`/space and resolves `.`/`..` before the folder is used, so
/// `is_dir` and docker `-v` would disagree; repeated separators collapse instead.
#[test]
fn dot_segments_and_trailing_dots_or_spaces_are_refused() {
    for folder in [
        r"C:\proj.",
        r"C:\proj. . .",
        r"C:\Code\repo \x",
        r"\\server.\share",
        // A no-break space, which trimming the whole folder takes away as well.
        "C:\\Code\\repo\u{a0}\\",
    ] {
        assert_eq!(
            normalize_folder(folder),
            Err(TRAILING_DOT_OR_SPACE.into()),
            "{folder}"
        );
    }
    for folder in [
        r"C:\a\..\b",
        r"C:\a\.\b",
        r"C:\..",
        "C:/a/./",
        r"\\server\..\x",
    ] {
        assert_eq!(
            normalize_folder(folder),
            Err(DOT_SEGMENT.into()),
            "{folder}"
        );
    }
    assert_eq!(normalize_folder(r"c:\a\\\b"), Ok(r"c:\a\b".into()));
    assert_eq!(normalize_folder(r"C:\\a//b\\"), Ok(r"C:\a\b".into()));
    assert_eq!(normalize_folder(r"C:\\"), Ok(r"C:\".into()));
    assert_eq!(
        normalize_folder(r"\\server\share\x"),
        Ok(r"\\server\share\x".into())
    );
    assert_eq!(
        normalize_folder(r"\\server\\share"),
        Ok(r"\\server\share".into())
    );
    for folder in [r"\\\server\share", r"\\\"] {
        assert_eq!(
            normalize_folder(folder),
            Err(NOT_ABSOLUTE.into()),
            "{folder}"
        );
    }
    for fine in [r"C:\.git-like\a.b", r"C:\a\...x", r"C:\ lead"] {
        assert!(normalize_folder(fine).is_ok(), "{fine}");
    }
}

#[test]
fn only_a_folder_below_a_wsl_host_names_a_distribution() {
    for (folder, distro) in [
        (r"\\wsl.localhost\Ubuntu\home\max", Some("Ubuntu")),
        (r"\\WSL.LocalHost\Ubuntu-24.04", Some("Ubuntu-24.04")),
        (r"\\wsl$\Debian\srv\app", Some("Debian")),
        (r"\\wsl.localhost", None),
        (r"\\wsl$\", None),
        (r"\\wsl\Ubuntu\home", None),
        (r"\\wsl.localhost.example\Ubuntu\home", None),
        (r"\\server\wsl$\Ubuntu", None),
        (r"C:\wsl$\Ubuntu", None),
        ("", None),
    ] {
        assert_eq!(wsl_distro(folder), distro, "{folder}");
    }
}

#[test]
fn a_folder_in_wsl_or_on_a_drive_is_not_on_another_machine() {
    for remote in [r"\\server\share\x", r"\\server@SSL@443\DavWWWRoot\x"] {
        assert!(is_remote_folder(remote), "{remote}");
        assert!(check_place(EnvId::Local, remote).is_ok(), "{remote}");
        assert!(check_place(EnvId::Docker, remote).is_err(), "{remote}");
        assert!(check_place(EnvId::Wsl, remote).is_err(), "{remote}");
        assert!(check_place(EnvId::Cloud, remote).is_err(), "{remote}");
    }
    let wsl = [
        r"\\wsl.localhost\Ubuntu\home\max\shop",
        r"\\WSL$\Ubuntu\srv",
    ];
    for near in wsl.into_iter().chain([r"C:\Code\demo", r"Z:\team\demo"]) {
        assert!(!is_remote_folder(near), "{near}");
        assert!(check_place(EnvId::Local, near).is_ok(), "{near}");
        assert!(check_place(EnvId::Docker, near).is_ok(), "{near}");
    }
    assert!(check_place(EnvId::Cloud, wsl[0]).is_err());
    assert!(check_place(EnvId::Cloud, r"Z:\team\demo").is_ok());
}

#[test]
fn the_folder_dialog_opens_at_an_existing_folder_and_never_asks_another_machine() {
    let known = [
        r"C:\Code\demo",
        r"Z:\team\demo",
        r"\\wsl.localhost\Ubuntu\home\max\shop",
        r"\\wsl$\Ubuntu\srv",
    ];
    let remote = r"\\server\share\x";
    let fs = known
        .into_iter()
        .fold(crate::testing::FakeFs::default().dir(remote), |fs, dir| {
            fs.dir(dir)
        });
    for folder in known {
        assert_eq!(dialog_folder(folder, &fs).as_deref(), Some(folder));
    }
    assert_eq!(dialog_folder("c:/code/gone", &fs), None);
    assert_eq!(dialog_folder(r"\\?\C:\Code", &fs), None);
    for typed in [remote, "//server/share/x"] {
        assert_eq!(dialog_folder(typed, &fs), None, "{typed}");
    }
    assert!(!fs.looked_at(r"\\server"));
}
