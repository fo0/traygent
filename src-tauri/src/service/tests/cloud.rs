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

const GIT: &str = r"C:\Program Files\Git\cmd\git.exe";

fn repo() -> crate::models::RepoRef {
    crate::models::RepoRef {
        owner: "fo0".into(),
        name: "traygent".into(),
    }
}

/// Git answering the one config read with `origin`; counts its calls.
struct FakeGit(&'static str, std::sync::Mutex<usize>);

impl crate::detect::Runner for FakeGit {
    fn run(
        &self,
        _: &str,
        _: &[&str],
    ) -> Result<crate::detect::RunOutput, crate::detect::RunError> {
        *self.1.lock().unwrap() += 1;
        Ok(crate::detect::RunOutput {
            success: true,
            stdout: self.0.into(),
        })
    }
}

/// The host CLI is resolved as for a local start and the plan is a local one's.
#[test]
fn a_cloud_start_is_prepared_with_the_host_cli_and_normalized_inputs() {
    let dir = TempDir::new("service-cloud-launch");
    let service = Service::open(&dir.0);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE]).dir(r"C:\Code\demo");
    let prepare = |request: &LaunchRequest| service.prepare_launch(request, &host, &fs, "abc");
    let mut started = cloud_request(AgentId::Claude, r"C:\Code\demo");
    started.repo = Some(repo());
    started.cloud = Some(inputs("  Fix the failing test ", Some("env-demo-1")));
    // A profile is not applied under Cloud: a named one is dropped, not refused.
    started.profile = Some("team".into());
    let prepared = prepare(&started).unwrap();
    assert_eq!(
        prepared.request.cloud,
        Some(inputs("Fix the failing test", None)),
        "trimmed, and the environment is Codex's"
    );
    assert_eq!(prepared.request.profile, None);
    assert_eq!(prepared.request.folder, r"C:\Code\demo");
    assert!(script(&prepared.plan).ends_with(&format!(
        "& '{CLAUDE_EXE}' '--cloud' 'Fix the failing test'"
    )));
    // Without a validated repository no cloud plan is built.
    assert_eq!(
        prepare(&cloud_request(AgentId::Claude, r"C:\Code\demo")).map(drop),
        Err("Cloud braucht ein GitHub-Repository.".into())
    );
    assert_eq!(
        prepare(&cloud_request(AgentId::Opencode, r"C:\Code\demo")).map(drop),
        Err("OpenCode kann in dieser Umgebung nicht starten.".into())
    );
    let mut ports = started.clone();
    ports.ports = vec!["3000".into()];
    assert_eq!(
        prepare(&ports).map(drop),
        Err(crate::ports::DOCKER_ONLY.into())
    );
    let mut broken = started.clone();
    broken.cloud = Some(inputs("say \"hi\"", None));
    assert_eq!(
        prepare(&broken).map(drop),
        Err("Der Prompt darf keine doppelten Anführungszeichen enthalten.".into())
    );
}

#[test]
fn a_plain_folder_gets_its_repository_from_the_origin_read() {
    let dir = TempDir::new("service-cloud-origin");
    let mut service = Service::open(&dir.0);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE, GIT]).dir(r"C:\Code\demo");
    let request = cloud_request(AgentId::Claude, r"C:\Code\demo\");
    let read = service
        .cloud_origin_read(&request, &host, &fs)
        .unwrap()
        .expect("a plain folder under Cloud is read");
    assert_eq!(
        (read.git.as_str(), read.folder.as_str()),
        (GIT, r"C:\Code\demo")
    );
    let git = FakeGit("git@github.com:fo0/traygent.git\n", Default::default());
    let started = LaunchRequest {
        repo: Some(read.run(&git).unwrap()),
        ..request.clone()
    };
    let prepared = service.prepare_launch(&started, &host, &fs, "abc").unwrap();
    assert_eq!(
        prepared.request.folder, r"C:\Code\demo",
        "the folder itself, no clone"
    );
    assert!(fs.created().is_empty());
    // The row keeps the validated repository and the inputs; ▶ sends both back.
    let recent = service.record_launch(&prepared.request, Utc::now());
    assert_eq!(recent.repo, Some(repo()));
    assert_eq!(recent.cloud, Some(inputs("Fix the failing test", None)));
    let restart = LaunchRequest {
        repo: recent.repo.clone(),
        cloud: recent.cloud.clone(),
        ..cloud_request(AgentId::Claude, &recent.folder)
    };
    assert_eq!(service.cloud_origin_read(&restart, &host, &fs), Ok(None));
    let again = service.prepare_launch(&restart, &host, &fs, "abc").unwrap();
    assert_eq!(again.plan, prepared.plan);
    let second = service.record_launch(&again.request, Utc::now());
    assert_eq!((second.id, second.starts), (recent.id, 2));
    // A stored row whose prompt broke on disk does not start.
    let mut tampered = restart.clone();
    tampered.cloud = Some(inputs("-rf", None));
    assert_eq!(
        service
            .prepare_launch(&tampered, &host, &fs, "abc")
            .map(drop),
        Err("Der Prompt darf nicht mit „-“ beginnen.".into())
    );
}

#[test]
fn the_origin_read_is_refused_before_git_wherever_git_cannot_help() {
    let service = Service::read_only("nur lesen");
    let host = windows_host();
    let fs = FakeFs::with(&[GIT])
        .dir(r"C:\Code\demo")
        .dir(r"\\nas\share\demo");
    let read = |request: &LaunchRequest| service.cloud_origin_read(request, &host, &fs);
    let plain = |agent| cloud_request(agent, r"C:\Code\demo");
    // No read for another environment, the repository form or a pair the launch refuses.
    assert_eq!(
        read(&request(AgentId::Claude, EnvId::Local, r"C:\Code\demo")),
        Ok(None)
    );
    assert_eq!(read(&plain(AgentId::Opencode)), Ok(None));
    let mut form = plain(AgentId::Claude);
    form.repo = Some(repo());
    form.folder = String::new();
    assert_eq!(read(&form), Ok(None));
    assert_eq!(
        read(&cloud_request(AgentId::Claude, r"\\nas\share\demo")),
        Err("Cloud braucht einen lokalen Ordner.".into())
    );
    assert_eq!(
        read(&cloud_request(AgentId::Claude, r"C:\Code\gone")),
        Err("Ordner nicht gefunden.".into())
    );
    assert_eq!(
        read(&cloud_request(AgentId::Claude, "demo")),
        Err("Bitte einen absoluten Ordnerpfad wählen.".into())
    );
    let mut empty = plain(AgentId::Claude);
    empty.cloud = None;
    assert_eq!(read(&empty), Err("Prompt fehlt".into()));
    let mut id = plain(AgentId::Codex);
    id.cloud = Some(inputs("", Some("-x")));
    assert_eq!(
        read(&id),
        Err("Die ID des Cloud-Environments ist ungültig.".into())
    );
    let no_git = FakeFs::default().dir(r"C:\Code\demo");
    assert_eq!(
        service.cloud_origin_read(&plain(AgentId::Claude), &host, &no_git),
        Err("Git ist nicht installiert.".into())
    );
    // A folder that is no GitHub clone is refused by the read itself, in one call.
    let git = FakeGit("../elsewhere\n", Default::default());
    let read = read(&plain(AgentId::Claude)).unwrap().unwrap();
    assert_eq!(
        read.run(&git),
        Err("Cloud braucht ein GitHub-Repository.".into())
    );
    assert_eq!(*git.1.lock().unwrap(), 1);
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
fn a_restored_row_keeps_cloud_inputs_on_cloud_rows_only() {
    let dir = TempDir::new("service-cloud-restore");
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
    // What is restored is what the row's agent takes.
    let mut switched = recent.clone();
    switched.agent = AgentId::Antigravity;
    let restored = service.restore_recent(switched).unwrap().recents;
    let row = restored
        .iter()
        .find(|row| row.agent == AgentId::Antigravity);
    assert_eq!(row.unwrap().cloud, Some(inputs("", None)));
}

/// „Bearbeiten …“ of the row `id` with everything but agent, environment and cloud inputs
/// at its default.
fn edit(
    service: &mut Service,
    id: &str,
    agent: AgentId,
    env: EnvId,
    cloud: Option<CloudStart>,
) -> Result<RecentSession, String> {
    let options = LaunchOptions::default();
    let snapshot = service.update_recent(
        id,
        agent,
        env,
        options,
        Vec::new(),
        None,
        false,
        false,
        cloud,
    )?;
    let id = recents::recent_id(r"C:\c", agent, env);
    Ok(snapshot
        .recents
        .into_iter()
        .find(|row| row.id == id)
        .unwrap())
}

#[test]
fn no_edit_moves_a_row_into_or_out_of_cloud() {
    let dir = TempDir::new("service-cloud-sides");
    let mut service = Service::open(&dir.0);
    let cloud = service.record_launch(&cloud_request(AgentId::Codex, r"C:\c"), Utc::now());
    let local = service.record_launch(&request(AgentId::Codex, EnvId::Local, r"C:\c"), Utc::now());
    let before = service.snapshot().recents;
    for env in [EnvId::Local, EnvId::Docker] {
        assert_eq!(
            edit(&mut service, &cloud.id, AgentId::Codex, env, None),
            Err("Ein Cloud-Workspace kann die Umgebung nicht wechseln.".into())
        );
        assert_eq!(
            edit(
                &mut service,
                &cloud.id,
                AgentId::Codex,
                env,
                cloud.cloud.clone()
            ),
            Err(crate::service::FROM_CLOUD.into())
        );
    }
    for inputs in [None, Some(inputs("Fix it", None))] {
        assert_eq!(
            edit(
                &mut service,
                &local.id,
                AgentId::Codex,
                EnvId::Cloud,
                inputs
            ),
            Err("Ein Workspace kann nicht nachträglich auf Cloud umgestellt werden.".into())
        );
    }
    assert_eq!(
        service.snapshot().recents,
        before,
        "a refused edit changes nothing"
    );
    // Outside Cloud the inputs of an edit are ignored.
    let edited = edit(
        &mut service,
        &local.id,
        AgentId::Codex,
        EnvId::Local,
        Some(inputs("Fix it", Some("e1"))),
    );
    assert_eq!(edited.unwrap().cloud, None);
}

#[test]
fn an_edit_replaces_a_cloud_rows_inputs_after_validation() {
    let dir = TempDir::new("service-cloud-edit");
    let mut service = Service::open(&dir.0);
    let row = service.record_launch(&cloud_request(AgentId::Codex, r"C:\c"), Utc::now());
    let mut codex = |cloud| edit(&mut service, &row.id, AgentId::Codex, EnvId::Cloud, cloud);
    // An edit without inputs keeps the row's own.
    assert_eq!(codex(None).unwrap().cloud, row.cloud);
    let replaced = codex(Some(inputs("  Write the docs ", Some(" env-2 ")))).unwrap();
    assert_eq!(
        replaced.cloud,
        Some(inputs("Write the docs", Some("env-2")))
    );
    assert_eq!(
        (replaced.starts, &replaced.last_started_at),
        (row.starts, &row.last_started_at)
    );
    // „Standard“ and no prompt are valid for Codex.
    assert_eq!(
        codex(Some(inputs("", None))).unwrap().cloud,
        Some(inputs("", None))
    );
    for (broken, error) in [
        (
            inputs("a\nb", None),
            "Der Prompt darf keine Zeilenumbrüche oder Steuerzeichen enthalten.",
        ),
        (
            inputs("say \"hi\"", None),
            "Der Prompt darf keine doppelten Anführungszeichen enthalten.",
        ),
        (
            inputs("-x", None),
            "Der Prompt darf nicht mit „-“ beginnen.",
        ),
        (
            inputs("x", Some("a b")),
            "Die ID des Cloud-Environments ist ungültig.",
        ),
    ] {
        assert_eq!(codex(Some(broken)), Err(error.into()));
    }
    assert_eq!(
        Service::open(&dir.0).snapshot().recents[0].cloud,
        Some(inputs("", None)),
        "the last valid edit is what is saved"
    );
}

#[test]
fn an_agent_switch_on_a_cloud_row_keeps_what_the_agent_takes() {
    let dir = TempDir::new("service-cloud-switch");
    let mut service = Service::open(&dir.0);
    let row = service.record_launch(&cloud_request(AgentId::Codex, r"C:\c"), Utc::now());
    // Away from Codex the environment goes; the prompt stays for Claude Code.
    let claude = edit(&mut service, &row.id, AgentId::Claude, EnvId::Cloud, None).unwrap();
    assert_eq!(claude.cloud, Some(inputs("Fix the failing test", None)));
    assert_eq!(
        service.snapshot().recents.len(),
        1,
        "the row moved, no second one"
    );
    // Antigravity takes neither prompt nor environment.
    let agy = edit(
        &mut service,
        &claude.id,
        AgentId::Antigravity,
        EnvId::Cloud,
        None,
    )
    .unwrap();
    assert_eq!(agy.cloud, Some(inputs("", None)));
    // Claude Code only for a row with a prompt — or an edit that brings one.
    assert_eq!(
        edit(&mut service, &agy.id, AgentId::Claude, EnvId::Cloud, None),
        Err("Prompt fehlt".into())
    );
    assert_eq!(
        edit(
            &mut service,
            &agy.id,
            AgentId::Claude,
            EnvId::Cloud,
            Some(inputs(" ", None))
        ),
        Err("Prompt fehlt".into())
    );
    assert_eq!(
        edit(&mut service, &agy.id, AgentId::Opencode, EnvId::Cloud, None),
        Err("OpenCode kann in dieser Umgebung nicht starten.".into())
    );
    let back = edit(
        &mut service,
        &agy.id,
        AgentId::Claude,
        EnvId::Cloud,
        Some(inputs("Fix it", Some("env-demo-1"))),
    );
    assert_eq!(back.unwrap().cloud, Some(inputs("Fix it", None)));
}
