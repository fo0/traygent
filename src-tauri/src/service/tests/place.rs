//! Folders on another machine through the service (docs/SPEC.md → Launch rules): only a local
//! start in one asks the file system about it; every other step decides by the path alone.
use super::*;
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
fn network_folders_wsl_folders_and_mapped_drives_still_start() {
    let dir = TempDir::new("service-place-start");
    let service = Service::open(&dir.0);
    let wsl = [
        r"\\wsl.localhost\Ubuntu\home\max\shop",
        r"\\wsl$\Ubuntu\srv\shop",
    ];
    let mapped = r"Z:\team\shop";
    let local = [REMOTE, wsl[0], wsl[1], mapped].map(|folder| (EnvId::Local, folder));
    let docker = [wsl[0], wsl[1], mapped].map(|folder| (EnvId::Docker, folder));
    for (env, folder) in local.into_iter().chain(docker) {
        let request = started(env, folder, None);
        let prepared = service.prepare_launch(&request, &windows_host(), &fs(folder), "n");
        assert_eq!(prepared.unwrap().request.folder, folder, "{env:?}");
    }
}
