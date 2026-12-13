//! Cloud through the service (ADR-0018): what a prepared start, a recorded and an edited
//! recent keep of the cloud inputs, and what a cloud session shares with a local one.
use super::*;
use crate::models::{AgentUpdateState, AgentUpdateStatus, CloudStart};

fn inputs(prompt: &str, environment: Option<&str>) -> CloudStart {
    CloudStart {
        prompt: prompt.into(),
        environment: environment.map(str::to_string),
    }
}

fn cloud_request(agent: AgentId, folder: &str) -> LaunchRequest {
    LaunchRequest {
        cloud: Some(inputs("Fix the failing test", Some("env-demo-1"))),
        ..request(agent, EnvId::Cloud, folder)
    }
}

/// The host CLI is resolved as for a local start; only the plan is still missing.
#[test]
fn a_cloud_start_reaches_the_planner_with_the_host_cli() {
    let dir = TempDir::new("service-cloud-launch");
    let service = Service::open(&dir.0);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE, WT]).dir(r"C:\Code\demo");
    let prepare = |request: &LaunchRequest| {
        let prepared = service.prepare_launch(request, &host, &fs, "abc");
        prepared.map(|_| ())
    };
    assert_eq!(
        prepare(&cloud_request(AgentId::Claude, r"C:\Code\demo")),
        Err(launch::CLOUD_SOON.into())
    );
    // A profile is not applied under Cloud: a named one is dropped, not refused.
    let mut profiled = cloud_request(AgentId::Claude, r"C:\Code\demo");
    profiled.profile = Some("team".into());
    assert_eq!(prepare(&profiled), Err(launch::CLOUD_SOON.into()));
    assert_eq!(
        prepare(&cloud_request(AgentId::Opencode, r"C:\Code\demo")),
        Err("OpenCode kann in dieser Umgebung nicht starten.".into())
    );
    let mut ports = cloud_request(AgentId::Claude, r"C:\Code\demo");
    ports.ports = vec!["3000".into()];
    assert_eq!(prepare(&ports), Err(crate::ports::DOCKER_ONLY.into()));
}

#[test]
fn a_cloud_start_is_refused_while_the_host_cli_updates() {
    let mut service = Service::read_only("nur lesen");
    let status = |docker_only| AgentUpdateStatus {
        docker_only,
        ..crate::agent_updates::status(
            AgentId::Claude,
            AgentUpdateState::Running,
            "2026-12-13T08:00:00Z".parse().unwrap(),
        )
    };
    assert!(!service.agent_updating_in(AgentId::Claude, EnvId::Cloud));
    service.set_agent_update(status(false));
    assert!(service.agent_updating_in(AgentId::Claude, EnvId::Cloud));
    assert!(!service.agent_updating_in(AgentId::Codex, EnvId::Cloud));
    let fs = FakeFs::with(&[CLAUDE_EXE]).dir(r"C:\x");
    let refused = service.prepare_launch(
        &cloud_request(AgentId::Claude, r"C:\x"),
        &windows_host(),
        &fs,
        "n",
    );
    assert_eq!(
        refused.map(|_| ()),
        Err("Claude Code wird gerade aktualisiert.".into())
    );
    // A run on the Docker tools volume alone leaves the host CLI as it is.
    service.set_agent_update(status(true));
    assert!(!service.agent_updating_in(AgentId::Claude, EnvId::Cloud));
}

#[test]
fn a_recorded_cloud_start_keeps_its_inputs_and_no_docker_fields() {
    let dir = TempDir::new("service-cloud-record");
    let mut service = Service::open(&dir.0);
    let mut started = cloud_request(AgentId::Codex, r"C:\a");
    started.docker_socket = true;
    started.profile = Some("team".into());
    let recent = service.record_launch(&started, Utc::now());
    assert_eq!(recent.env, EnvId::Cloud);
    assert_eq!(
        recent.cloud,
        Some(inputs("Fix the failing test", Some("env-demo-1")))
    );
    assert!(!recent.docker_socket && recent.ports.is_empty());
    assert_eq!(recent.profile, None);
    assert_eq!(
        Service::open(&dir.0).snapshot().recents[0].cloud,
        recent.cloud
    );
    // Any other environment stores none, whatever the request carried.
    let mut local = cloud_request(AgentId::Codex, r"C:\b");
    local.env = EnvId::Local;
    assert_eq!(service.record_launch(&local, Utc::now()).cloud, None);
}

#[test]
fn restore_and_edit_keep_cloud_inputs_on_cloud_rows_only() {
    let dir = TempDir::new("service-cloud-edit");
    let mut service = Service::open(&dir.0);
    let recent = service.record_launch(&cloud_request(AgentId::Codex, r"C:\a"), Utc::now());
    service.remove_recent(&recent.id).unwrap();
    let restored = service.restore_recent(recent.clone()).unwrap();
    assert_eq!(restored.recents[0].cloud, recent.cloud);
    let mut tampered = recent.clone();
    tampered.env = EnvId::Local;
    service.remove_recent(&recent.id).unwrap();
    let restored = service.restore_recent(tampered).unwrap();
    assert_eq!(restored.recents[0].cloud, None);
    let cloud = service.record_launch(&cloud_request(AgentId::Codex, r"C:\c"), Utc::now());
    let mut edit = |env: EnvId| {
        let id = recents::recent_id(r"C:\c", AgentId::Codex, cloud.env);
        let options = LaunchOptions::default();
        let snapshot = service.update_recent(
            &id,
            AgentId::Codex,
            env,
            options,
            Vec::new(),
            None,
            false,
            false,
        );
        let rows = snapshot.unwrap().recents;
        rows.into_iter().find(|row| row.folder == r"C:\c").unwrap()
    };
    // An edit that keeps the environment keeps the inputs; one that leaves Cloud drops them.
    assert_eq!(edit(EnvId::Cloud).cloud, cloud.cloud);
    let moved = edit(EnvId::Local);
    assert_eq!((moved.env, moved.cloud), (EnvId::Local, None));
}
