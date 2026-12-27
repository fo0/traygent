//! Folders on another machine through the service (docs/SPEC.md → Launch rules): only a local
//! start in one asks the file system about it; every other step decides by the path alone.
use super::*;
use crate::dev_drive::DriveKind;
use crate::models::{CloudStart, RepoRef};
use crate::service::{Goal, Movable};

const REMOTE: &str = r"\\server\share\traygent";
const GIT: &str = r"C:\Program Files\Git\cmd\git.exe";

fn repo() -> RepoRef {
    RepoRef {
        owner: "fo0".into(),
        name: "traygent".into(),
    }
}

/// Everything installed, and the folder there: nothing but its place speaks against it.
fn fs(folder: &str) -> FakeFs {
    FakeFs::with(&[CLAUDE_EXE, DOCKER, GIT]).dir(folder)
}

fn started(env: EnvId, folder: &str, repo: Option<RepoRef>) -> LaunchRequest {
    LaunchRequest {
        repo,
        cloud: (env == EnvId::Cloud).then(|| CloudStart {
            prompt: "Fix the failing test".into(),
            environment: None,
        }),
        ..request(AgentId::Claude, env, folder)
    }
}

#[test]
fn a_docker_start_decides_about_a_network_folder_by_its_path() {
    let dir = TempDir::new("service-place-docker");
    let mut service = Service::open(&dir.0);
    let host = windows_host();
    let fs = fs(REMOTE);
    let refused = |service: &Service, request: LaunchRequest| {
        let error = service.prepare_launch(&request, &host, &fs, "n");
        let error = error.unwrap_err();
        assert!(
            error.starts_with("Docker kann keine Netzwerkpfade einbinden."),
            "{error}"
        );
        assert!(!fs.looked_at(r"\\server"));
    };
    for repo in [None, Some(repo())] {
        refused(&service, started(EnvId::Docker, REMOTE, repo));
    }
    service.state.settings.github.clone_root = r"\\server\share".into();
    refused(&service, started(EnvId::Docker, "", Some(repo())));
}

#[test]
fn a_cloud_start_decides_about_a_network_folder_by_its_path() {
    let dir = TempDir::new("service-place-cloud");
    let mut service = Service::open(&dir.0);
    let host = windows_host();
    let fs = fs(REMOTE);
    let refused = |service: &Service, request: LaunchRequest| {
        let needs_local = "Cloud braucht einen lokalen Ordner.";
        let read = service.cloud_origin_read(&request, &host, &fs);
        assert_eq!(read.unwrap_err(), needs_local);
        let prepared = service.prepare_launch(&request, &host, &fs, "n");
        assert_eq!(prepared.unwrap_err(), needs_local);
        assert!(!fs.looked_at(r"\\server"));
    };
    for repo in [None, Some(repo())] {
        refused(&service, started(EnvId::Cloud, REMOTE, repo));
    }
    service.state.settings.github.clone_root = r"\\server\share".into();
    refused(&service, started(EnvId::Cloud, "", Some(repo())));
}

#[test]
fn a_move_decides_about_a_network_folder_by_its_path() {
    let dir = TempDir::new("service-place-move");
    let service = Service::open(&dir.0);
    let fs = fs(REMOTE).drive('V', crate::dev_drive::DriveKind::DevDrive);
    let project = Movable {
        folder: REMOTE.into(),
        repo: None,
    };
    let plan = service.move_plan(&project, &Goal::Drive('V'), &windows_host(), &fs);
    assert_eq!(
        plan.unwrap_err(),
        "Ein Netzwerkordner kann nicht verschoben werden."
    );
    assert!(!fs.looked_at(r"\\server"));
}

#[test]
fn a_move_of_a_repository_leaves_a_clone_root_on_another_machine_alone() {
    let dir = TempDir::new("service-place-move-root");
    let mut service = Service::open(&dir.0);
    service.state.settings.github.clone_root = r"\\server\share".into();
    let fs = fs(r"\\server\share\fo0\traygent").drive('V', crate::dev_drive::DriveKind::DevDrive);
    let project = Movable {
        folder: String::new(),
        repo: Some(repo()),
    };
    let home = crate::wsl::Home {
        user: "max".into(),
        folder: "/home/max".into(),
        docker: true,
    };
    let distro = "Ubuntu".into();
    for goal in [Goal::Drive('V'), Goal::Wsl { distro, home }] {
        let plan = service.move_plan(&project, &goal, &windows_host(), &fs);
        assert!(!fs.looked_at(r"\\server"), "{goal:?}");
        assert_eq!(plan.unwrap().from, None, "{goal:?}");
    }
}

#[test]
fn wsl_folders_and_mapped_drives_start_without_a_question() {
    let dir = TempDir::new("service-place-start");
    let service = Service::open(&dir.0);
    let wsl = [
        r"\\wsl.localhost\Ubuntu\home\max\shop",
        r"\\wsl$\Ubuntu\srv\shop",
    ];
    for folder in wsl.into_iter().chain([r"Z:\team\shop"]) {
        for env in [EnvId::Local, EnvId::Docker] {
            let request = started(env, folder, None);
            assert_eq!(service.network_folder(&request, &fs(folder)), None);
            let prepared = service.prepare_launch(&request, &windows_host(), &fs(folder), "n");
            assert_eq!(prepared.unwrap().request.folder, folder, "{env:?}");
        }
    }
}

const UNCONFIRMED: &str = "Dieser Netzwerkordner ist noch nicht bestätigt.";

#[test]
fn a_local_start_looks_at_a_network_folder_only_after_the_users_yes() {
    let dir = TempDir::new("service-place-confirm");
    let mut service = Service::open(&dir.0);
    let host = windows_host();
    let fs = fs(REMOTE);
    for repo in [None, Some(repo())] {
        let request = started(EnvId::Local, "//server/share//traygent/", repo);
        assert_eq!(
            service.network_folder(&request, &fs).as_deref(),
            Some(REMOTE)
        );
        let refused = service.prepare_launch(&request, &host, &fs, "n");
        assert_eq!(refused.unwrap_err(), UNCONFIRMED);
    }
    assert!(!fs.looked_at(r"\\server"));

    service.confirm_network_folder(REMOTE).unwrap();
    // It holds for the folder in any spelling and what lies in it, also after a restart.
    let service = Service::open(&dir.0);
    for folder in [
        REMOTE,
        r"\\SERVER\Share\Traygent",
        r"\\server\share\traygent\docs",
    ] {
        let request = started(EnvId::Local, folder, None);
        assert_eq!(service.network_folder(&request, &fs), None, "{folder}");
    }
    let request = started(EnvId::Local, REMOTE, None);
    let prepared = service.prepare_launch(&request, &host, &fs, "n");
    assert_eq!(prepared.unwrap().request.folder, REMOTE);
    // Its neighbours are other folders.
    for folder in [
        r"\\server\share\traygent2",
        r"\\server\share",
        r"\\other\share\traygent",
    ] {
        let request = started(EnvId::Local, folder, None);
        let asked = service.network_folder(&request, &fs);
        assert_eq!(asked.as_deref(), Some(folder));
        let refused = service.prepare_launch(&request, &host, &fs, "n");
        assert_eq!(refused.unwrap_err(), UNCONFIRMED, "{folder}");
    }
}

#[test]
fn a_clone_root_on_another_machine_is_asked_about_once_for_every_repository() {
    let dir = TempDir::new("service-place-confirm-root");
    let mut service = Service::open(&dir.0);
    let root = r"\\server\share";
    service.state.settings.github.clone_root = root.into();
    let host = windows_host();
    let local = r"C:\Code\traygent";
    let fs = fs(local);
    // A row whose clone is on this machine never gets that far.
    let row = started(EnvId::Local, local, Some(repo()));
    assert_eq!(service.network_folder(&row, &fs), None);
    assert!(service.prepare_launch(&row, &host, &fs, "n").is_ok());
    // Nor does one whose drive is not connected: that start is refused.
    let gone = started(EnvId::Local, r"V:\traygent", Some(repo()));
    let unplugged = FakeFs::with(&[CLAUDE_EXE, GIT]).drive('V', DriveKind::Missing);
    assert_eq!(service.network_folder(&gone, &unplugged), None);
    assert!(service
        .prepare_launch(&gone, &host, &unplugged, "n")
        .is_err());

    let request = started(EnvId::Local, "", Some(repo()));
    assert_eq!(service.network_folder(&request, &fs).as_deref(), Some(root));
    let refused = service.prepare_launch(&request, &host, &fs, "n");
    assert_eq!(refused.unwrap_err(), UNCONFIRMED);
    assert!(!fs.looked_at(root));

    service.confirm_network_folder(root).unwrap();
    assert_eq!(service.network_folder(&request, &fs), None);
    let prepared = service.prepare_launch(&request, &host, &fs, "n").unwrap();
    assert_eq!(prepared.request.folder, r"\\server\share\fo0\traygent");
}

#[test]
fn nothing_is_asked_for_a_start_that_looks_at_no_other_machine() {
    let dir = TempDir::new("service-place-no-question");
    let mut service = Service::open(&dir.0);
    let fs = fs(REMOTE);
    for env in [EnvId::Docker, EnvId::Cloud] {
        let request = started(env, REMOTE, None);
        assert_eq!(service.network_folder(&request, &fs), None, "{env:?}");
    }
    let on_drive = LaunchRequest {
        dev_drive: Some('V'),
        ..started(EnvId::Local, REMOTE, Some(repo()))
    };
    assert_eq!(service.network_folder(&on_drive, &fs), None);
    assert!(!fs.looked_at(r"\\server"));
    // A folder on this machine is no network folder to remember.
    service.confirm_network_folder(r"C:\Code").unwrap();
    assert!(service.state.network_folders.is_empty());
}

#[test]
fn a_yes_that_cannot_be_saved_still_counts() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    service.confirm_network_folder(REMOTE).unwrap();
    let request = started(EnvId::Local, REMOTE, None);
    assert_eq!(service.network_folder(&request, &fs(REMOTE)), None);
}
