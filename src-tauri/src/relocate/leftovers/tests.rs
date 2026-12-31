use super::super::{drive::Drive, run, Move, Moved, Phase, Place, Progress, Project};
use super::*;
use crate::testing::TempDir;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

const NONCE: &str = "abc123";
/// Tells the process that [`Setup::killed_at`] starts what to do.
const JOB: &str = "TRAYGENT_TEST_KILLED_MOVE";
const READY: &str = "ready to be killed";

struct Setup {
    dir: TempDir,
}

impl Setup {
    /// `old/shop` with two files, an empty folder `new` and the app data dir.
    fn new(name: &str) -> Self {
        let setup = Self {
            dir: TempDir::new(name),
        };
        fs::create_dir_all(setup.path("old/shop/src")).unwrap();
        fs::write(setup.path("old/shop/readme.md"), "hello").unwrap();
        fs::write(setup.path("old/shop/src/a.rs"), "fn a() {}").unwrap();
        fs::create_dir_all(setup.path("new")).unwrap();
        setup
    }

    fn path(&self, below: &str) -> PathBuf {
        below
            .split('/')
            .fold(self.dir.0.clone(), |at, name| at.join(name))
    }

    fn text(&self, below: &str) -> String {
        self.path(below).to_str().unwrap().into()
    }

    fn begin(&self) -> Record {
        let (from, to) = (self.text("old/shop"), self.text("new/shop"));
        Record::begin(&self.path("data"), NONCE, &from, &to).unwrap()
    }

    fn rename(&self, from: &str, to: &str) {
        fs::rename(self.path(from), self.path(to)).unwrap();
    }

    fn recorded(&self) -> bool {
        self.path("data/moves/abc123.json").exists()
    }

    fn search<T>(&self, task: impl FnOnce(&Search) -> T) -> T {
        self.search_near(&|_| true, task)
    }

    fn search_near<T>(&self, near: &dyn Fn(&Path) -> bool, task: impl FnOnce(&Search) -> T) -> T {
        task(&Search {
            data: &self.path("data"),
            places: &[self.path("old"), self.path("new")],
            near,
        })
    }

    /// Each leftover's state and folder.
    fn left(&self) -> Vec<(State, String)> {
        let found = self.search(|search| search.leftovers());
        found
            .into_iter()
            .map(|left| (left.state, left.folder))
            .collect()
    }

    fn restore(&self, folder: &str) -> Result<(), String> {
        self.search(|search| search.restore(&self.text(folder)))
    }

    fn is_whole(&self, folder: &str) -> bool {
        let is = |name: &str, content: &str| {
            fs::read_to_string(self.path(folder).join(name)).is_ok_and(|text| text == content)
        };
        is("readme.md", "hello") && is("src/a.rs", "fn a() {}")
    }

    /// A process of its own moves the project and is killed after `step`, as Task Manager
    /// does it: nothing of it runs on, no drop either.
    fn killed_at(&self, step: &str) {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "--nocapture", "--test-threads=1"])
            .arg("relocate::leftovers::tests::a_move_waits_to_be_killed")
            .env(JOB, format!("{step}|{}", self.dir.0.display()))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let printed = BufReader::new(child.stdout.take().unwrap());
        let mut lines = printed.lines().map_while(Result::ok);
        assert!(lines.any(|line| line.contains(READY)), "{step}");
        // Until then it is a move under way in another Traygent: neither told nor touched.
        assert_eq!(self.left(), [], "{step}");
        let aside = self.path(OLD);
        if aside.exists() {
            assert_eq!(self.restore(OLD).unwrap_err(), CHANGED.get(), "{step}");
            assert!(aside.exists(), "{step}");
        }
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(self.recorded(), "{step}");
    }
}

const OLD: &str = "old/shop.traygent-move-abc123";
const COPY: &str = "new/shop.traygent-move-abc123";

/// A Dev Drive that stops to be killed.
struct Stopping<'a> {
    drive: Drive<'a>,
    at: &'a (dyn Fn(&str) + Sync),
}

impl Place for Stopping<'_> {
    fn taken(&self) -> Result<bool, String> {
        self.drive.taken()
    }
    fn accepts(&self, job: &Move, project: &Project) -> Result<(), String> {
        self.drive.accepts(job, project)
    }
    fn free(&self) -> Result<u64, String> {
        self.drive.free()
    }
    fn copy(&self, job: &Move, project: &Project) -> Result<(), String> {
        self.drive.copy(job, project)
    }
    /// The project has its temporary name, and so has the copy.
    fn same(&self, job: &Move, project: &Project, old: &Path) -> Result<(), String> {
        (self.at)("between the renames");
        self.drive.same(job, project, old)
    }
    fn switch(&self, job: &Move) -> Result<(), String> {
        self.drive.switch(job)?;
        (self.at)("switched");
        Ok(())
    }
    fn settle(&self, project: &Project) {
        self.drive.settle(project);
    }
    fn discard(&self) {
        self.drive.discard();
    }
    fn left(&self) -> bool {
        self.drive.left()
    }
}

/// No test of its own: the process that [`Setup::killed_at`] starts and kills.
#[test]
fn a_move_waits_to_be_killed() {
    let Ok(job) = std::env::var(JOB) else {
        return;
    };
    let (step, dir) = job.split_once('|').unwrap();
    let at = |now: &str| {
        if now == step {
            println!("{READY}");
            std::thread::sleep(std::time::Duration::from_secs(60));
            panic!("nobody killed it");
        }
    };
    let (from, to) = (
        Path::new(dir).join("old").join("shop"),
        Path::new(dir).join("new").join("shop"),
    );
    let data = Path::new(dir).join("data");
    let texts = [&from, &to].map(|path| path.to_str().unwrap());
    let _record = Record::begin(&data, NONCE, texts[0], texts[1]).unwrap();
    let job = Move {
        from: &from,
        nonce: NONCE,
        kept: &|| None,
        cancel: &AtomicBool::new(false),
        progress: &|progress: Progress| {
            if progress.phase == Phase::Copying {
                at("copying");
            }
        },
    };
    let place = Stopping {
        drive: Drive::new(&to, 1 << 40, NONCE),
        at: &at,
    };
    let _moved = run(&job, &place).unwrap();
}

#[test]
fn killed_between_the_two_renames_the_project_gets_its_name_back() {
    let setup = Setup::new("left-between");
    setup.killed_at("between the renames");
    assert!(!setup.path("old/shop").exists());
    assert_eq!(setup.left(), [(State::Original, setup.text(OLD))]);
    // Looking changed nothing.
    assert!(setup.is_whole(OLD) && setup.path(COPY).exists());
    setup.restore(OLD).unwrap();
    assert!(setup.is_whole("old/shop") && !setup.path(OLD).exists());
    // The copy is told next, and never takes the project's place.
    assert_eq!(setup.left(), [(State::Copy, setup.text(COPY))]);
    assert_eq!(setup.restore(COPY).unwrap_err(), CHANGED.get());
    assert!(setup.path(COPY).exists());
    fs::remove_dir_all(setup.path(COPY)).unwrap();
    assert_eq!(setup.left(), []);
    assert!(!setup.recorded());
}

#[test]
fn killed_while_it_copies_the_project_is_in_place_and_the_copy_is_told() {
    let setup = Setup::new("left-copying");
    setup.killed_at("copying");
    assert!(setup.is_whole("old/shop"));
    assert_eq!(setup.left(), [(State::Copy, setup.text(COPY))]);
    // Also when the project itself went elsewhere: the copy is no project.
    fs::remove_dir_all(setup.path("old/shop")).unwrap();
    assert_eq!(setup.left(), [(State::Copy, setup.text(COPY))]);
    assert_eq!(setup.restore(COPY).unwrap_err(), CHANGED.get());
}

#[test]
fn killed_after_the_switch_both_are_whole_and_the_new_place_is_told_once() {
    let setup = Setup::new("left-switched");
    setup.killed_at("switched");
    assert!(setup.is_whole(OLD) && setup.is_whole("new/shop"));
    assert_eq!(setup.left(), [(State::Original, setup.text(OLD))]);
    setup.restore(OLD).unwrap();
    assert!(setup.is_whole("old/shop") && setup.is_whole("new/shop"));
    let there = setup.text("new/shop");
    assert_eq!(setup.left(), [(State::Maybe, there.clone())]);
    // It stays when nothing could be shown.
    let shown = |opens: bool| {
        let open = |place: &Path| {
            assert_eq!(place, setup.path("new"));
            opens.then_some(()).ok_or("no".to_string())
        };
        setup.search(|search| search.show(&there, open))
    };
    assert_eq!(shown(false).unwrap_err(), "no");
    assert_eq!(setup.left().len(), 1);
    shown(true).unwrap();
    assert_eq!(setup.left(), []);
    assert!(setup.is_whole("new/shop"));
}

#[test]
fn killed_before_a_copy_exists_only_a_temporary_name_is_left() {
    // Before the first rename: nothing to tell.
    let setup = Setup::new("left-early");
    drop(setup.begin());
    assert_eq!(setup.left(), []);
    assert!(!setup.recorded() && setup.is_whole("old/shop"));
    // During the try whether the folder is in use.
    drop(setup.begin());
    setup.rename("old/shop", OLD);
    assert_eq!(setup.left(), [(State::Original, setup.text(OLD))]);
    setup.restore(OLD).unwrap();
    assert_eq!(setup.left(), []);
    assert!(!setup.recorded() && setup.is_whole("old/shop"));
}

#[test]
fn killed_while_the_old_folder_is_deleted_it_never_passes_for_the_project() {
    let setup = Setup::new("left-deleting");
    drop(setup.begin());
    setup.rename("old/shop", OLD);
    fs::create_dir(setup.path("new/shop")).unwrap();
    let file = setup.path("data/moves/abc123.json");
    let begun = fs::read_to_string(&file).unwrap();
    fs::remove_file(setup.path(OLD).join("readme.md")).unwrap();
    // Also when the power went while the word was written.
    for word in ["moved\n", "mo"] {
        fs::write(&file, format!("{begun}{word}")).unwrap();
        assert_eq!(setup.left(), [(State::Rest, setup.text(OLD))]);
        assert_eq!(setup.restore(OLD).unwrap_err(), CHANGED.get());
    }
    assert!(!setup.path("old/shop").exists());
    fs::remove_dir_all(setup.path(OLD)).unwrap();
    assert_eq!(setup.left(), []);
    assert!(!setup.recorded());
}

#[test]
fn a_name_that_is_taken_again_is_never_overwritten() {
    let setup = Setup::new("left-taken");
    drop(setup.begin());
    setup.rename("old/shop", OLD);
    // An empty folder and a file, which a rename would replace.
    fs::create_dir(setup.path("old/shop")).unwrap();
    assert_eq!(setup.left(), [(State::Taken, setup.text(OLD))]);
    assert_eq!(setup.restore(OLD).unwrap_err(), CHANGED.get());
    fs::remove_dir(setup.path("old/shop")).unwrap();
    fs::write(setup.path("old/shop"), "somebody else's").unwrap();
    assert_eq!(setup.restore(OLD).unwrap_err(), CHANGED.get());
    let there = fs::read_to_string(setup.path("old/shop")).unwrap();
    assert_eq!(there, "somebody else's");
    assert!(setup.is_whole(OLD));
    fs::remove_file(setup.path("old/shop")).unwrap();
    assert_eq!(setup.left(), [(State::Original, setup.text(OLD))]);
}

#[test]
fn a_folder_without_a_record_is_told_and_never_renamed() {
    let setup = Setup::new("left-unrecorded");
    setup.rename("old/shop", OLD);
    // Not one of Traygent's, or not beside a project.
    for other in [
        "old/shop.traygent-move-",
        "old/.traygent-move-abc123",
        "old/a/b.traygent-move-abc123",
    ] {
        fs::create_dir_all(setup.path(other)).unwrap();
    }
    fs::write(setup.path("old/b.traygent-move-abc123"), "a file").unwrap();
    let found = setup.search(|search| search.leftovers());
    let expected = Leftover {
        state: State::Unknown,
        from: setup.text("old/shop"),
        to: None,
        folder: setup.text(OLD),
    };
    assert_eq!(found, [expected]);
    assert_eq!(setup.restore(OLD).unwrap_err(), CHANGED.get());
    assert!(setup.is_whole(OLD));
    // A record cut short is none, and stays.
    fs::create_dir_all(setup.path("data/moves")).unwrap();
    fs::write(setup.path("data/moves/abc123.json"), "{\"from\":").unwrap();
    assert_eq!(setup.left(), [(State::Unknown, setup.text(OLD))]);
    assert!(setup.recorded());
}

#[test]
fn a_drive_that_is_away_keeps_its_record_and_is_not_looked_at() {
    let setup = Setup::new("left-away");
    drop(setup.begin());
    setup.rename("old/shop", OLD);
    fs::create_dir(setup.path(COPY)).unwrap();
    let without = |away: &str, task: &dyn Fn(&Search) -> Vec<Leftover>| {
        let away = setup.path(away);
        setup.search_near(&|path| !path.starts_with(&away), task)
    };
    let left = |away: &str| without(away, &|search| search.leftovers());
    assert_eq!(left("old"), []);
    // The original needs nothing of the other drive.
    assert_eq!(left("new").len(), 1);
    without("new", &|search| {
        search.restore(&setup.text(OLD)).unwrap();
        search.leftovers()
    });
    assert!(setup.is_whole("old/shop"));
    assert_eq!(left("new"), []);
    assert!(setup.recorded());
    assert_eq!(setup.left(), [(State::Copy, setup.text(COPY))]);
}

#[test]
fn a_copy_in_wsl_is_told_without_a_look_at_the_distribution() {
    let setup = Setup::new("left-wsl");
    let to = r"\\wsl.localhost\Ubuntu\home\max\Traygent\shop";
    let begin = || Record::begin(&setup.path("data"), NONCE, &setup.text("old/shop"), to).unwrap();
    drop(begin());
    let near = |path: &Path| {
        assert!(!path.to_str().unwrap().contains("wsl.localhost"));
        true
    };
    let left = || setup.search_near(&near, |search| search.leftovers());
    // The original first, whatever became of the copy.
    setup.rename("old/shop", OLD);
    assert_eq!(left()[0].state, State::Original);
    setup.restore(OLD).unwrap();
    let copy = format!("{to}.traygent-move-abc123");
    assert_eq!((left()[0].state, &left()[0].folder), (State::Maybe, &copy));
    setup.search(|search| search.show(&copy, |_| Ok(())).unwrap());
    assert_eq!(left(), []);
    assert!(!setup.recorded());
}

#[test]
fn a_move_that_ends_by_itself_leaves_a_record_only_of_what_is_left() {
    let setup = Setup::new("left-ended");
    setup.begin().close(false);
    assert!(!setup.recorded());
    setup.begin().close(true);
    assert!(setup.recorded());
    fs::remove_dir_all(setup.path("data")).unwrap();
    // The project could not get its name back.
    let record = setup.begin();
    setup.rename("old/shop", OLD);
    // Under way in this very process.
    assert_eq!(setup.left(), []);
    record.close(false);
    assert_eq!(setup.left(), [(State::Original, setup.text(OLD))]);
    setup.restore(OLD).unwrap();
    assert_eq!(setup.left(), []);
    // Well done: the old folder goes, and the record after it.
    let record = setup.begin();
    setup.rename("old/shop", OLD);
    let moved = || Moved {
        old: setup.path(OLD),
        files: 2,
        bytes: 14,
    };
    record.clean_up(moved()).unwrap();
    assert!(!setup.path(OLD).exists() && !setup.recorded());
}

#[test]
fn an_old_folder_is_not_deleted_before_the_record_says_so() {
    let setup = Setup::new("left-unnoted");
    drop(setup.begin());
    setup.rename("old/shop", OLD);
    // Read again, the file is open for reading only.
    let (_, record) = record::all(&setup.path("data")).remove(0);
    let old = setup.path(OLD);
    let moved = Moved {
        old: old.clone(),
        files: 2,
        bytes: 14,
    };
    assert_eq!(record.unwrap().clean_up(moved).unwrap_err(), old);
    assert!(setup.is_whole(OLD));
    assert_eq!(setup.left(), [(State::Original, setup.text(OLD))]);
}

#[test]
fn a_move_that_cannot_be_noted_does_not_begin() {
    let setup = Setup::new("left-refused");
    let begin = |data: &Path| Record::begin(data, NONCE, "a", "b").map(drop).unwrap_err();
    // No app data dir, a file in its place, and a record of that name.
    assert!(begin(Path::new("")).ends_with("Es wurde nichts verschoben."));
    fs::write(setup.path("file"), "").unwrap();
    begin(&setup.path("file"));
    drop(setup.begin());
    begin(&setup.path("data"));
    assert!(setup.recorded());
}
