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
