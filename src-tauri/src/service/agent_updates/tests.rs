use super::*;
use crate::detect::{Candidate, Detection};
use crate::models::{
    AgentDockerUpdate, AppSettings, EnvId, LaunchOptions, LaunchRequest, PerAgent, ProbeState,
    SessionMode,
};
use crate::service::{initial_statuses, DetectionEnd};
use crate::testing::{windows_host, FakeFs, TempDir};
use std::time::Duration;

const CLAUDE_EXE: &str = r"C:\Users\max\.local\bin\claude.exe";
const CODEX_CMD: &str = r"C:\Users\max\AppData\Roaming\npm\codex.cmd";
const DOCKER: &str = r"C:\Program Files\Docker\Docker\resources\bin\docker.exe";
const FOLDER: &str = r"C:\Code\demo";

fn status(agent: AgentId, state: AgentUpdateState) -> AgentUpdateStatus {
    let now = "2026-11-10T08:00:00Z".parse().unwrap();
    agent_updates::status(agent, state, now)
}

/// A finished detection with Claude (exe) and Codex (npm shim) ready, OpenCode missing.
fn detected(service: &mut Service) {
    detected_with(
        service,
        PerAgent {
            claude: Some(Candidate {
                path: CLAUDE_EXE.into(),
                shim: false,
            }),
            opencode: None,
            codex: Some(Candidate {
                path: CODEX_CMD.into(),
                shim: true,
            }),
            antigravity: None,
        },
    );
}

fn detected_with(service: &mut Service, clis: PerAgent<Option<Candidate>>) {
    let (agents, environments) = initial_statuses();
    assert!(service.begin_detection());
    service.finish_detection(Some(Detection {
        agents,
        environments,
        clis,
        docker: Some(DOCKER.into()),
        antigravity_models: None,
        checked_at: "2026-11-10T07:59:00Z".into(),
    }));
}

fn request(agent: AgentId, env: EnvId) -> LaunchRequest {
    LaunchRequest {
        agent,
        env,
        folder: FOLDER.into(),
        repo: None,
        options: LaunchOptions::default(),
        session: SessionMode::New,
        profile: None,
        keep_agent_model: false,
        docker_socket: false,
        ports: Vec::new(),
        cloud: None,
        dev_drive: None,
    }
}

#[test]
fn a_second_run_does_not_begin_while_one_is_in_progress() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    detected(&mut service);
    let revision = service.snapshot().revision;
    assert!(service.begin_agent_updates());
    assert!(service.snapshot().revision > revision);
    assert!(!service.begin_agent_updates());
    assert_eq!(service.start_agent_updates(), Err(UPDATE_RUNNING.into()));
    assert_eq!(UPDATE_RUNNING, "Agenten werden bereits aktualisiert.");
    service.finish_agent_updates(Instant::now());
    assert!(service.begin_agent_updates());
}

#[test]
fn a_run_targets_the_ready_local_clis_of_a_finished_detection() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    // Before the first detection and while one runs there is nothing to update yet.
    assert_eq!(service.agent_update_targets(), None);
    assert_eq!(service.start_agent_updates(), Err(UPDATE_DETECTING.into()));
    assert!(
        service.begin_agent_updates(),
        "the refused start began no run"
    );
    service.finish_agent_updates(Instant::now());
    detected(&mut service);
    let targets = service.start_agent_updates().unwrap();
    let found: Vec<_> = targets
        .iter()
        .map(|target| {
            let cli = target.local.as_ref().unwrap();
            (
                target.agent,
                cli.path.as_str(),
                cli.shim,
                target.docker.is_some(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (AgentId::Claude, CLAUDE_EXE, false, false),
            (AgentId::Codex, CODEX_CMD, true, false)
        ]
    );
    service.finish_agent_updates(Instant::now());
    assert!(service.begin_detection());
    assert_eq!(service.agent_update_targets(), None);
}

#[test]
fn statuses_reach_the_snapshot_in_catalog_order_and_bump_the_revision() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    assert!(service.snapshot().agent_updates.is_empty());
    assert!(service.begin_agent_updates());
    let revision = service.snapshot().revision;
    service.set_agent_update(status(AgentId::Codex, AgentUpdateState::Running));
    assert_eq!(service.snapshot().revision, revision + 1);
    service.set_agent_update(status(AgentId::Claude, AgentUpdateState::InUse));
    let listed = |service: &Service| -> Vec<_> {
        let statuses = service.snapshot().agent_updates;
        statuses.iter().map(|s| (s.agent, s.state)).collect()
    };
    assert_eq!(
        listed(&service),
        [
            (AgentId::Claude, AgentUpdateState::InUse),
            (AgentId::Codex, AgentUpdateState::Running)
        ]
    );
    assert!(service.agent_updating(AgentId::Codex));
    assert!(!service.agent_updating(AgentId::Claude));
    assert!(!service.agent_updating(AgentId::Opencode));
    service.set_agent_update(status(AgentId::Codex, AgentUpdateState::Current));
    assert!(!service.agent_updating(AgentId::Codex));
    assert_eq!(listed(&service)[1].1, AgentUpdateState::Current);
}

#[test]
fn a_run_that_died_leaves_no_agent_running() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    assert!(service.begin_agent_updates());
    service.set_agent_update(status(AgentId::Claude, AgentUpdateState::Updated));
    service.set_agent_update(status(AgentId::Codex, AgentUpdateState::Running));
    let revision = service.snapshot().revision;
    service.finish_agent_updates(Instant::now());
    let snapshot = service.snapshot();
    assert!(snapshot.revision > revision);
    let states: Vec<_> = snapshot.agent_updates.iter().map(|s| s.state).collect();
    assert_eq!(
        states,
        [AgentUpdateState::Updated, AgentUpdateState::Failed]
    );
    assert!(!service.agent_updating(AgentId::Codex));
    assert!(service.begin_agent_updates());
}

#[test]
fn a_local_start_is_refused_only_while_its_agent_updates() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    detected(&mut service);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE, CODEX_CMD, DOCKER]).dir(FOLDER);
    let launch = |service: &Service, agent, env| {
        service
            .prepare_launch(&request(agent, env), &host, &fs, "abc")
            .map(|_| ())
    };
    assert!(service.begin_agent_updates());
    service.set_agent_update(status(AgentId::Claude, AgentUpdateState::Running));
    assert_eq!(
        launch(&service, AgentId::Claude, EnvId::Local),
        Err("Claude Code wird gerade aktualisiert.".into())
    );
    // Docker runs its own CLI from a volume; another agent's local CLI is untouched.
    assert_eq!(launch(&service, AgentId::Claude, EnvId::Docker), Ok(()));
    assert_eq!(launch(&service, AgentId::Codex, EnvId::Local), Ok(()));
    service.set_agent_update(status(AgentId::Claude, AgentUpdateState::Updated));
    assert_eq!(launch(&service, AgentId::Claude, EnvId::Local), Ok(()));
    service.set_agent_update(status(AgentId::Codex, AgentUpdateState::InUse));
    assert_eq!(launch(&service, AgentId::Codex, EnvId::Local), Ok(()));
}

#[test]
fn the_schedule_follows_the_setting_the_start_and_the_last_run() {
    let dir = TempDir::new("service-agent-updates");
    // A state file from before the setting loads with it off.
    std::fs::write(
        dir.0.join("state.json"),
        r#"{"version":1,"settings":{"terminal":"console"}}"#,
    )
    .unwrap();
    let mut service = Service::open(&dir.0);
    assert!(!service.settings().agent_updates);
    let started = Instant::now();
    let after = |duration: Duration| started + duration;
    let late = after(agent_updates::INTERVAL * 3);
    assert!(!service.agent_updates_due(started, late));
    let on = AppSettings {
        agent_updates: true,
        ..service.settings().clone()
    };
    assert!(
        service
            .save_settings(on)
            .unwrap()
            .snapshot
            .settings
            .agent_updates
    );
    assert!(Service::open(&dir.0).settings().agent_updates);
    assert!(!service.agent_updates_due(started, started));
    assert!(service.agent_updates_due(started, after(agent_updates::STARTUP_DELAY)));
    // Not while a run is in progress, then four hours after it ended.
    assert!(service.begin_agent_updates());
    assert!(!service.agent_updates_due(started, late));
    let ended = after(Duration::from_secs(300));
    service.finish_agent_updates(ended);
    assert!(!service.agent_updates_due(started, ended + Duration::from_secs(3600)));
    assert!(service.agent_updates_due(started, ended + agent_updates::INTERVAL));
}

/// A service with the setting on and a finished detection that found no local CLI.
fn without_local_clis(dir: &TempDir) -> Service {
    let mut service = Service::open(&dir.0);
    let on = AppSettings {
        agent_updates: true,
        ..service.settings().clone()
    };
    service.save_settings(on).unwrap();
    detected_with(&mut service, PerAgent::default());
    service
}

#[test]
fn a_run_without_a_local_cli_is_refused_and_begins_nothing() {
    let dir = TempDir::new("service-agent-updates-empty");
    let mut service = without_local_clis(&dir);
    let revision = service.snapshot().revision;
    assert_eq!(service.start_agent_updates(), Err(NO_LOCAL_AGENT.into()));
    assert_eq!(NO_LOCAL_AGENT, "Kein Agent installiert.");
    assert!(!service.snapshot().agent_updates_running);
    assert_eq!(service.snapshot().revision, revision);
    assert!(
        service.begin_agent_updates(),
        "the refused start set no run flag"
    );
}

#[test]
fn the_schedule_waits_an_interval_after_finding_no_local_cli() {
    let dir = TempDir::new("service-agent-updates-schedule-empty");
    let mut service = without_local_clis(&dir);
    let started = Instant::now();
    let first = started + agent_updates::STARTUP_DELAY;
    assert!(service.agent_updates_due(started, first));
    assert_eq!(service.start_scheduled_agent_updates(first), None);
    assert!(!service.snapshot().agent_updates_running);
    // No retry every tick: the next try is an interval after the empty one.
    let tick = first + agent_updates::TICK;
    assert!(!service.agent_updates_due(started, tick));
    assert!(!service.agent_updates_due(started, first + Duration::from_secs(3600)));
    assert!(service.agent_updates_due(started, first + agent_updates::INTERVAL));
}

#[test]
fn the_schedule_retries_on_the_next_tick_while_the_clis_are_not_known() {
    let dir = TempDir::new("service-agent-updates-schedule-detecting");
    let mut service = Service::open(&dir.0);
    let on = AppSettings {
        agent_updates: true,
        ..service.settings().clone()
    };
    service.save_settings(on).unwrap();
    let started = Instant::now();
    let first = started + agent_updates::STARTUP_DELAY;
    assert_eq!(service.start_scheduled_agent_updates(first), None);
    assert!(service.agent_updates_due(started, first + agent_updates::TICK));
    detected(&mut service);
    let targets = service.start_scheduled_agent_updates(first).unwrap();
    assert_eq!(targets.len(), 2);
    assert!(service.snapshot().agent_updates_running);
    assert_eq!(service.start_scheduled_agent_updates(first), None);
}

#[test]
fn the_snapshot_shows_a_run_in_progress() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    detected(&mut service);
    assert!(!service.snapshot().agent_updates_running);
    service.start_agent_updates().unwrap();
    assert!(service.snapshot().agent_updates_running);
    service.finish_agent_updates(Instant::now());
    assert!(!service.snapshot().agent_updates_running);
}

#[test]
fn a_run_whose_thread_never_started_does_not_reset_the_schedule() {
    let dir = TempDir::new("service-agent-updates-abort");
    let mut service = Service::open(&dir.0);
    let on = AppSettings {
        agent_updates: true,
        ..service.settings().clone()
    };
    service.save_settings(on).unwrap();
    detected(&mut service);
    let started = Instant::now();
    let first = started + agent_updates::STARTUP_DELAY;
    service.start_agent_updates().unwrap();
    let revision = service.snapshot().revision;
    service.abort_agent_updates();
    let snapshot = service.snapshot();
    assert!(snapshot.revision > revision);
    assert!(!snapshot.agent_updates_running);
    assert!(
        service.agent_updates_due(started, first),
        "no last run recorded"
    );
    assert!(service.start_agent_updates().is_ok());
}

#[test]
fn a_detection_follows_every_run() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    detected(&mut service);
    // None running: one begins and the caller starts its thread.
    assert!(service.begin_or_rerun_detection());
    assert!(service.snapshot().detecting);
    // One running (it may have probed a CLI mid-replace): it is marked stale and reruns.
    assert!(!service.begin_or_rerun_detection());
    assert_eq!(service.finish_detection(None), DetectionEnd::Rerun);
    assert!(service.snapshot().detecting);
    assert!(matches!(
        service.finish_detection(None),
        DetectionEnd::Finished(_)
    ));
    assert!(!service.snapshot().detecting);
}

#[test]
fn docker_tools_volumes_join_targets_with_or_without_local_clis() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    let (mut agents, mut environments) = initial_statuses();
    for env in &mut environments {
        if env.env == EnvId::Docker {
            env.state = ProbeState::Ready;
        }
    }
    for agent in &mut agents {
        if agent.env != EnvId::Docker {
            continue;
        }
        agent.state = ProbeState::Ready;
        agent.detail = match agent.agent {
            // Volume exists (already pulled).
            AgentId::Claude => None,
            // Volume exists, image not pulled yet — still a valid tools volume!
            AgentId::Codex => Some("Image wird beim ersten Start geladen".into()),
            // No volume yet: must not be targeted.
            AgentId::Opencode => Some("CLI wird beim ersten Start installiert".into()),
            AgentId::Antigravity => Some("Image und CLI werden beim ersten Start geladen".into()),
        };
    }
    assert!(service.begin_detection());
    service.finish_detection(Some(Detection {
        agents,
        environments,
        // Only Claude has a local CLI; Codex is Docker-only.
        clis: PerAgent {
            claude: Some(crate::detect::Candidate {
                path: CLAUDE_EXE.into(),
                shim: false,
            }),
            opencode: None,
            codex: None,
            antigravity: None,
        },
        docker: Some(DOCKER.into()),
        antigravity_models: None,
        checked_at: "2026-11-10T07:59:00Z".into(),
    }));

    let targets = service.start_agent_updates().unwrap();
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].agent, AgentId::Claude);
    assert!(targets[0].local.is_some());
    assert!(targets[0].docker.is_some());
    assert_eq!(targets[1].agent, AgentId::Codex);
    assert!(targets[1].local.is_none());
    assert_eq!(
        targets[1].docker.as_ref().map(|d| d.docker.as_str()),
        Some(DOCKER)
    );
    // Docker-only running status does not block local launches and fails cleanly on crash.
    service.set_agent_update(agent_updates::running_status(
        &targets[1],
        "2026-11-10T08:00:00Z".parse().unwrap(),
    ));
    assert!(!service.agent_updating(AgentId::Codex));
    service.finish_agent_updates(Instant::now());
    let codex = service
        .snapshot()
        .agent_updates
        .into_iter()
        .find(|s| s.agent == AgentId::Codex)
        .unwrap();
    assert_eq!(codex.state, AgentUpdateState::Failed);
    assert_eq!(
        codex.docker,
        Some(AgentDockerUpdate {
            state: AgentUpdateState::Failed,
            version: None,
            from: None,
            by: None,
        })
    );
}

#[test]
fn a_docker_start_is_refused_while_its_docker_volume_updates() {
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    detected(&mut service);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE, CODEX_CMD, DOCKER]).dir(FOLDER);
    let prepare = |service: &Service, agent, env| {
        service
            .prepare_launch(&request(agent, env), &host, &fs, "abc")
            .map(|_| ())
    };
    let confirm = |service: &Service, agent, env| service.confirm_launch(&request(agent, env));

    assert!(service.begin_agent_updates());

    // Docker-only update running: Docker start refused in both prepare and confirm,
    // local start still allowed, other agents untouched.
    let docker_running = AgentUpdateStatus {
        docker_only: true,
        docker: Some(AgentDockerUpdate {
            state: AgentUpdateState::Running,
            version: None,
            from: None,
            by: None,
        }),
        ..status(AgentId::Claude, AgentUpdateState::Running)
    };
    service.set_agent_update(docker_running);
    assert!(service.agent_docker_updating(AgentId::Claude));
    assert!(!service.agent_updating(AgentId::Claude));
    assert_eq!(
        prepare(&service, AgentId::Claude, EnvId::Docker),
        Err("Claude Code wird gerade aktualisiert.".into())
    );
    assert_eq!(
        confirm(&service, AgentId::Claude, EnvId::Docker),
        Err("Claude Code wird gerade aktualisiert.".into())
    );
    assert_eq!(prepare(&service, AgentId::Claude, EnvId::Local), Ok(()));
    assert_eq!(confirm(&service, AgentId::Claude, EnvId::Local), Ok(()));
    assert_eq!(prepare(&service, AgentId::Codex, EnvId::Docker), Ok(()));

    // Combined local + Docker running: both local and Docker starts refused.
    let both_running = AgentUpdateStatus {
        docker: Some(AgentDockerUpdate {
            state: AgentUpdateState::Running,
            version: None,
            from: None,
            by: None,
        }),
        ..status(AgentId::Claude, AgentUpdateState::Running)
    };
    service.set_agent_update(both_running);
    assert!(service.agent_updating(AgentId::Claude));
    assert!(service.agent_docker_updating(AgentId::Claude));
    assert_eq!(
        prepare(&service, AgentId::Claude, EnvId::Local),
        Err("Claude Code wird gerade aktualisiert.".into())
    );
    assert_eq!(
        prepare(&service, AgentId::Claude, EnvId::Docker),
        Err("Claude Code wird gerade aktualisiert.".into())
    );

    // Once finished, Docker start is allowed again.
    let done = AgentUpdateStatus {
        docker: Some(AgentDockerUpdate {
            state: AgentUpdateState::Updated,
            version: Some("2.1.2".into()),
            from: Some("2.1.1".into()),
            by: None,
        }),
        ..status(AgentId::Claude, AgentUpdateState::Current)
    };
    service.set_agent_update(done);
    assert!(!service.agent_docker_updating(AgentId::Claude));
    assert_eq!(prepare(&service, AgentId::Claude, EnvId::Docker), Ok(()));
    assert_eq!(confirm(&service, AgentId::Claude, EnvId::Docker), Ok(()));
}
