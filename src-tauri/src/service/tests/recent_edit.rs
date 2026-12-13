//! „Bearbeiten …“ of a „Workspaces“ row through the service.
use super::*;

fn bypass(model: &str) -> LaunchOptions {
    LaunchOptions {
        model: model.into(),
        permission: PermissionId::Bypass,
        ..LaunchOptions::default()
    }
}

#[test]
fn an_edited_recent_keeps_its_place_time_and_count_and_is_saved() {
    let dir = TempDir::new("service-recents-edit");
    let mut service = Service::open(&dir.0);
    let older = service.record_launch(
        &request(AgentId::Claude, EnvId::Docker, r"C:\a"),
        "2026-11-03T08:00:00Z".parse().unwrap(),
    );
    let newer = service.record_launch(
        &request(AgentId::Claude, EnvId::Local, r"C:\b"),
        "2026-11-03T09:00:00Z".parse().unwrap(),
    );
    let before = service.snapshot().revision;
    let snapshot = service
        .update_recent(
            &older.id,
            AgentId::Claude,
            EnvId::Docker,
            bypass(" opus "),
            vec![" 3000 ".into()],
            None,
            false,
            false,
            None,
        )
        .unwrap();
    assert!(snapshot.revision > before);
    let ids: Vec<_> = snapshot.recents.iter().map(|r| r.id.clone()).collect();
    assert_eq!(ids, [newer.id, older.id.clone()], "the order stays");
    let edited = &snapshot.recents[1];
    assert_eq!(edited.options, bypass("opus"), "stored normalized");
    assert_eq!(edited.ports, ["127.0.0.1:3000:3000"]);
    assert_eq!(edited.last_started_at, older.last_started_at);
    assert_eq!(edited.starts, older.starts);
    assert_eq!(Service::open(&dir.0).snapshot().recents, snapshot.recents);
}

#[test]
fn an_invalid_edit_or_a_gone_entry_changes_nothing() {
    let dir = TempDir::new("service-recents-edit-invalid");
    let mut service = Service::open(&dir.0);
    let local = service.record_launch(&request(AgentId::Claude, EnvId::Local, r"C:\a"), Utc::now());
    let before = service.snapshot().recents;
    assert_eq!(
        service.update_recent(
            &local.id,
            AgentId::Claude,
            EnvId::Local,
            LaunchOptions::default(),
            vec!["3000".into()],
            None,
            false,
            false,
            None
        ),
        Err(crate::ports::DOCKER_ONLY.into())
    );
    assert!(service
        .update_recent(
            &local.id,
            AgentId::Claude,
            EnvId::Local,
            bypass("-p"),
            Vec::new(),
            None,
            false,
            false,
            None
        )
        .is_err());
    let quoted = LaunchOptions {
        extra_args: "\"x\"".into(),
        ..LaunchOptions::default()
    };
    assert!(service
        .update_recent(
            &local.id,
            AgentId::Claude,
            EnvId::Local,
            quoted,
            Vec::new(),
            None,
            false,
            false,
            None
        )
        .is_err());
    assert_eq!(
        service.update_recent(
            "unknown",
            AgentId::Claude,
            EnvId::Local,
            LaunchOptions::default(),
            Vec::new(),
            None,
            false,
            false,
            None
        ),
        Err(RECENT_GONE.into())
    );
    assert_eq!(service.snapshot().recents, before);
    assert_eq!(Service::open(&dir.0).snapshot().recents, before);
}

/// A service whose Claude Code has the profile „Team“.
fn with_team(dir: &TempDir) -> Service {
    let mut service = Service::open(&dir.0);
    let mut settings = crate::models::AppSettings::default();
    settings.profiles.claude = vec![crate::models::AgentProfile {
        id: "team".into(),
        label: "Team".into(),
        icon: None,
    }];
    service.save_settings(settings).unwrap();
    service
}

#[test]
fn an_edit_stores_the_profile_normalized_like_a_start() {
    let dir = TempDir::new("service-recents-edit-profile");
    let mut service = with_team(&dir);
    let local = service.record_launch(&request(AgentId::Claude, EnvId::Local, r"C:\a"), Utc::now());
    let edit = |service: &mut Service, profile: Option<&str>| {
        let snapshot = service
            .update_recent(
                &local.id,
                AgentId::Claude,
                EnvId::Local,
                LaunchOptions::default(),
                Vec::new(),
                profile.map(Into::into),
                false,
                false,
                None,
            )
            .unwrap();
        snapshot.recents[0].profile.clone()
    };
    assert_eq!(edit(&mut service, Some(" team ")).as_deref(), Some("team"));
    assert_eq!(
        Service::open(&dir.0).snapshot().recents[0]
            .profile
            .as_deref(),
        Some("team"),
        "saved"
    );
    for standard in [None, Some(""), Some("  "), Some("default")] {
        edit(&mut service, Some("team"));
        assert_eq!(edit(&mut service, standard), None, "{standard:?}");
    }
    let docker = service.record_launch(
        &request(AgentId::Claude, EnvId::Docker, r"C:\b"),
        Utc::now(),
    );
    let snapshot = service
        .update_recent(
            &docker.id,
            AgentId::Claude,
            EnvId::Docker,
            LaunchOptions::default(),
            Vec::new(),
            Some("team".into()),
            false,
            false,
            None,
        )
        .unwrap();
    let edited = snapshot.recents.iter().find(|r| r.id == docker.id).unwrap();
    assert_eq!(edited.profile.as_deref(), Some("team"));
}

#[test]
fn an_unlisted_profile_is_refused_and_changes_nothing() {
    let dir = TempDir::new("service-recents-edit-profile-unknown");
    let mut service = with_team(&dir);
    let claude =
        service.record_launch(&request(AgentId::Claude, EnvId::Local, r"C:\a"), Utc::now());
    let codex = service.record_launch(&request(AgentId::Codex, EnvId::Local, r"C:\b"), Utc::now());
    let before = service.snapshot().recents;
    for (id, agent, profile) in [
        (&claude.id, AgentId::Claude, "gone"),
        (&claude.id, AgentId::Claude, "Team"),
        (&codex.id, AgentId::Codex, "team"),
    ] {
        assert_eq!(
            service.update_recent(
                id,
                agent,
                EnvId::Local,
                bypass("opus"),
                Vec::new(),
                Some(profile.into()),
                false,
                false,
                None
            ),
            Err(PROFILE_MISSING.into()),
            "{profile}"
        );
    }
    assert_eq!(service.snapshot().recents, before);
    // An agent without profiles stores none, as before.
    let snapshot = service
        .update_recent(
            &codex.id,
            AgentId::Codex,
            EnvId::Local,
            LaunchOptions::default(),
            Vec::new(),
            None,
            false,
            false,
            None,
        )
        .unwrap();
    let edited = snapshot.recents.iter().find(|r| r.id == codex.id).unwrap();
    assert_eq!(edited.profile, None);
}

#[test]
fn an_edit_sets_the_agent_model_mode_and_a_row_start_keeps_it_and_the_stored_model() {
    let dir = TempDir::new("service-recents-edit-agent-model");
    let mut service = Service::open(&dir.0);
    let local = service.record_launch(&request(AgentId::Claude, EnvId::Local, r"C:\a"), Utc::now());
    let snapshot = service
        .update_recent(
            &local.id,
            AgentId::Claude,
            EnvId::Local,
            bypass("opus"),
            Vec::new(),
            None,
            true,
            false,
            None,
        )
        .unwrap();
    assert!(snapshot.recents[0].keep_agent_model);
    let saved = Service::open(&dir.0).snapshot().recents;
    assert!(saved[0].keep_agent_model, "saved");
    // The row's start: flagged, it sends the stored options; neither changes.
    let row = LaunchRequest {
        options: bypass("opus"),
        keep_agent_model: true,
        ..request(AgentId::Claude, EnvId::Local, r"C:\a")
    };
    let started = service.record_launch(&row, Utc::now());
    assert!(started.keep_agent_model);
    assert_eq!(started.options, bypass("opus"));
    let snapshot = service
        .update_recent(
            &local.id,
            AgentId::Claude,
            EnvId::Local,
            bypass("opus"),
            Vec::new(),
            None,
            false,
            false,
            None,
        )
        .unwrap();
    assert!(
        !snapshot.recents[0].keep_agent_model,
        "only an edit clears it"
    );
}

#[test]
fn switching_agent_recomputes_id_validates_against_target_and_deduplicates() {
    let dir = TempDir::new("service-recents-switch-agent");
    let mut service = with_team(&dir);
    let claude = service.record_launch(
        &request(AgentId::Claude, EnvId::Local, r"C:\a"),
        "2026-11-03T08:00:00Z".parse().unwrap(),
    );
    // Invalid model for Antigravity (`provider/model` is refused for Antigravity).
    assert!(service
        .update_recent(
            &claude.id,
            AgentId::Antigravity,
            EnvId::Local,
            bypass("google/gemini"),
            Vec::new(),
            None,
            false,
            false,
            None
        )
        .is_err());
    // Valid switch from Claude to Antigravity updates id, agent, and drops profile.
    let snapshot = service
        .update_recent(
            &claude.id,
            AgentId::Antigravity,
            EnvId::Local,
            bypass("gemini-4-neon"),
            Vec::new(),
            None,
            false,
            false,
            None,
        )
        .unwrap();
    let expected_id = crate::recents::recent_id(r"C:\a", AgentId::Antigravity, EnvId::Local);
    assert_eq!(snapshot.recents.len(), 1);
    assert_eq!(snapshot.recents[0].id, expected_id);
    assert_eq!(snapshot.recents[0].agent, AgentId::Antigravity);
    assert_eq!(snapshot.recents[0].profile, None);

    // Collision: a second entry for the same folder under Claude switches to Antigravity
    // and keeps its own slot while dropping the duplicate target.
    let second = service.record_launch(
        &request(AgentId::Claude, EnvId::Local, r"C:\a"),
        "2026-11-03T09:00:00Z".parse().unwrap(),
    );
    let snapshot = service
        .update_recent(
            &second.id,
            AgentId::Antigravity,
            EnvId::Local,
            LaunchOptions::default(),
            Vec::new(),
            None,
            false,
            false,
            None,
        )
        .unwrap();
    assert_eq!(snapshot.recents.len(), 1);
    assert_eq!(snapshot.recents[0].id, expected_id);
    assert_eq!(snapshot.recents[0].starts, second.starts);
}

#[test]
fn switching_env_recomputes_id_normalizes_docker_fields_deduplicates_and_rejects_wsl() {
    let dir = TempDir::new("service-recents-switch-env");
    let mut service = Service::open(&dir.0);
    let local = service.record_launch(
        &request(AgentId::Claude, EnvId::Local, r"C:\a"),
        "2026-11-03T08:00:00Z".parse().unwrap(),
    );
    // WSL is refused and changes nothing.
    assert_eq!(
        service.update_recent(
            &local.id,
            AgentId::Claude,
            EnvId::Wsl,
            LaunchOptions::default(),
            Vec::new(),
            None,
            false,
            false,
            None
        ),
        Err(crate::launch::WSL_SOON.into())
    );
    // Local -> Docker: updates id, env, ports and docker_socket.
    let snapshot = service
        .update_recent(
            &local.id,
            AgentId::Claude,
            EnvId::Docker,
            LaunchOptions::default(),
            vec!["3000".into()],
            None,
            false,
            true,
            None,
        )
        .unwrap();
    let docker_id = crate::recents::recent_id(r"C:\a", AgentId::Claude, EnvId::Docker);
    assert_eq!(snapshot.recents.len(), 1);
    assert_eq!(snapshot.recents[0].id, docker_id);
    assert_eq!(snapshot.recents[0].env, EnvId::Docker);
    assert_eq!(snapshot.recents[0].ports, ["127.0.0.1:3000:3000"]);
    assert!(snapshot.recents[0].docker_socket);

    // Docker -> Local with non-empty ports is refused.
    assert_eq!(
        service.update_recent(
            &docker_id,
            AgentId::Claude,
            EnvId::Local,
            LaunchOptions::default(),
            vec!["3000".into()],
            None,
            false,
            false,
            None
        ),
        Err(crate::ports::DOCKER_ONLY.into())
    );

    // Docker -> Local clears ports and docker_socket (even if socket=true was passed).
    let snapshot = service
        .update_recent(
            &docker_id,
            AgentId::Claude,
            EnvId::Local,
            LaunchOptions::default(),
            Vec::new(),
            None,
            false,
            true,
            None,
        )
        .unwrap();
    let local_id = crate::recents::recent_id(r"C:\a", AgentId::Claude, EnvId::Local);
    assert_eq!(snapshot.recents.len(), 1);
    assert_eq!(snapshot.recents[0].id, local_id);
    assert_eq!(snapshot.recents[0].env, EnvId::Local);
    assert!(snapshot.recents[0].ports.is_empty());
    assert!(!snapshot.recents[0].docker_socket);

    // Collision: a Docker entry for the same folder switches to Local and deduplicates.
    let docker = service.record_launch(
        &request(AgentId::Claude, EnvId::Docker, r"C:\a"),
        "2026-11-03T09:00:00Z".parse().unwrap(),
    );
    let snapshot = service
        .update_recent(
            &docker.id,
            AgentId::Claude,
            EnvId::Local,
            LaunchOptions::default(),
            Vec::new(),
            None,
            false,
            false,
            None,
        )
        .unwrap();
    assert_eq!(snapshot.recents.len(), 1);
    assert_eq!(snapshot.recents[0].id, local_id);
    assert_eq!(snapshot.recents[0].last_started_at, docker.last_started_at);
}
