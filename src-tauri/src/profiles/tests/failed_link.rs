//! A link that could not be created (BUG-05, #172): the attempt takes back exactly what it
//! copied into the default home, so a later link hands over what the session wrote since.
use super::*;
use crate::profiles::files::BACKUP_DIR;
use crate::profiles::links::{inspect, Found};
use crate::testing::NoLinker;

const LINK_FAILED: &str = "projects: Verknüpfung konnte nicht angelegt werden";

/// A linker that runs `before` and then links only what `allowed` lets through.
struct Scripted<B: Fn(&[Link]) + Sync, A: Fn(&Link) -> bool + Sync> {
    before: B,
    allowed: A,
}

impl<B: Fn(&[Link]) + Sync, A: Fn(&Link) -> bool + Sync> Linker for Scripted<B, A> {
    fn link(&self, links: &[Link]) {
        (self.before)(links);
        let allowed: Vec<Link> = links
            .iter()
            .filter(|pair| (self.allowed)(pair))
            .cloned()
            .collect();
        linker().link(&allowed);
    }
}

fn run(world: &World, ids: &[&str], linker: &dyn Linker, minute: u32) -> Vec<ProfileReport> {
    let profiles: Vec<_> = ids.iter().map(|id| profile(id)).collect();
    let share = ProfileShare::default();
    sync_agent(&world.homes, CLAUDE, &profiles, &share, linker, at(minute))
}

/// The files below `root`, relative, with their content.
fn files(root: &Path) -> Vec<(String, String)> {
    let relative = |path: &Path| {
        path.strip_prefix(root)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/")
    };
    tree(root)
        .into_iter()
        .map(|(path, bytes, _)| (relative(&path), String::from_utf8(bytes).unwrap()))
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(path, text): &(&str, &str)| (path.to_string(), text.to_string());
    list.iter().map(owned).collect()
}

#[test]
fn a_failed_link_takes_its_copies_back_and_a_later_link_hands_over_the_newer_files() {
    let world = World::new("failed-link-newer");
    let (ours, theirs) = (world.dir("default"), world.dir("team"));
    own(&world, "team");
    write(&ours.join("projects/demo/other.jsonl"), "default session");
    write(&theirs.join("projects/demo/session.jsonl"), "turn 1\n");
    write(
        &theirs.join("projects/demo/memory/MEMORY.md"),
        "memory v1\n",
    );
    write(&theirs.join("projects/solo/notes.md"), "solo\n");
    let before = pairs(&[("demo/other.jsonl", "default session")]);
    for minute in [1, 2] {
        let reports = run(&world, &["team"], &NoLinker, minute);
        assert!(reports[0].errors.contains(&LINK_FAILED.to_string()));
        // Nothing of the attempt stays in the default home, no directory either.
        assert_eq!(files(&ours.join("projects")), before, "run {minute}");
        assert!(!ours.join("projects/demo/memory").exists(), "run {minute}");
        assert!(!ours.join("projects/solo").exists(), "run {minute}");
        assert_eq!(
            read(&theirs.join("projects/demo/session.jsonl")),
            "turn 1\n"
        );
        assert!(!theirs.join(BACKUP_DIR).exists());
    }
    // The session writes on in the profile.
    write(
        &theirs.join("projects/demo/session.jsonl"),
        "turn 1\nturn 2\n",
    );
    write(
        &theirs.join("projects/demo/memory/MEMORY.md"),
        "memory v2\n",
    );
    world.synced(&["team"], 3);
    assert_eq!(
        inspect(&theirs.join("projects"), &ours.join("projects")).unwrap(),
        Found::Linked
    );
    let now = pairs(&[
        ("demo/memory/MEMORY.md", "memory v2\n"),
        ("demo/other.jsonl", "default session"),
        ("demo/session.jsonl", "turn 1\nturn 2\n"),
        ("solo/notes.md", "solo\n"),
    ]);
    assert_eq!(files(&ours.join("projects")), now);
    assert_eq!(
        read(&theirs.join("projects/demo/memory/MEMORY.md")),
        "memory v2\n"
    );
}

#[test]
fn a_file_the_default_home_already_had_is_never_removed() {
    let world = World::new("failed-link-existing");
    let (ours, theirs) = (world.dir("default"), world.dir("team"));
    own(&world, "team");
    // The same name with the same and with other content, and a directory of its own.
    write(&ours.join("projects/demo/same.md"), "equal");
    write(&ours.join("projects/demo/differs.md"), "default's");
    write(&ours.join("projects/kept/own.md"), "own");
    std::fs::create_dir_all(ours.join("projects/empty")).unwrap();
    write(&theirs.join("projects/demo/same.md"), "equal");
    write(&theirs.join("projects/demo/differs.md"), "team's");
    write(&theirs.join("projects/demo/new.md"), "new");
    std::fs::create_dir_all(theirs.join("projects/empty")).unwrap();
    let before = files(&ours.join("projects"));
    let reports = run(&world, &["team"], &NoLinker, 1);
    assert!(reports[0].errors.contains(&LINK_FAILED.to_string()));
    assert_eq!(files(&ours.join("projects")), before);
    assert!(ours.join("projects/empty").is_dir());
    assert_eq!(read(&theirs.join("projects/demo/differs.md")), "team's");
}

#[test]
fn a_copy_somebody_changed_before_the_undo_stays_with_its_directory() {
    let world = World::new("failed-link-changed");
    let (ours, theirs) = (world.dir("default"), world.dir("team"));
    own(&world, "team");
    write(&theirs.join("projects/a/changed.md"), "copied");
    write(&theirs.join("projects/a/untouched.md"), "copied");
    write(&theirs.join("projects/b/deep/untouched.md"), "copied");
    write(&theirs.join("projects/c/untouched.md"), "copied");
    // Between the copy and the undo: one copy is rewritten (same length), one directory
    // the attempt created gets a file of somebody else's.
    let meanwhile = |_: &[Link]| {
        write(&ours.join("projects/a/changed.md"), "edited");
        write(&ours.join("projects/c/foreign.md"), "foreign");
    };
    let nothing = Scripted {
        before: meanwhile,
        allowed: |_: &Link| false,
    };
    let reports = run(&world, &["team"], &nothing, 1);
    assert!(reports[0].errors.contains(&LINK_FAILED.to_string()));
    let left = pairs(&[("a/changed.md", "edited"), ("c/foreign.md", "foreign")]);
    assert_eq!(files(&ours.join("projects")), left);
    assert!(!ours.join("projects/b").exists());
    // The profile has its directory back, complete.
    assert_eq!(read(&theirs.join("projects/a/changed.md")), "copied");
    assert_eq!(read(&theirs.join("projects/c/untouched.md")), "copied");
}

#[test]
fn a_directory_that_cannot_be_handed_back_keeps_the_copies() {
    let world = World::new("failed-link-no-undo");
    let (ours, theirs) = (world.dir("default"), world.dir("team"));
    own(&world, "team");
    write(&theirs.join("projects/demo/session.jsonl"), "turn 1\n");
    // The CLI makes the directory anew while the link is being created: the place is
    // taken, the undo cannot hand the moved directory back.
    let taken = Scripted {
        before: |_: &[Link]| std::fs::create_dir(theirs.join("projects")).unwrap(),
        allowed: |pair: &Link| !pair.link.ends_with("projects"),
    };
    let reports = run(&world, &["team"], &taken, 1);
    assert_eq!(reports[0].errors, [LINK_FAILED]);
    // The copies are what a later link shows; the moved directory waits in the backup.
    assert_eq!(read(&ours.join("projects/demo/session.jsonl")), "turn 1\n");
    let kept = world.backup("team").join("projects/demo/session.jsonl");
    assert_eq!(read(&kept), "turn 1\n");
    world.synced(&["team"], 2);
    assert_eq!(
        read(&theirs.join("projects/demo/session.jsonl")),
        "turn 1\n"
    );
}

#[test]
fn an_adoption_that_stops_before_the_move_takes_its_copies_back() {
    let world = World::new("failed-link-adopt");
    let (ours, theirs) = (world.dir("default"), world.dir("team"));
    own(&world, "team");
    write(&theirs.join("projects/demo/session.jsonl"), "turn 1\n");
    // A file where the backup folder belongs: the directory cannot be moved away.
    write(&theirs.join(BACKUP_DIR), "in the way");
    let reports = world.sync(&["team"], 1);
    let failed = "projects: Inhalt konnte nicht übernommen werden".to_string();
    assert!(
        reports[0].errors.contains(&failed),
        "{:?}",
        reports[0].errors
    );
    assert_eq!(files(&ours.join("projects")), []);
    assert!(!ours.join("projects/demo").exists());
    assert_eq!(
        read(&theirs.join("projects/demo/session.jsonl")),
        "turn 1\n"
    );
}

#[test]
fn a_profile_linked_in_the_same_run_hands_over_what_the_failed_copies_stood_in_for() {
    let world = World::new("failed-link-two");
    let ours = world.dir("default");
    let (team, work) = (world.dir("team"), world.dir("work"));
    own(&world, "team");
    own(&world, "work");
    write(&team.join("projects/demo/MEMORY.md"), "team's memory");
    write(&team.join("projects/demo/team.jsonl"), "team session");
    write(&work.join("projects/demo/MEMORY.md"), "work's memory");
    write(&work.join("projects/demo/work.jsonl"), "work session");
    // `team` is prepared first and its link fails; `work` is linked.
    let only_work = Scripted {
        before: |_: &[Link]| {},
        allowed: |pair: &Link| pair.link.starts_with(&work),
    };
    let reports = run(&world, &["team", "work"], &only_work, 1);
    assert!(reports[0].errors.contains(&LINK_FAILED.to_string()));
    assert_eq!(reports[1].errors, Vec::<String>::new());
    let shared = pairs(&[
        ("demo/MEMORY.md", "work's memory"),
        ("demo/work.jsonl", "work session"),
    ]);
    assert_eq!(files(&ours.join("projects")), shared);
    assert_eq!(read(&work.join("projects/demo/MEMORY.md")), "work's memory");
    // `team` keeps its own directory; nothing of it is in the default home.
    assert_eq!(
        inspect(&team.join("projects"), &ours.join("projects")).unwrap(),
        Found::Directory
    );
    assert_eq!(read(&team.join("projects/demo/MEMORY.md")), "team's memory");
    assert_eq!(read(&team.join("projects/demo/team.jsonl")), "team session");
}

/// Git pack files in `plugins` are read-only: the copy of a failed attempt goes all the same.
#[test]
fn a_read_only_copy_is_taken_back_too() {
    let world = World::new("failed-link-readonly");
    let (ours, theirs) = (world.dir("default"), world.dir("team"));
    own(&world, "team");
    let pack = theirs.join("plugins/repo/pack.idx");
    write(&pack, "pack");
    let mut read_only = std::fs::metadata(&pack).unwrap().permissions();
    read_only.set_readonly(true);
    std::fs::set_permissions(&pack, read_only).unwrap();
    run(&world, &["team"], &NoLinker, 1);
    assert!(!ours.join("plugins/repo").exists());
    assert!(std::fs::metadata(&pack).unwrap().permissions().readonly());
    assert_eq!(read(&pack), "pack");
    // Writable again, so the temp dir can be removed on every platform.
    let mut writable = std::fs::metadata(&pack).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(&pack, writable).unwrap();
}
