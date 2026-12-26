use super::*;

/// The paths of these tests as this system writes them.
fn path(text: &str) -> PathBuf {
    match cfg!(windows) {
        true => format!("C:{}", text.replace('/', "\\")).into(),
        false => text.into(),
    }
}

fn moved(at: &str, target: PathBuf) -> PathBuf {
    let link = Link {
        target,
        kind: Kind::Symbolic { folder: true },
    };
    link.moved(Path::new(at), &[path("/old/shop")], &path("/new/shop"))
        .target
}

#[test]
fn a_link_into_the_project_follows_and_one_out_of_it_keeps_its_target() {
    assert_eq!(moved("a", path("/old/shop/src")), path("/new/shop/src"));
    assert_eq!(moved("a", path("/old/shop")), path("/new/shop"));
    assert_eq!(moved("a", path("/old/shop-two")), path("/old/shop-two"));
    // Relative: both ends move, or the target stays where it is.
    assert_eq!(moved("a/b", "../src".into()), PathBuf::from("../src"));
    assert_eq!(moved("a/b", "../../env".into()), path("/old/env"));
    // Out and in again, by a name the project may lose.
    assert_eq!(moved("a", "../shop/src".into()), path("/new/shop/src"));
    assert_eq!(moved("a", "../../../env".into()), path("/env"));
}

#[test]
fn only_the_prefix_of_a_drive_letter_is_left_out() {
    assert_eq!(plain(Path::new(r"\\?\C:\a")), PathBuf::from(r"C:\a"));
    for other in [r"\\?\Volume{1}\", r"\\?\UNC\server\share", r"C:\a"] {
        assert_eq!(plain(Path::new(other)), PathBuf::from(other));
    }
}

#[cfg(windows)]
#[test]
fn links_with_a_long_target_are_read_and_written_as_they_are() {
    let dir = crate::testing::TempDir::new("links-long");
    let deep = dir.0.join(["deep-folder-name"; 20].join("\\"));
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("a.txt"), "a").unwrap();
    let link = Link {
        target: deep.clone(),
        kind: Kind::Junction,
    };
    let place = dir.0.join("junction");
    link.create(&place).unwrap();
    assert_eq!(read(&place).unwrap(), link);
    assert!(place.join("a.txt").exists());
    std::fs::remove_dir(&place).unwrap();
    // A symbolic link takes a right that a normal user has in developer mode only.
    const NOT_HELD: i32 = 1314;
    let link = Link {
        kind: Kind::Symbolic { folder: true },
        ..link
    };
    match link.create(&place) {
        Err(error) if error.raw_os_error() == Some(NOT_HELD) => return,
        created => created.unwrap(),
    }
    assert_eq!(read(&place).unwrap(), link);
    assert!(place.join("a.txt").exists());
    std::fs::remove_dir(&place).unwrap();
}

/// Such a link of a container on a Windows drive: Windows reads and writes it, follows it not.
#[cfg(windows)]
#[test]
fn a_link_of_linux_is_read_and_written_as_it_is() {
    let dir = crate::testing::TempDir::new("links-linux");
    let link = Link {
        target: "../ts/bin/tsc-ü".into(),
        kind: Kind::Linux,
    };
    let place = dir.0.join("tsc");
    link.create(&place).unwrap();
    assert!(std::fs::symlink_metadata(&place).unwrap().is_symlink());
    assert_eq!(read(&place).unwrap(), link);
    let origins = [dir.0.clone()];
    assert_eq!(link.clone().moved(Path::new("tsc"), &origins, &dir.0), link);
}
