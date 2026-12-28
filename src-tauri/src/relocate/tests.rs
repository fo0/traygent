use super::drive::Drive;
use super::*;
use crate::testing::TempDir;
use std::sync::Mutex;

const FREE: u64 = 1 << 40;

struct Setup {
    dir: TempDir,
    cancel: AtomicBool,
}

impl Setup {
    /// `old/shop` with a file, an empty folder and a read-only file in a subfolder.
    fn new(name: &str) -> Self {
        let dir = TempDir::new(name);
        let shop = dir.0.join("old/shop");
        fs::create_dir_all(shop.join("src/deep")).unwrap();
        fs::create_dir_all(shop.join("empty")).unwrap();
        fs::write(shop.join("readme.md"), "hello").unwrap();
        fs::write(shop.join("src/deep/a.rs"), "fn a() {}").unwrap();
        let sealed = shop.join("src/sealed");
        fs::write(&sealed, "sealed").unwrap();
        let mut rights = fs::metadata(&sealed).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&sealed, rights).unwrap();
        fs::create_dir_all(dir.0.join("new")).unwrap();
        Self {
            dir,
            cancel: AtomicBool::new(false),
        }
    }

    fn from(&self) -> PathBuf {
        self.dir.0.join("old/shop")
    }

    fn to(&self) -> PathBuf {
        self.dir.0.join("new/shop")
    }

    fn run(&self, free: u64, progress: &(dyn Fn(Progress) + Sync)) -> Result<Moved, String> {
        let job = Move {
            from: &self.from(),
            nonce: "abc123",
            kept: &|| None,
            cancel: &self.cancel,
            progress,
        };
        run(&job, &Drive::new(&self.to(), free, "abc123"))
    }

    /// The names next to the project's old and new place: nothing temporary may stay.
    fn names(&self) -> (Vec<String>, Vec<String>) {
        let names = |folder: &str| {
            let mut names: Vec<String> = fs::read_dir(self.dir.0.join(folder))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        (names("old"), names("new"))
    }

    fn untouched(&self) {
        assert_eq!(self.names(), (vec!["shop".to_string()], vec![]));
        assert_eq!(
            fs::read_to_string(self.from().join("readme.md")).unwrap(),
            "hello"
        );
    }
}

#[test]
fn a_project_moves_with_everything_in_it() {
    let setup = Setup::new("move");
    let written = fs::metadata(setup.from().join("readme.md"))
        .unwrap()
        .modified()
        .unwrap();
    let seen = Mutex::new(Vec::new());
    let moved = setup
        .run(FREE, &|progress| seen.lock().unwrap().push(progress.phase))
        .unwrap();
    assert_eq!((moved.files, moved.bytes), (6, 5 + 9 + 6));
    // The old folder still exists aside until it is cleaned up.
    let aside = ["shop.traygent-move-abc123".to_string()];
    assert_eq!(setup.names(), (aside.to_vec(), vec!["shop".into()]));
    moved.clean_up().unwrap();
    assert_eq!(setup.names(), (vec![], vec!["shop".into()]));
    let to = setup.to();
    assert_eq!(
        fs::read_to_string(to.join("src/deep/a.rs")).unwrap(),
        "fn a() {}"
    );
    assert!(to.join("empty").is_dir());
    let sealed = fs::metadata(to.join("src/sealed")).unwrap();
    assert!(sealed.permissions().readonly());
    let copied = fs::metadata(to.join("readme.md")).unwrap();
    assert_eq!(copied.modified().unwrap(), written);
    let seen = seen.into_inner().unwrap();
    assert_eq!(seen.first(), Some(&Phase::Reading));
    assert_eq!(seen.last(), Some(&Phase::Finishing));
}

#[test]
fn an_existing_folder_at_the_new_place_is_never_touched() {
    let setup = Setup::new("move-exists");
    fs::create_dir(setup.to()).unwrap();
    assert_eq!(setup.run(FREE, &|_| {}).unwrap_err(), EXISTS.get());
    fs::remove_dir(setup.to()).unwrap();
    setup.untouched();
}

#[test]
fn a_project_too_large_stays_where_it_is() {
    let setup = Setup::new("move-full");
    let error = setup.run(100 << 20, &|_| {}).unwrap_err();
    assert_eq!(
        error,
        "Das Projekt braucht 0,3 GB, am neuen Ort sind 0,1 GB frei. Es wurde nichts verschoben."
    );
    setup.untouched();
}

#[test]
fn a_cancelled_move_leaves_the_project_and_no_copy() {
    // While it reads, while it copies, and as late as while it compares.
    for phase in [Phase::Reading, Phase::Copying, Phase::Finishing] {
        let setup = Setup::new("move-cancel");
        let begun = AtomicBool::new(false);
        let error = setup.run(FREE, &|progress| {
            if progress.phase == phase {
                begun.store(setup.names().1.len() == 1, Ordering::Relaxed);
                setup.cancel.store(true, Ordering::Relaxed);
            }
        });
        assert!(cancelled(&error.unwrap_err()), "{phase:?}");
        // A copy had begun, and is gone.
        assert_eq!(begun.into_inner(), phase != Phase::Reading, "{phase:?}");
        setup.untouched();
    }
}

#[test]
fn a_place_taken_at_the_last_moment_undoes_the_move() {
    let setup = Setup::new("move-taken");
    let to = setup.to();
    let error = setup.run(FREE, &|progress| {
        if progress.phase == Phase::Finishing {
            fs::write(&to, "somebody else's").unwrap();
        }
    });
    assert_eq!(error.unwrap_err(), EXISTS.get());
    assert_eq!(fs::read_to_string(&to).unwrap(), "somebody else's");
    fs::remove_file(&to).unwrap();
    setup.untouched();
}

#[test]
fn a_folder_a_container_uses_stays_even_when_that_begins_late() {
    let setup = Setup::new("move-kept");
    let (from, to) = (setup.from(), setup.to());
    for asked in [0, 1] {
        let times = std::sync::atomic::AtomicUsize::new(0);
        let kept = || {
            let now = times.fetch_add(1, Ordering::Relaxed);
            (now == asked).then(|| "a container".to_string())
        };
        let job = Move {
            from: &from,
            nonce: "abc123",
            kept: &kept,
            cancel: &setup.cancel,
            progress: &|_| {},
        };
        let error = run(&job, &Drive::new(&to, FREE, "abc123")).unwrap_err();
        assert_eq!(error, "a container");
        setup.untouched();
    }
}

#[test]
fn only_a_held_folder_is_called_in_use() {
    let denied = io::Error::from(io::ErrorKind::PermissionDenied);
    assert_eq!(in_use(denied), IN_USE);
    let other = io::Error::from(io::ErrorKind::ReadOnlyFilesystem);
    assert_eq!(in_use(other), NOT_RENAMED);
}

#[test]
fn waiting_for_a_held_folder_ends_with_a_cancel() {
    let (stop, tries) = (AtomicBool::new(false), std::cell::Cell::new(0));
    let held = || -> io::Result<()> {
        tries.set(tries.get() + 1);
        stop.store(tries.get() == 3, Ordering::Relaxed);
        Err(io::ErrorKind::PermissionDenied.into())
    };
    assert!(patiently(Duration::from_secs(60), &stop, held).is_err());
    assert_eq!(tries.get(), 3);
    // Anything else is no reason to wait.
    let gone = || -> io::Result<()> { Err(io::ErrorKind::NotFound.into()) };
    let started = Instant::now();
    assert!(patiently(Duration::from_secs(60), &AtomicBool::new(false), gone).is_err());
    assert!(started.elapsed() < Duration::from_secs(5));
}

/// Real Git, in the layouts whose worktrees are not below a `.git` folder of the project.
#[test]
fn worktrees_work_after_the_move_in_every_layout() {
    let git = |place: &Path, args: &[&str]| {
        let ran = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "protocol.file.allow=always", "-C"])
            .arg(place)
            .args(args)
            .output()
            .unwrap();
        assert!(ran.status.success(), "{args:?} {ran:?}");
    };
    let commit = ["commit", "-q", "--allow-empty", "-m", "a"];

    // A folder with a repository and its worktree side by side.
    let setup = Setup::new("move-side-by-side");
    let from = setup.from();
    git(&from, &["init", "-q", "api"]);
    git(&from.join("api"), &commit);
    git(&from.join("api"), &["worktree", "add", "-q", "../feature"]);
    // A bare repository, named by a relative `.git` file, with a worktree beside it.
    git(&from, &["clone", "-q", "--bare", "api", "bare/.bare"]);
    fs::write(from.join("bare/.git"), "gitdir: ./.bare\n").unwrap();
    git(
        &from.join("bare"),
        &["worktree", "add", "-q", "--detach", "one"],
    );
    // One whose relative way back leaves the project and names it to come back.
    let entry = from.join("api/.git/worktrees/feature/gitdir");
    fs::write(&entry, "../../../../../shop/feature/.git\n").unwrap();
    git(&from.join("feature"), &["status"]);
    // A worktree outside with relative paths both ways, as Git 2.48 can write them.
    let outside = setup.dir.0.join("old/outside");
    let place = outside.to_str().unwrap();
    git(
        &from.join("api"),
        &["worktree", "add", "-q", "--detach", place],
    );
    let entry = from.join("api/.git/worktrees/outside/gitdir");
    fs::write(&entry, "../../../../../outside/.git\n").unwrap();
    let back = "gitdir: ../shop/api/.git/worktrees/outside\n";
    fs::write(outside.join(".git"), back).unwrap();
    git(&outside, &["status"]);

    setup.run(FREE, &|_| {}).unwrap().clean_up().unwrap();
    let to = setup.to();
    for tree in ["api", "feature", "bare/one"] {
        git(&to.join(tree), &["status"]);
    }
    git(&outside, &["status"]);
    let named = fs::read_to_string(to.join("bare/.git")).unwrap();
    assert_eq!(named, "gitdir: ./.bare\n");
    // Git would drop a worktree whose way back is wrong.
    git(&to.join("api"), &["worktree", "prune"]);
    git(&to.join("feature"), &["status"]);
    git(&outside, &["status"]);
}

#[test]
fn a_name_windows_would_cut_short_is_known() {
    let cut = |name: &str| loses_its_end(OsStr::new(name));
    assert!(cut("shop.") && cut("shop ") && cut(".. ."));
    assert!(!cut(".git") && !cut("a.b") && !cut(" shop"));
}

/// `shop.` opens `shop`, so the copy would hold that twice and lose the other.
#[cfg(windows)]
#[test]
fn a_file_windows_cannot_name_keeps_the_project_where_it_is() {
    let dir = TempDir::new("relocate-dot");
    let folder = dir.0.join("shop");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("notes"), "one").unwrap();
    let odd = fs::canonicalize(&folder).unwrap().join("notes.");
    fs::write(&odd, "two").unwrap();
    let error = read(&folder, &AtomicBool::new(false)).unwrap_err();
    assert!(
        error.contains("notes.“ konnte nicht kopiert werden"),
        "{error}"
    );
    // Nor could the clean-up of the test.
    fs::remove_file(&odd).unwrap();
}

#[test]
fn a_submodule_does_not_leave_its_repository() {
    let setup = Setup::new("move-submodule");
    let git = setup.dir.0.join("old/.git/modules/shop");
    fs::create_dir_all(&git).unwrap();
    let link = setup.from().join(".git");
    fs::write(&link, "gitdir: ../.git/modules/shop\n").unwrap();
    assert_eq!(setup.run(FREE, &|_| {}).unwrap_err(), SUBMODULE.get());
    // One of the project's own is no reason.
    fs::remove_file(&link).unwrap();
    let inner = setup.from().join("vendor/lib");
    fs::create_dir_all(&inner).unwrap();
    fs::write(inner.join(".git"), "gitdir: ../../.git/modules/lib\n").unwrap();
    // Nor is one in a worktree that lies in the project too.
    let entry = setup.from().join(".git/worktrees/one");
    let lib = entry.join("modules/modules/lib");
    fs::create_dir_all(&lib).unwrap();
    fs::write(lib.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let place = |tree: &Path| format!("{}\n", tree.join(".git").display());
    // One in a worktree outside is.
    fs::write(entry.join("gitdir"), place(&setup.dir.0.join("old/one"))).unwrap();
    assert_eq!(setup.run(FREE, &|_| {}).unwrap_err(), SUBMODULE.get());
    fs::write(entry.join("gitdir"), place(&setup.from().join("one"))).unwrap();
    setup.run(FREE, &|_| {}).unwrap().clean_up().unwrap();
}

#[test]
fn a_change_during_the_copy_undoes_the_move() {
    let setup = Setup::new("move-changed");
    let from = setup.from();
    let error = setup.run(FREE, &|progress| {
        if progress.phase == Phase::Finishing {
            fs::write(from.join("late.txt"), "late").unwrap();
        }
    });
    assert_eq!(error.unwrap_err(), CHANGED.get());
    setup.untouched();
    assert!(from.join("late.txt").exists());
}

#[test]
fn a_file_overwritten_during_the_copy_undoes_the_move() {
    let setup = Setup::new("move-overwritten");
    let from = setup.from();
    let error = setup.run(FREE, &|progress| {
        if progress.phase == Phase::Finishing {
            fs::write(from.join("src/deep/a.rs"), "fn b() {}").unwrap();
        }
    });
    assert_eq!(error.unwrap_err(), CHANGED.get());
    setup.untouched();
}

#[cfg(unix)]
#[test]
fn a_socket_is_left_behind() {
    let setup = Setup::new("move-socket");
    let place = setup.from().join("daemon.sock");
    let _socket = std::os::unix::net::UnixListener::bind(&place).unwrap();
    let moved = setup.run(FREE, &|_| {}).unwrap();
    assert_eq!(moved.files, 6);
    moved.clean_up().unwrap();
    assert!(!exists(&setup.to().join("daemon.sock")));
}

#[cfg(unix)]
#[test]
fn links_into_the_project_follow_it_and_others_stay() {
    use std::os::unix::fs::symlink;
    let setup = Setup::new("move-links");
    let from = setup.from();
    symlink(from.join("src/deep"), from.join("inside")).unwrap();
    symlink("src/deep", from.join("relative")).unwrap();
    symlink("../../shared.env", from.join("src/shared.env")).unwrap();
    symlink(setup.dir.0.join("elsewhere"), from.join("outside")).unwrap();
    symlink(setup.dir.0.join("old/shop-two"), from.join("neighbour")).unwrap();
    setup.run(FREE, &|_| {}).unwrap().clean_up().unwrap();
    let to = setup.to();
    let target = |name: &str| fs::read_link(to.join(name)).unwrap();
    assert_eq!(target("inside"), to.join("src/deep"));
    assert_eq!(target("relative"), PathBuf::from("src/deep"));
    assert_eq!(target("src/shared.env"), setup.dir.0.join("old/shared.env"));
    assert_eq!(target("outside"), setup.dir.0.join("elsewhere"));
    assert_eq!(target("neighbour"), setup.dir.0.join("old/shop-two"));
}

#[test]
fn both_sides_of_a_worktree_name_the_new_place() {
    let setup = Setup::new("move-worktree");
    let (from, to) = (setup.from(), setup.to());
    let slashes = |path: &Path| path.to_str().unwrap().replace('\\', "/");
    // One worktree inside the project, one outside, one with Git's relative paths.
    let entry = |name: &str| from.join(".git/worktrees").join(name);
    let outside = setup.dir.0.join("new/outside");
    let inside = from.join(".claude/worktrees/in");
    for (name, tree) in [("in", &inside), ("out", &outside)] {
        fs::create_dir_all(entry(name)).unwrap();
        fs::create_dir_all(tree).unwrap();
        let file = tree.join(".git");
        fs::write(entry(name).join("gitdir"), slashes(&file) + "\n").unwrap();
        fs::write(&file, format!("gitdir: {}\n", slashes(&entry(name)))).unwrap();
    }
    fs::create_dir_all(entry("rel")).unwrap();
    fs::write(entry("rel").join("gitdir"), "../../../rel/.git\n").unwrap();
    setup.run(FREE, &|_| {}).unwrap().clean_up().unwrap();
    let read = |path: PathBuf| fs::read_to_string(path).unwrap();
    let entry = |name: &str| to.join(".git/worktrees").join(name);
    let inside = to.join(".claude/worktrees/in/.git");
    assert_eq!(read(entry("in").join("gitdir")), slashes(&inside) + "\n");
    assert_eq!(read(inside), format!("gitdir: {}\n", slashes(&entry("in"))));
    let tree = outside.join(".git");
    assert_eq!(read(entry("out").join("gitdir")), slashes(&tree) + "\n");
    assert_eq!(read(tree), format!("gitdir: {}\n", slashes(&entry("out"))));
    assert_eq!(read(entry("rel").join("gitdir")), "../../../rel/.git\n");
}

#[test]
fn a_moved_worktree_is_named_by_its_repository_again() {
    let setup = Setup::new("move-is-worktree");
    let (from, to) = (setup.from(), setup.to());
    let entry = setup.dir.0.join("main/.git/worktrees/shop");
    fs::create_dir_all(&entry).unwrap();
    fs::write(from.join(".git"), format!("gitdir: {}\n", entry.display())).unwrap();
    let link = from.join(".git");
    fs::write(entry.join("gitdir"), format!("{}\n", link.display())).unwrap();
    setup.run(FREE, &|_| {}).unwrap().clean_up().unwrap();
    let named = fs::read_to_string(entry.join("gitdir")).unwrap();
    let wanted = to.join(".git").to_str().unwrap().replace('\\', "/");
    assert_eq!(named, format!("{wanted}\n"));
}

/// Looking at a server signs the user in to it. On Linux `//tmp/…` is the folder itself, so
/// a look would show here.
#[test]
fn a_repository_on_a_server_is_not_looked_at() {
    let setup = Setup::new("move-server");
    let entry = setup.dir.0.join("main/.git/worktrees/shop");
    fs::create_dir_all(&entry).unwrap();
    let old = format!("{}\n", setup.from().join(".git").display());
    fs::write(entry.join("gitdir"), &old).unwrap();
    let link = format!("gitdir: /{}\n", entry.display());
    fs::write(setup.from().join(".git"), &link).unwrap();
    setup.run(FREE, &|_| {}).unwrap().clean_up().unwrap();
    assert_eq!(fs::read_to_string(entry.join("gitdir")).unwrap(), old);
    assert_eq!(fs::read_to_string(setup.to().join(".git")).unwrap(), link);
}
