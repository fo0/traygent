//! Owner decision #189 through the service: a Claude Code cloud start and its row carry
//! model, effort and profile as a local start does; Codex and Antigravity never do.
use super::*;

const TEAM_DIR: &str = r"C:\Users\max\.claude-team";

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

fn claude_request(profile: Option<&str>) -> LaunchRequest {
    let mut request = cloud_request(AgentId::Claude, r"C:\Code\demo");
    request.repo = Some(repo());
    request.options.model = "opus".into();
    request.options.effort = "high".into();
    request.profile = profile.map(str::to_string);
    request
}

#[test]
fn a_claude_code_cloud_start_is_prepared_with_model_effort_and_profile() {
    let dir = TempDir::new("service-cloud-profile-launch");
    let service = with_team(&dir);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE]).dir(r"C:\Code\demo");
    let prepare = |request: &LaunchRequest| service.prepare_launch(request, &host, &fs, "abc");
    let prepared = prepare(&claude_request(Some("team"))).unwrap();
    assert_eq!(prepared.request.profile.as_deref(), Some("team"));
    let text = script(&prepared.plan);
    assert!(text.contains(&format!("$env:CLAUDE_CONFIG_DIR='{TEAM_DIR}'")));
    assert!(text.ends_with(&format!(
        "{}; {}",
        format_args!(
            "& '{CLAUDE_EXE}' '--model' 'opus' '--effort' 'high' '--cloud' 'Fix the failing test'"
        ),
        crate::launch::cloud::open_created()
    )));
    // The same line as the local start with that profile.
    let mut local = claude_request(Some("team"));
    local.env = EnvId::Local;
    local.cloud = None;
    let local = script(&prepare(&local).unwrap().plan);
    assert!(local.contains(&format!("$env:CLAUDE_CONFIG_DIR='{TEAM_DIR}'")));
    // „Standard“ behaves as before: no profile, the stray variable cleared.
    for standard in [None, Some("default"), Some(" ")] {
        let prepared = prepare(&claude_request(standard)).unwrap();
        assert_eq!(prepared.request.profile, None);
        let text = script(&prepared.plan);
        assert!(text.contains("Remove-Item Env:CLAUDE_CONFIG_DIR"));
        assert!(!text.contains("$env:CLAUDE_CONFIG_DIR="));
    }
    // A profile the agent does not list is refused, never replaced — as locally.
    assert_eq!(
        prepare(&claude_request(Some("gone"))).map(drop),
        Err(PROFILE_MISSING.into())
    );
    // The profiles are synced before the start, as for a local one.
    let prepared = prepare(&claude_request(Some("team"))).unwrap();
    assert!(service.launch_sync_plan(&prepared.request).is_some());
}

/// Codex and Antigravity have no profile under Cloud: a named one is dropped, not applied,
/// and no effort reaches the argv.
#[test]
fn codex_and_antigravity_cloud_starts_take_no_profile_and_no_effort() {
    const CODEX_EXE: &str = r"C:\Users\max\AppData\Local\Programs\OpenAI\Codex\bin\codex.exe";
    const AGY_EXE: &str = r"C:\Users\max\AppData\Local\agy\bin\agy.exe";
    let dir = TempDir::new("service-cloud-profile-others");
    let mut service = with_team(&dir);
    let host = windows_host();
    let fs = FakeFs::with(&[CODEX_EXE, AGY_EXE]).dir(r"C:\Code\demo");
    for (agent, exe, argv) in [
        (
            AgentId::Codex,
            CODEX_EXE,
            "'--cloud' '--env' 'env-demo-1' 'Fix the failing test'",
        ),
        (AgentId::Antigravity, AGY_EXE, "'--remote-agent'"),
    ] {
        let mut request = cloud_request(agent, r"C:\Code\demo");
        request.repo = Some(repo());
        request.options.effort = "high".into();
        request.profile = Some("team".into());
        let prepared = service
            .prepare_launch(&request, &host, &fs, "abc")
            .unwrap_or_else(|error| panic!("{agent:?}: {error}"));
        assert_eq!(prepared.request.profile, None, "{agent:?}");
        let text = script(&prepared.plan);
        assert!(!text.contains("CLAUDE_CONFIG_DIR"), "{agent:?}: {text}");
        assert!(
            text.contains(&format!("& '{exe}' {argv}")),
            "{agent:?}: {text}"
        );
        assert!(service.launch_sync_plan(&prepared.request).is_none());
        // Neither does its row keep one, by a start or by „Bearbeiten …“.
        let row = service.record_launch(&prepared.request, Utc::now());
        assert_eq!(row.profile, None);
        let edited = service
            .update_recent(
                &row.id,
                agent,
                EnvId::Cloud,
                LaunchOptions::default(),
                Vec::new(),
                Some("team".into()),
                false,
                false,
                None,
            )
            .unwrap();
        assert_eq!(edited.recents[0].profile, None, "{agent:?}");
    }
}

#[test]
fn a_claude_code_cloud_row_stores_and_restores_model_effort_and_profile() {
    let dir = TempDir::new("service-cloud-profile-row");
    let mut service = with_team(&dir);
    let row = service.record_launch(&claude_request(Some("team")), Utc::now());
    assert_eq!(row.profile.as_deref(), Some("team"));
    assert_eq!(
        (row.options.model.as_str(), row.options.effort.as_str()),
        ("opus", "high")
    );
    // Reloaded from `state.json` and after „Entfernen“ + „Rückgängig“ it is the same row.
    assert_eq!(Service::open(&dir.0).snapshot().recents[0], row);
    service.remove_recent(&row.id).unwrap();
    let restored = service.restore_recent(row.clone()).unwrap();
    assert_eq!(restored.recents[0], row);
    // „Bearbeiten …“ replaces all three, validated like a start.
    let mut edit = |options: LaunchOptions, profile: Option<&str>| {
        service
            .update_recent(
                &row.id,
                AgentId::Claude,
                EnvId::Cloud,
                options,
                Vec::new(),
                profile.map(str::to_string),
                false,
                false,
                None,
            )
            .map(|snapshot| snapshot.recents[0].clone())
    };
    let sonnet = LaunchOptions {
        model: "sonnet".into(),
        effort: "low".into(),
        ..LaunchOptions::default()
    };
    let edited = edit(sonnet.clone(), None).unwrap();
    assert_eq!(edited.profile, None);
    assert_eq!(
        (
            edited.options.model.as_str(),
            edited.options.effort.as_str()
        ),
        ("sonnet", "low")
    );
    assert_eq!(edited.cloud, row.cloud, "the prompt stays");
    assert_eq!(
        edit(sonnet.clone(), Some("team"))
            .unwrap()
            .profile
            .as_deref(),
        Some("team")
    );
    assert_eq!(
        edit(sonnet.clone(), Some("gone")),
        Err(PROFILE_MISSING.into())
    );
    let unknown = LaunchOptions {
        effort: "turbo".into(),
        ..sonnet
    };
    assert_eq!(
        edit(unknown, None),
        Err("Unbekannte Denkstufe für Claude Code.".into())
    );
}

/// A cloud row stored before #189 has no profile and default options: it loads and starts
/// as „Standard“.
#[test]
fn a_stored_cloud_row_without_the_new_fields_loads_as_standard() {
    let dir = TempDir::new("service-cloud-profile-legacy");
    let mut service = with_team(&dir);
    let mut legacy = cloud_request(AgentId::Claude, r"C:\Code\demo");
    legacy.repo = Some(repo());
    let row = service.record_launch(&legacy, Utc::now());
    let json = std::fs::read_to_string(dir.0.join("state.json")).unwrap();
    assert!(!json.contains("\"profile\""), "{json}");
    let loaded = Service::open(&dir.0).snapshot().recents[0].clone();
    assert_eq!(loaded, row);
    assert_eq!(loaded.profile, None);
    assert_eq!(
        (
            loaded.options.model.as_str(),
            loaded.options.effort.as_str()
        ),
        ("default", "default")
    );
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE]).dir(r"C:\Code\demo");
    let restart = LaunchRequest {
        folder: loaded.folder.clone(),
        repo: loaded.repo.clone(),
        options: loaded.options.clone(),
        cloud: loaded.cloud.clone(),
        profile: loaded.profile.clone(),
        ..request(AgentId::Claude, EnvId::Cloud, &loaded.folder)
    };
    let prepared = service.prepare_launch(&restart, &host, &fs, "abc").unwrap();
    assert!(script(&prepared.plan).ends_with(&format!(
        "{}; {}",
        format_args!("& '{CLAUDE_EXE}' '--cloud' 'Fix the failing test'"),
        crate::launch::cloud::open_created()
    )));
}
