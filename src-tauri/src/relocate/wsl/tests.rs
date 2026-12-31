use super::*;
use crate::relocate::{self, cancelled, Phase, Progress};
use crate::testing::TempDir;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

const FREE: u64 = 1 << 40;
/// Where the project goes, as Windows names it.
const HOST: &str = r"\\wsl.localhost\Ubuntu";

struct Setup {
    dir: TempDir,
    cancel: AtomicBool,
    /// What the last place said of its copy.
    left: AtomicBool,
}

impl Setup {
    /// `old/shop` with a file, a script, an empty folder and a read-only file.
    fn new(name: &str) -> Self {
        let dir = TempDir::new(name);
        let shop = dir.0.join("old/my shop");
        fs::create_dir_all(shop.join("src/deep")).unwrap();
        fs::create_dir_all(shop.join("empty")).unwrap();
        fs::write(shop.join("readme.md"), "hello\r\n").unwrap();
        fs::write(shop.join("src/run"), "#!/bin/sh\n").unwrap();
        let sealed = shop.join("src/deep/sealed");
        fs::write(&sealed, "sealed").unwrap();
        fs::set_permissions(&sealed, fs::Permissions::from_mode(0o444)).unwrap();
        fs::create_dir_all(dir.0.join("new")).unwrap();
        Self {
            dir,
            cancel: AtomicBool::new(false),
            left: AtomicBool::new(false),
        }
    }

    fn from(&self) -> PathBuf {
        self.dir.0.join("old/my shop")
    }

    fn to(&self) -> PathBuf {
        self.dir.0.join("new/of 'max'/my shop")
    }

    fn run(
        &self,
        free: u64,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<relocate::Moved, String> {
        self.run_in(Shell::here(), Box::new(move || free), progress)
    }

    fn run_in(
        &self,
        shell: Shell,
        free: Box<dyn Fn() -> u64 + Sync>,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<relocate::Moved, String> {
        let from = self.from();
        let there = format!("{HOST}{}", self.to().to_str().unwrap().replace('/', "\\"));
        let between = [from.to_str().unwrap(), &there];
        let place = Wsl::with("Ubuntu", shell, between, free, "abc123").unwrap();
        let job = Move {
            from: &from,
            nonce: "abc123",
            kept: &|| None,
            cancel: &self.cancel,
            progress,
        };
        let moved = relocate::run(&job, &place);
        self.left.store(place.left(), Ordering::Relaxed);
        moved
    }

    /// Nothing temporary stays next to the project's old and new place.
    fn untouched(&self) {
        let old: Vec<_> = fs::read_dir(self.dir.0.join("old")).unwrap().collect();
        assert_eq!(old.len(), 1);
        assert!(self.from().join("readme.md").exists());
        if let Ok(new) = fs::read_dir(self.to().parent().unwrap()) {
            assert_eq!(new.count(), 0);
        }
        assert!(!self.left.load(Ordering::Relaxed));
    }
}

#[test]
fn a_project_arrives_as_linux_would_have_it() {
    let setup = Setup::new("wsl-move");
    let from = setup.from();
    let large: Vec<u8> = (0..3 * SMALL as u32 / 4)
        .flat_map(u32::to_le_bytes)
        .collect();
    fs::write(from.join("large.bin"), &large).unwrap();
    fs::write(from.join("program"), b"\x7fELF...").unwrap();
    let deep = ["deep-folder-name"; 20].join("/");
    fs::create_dir_all(from.join(&deep)).unwrap();
    fs::write(from.join(&deep).join("ü\u{f03a}"), "deep").unwrap();
    symlink(from.join("src/deep"), from.join("src/inside")).unwrap();
    symlink("deep/sealed", from.join("src/relative")).unwrap();
    symlink("/usr/bin/env", from.join("outside")).unwrap();
    let written = fs::metadata(from.join("readme.md")).unwrap().modified();
    let seen = Mutex::new(Vec::new());
    let moved = setup
        .run(FREE, &|progress| seen.lock().unwrap().push(progress))
        .unwrap();
    let bytes = moved.bytes;
    moved.clean_up().unwrap();
    assert!(!from.exists());
    let to = setup.to();
    assert_eq!(fs::read(to.join("large.bin")).unwrap(), large);
    assert_eq!(fs::read(to.join("readme.md")).unwrap(), b"hello\r\n");
    assert_eq!(fs::read(to.join(&deep).join("ü:")).unwrap(), b"deep");
    assert!(to.join("empty").is_dir());
    let mode = |name: &str| fs::metadata(to.join(name)).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode("src/run"), mode("program")), (0o755, 0o755));
    assert_eq!((mode("readme.md"), mode("src/deep/sealed")), (0o644, 0o444));
    let copied = fs::metadata(to.join("readme.md")).unwrap().modified();
    assert_eq!(seconds(copied.unwrap()), seconds(written.unwrap()));
    let link = |name: &str| fs::read_link(to.join(name)).unwrap();
    assert_eq!(link("src/inside"), PathBuf::from("deep"));
    assert_eq!(link("src/relative"), PathBuf::from("deep/sealed"));
    assert_eq!(link("outside"), PathBuf::from("/usr/bin/env"));
    // The large file alone shows more than one step.
    let seen = seen.into_inner().unwrap();
    assert_eq!(seen.first().unwrap().phase, Phase::Reading);
    let last = seen.last().unwrap();
    assert_eq!((last.phase, last.copied), (Phase::Finishing, bytes));
    let most = seen.iter().map(|progress| progress.copied).max();
    assert_eq!(most, Some(bytes));
}

#[test]
fn a_cancelled_move_leaves_the_project_and_no_copy() {
    for phase in [Phase::Reading, Phase::Copying, Phase::Finishing] {
        let setup = Setup::new("wsl-cancel");
        fs::write(setup.from().join("large.bin"), vec![1; 5 * SMALL as usize]).unwrap();
        let error = setup.run(FREE, &|progress| {
            if progress.phase == phase {
                setup.cancel.store(true, Ordering::Relaxed);
            }
        });
        assert!(cancelled(&error.unwrap_err()), "{phase:?}");
        setup.untouched();
    }
}

#[test]
fn a_place_that_is_taken_or_too_small_is_refused() {
    let setup = Setup::new("wsl-taken");
    let error = setup.run(100 << 20, &|_| {}).unwrap_err();
    assert_eq!(
        error,
        "Das Projekt braucht 0,3 GB, am neuen Ort sind 0,1 GB frei. Es wurde nichts verschoben."
    );
    setup.untouched();
    // At the last moment, by a link that leads nowhere.
    let to = setup.to();
    let error = setup.run(FREE, &|progress| {
        if progress.phase == Phase::Finishing {
            symlink("/nowhere", &to).unwrap();
        }
    });
    assert_eq!(error.unwrap_err(), EXISTS.get());
    assert_eq!(setup.run(FREE, &|_| {}).unwrap_err(), EXISTS.get());
    fs::remove_file(&to).unwrap();
    setup.untouched();
}

impl Setup {
    /// This system with a program of its own: an `sh` script.
    fn with_program(&self, name: &str, script: &str) -> Shell {
        let folder = self.dir.0.join("bin");
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join(name);
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Shell::with_programs(&folder)
    }
}

/// The disk file of a distribution cannot grow on a full drive: Linux keeps what it could not
/// write in its memory, and all looks well until it is asked to write everything out.
#[test]
fn a_copy_that_did_not_reach_the_disk_undoes_the_move() {
    let error = "sync: error syncing 'x': Input/output error";
    let failing =
        |when: &str| format!("case \"$*\" in {when}) echo \"{error}\" >&2; exit 1;; esac");
    let help = "[ \"$1\" = --help ] && exec /bin/sync --help";
    let free = || Box::new(|| FREE);
    // The copy, then the project under its new name.
    for when in ["*traygent-move*", "*shop"] {
        let setup = Setup::new("wsl-sync");
        let shell = setup.with_program("sync", &format!("{help}\n{}", failing(when)));
        let said = setup.run_in(shell, free(), &|_| {}).unwrap_err();
        let wanted = format!("„Ubuntu“ meldet: {error}. Es wurde nichts verschoben.");
        assert_eq!(said, wanted, "{when}");
        setup.untouched();
    }
    // Linux noticed nothing, but the drive of Windows is full by now.
    let setup = Setup::new("wsl-host-full");
    let asked = std::sync::atomic::AtomicU64::new(0);
    let shrinking = Box::new(move || match asked.fetch_add(1, Ordering::Relaxed) {
        0 => FREE,
        _ => HOST_SPARE - 1,
    });
    let said = setup.run_in(Shell::here(), shrinking, &|_| {}).unwrap_err();
    assert_eq!(said, NO_ROOM.get());
    setup.untouched();
}

#[test]
fn a_switch_without_an_answer_is_taken_back() {
    // The project has its new name when the distribution is lost for a moment.
    let setup = Setup::new("wsl-lost");
    let once = setup.dir.0.join("once");
    let once = once.display();
    let lose = format!("[ -e {once} ] || {{ : >{once}; /bin/mv \"$@\"; exit 9; }}");
    let shell = setup.with_program("mv", &format!("{lose}\nexec /bin/mv \"$@\""));
    let said = setup.run_in(shell, Box::new(|| FREE), &|_| {});
    let lost = "„Ubuntu“ antwortet nicht. Es wurde nichts verschoben.";
    assert_eq!(said.unwrap_err(), lost);
    setup.untouched();
    // For good: the project is where it was, and the message says where a copy may be.
    let setup = Setup::new("wsl-lost-for-good");
    let shell = setup.with_program("mv", "/bin/mv \"$@\"; exit 9");
    let said = setup.run_in(shell, Box::new(|| FREE), &|_| {}).unwrap_err();
    let folder = setup.to();
    let folder = folder.parent().unwrap().display();
    let left = format!("In „Ubuntu“ liegt vielleicht noch eine Kopie unter „{folder}“.");
    assert_eq!(said, format!("{lost} {left}"));
    assert!(setup.left.load(Ordering::Relaxed));
    assert!(setup.from().join("readme.md").exists());
}

/// Only what this move put there is ever taken away again.
#[test]
fn a_folder_that_took_the_place_stays_although_the_copy_is_gone() {
    let setup = Setup::new("wsl-foreign");
    let (to, copy) = (setup.to(), setup.copy());
    // Between the comparison and the switch, which asks for the place with `[`.
    let steal = format!(
        "rm -rf '{0}'\nmkdir -p '{1}'\necho theirs >'{1}/file'",
        copy.display().to_string().replace('\'', "'\\''"),
        to.display().to_string().replace('\'', "'\\''"),
    );
    let shell = setup.with_program(
        "find",
        &format!("/usr/bin/find \"$@\"\n[ \"$1\" = / ] || {{\n{steal}\n}}"),
    );
    let said = setup.run_in(shell, Box::new(|| FREE), &|_| {}).unwrap_err();
    assert_eq!(said, EXISTS.get());
    assert_eq!(fs::read_to_string(to.join("file")).unwrap(), "theirs\n");
    assert!(setup.from().join("readme.md").exists());
}

#[test]
fn a_distribution_without_the_tools_is_refused_before_the_copy() {
    let setup = Setup::new("wsl-lacking");
    let shell = setup.with_program("tar", "echo 'tar (busybox) 1.37.0'");
    let copying = AtomicBool::new(false);
    let said = setup.run_in(shell, Box::new(|| FREE), &|progress| {
        copying.fetch_or(progress.phase == Phase::Copying, Ordering::Relaxed);
    });
    assert_eq!(said.unwrap_err(), LACKING.get());
    assert!(!copying.into_inner());
    setup.untouched();
}

#[test]
fn a_change_on_either_side_undoes_the_move() {
    let changes: [fn(&Setup); 5] = [
        |setup| fs::write(setup.from().join("late.txt"), "late").unwrap(),
        |setup| fs::write(setup.from().join("src/run"), "#!/bin/sx\n").unwrap(),
        |setup| fs::remove_dir(setup.from().join("empty")).unwrap(),
        |setup| fs::write(setup.copy().join("more.txt"), "more").unwrap(),
        |setup| fs::write(setup.copy().join("readme.md"), "cut").unwrap(),
    ];
    for (at, change) in changes.iter().enumerate() {
        let setup = Setup::new("wsl-changed");
        let error = setup.run(FREE, &|progress| {
            if progress.phase == Phase::Finishing {
                change(&setup);
            }
        });
        assert_eq!(error.unwrap_err(), CHANGED.get(), "{at}");
        setup.untouched();
    }
}

impl Setup {
    /// The unfinished copy.
    fn copy(&self) -> PathBuf {
        self.to().with_file_name("my shop.traygent-move-abc123")
    }
}

#[test]
fn a_file_that_cannot_be_read_is_named() {
    let setup = Setup::new("wsl-unread");
    let gone = setup.from().join("src/run");
    let error = setup.run(FREE, &|progress| {
        if progress.phase == Phase::Copying {
            let _ = fs::remove_file(&gone);
        }
    });
    let path = gone.display();
    assert_eq!(
        error.unwrap_err(),
        format!("„{path}“ konnte nicht kopiert werden. Es wurde nichts verschoben.")
    );
    setup.untouched();
}

#[test]
fn a_distribution_that_cannot_take_it_says_why() {
    let setup = Setup::new("wsl-refused");
    // Its parent folder is a file.
    fs::write(setup.to().parent().unwrap(), "").unwrap();
    let error = setup.run(FREE, &|_| {}).unwrap_err();
    assert!(error.starts_with("„Ubuntu“ meldet: "), "{error}");
    assert!(error.ends_with(". Es wurde nichts verschoben."), "{error}");
    fs::remove_file(setup.to().parent().unwrap()).unwrap();
    setup.untouched();
}

#[test]
fn worktrees_in_the_project_work_for_git_in_a_container() {
    let setup = Setup::new("wsl-worktree");
    let from = setup.from();
    let entry = |name: &str| from.join(".git/worktrees").join(name);
    let [was, will_be] = {
        let there = format!("{HOST}{}", setup.to().to_str().unwrap().replace('/', "\\"));
        [workspace(from.to_str().unwrap()), workspace(&there)]
    };
    // One made on Windows, one in a container, one with Git's relative paths.
    let windows = from.to_str().unwrap().to_string();
    for (name, root) in [("host", &windows), ("agent", &was)] {
        let tree = from.join("trees").join(name);
        fs::create_dir_all(entry(name)).unwrap();
        fs::create_dir_all(&tree).unwrap();
        let back = format!("{root}/trees/{name}/.git\n");
        fs::write(entry(name).join("gitdir"), back).unwrap();
        let link = format!("gitdir: {root}/.git/worktrees/{name}\n");
        fs::write(tree.join(".git"), link).unwrap();
    }
    fs::create_dir_all(entry("rel")).unwrap();
    fs::write(entry("rel").join("gitdir"), "../../../trees/rel/.git\n").unwrap();
    // One that is long gone, somewhere in an old container.
    fs::create_dir_all(entry("gone")).unwrap();
    fs::write(entry("gone").join("gitdir"), "/tmp/no-such-tree/.git\n").unwrap();
    setup.run(FREE, &|_| {}).unwrap().clean_up().unwrap();
    let read = |path: &str| fs::read_to_string(setup.to().join(path)).unwrap();
    for name in ["host", "agent"] {
        let link = format!("gitdir: ../../.git/worktrees/{name}\n");
        assert_eq!(read(&format!("trees/{name}/.git")), link);
        let back = format!("{will_be}/trees/{name}/.git\n");
        assert_eq!(read(&format!(".git/worktrees/{name}/gitdir")), back);
    }
    let kept = "../../../trees/rel/.git\n";
    assert_eq!(read(".git/worktrees/rel/gitdir"), kept);
    let kept = "/tmp/no-such-tree/.git\n";
    assert_eq!(read(".git/worktrees/gone/gitdir"), kept);
}

#[test]
fn a_worktree_outside_keeps_the_project_where_it_is() {
    let setup = Setup::new("wsl-tied");
    let entry = setup.from().join(".git/worktrees/one");
    fs::create_dir_all(&entry).unwrap();
    let tree = setup.dir.0.join("new/one");
    fs::create_dir_all(&tree).unwrap();
    fs::write(tree.join(".git"), "").unwrap();
    let back = format!("{}\n", tree.join(".git").display());
    fs::write(entry.join("gitdir"), back).unwrap();
    assert_eq!(setup.run(FREE, &|_| {}).unwrap_err(), TIED.get());
    assert!(setup.from().join("readme.md").exists());
    // And the other way round: the project is such a worktree.
    fs::remove_dir_all(setup.from().join(".git")).unwrap();
    let main = setup.dir.0.join("new/main/.git/worktrees/shop");
    fs::create_dir_all(&main).unwrap();
    let link = format!("gitdir: {}\n", main.display());
    fs::write(setup.from().join(".git"), link).unwrap();
    assert_eq!(setup.run(FREE, &|_| {}).unwrap_err(), TIED.get());
}
