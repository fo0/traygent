use super::*;

fn volume(letter: char, dev_drive: bool, free_gb: u64) -> Volume {
    Volume {
        letter,
        dev_drive,
        label: format!("{letter}-Volume"),
        free: free_gb * GB,
        size: 500 * GB,
    }
}

/// A, C, D and V in use.
const USED: u32 = 0b10_0000_0000_0000_0000_1101;

#[test]
fn the_overview_lists_dev_drives_free_letters_and_the_room_for_a_new_one() {
    let volumes = [
        volume('C', false, 212),
        volume('D', false, 9),
        volume('V', true, 40),
    ];
    let found = describe(&volumes, USED, 26_100, r"C:\Users\max\DevDrives".into());
    assert!(found.supported);
    assert_eq!(
        found.drives,
        [DevDrive {
            letter: 'V',
            label: "V-Volume".into(),
            free: 40 * GB,
            size: 500 * GB,
        }]
    );
    assert_eq!(found.max_size_gb, 212);
    assert_eq!(found.letters.first(), Some(&'E'));
    assert_eq!(found.letters.last(), Some(&'Z'));
    assert!(!found.letters.contains(&'D') && !found.letters.contains(&'V'));
}

#[test]
fn an_older_windows_offers_nothing_unless_a_dev_drive_is_there() {
    let none = describe(&[volume('C', false, 200)], USED, 19_045, String::new());
    assert!(!none.supported && none.drives.is_empty());
    assert_eq!(none.max_size_gb, 0);
    assert!(describe(&[volume('E', true, 1)], USED, 0, String::new()).supported);
}

#[test]
fn a_new_ones_file_goes_to_the_user_profile_by_default() {
    assert_eq!(
        default_location(Some(r"C:\Users\max")),
        r"C:\Users\max\DevDrives"
    );
    assert_eq!(default_location(Some("relative")), "");
    assert_eq!(default_location(None), "");
    assert!(overview(Some(r"\\server\share"), None).is_err());
}

#[test]
fn a_letter_is_read_from_a_local_folder_only() {
    assert_eq!(letter_of(r"v:\Traygent"), Some('V'));
    assert_eq!(letter_of(r"\\server\share"), None);
    assert_eq!(letter_of(""), None);
}

#[test]
fn a_project_keeps_its_name_and_a_repository_its_owner() {
    let repo = RepoRef {
        owner: "fo0".into(),
        name: "traygent".into(),
    };
    assert_eq!(
        destination('V', r"C:\work\shop", None).unwrap(),
        r"V:\Traygent\shop"
    );
    assert_eq!(
        destination('V', r"C:\work\anything", Some(&repo)).unwrap(),
        r"V:\Traygent\fo0\traygent"
    );
    assert_eq!(destination('V', r"C:\", None).unwrap_err(), NO_NAME.get());
}

/// Needs a real Dev Drive, administrator rights and minutes: run by hand or by the Windows
/// CI job (`-- --ignored`). Creates one, tells it from the others, moves a project onto it.
#[cfg(windows)]
#[test]
#[ignore = "creates a Dev Drive on this PC"]
fn a_real_dev_drive_is_created_told_apart_and_moved_to() {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::process::Command;
    let dir = crate::testing::TempDir::new("real-dev-drive");
    let used = volumes::used_letters();
    let letter = ('D'..='Z').rev().find(|l| !has(used, *l)).unwrap();
    let file = dir.0.join("DevDrive.vhdx");
    let args = |file: &std::path::Path| {
        [
            create::CLI_ARG.into(),
            letter.to_string().into(),
            MIN_SIZE_GB.to_string().into(),
            file.as_os_str().to_os_string(),
        ]
    };
    assert_eq!(create::handle(args(&file)), Some(0));
    let undo = Undo(file.clone());
    assert_eq!(kind(letter), DriveKind::DevDrive);
    assert_eq!(kind('C'), DriveKind::Other);
    // A second one for the same letter, or into the same file, changes nothing.
    let other = dir.0.join("Other.vhdx");
    assert_eq!(
        create::handle(args(&other)),
        Some(create::Failure::LetterTaken as i32)
    );
    assert_eq!(
        create::handle(args(&file)),
        Some(create::Failure::FileExists as i32)
    );
    assert!(!other.exists());

    let volume = volumes::fixed()
        .into_iter()
        .find(|volume| volume.letter == letter)
        .unwrap();
    assert!(volume.dev_drive);
    let host = volumes::fixed()
        .into_iter()
        .find(|volume| Some(volume.letter) == letter_of(dir.0.to_str().unwrap()))
        .unwrap();
    // The virtual disk promises 50 GB; what counts is what its file can still grow by.
    let growth = host.free + std::fs::metadata(&file).unwrap().len();
    assert!(volume.free <= growth && volume.free > 0, "{volume:?}");

    // A project with a repository, a worktree, a junction, a read-only and a deep file.
    let from = dir.0.join("shop");
    let git = |args: &[&str]| {
        let ran = Command::new("git").args(args).output().unwrap();
        assert!(ran.status.success(), "{ran:?}");
        String::from_utf8(ran.stdout).unwrap()
    };
    let at = |path: &std::path::Path| path.to_str().unwrap().to_string();
    git(&["init", "-q", &at(&from)]);
    std::fs::write(from.join("a.txt"), "a").unwrap();
    let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    git(&["-C", &at(&from), "add", "."]);
    let mut commit = vec!["-C", from.to_str().unwrap()];
    commit.extend(who);
    commit.extend(["commit", "-q", "-m", "a"]);
    git(&commit);
    let tree = from.join(r".claude\worktrees\one");
    git(&["-C", &at(&from), "worktree", "add", "-q", &at(&tree)]);
    let deep = from.join(["deep-folder-name"; 20].join("\\"));
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("file.txt"), "deep").unwrap();
    let store = from.join(r"node_modules\.pnpm\left-pad");
    std::fs::create_dir_all(&store).unwrap();
    std::fs::write(store.join("index.js"), "x").unwrap();
    let junction = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(from.join(r"node_modules\left-pad"))
        .arg(&store)
        .output()
        .unwrap();
    assert!(junction.status.success());

    let to = std::path::PathBuf::from(root(letter)).join("shop");
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let job = |nonce| relocate::Move {
        from: &from,
        to: &to,
        nonce,
        free: volume.free,
        cancel: &cancel,
        progress: &|_| {},
    };
    // An open file, as a session's program holds one, keeps everything where it is.
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(from.join("a.txt"))
        .unwrap();
    assert!(relocate::run(&job("aaaaaa")).is_err());
    assert!(from.join("a.txt").exists() && !to.exists());
    drop(held);

    relocate::run(&job("bbbbbb")).unwrap().clean_up().unwrap();
    assert!(!from.exists());
    assert_eq!(git(&["-C", &at(&to), "status", "--porcelain", "-uno"]), "");
    let tree = to.join(r".claude\worktrees\one");
    assert_eq!(git(&["-C", &at(&tree), "status", "--porcelain"]), "");
    const HIDDEN: u32 = 2;
    let git_dir = std::fs::metadata(to.join(".git")).unwrap();
    assert_ne!(git_dir.file_attributes() & HIDDEN, 0);
    let link = std::fs::read_link(to.join(r"node_modules\left-pad")).unwrap();
    assert_eq!(link, to.join(r"node_modules\.pnpm\left-pad"));
    assert!(to.join(r"node_modules\left-pad\index.js").exists());
    drop(undo);

    /// Ejects the virtual disk, so its file can go with the temp dir.
    struct Undo(std::path::PathBuf);
    impl Drop for Undo {
        fn drop(&mut self) {
            let script = format!("Dismount-DiskImage -ImagePath '{}'", self.0.display());
            let _ = Command::new("powershell")
                .args(["-NoProfile", "-Command", &script])
                .status();
        }
    }
}

#[cfg(windows)]
#[test]
#[ignore = "probe"]
fn a_probe() {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::process::Command;
    use windows_sys::Win32::System::Ioctl::{DISK_PERFORMANCE, IOCTL_DISK_PERFORMANCE};
    use windows_sys::Win32::System::IO::DeviceIoControl;
    let shell = |script: &str| {
        let ran = Command::new("powershell").args(["-NoProfile", "-Command", script]).output().unwrap();
        println!("PROBE $ {script}\n{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    };
    let dir = crate::testing::TempDir::new("probe-dev-drive");
    let create = |letter: char, file: &std::path::Path| {
        create::handle([create::CLI_ARG.into(), letter.to_string().into(), MIN_SIZE_GB.to_string().into(), file.as_os_str().to_os_string()])
    };
    println!("PROBE create {:?}", create('V', &dir.0.join("DevDrive.vhdx")));
    std::fs::create_dir_all(r"V:\Traygent").unwrap();
    shell(r"icacls V:\; icacls V:\Traygent; icacls $env:USERPROFILE");

    // 1. Does the flush reach the disk?
    let device = std::fs::OpenOptions::new().access_mode(0).share_mode(7).open(r"\\.\V:").unwrap();
    let written = || -> i64 {
        let mut out: DISK_PERFORMANCE = unsafe { std::mem::zeroed() };
        let mut size = 0u32;
        let ok = unsafe { DeviceIoControl(device.as_raw_handle(), IOCTL_DISK_PERFORMANCE, std::ptr::null(), 0, (&raw mut out).cast(), std::mem::size_of::<DISK_PERFORMANCE>() as u32, &mut size, std::ptr::null_mut()) };
        assert!(ok != 0, "{}", std::io::Error::last_os_error());
        out.BytesWritten
    };
    for (round, mode) in ["none", "data", "full", "none", "data", "full"].into_iter().enumerate() {
        let (mut hits, mut bytes) = (0, 0);
        for n in 0..60u8 {
            let path = format!(r"V:\Traygent\{round}-{n}.js");
            std::fs::write(&path, vec![n; 3000 + 40_000 * (n as usize % 2)]).unwrap();
            let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
            let before = written();
            match mode { "data" => relocate::copy::write_out(&file).unwrap(), "full" => file.sync_all().unwrap(), _ => {} }
            let now = written() - before;
            bytes += now;
            hits += i32::from(now >= if n % 2 == 0 { 3000 } else { 43_000 });
        }
        println!("PROBE {mode}: {hits} of 60 files on the disk at once, {bytes} bytes (content {})", 30 * 3000 + 30 * 43_000);
    }

    // 2. What keeps a folder from being renamed?
    for base in [dir.0.join("open"), std::path::PathBuf::from(r"V:\open")] {
        for (name, share) in [("read", 1), ("read-write", 3), ("all", 7)] {
            let (a, b) = (base.join(name), base.join(format!("{name}-moved")));
            std::fs::create_dir_all(a.join("sub")).unwrap();
            std::fs::write(a.join("sub/f.txt"), "x").unwrap();
            let held = std::fs::OpenOptions::new().read(true).write(true).share_mode(share).open(a.join("sub/f.txt")).unwrap();
            println!("PROBE file open, share {share}: {:?}", std::fs::rename(&a, &b));
            drop(held);
            let a = if b.exists() { b } else { a };
            let c = base.join(format!("{name}-again"));
            const BACKUP: u32 = 0x0200_0000;
            let held = std::fs::OpenOptions::new().read(true).share_mode(share).custom_flags(BACKUP).open(a.join("sub")).unwrap();
            println!("PROBE subfolder open, share {share}: {:?}", std::fs::rename(&a, &c));
            drop(held);
            let a = if c.exists() { c } else { a };
            let d = base.join(format!("{name}-third"));
            let held = std::fs::OpenOptions::new().read(true).share_mode(share).custom_flags(BACKUP).open(&a).unwrap();
            println!("PROBE folder itself open, share {share}: {:?}", std::fs::rename(&a, &d));
            drop(held);
        }
        let (a, b) = (base.join("cwd"), base.join("cwd-moved"));
        std::fs::create_dir_all(a.join("sub")).unwrap();
        let mut child = Command::new("ping").args(["-n", "30", "127.0.0.1"]).current_dir(a.join("sub")).stdout(std::process::Stdio::null()).spawn().unwrap();
        println!("PROBE process in subfolder: {:?}", std::fs::rename(&a, &b));
        child.kill().unwrap(); child.wait().unwrap();
        let script = "const fs=require('fs');fs.openSync('log.txt','a');console.log('up');setTimeout(()=>{},30000)";
        let (a, b) = (base.join("node"), base.join("node-moved"));
        std::fs::create_dir_all(&a).unwrap();
        let mut child = Command::new("node").args(["-e", &script.replace("log.txt", &a.join("log.txt").display().to_string().replace('\\', "/"))]).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut line = [0u8; 2];
        std::io::Read::read_exact(child.stdout.as_mut().unwrap(), &mut line).unwrap();
        println!("PROBE node has a log open: {:?}", std::fs::rename(&a, &b));
        child.kill().unwrap(); child.wait().unwrap();
    }

    // 3. The disk below fills up.
    let host = dir.0.join("host.vhdx");
    let script = dir.0.join("host.txt");
    std::fs::write(&script, format!("create vdisk file=\"{0}\" maximum=2600 type=expandable\r\nselect vdisk file=\"{0}\"\r\nattach vdisk\r\ncreate partition primary\r\nformat fs=ntfs quick\r\nassign letter=H\r\n", host.display())).unwrap();
    shell(&format!("diskpart /s '{}'", script.display()));
    println!("PROBE create on H {:?}", create('W', std::path::Path::new(r"H:\DevDrive.vhdx")));
    shell("Get-Volume H,W | Format-Table DriveLetter,FileSystem,Size,SizeRemaining");
    let from = dir.0.join("big");
    std::fs::create_dir_all(&from).unwrap();
    for n in 0..1500 { std::fs::write(from.join(format!("{n}.bin")), vec![n as u8 | 1; 2 << 20]).unwrap(); }
    let cancel = std::sync::atomic::AtomicBool::new(false);
    for (mode, nonce) in [("data", "aaaaaa"), ("none", "bbbbbb")] {
        if mode == "none" { std::env::set_var("NO_FLUSH", "1"); }
        let started = std::time::Instant::now();
        let job = relocate::Move { from: &from, to: std::path::Path::new(r"W:\big"), nonce, free: u64::MAX, cancel: &cancel, progress: &|_| {} };
        let moved = relocate::run(&job);
        println!("PROBE host full, {mode}: {:?} after {:?}", moved.as_ref().map(|m| m.files), started.elapsed());
        println!("PROBE old folder there: {} with {} files", from.exists(), std::fs::read_dir(&from).map_or(0, |all| all.count()));
        if let Ok(moved) = moved {
            drop(moved);
            std::thread::sleep(std::time::Duration::from_secs(5));
            let bad = (0..1500).filter(|n| std::fs::read(format!(r"W:\big\{n}.bin")).map_or(true, |c| c.len() != 2 << 20)).count();
            println!("PROBE unreadable files at the new place: {bad}");
        }
        shell("Get-Volume H,W | Format-Table DriveLetter,FileSystem,Size,SizeRemaining");
    }
    std::env::remove_var("NO_FLUSH");
    shell(r"Get-WinEvent -FilterHashtable @{LogName='System';Id=50,140,153,157,27} -MaxEvents 6 -ErrorAction SilentlyContinue | Format-List Id,ProviderName,Message; Dismount-DiskImage -ImagePath H:\DevDrive.vhdx | Out-Null");
    shell(&format!("Dismount-DiskImage -ImagePath '{}' | Out-Null; Dismount-DiskImage -ImagePath '{}' | Out-Null", host.display(), dir.0.join("DevDrive.vhdx").display()));
}
