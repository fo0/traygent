use super::super::tests::request;
use super::*;
use crate::models::{AgentId, EnvId, LaunchRequest};
use crate::testing::{windows_host, FakeFs, TempDir};

const CLAUDE: &str = r"C:\Users\max\.local\bin\claude.exe";
const GIT: &str = r"C:\Program Files\Git\cmd\git.exe";
const SHOP: &str = r"C:\work\shop";
const CLONE: &str = r"C:\Users\max\Traygent\fo0\traygent";
const ON_DRIVE: &str = r"V:\Traygent\fo0\traygent";

fn fs() -> FakeFs {
    FakeFs::with(&[CLAUDE, GIT])
        .dir(SHOP)
        .drive('V', DriveKind::DevDrive)
        .drive('X', DriveKind::Missing)
}

fn repo() -> RepoRef {
    RepoRef {
        owner: "fo0".into(),
        name: "traygent".into(),
    }
}

fn target(folder: &str, repo: Option<RepoRef>, drive: char) -> (Movable, Goal) {
    let folder = folder.into();
    (Movable { folder, repo }, Goal::Drive(drive))
}

/// Into the home of `max` in the distribution „Ubuntu“.
fn into_wsl(folder: &str, repo: Option<RepoRef>) -> (Movable, Goal) {
    let home = wsl::Home {
        user: "max".into(),
        folder: "/home/max".into(),
        docker: true,
    };
    let distro = "Ubuntu".into();
    (target(folder, repo, 'V').0, Goal::Wsl { distro, home })
}

fn folder_request(folder: &str) -> LaunchRequest {
    request(AgentId::Claude, EnvId::Local, folder)
}

fn repo_request(repo: RepoRef) -> LaunchRequest {
    LaunchRequest {
        repo: Some(repo),
        ..folder_request("")
    }
}

struct Setup {
    service: Service,
    _dir: TempDir,
}

impl Setup {
    fn new(name: &str) -> Self {
        let dir = TempDir::new(name);
        Self {
            service: Service::open(&dir.0),
            _dir: dir,
        }
    }

    fn plan(&self, (project, goal): &(Movable, Goal), fs: &FakeFs) -> Result<MovePlan, String> {
        self.service.move_plan(project, goal, &windows_host(), fs)
    }

    fn prepare(&self, request: &LaunchRequest, fs: &FakeFs) -> Result<LaunchRequest, String> {
        self.service
            .prepare_launch(request, &windows_host(), fs, "abc123")
            .map(|prepared| prepared.request)
    }
}

fn plan(from: Option<&str>, to: &str) -> MovePlan {
    MovePlan {
        from: from.map(String::from),
        to: to.into(),
        docker_reaches: None,
    }
}

#[test]
fn a_folder_elsewhere_has_to_move_and_one_on_the_drive_does_not() {
    let setup = Setup::new("dev-drive-folder");
    let moved = setup.plan(&target(SHOP, None, 'V'), &fs()).unwrap();
    assert_eq!(moved, plan(Some(SHOP), r"V:\Traygent\shop"));
    let there = fs().dir(r"v:\code\shop");
    let stays = setup.plan(&target(r"v:\code\shop", None, 'V'), &there);
    assert_eq!(stays.unwrap(), plan(None, r"v:\code\shop"));
}

#[test]
fn a_repository_is_reused_moved_or_cloned_onto_the_drive() {
    let setup = Setup::new("dev-drive-repo");
    let wanted = target("", Some(repo()), 'V');
    assert_eq!(setup.plan(&wanted, &fs()).unwrap(), plan(None, ON_DRIVE));
    let cloned = fs().dir(CLONE);
    assert_eq!(
        setup.plan(&wanted, &cloned).unwrap(),
        plan(Some(CLONE), ON_DRIVE)
    );
    // Both exist: the one on the chosen drive is the one the user asked for.
    let both = cloned.dir(ON_DRIVE);
    assert_eq!(setup.plan(&wanted, &both).unwrap(), plan(None, ON_DRIVE));
}

#[test]
fn a_repository_row_keeps_its_owner_folder_on_the_drive() {
    let setup = Setup::new("dev-drive-row");
    let row = target(r"D:\elsewhere\tg", Some(repo()), 'V');
    let there = fs().dir(r"D:\elsewhere\tg");
    assert_eq!(
        setup.plan(&row, &there).unwrap(),
        plan(Some(r"D:\elsewhere\tg"), ON_DRIVE)
    );
}

#[test]
fn a_repository_row_whose_folder_is_gone_moves_no_other_clone() {
    let setup = Setup::new("dev-drive-row-gone");
    let cloned = fs().dir(CLONE);
    for (folder, reason) in [
        (
            r"X:\Traygent\fo0\traygent",
            "Laufwerk X: ist nicht verbunden.",
        ),
        (r"D:\gone\traygent", "Ordner nicht gefunden."),
    ] {
        let row = target(folder, Some(repo()), 'V');
        assert_eq!(setup.plan(&row, &cloned).unwrap_err(), reason);
    }
}

#[test]
fn a_drive_that_is_no_dev_drive_now_is_refused() {
    let setup = Setup::new("dev-drive-other");
    for drive in ['C', 'X', 'v', 'ß'] {
        let refused = setup.plan(&target(SHOP, None, drive), &fs()).unwrap_err();
        assert_eq!(refused, dev_drive::not_a_dev_drive(drive));
    }
}

#[test]
fn an_existing_folder_at_the_new_place_is_refused() {
    let setup = Setup::new("dev-drive-exists");
    let taken = fs().dir(r"V:\Traygent\shop");
    assert_eq!(
        setup.plan(&target(SHOP, None, 'V'), &taken).unwrap_err(),
        r"„V:\Traygent\shop“ gibt es schon."
    );
}

#[test]
fn a_personal_folder_elsewhere_or_by_its_short_name_never_moves() {
    let mut setup = Setup::new("dev-drive-personal");
    setup.service.state.settings.github.clone_root = r"C:\Users\MAX~1\Klone".into();
    let there = |folder: &str| FakeFs {
        personal: vec![r"D:\Daten\Dokumente".into()],
        short: [(r"C:\Users\MAX~1".into(), r"C:\Users\max".into())].into(),
        ..fs().dir(folder)
    };
    for folder in [
        r"D:\Daten\Dokumente",
        r"d:\daten\dokumente",
        r"D:\Daten",
        r"C:\Users\MAX~1",
        r"C:\Users\MAX~1\Desktop",
        r"C:\Users\MAX~1\.ssh",
        r"C:\Users\MAX~1\Klone",
        r"C:\Users\max\klone",
    ] {
        let refused = setup.plan(&target(folder, None, 'V'), &there(folder));
        assert_eq!(refused.unwrap_err(), NOT_MOVABLE.get(), "{folder}");
    }
    // A project in one, or by a short name, does.
    for folder in [r"D:\Daten\Dokumente\shop", r"C:\Users\MAX~1\code"] {
        let plan = setup.plan(&target(folder, None, 'V'), &there(folder));
        assert_eq!(plan.unwrap().from.as_deref(), Some(folder));
    }
}

#[test]
fn folders_windows_the_user_or_traygent_live_in_never_move() {
    let setup = Setup::new("dev-drive-kept");
    for folder in [
        r"C:\Users",
        r"C:\Users\max",
        r"c:\users\MAX",
        r"C:\Users\max\AppData",
        r"C:\Users\max\Traygent",
        r"C:\Windows",
        r"C:\Windows\Temp\x",
        r"C:\Program Files\Something",
        r"C:\Program Files (x86)\Something",
        r"C:\ProgramData",
        r"C:\Users\max\documents",
        r"C:\Users\max\Desktop",
        r"C:\Users\max\OneDrive - Contoso",
        r"C:\Users\max\OneDrive\Desktop",
        r"D:\OneDrive",
        r"D:\Cloud\OneDrive\Pictures",
        r"C:\Users\max\OneDrive - Contoso\Dokumente",
        r"C:\Users\max\.ssh",
        r"C:\Users\max\.claude",
        r"C:\Users\max\AppData\LocalLow\Something",
    ] {
        let there = fs().dir(folder);
        let refused = setup.plan(&target(folder, None, 'V'), &there);
        assert_eq!(refused.unwrap_err(), NOT_MOVABLE.get(), "{folder}");
    }
    assert!(setup
        .plan(&target(r"C:\", None, 'V'), &fs().dir(r"C:\"))
        .is_err());
    // A project next to them does.
    for folder in [
        r"C:\Users\max\Traygent2",
        r"C:\Users\max\code",
        r"C:\Users\max\Documents\shop",
        r"C:\Users\max\Desktop\shop",
        r"C:\Users\max\OneDrive\shop",
        r"C:\Users\max\OneDrive\Desktop\shop",
    ] {
        let there = fs().dir(folder);
        assert!(setup.plan(&target(folder, None, 'V'), &there).is_ok());
    }
}

#[test]
fn a_link_a_network_folder_and_a_missing_one_are_refused() {
    let setup = Setup::new("dev-drive-link");
    let mut linked = fs();
    linked.links.insert(SHOP.into());
    let refused = |folder: &str, fs: &FakeFs| {
        setup
            .plan(&target(folder, None, 'V'), fs)
            .expect_err(folder)
    };
    assert_eq!(refused(SHOP, &linked), IS_LINK.get());
    let share = r"\\server\share\shop";
    assert_eq!(refused(share, &fs().dir(share)), NETWORK.get());
    let mapped = r"Z:\team\shop";
    let network = fs().dir(mapped).drive('Z', DriveKind::Network);
    assert_eq!(refused(mapped, &network), NETWORK.get());
    assert_eq!(refused(r"C:\gone", &fs()), "Ordner nicht gefunden.");
    assert_eq!(
        refused(r"X:\shop", &fs()),
        "Laufwerk X: ist nicht verbunden."
    );
}

#[test]
fn a_project_goes_to_the_home_in_wsl_or_to_a_clone_root_there() {
    const ROOT: &str = r"\\wsl.localhost\Ubuntu\home\max\Traygent";
    let mut setup = Setup::new("wsl-folder");
    let moved = setup.plan(&into_wsl(SHOP, None), &fs()).unwrap();
    assert_eq!(moved.from.as_deref(), Some(SHOP));
    assert_eq!(moved.to, format!(r"{ROOT}\shop"));
    assert_eq!(moved.docker_reaches, Some(true));
    let row = setup.plan(&into_wsl(SHOP, Some(repo())), &fs()).unwrap();
    assert_eq!(row.to, format!(r"{ROOT}\fo0\traygent"));
    // Wherever in the distribution: it is there.
    let inside = r"\\wsl.localhost\Ubuntu\srv\shop";
    let there = fs().dir(inside);
    let stays = setup.plan(&into_wsl(inside, None), &there).unwrap();
    assert_eq!((stays.from, stays.to.as_str()), (None, inside));
    // Windows does not tell the case of its name apart.
    let other = r"\\wsl$\ubuntu\srv\shop";
    let stays = setup.plan(&into_wsl(other, None), &fs().dir(other));
    assert_eq!(stays.unwrap().from, None);
    let taken = fs().dir(&format!(r"{ROOT}\shop"));
    assert!(setup.plan(&into_wsl(SHOP, None), &taken).is_err());
    // The clone root counts only in this distribution.
    for (root, to) in [
        (r"\\wsl$\Ubuntu\srv\code", r"\\wsl$\Ubuntu\srv\code\shop"),
        (r"\\wsl$\Debian\srv\code", &format!(r"{ROOT}\shop")),
        (r"D:\code", &format!(r"{ROOT}\shop")),
    ] {
        setup.service.state.settings.github.clone_root = root.into();
        let moved = setup.plan(&into_wsl(SHOP, None), &fs()).unwrap();
        assert_eq!(moved.to, to);
    }
}

#[test]
fn a_local_start_clones_onto_the_chosen_drive_only() {
    let setup = Setup::new("dev-drive-start");
    let wanted = LaunchRequest {
        dev_drive: Some('V'),
        ..repo_request(repo())
    };
    assert_eq!(setup.prepare(&wanted, &fs()).unwrap().folder, ON_DRIVE);
    // Without the choice nothing changes, whatever drives there are.
    let plain = repo_request(repo());
    assert_eq!(setup.prepare(&plain, &fs()).unwrap().folder, CLONE);
    // The drive went away between the choice and the start.
    let gone = fs().drive('V', DriveKind::Missing);
    assert_eq!(
        setup.prepare(&wanted, &gone).unwrap_err(),
        dev_drive::not_a_dev_drive('V')
    );
}

#[test]
fn a_start_never_moves_a_folder_by_itself() {
    let setup = Setup::new("dev-drive-unmoved");
    let wanted = LaunchRequest {
        dev_drive: Some('V'),
        ..folder_request(SHOP)
    };
    assert_eq!(
        setup.prepare(&wanted, &fs()).unwrap_err(),
        "Der Ordner liegt noch nicht auf V:."
    );
    assert!(setup.prepare(&folder_request(SHOP), &fs()).is_ok());
}

#[test]
fn a_repository_row_on_a_drive_that_is_gone_is_not_cloned_elsewhere() {
    let setup = Setup::new("dev-drive-gone");
    let row = |folder: &str| LaunchRequest {
        folder: folder.into(),
        ..repo_request(repo())
    };
    assert_eq!(
        setup
            .prepare(&row(r"X:\Traygent\fo0\traygent"), &fs())
            .unwrap_err(),
        "Laufwerk X: ist nicht verbunden."
    );
    // The drive is there, the folder is not: cloned as before.
    let cloned = setup.prepare(&row(r"C:\old\fo0\traygent"), &fs()).unwrap();
    assert_eq!(cloned.folder, CLONE);
}

#[test]
fn while_a_project_moves_nothing_starts_in_it_and_no_second_one_moves() {
    let mut setup = Setup::new("dev-drive-moving");
    let host = windows_host();
    let there = fs().dir(r"C:\work\shop\api").dir(r"C:\work\shop2");
    let (project, goal) = target(SHOP, None, 'V');
    let begun = setup.service.begin_move(&project, &goal, &host, &there);
    let (from, to) = begun.unwrap();
    assert_eq!((from.as_str(), to.as_str()), (SHOP, r"V:\Traygent\shop"));
    for folder in [SHOP, r"c:\WORK\shop", r"C:\work\shop\api"] {
        let folder_fs = fs().dir(folder);
        let refused = setup.prepare(&folder_request(folder), &folder_fs);
        assert_eq!(refused.unwrap_err(), MOVING.get(), "{folder}");
    }
    assert!(setup
        .prepare(&folder_request(r"C:\work\shop2"), &there)
        .is_ok());
    // Its new place is taken too: no start clones into it meanwhile.
    assert!(setup.service.refuse_moving(r"V:\Traygent\shop").is_err());
    assert!(setup.service.refuse_moving(r"V:\Traygent\other").is_ok());
    let (second, goal) = target(r"C:\work\shop2", None, 'V');
    let refused = setup.service.begin_move(&second, &goal, &host, &there);
    assert_eq!(refused.unwrap_err(), MOVING.get());
    setup.service.end_move();
    assert!(setup.prepare(&folder_request(SHOP), &there).is_ok());
}

#[test]
fn the_rows_of_a_moved_project_follow_it() {
    let mut setup = Setup::new("dev-drive-rows");
    for (folder, agent, env) in [
        (SHOP, AgentId::Claude, EnvId::Local),
        (r"c:\work\SHOP", AgentId::Claude, EnvId::Docker),
        (r"C:\work\shop\api", AgentId::Codex, EnvId::Local),
        (r"C:\work\shop2", AgentId::Claude, EnvId::Local),
    ] {
        let started = request(agent, env, folder);
        setup.service.record_launch(&started, chrono::Utc::now());
    }
    let before = setup.service.snapshot();
    let after = setup.service.finish_move(SHOP, r"V:\Traygent\shop");
    let mut folders: Vec<&str> = after
        .recents
        .iter()
        .map(|row| row.folder.as_str())
        .collect();
    folders.sort();
    assert_eq!(
        folders,
        [
            r"C:\work\shop2",
            r"V:\Traygent\shop",
            r"V:\Traygent\shop",
            r"V:\Traygent\shop\api"
        ]
    );
    for row in &after.recents {
        assert_eq!(row.id, recents::recent_id(&row.folder, row.agent, row.env));
    }
    assert!(after.revision > before.revision);
    // Written, not only shown.
    let again = Service::open(&setup._dir.0).snapshot();
    assert_eq!(again.recents, after.recents);
}

#[test]
fn a_path_lies_below_a_folder_only_at_a_separator() {
    let below = recents::below;
    assert_eq!(below(r"C:\a\b", r"c:\A"), Some(r"\b"));
    assert_eq!(below(r"C:\a", r"C:\a"), Some(""));
    assert_eq!(below(r"C:\ab", r"C:\a"), None);
    assert_eq!(below(r"C:\a", r"C:\a\b"), None);
    assert_eq!(below(r"C:\a", r"C:\"), Some(r"\a"));
    assert_eq!(below("C:\\\u{e4}", "C:\\a"), None);
}

#[test]
fn what_an_old_move_left_is_looked_for_beside_projects_and_where_they_go() {
    let mut setup = Setup::new("move-places");
    for folder in [
        r"C:\work\shop",
        r"c:\WORK\api",
        r"C:\top",
        r"\\nas\team\app",
        r"\\wsl.localhost\Ubuntu\srv\app",
    ] {
        let started = folder_request(folder);
        setup.service.record_launch(&started, chrono::Utc::now());
    }
    let row = LaunchRequest {
        folder: r"D:\elsewhere\tg".into(),
        ..repo_request(repo())
    };
    setup.service.record_launch(&row, chrono::Utc::now());
    let clones = r"C:\Users\max\Traygent".to_string();
    setup.service.set_default_clone_root(clones);
    let places = |setup: &Setup| -> Vec<String> {
        let places = setup.service.move_places(vec![r"V:\Traygent".into()]);
        let text = |place: PathBuf| place.to_str().unwrap().to_lowercase();
        places.into_iter().map(text).collect()
    };
    // Each once; the shell leaves out what is not on a drive of this PC.
    let mut expected = vec![
        r"\\nas\team",
        r"\\wsl.localhost\ubuntu\srv",
        r"c:\",
        r"c:\users\max\traygent",
        r"c:\users\max\traygent\fo0",
        r"c:\work",
        r"d:\elsewhere",
        r"v:\traygent",
        r"v:\traygent\fo0",
    ];
    assert_eq!(places(&setup), expected);
    setup.service.state.settings.github.clone_root = r"E:\code".into();
    expected.splice(3..5, []);
    expected.splice(5..5, [r"e:\code", r"e:\code\fo0"]);
    assert_eq!(places(&setup), expected);
}
