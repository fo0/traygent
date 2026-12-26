//! Cloud in `state.json` (ADR-0018): `settings.codexCloud`, the `cloud` environment and a
//! cloud row's inputs — old files, the round trip, a tampered file.
use super::*;
use crate::models::{CloudStart, CodexCloudEnvironment, CodexCloudSettings};

fn env(id: &str, name: &str) -> CodexCloudEnvironment {
    CodexCloudEnvironment {
        id: id.into(),
        name: name.into(),
    }
}

#[test]
fn a_file_from_before_cloud_has_no_environment_list_and_cloud_stays_off() {
    let dir = TempDir::new("cloud-old");
    dir.write(&json!({"version": 1, "settings": {"terminal": "console"}}).to_string());
    let settings = load(&dir.0).state.settings;
    assert_eq!(settings.codex_cloud, CodexCloudSettings::default());
    assert!(!settings.environments.contains(&EnvId::Cloud));
    // A stored list stays as it is: no migration adds Cloud.
    dir.write(&json!({"version": 1, "settings": {"environments": ["local"]}}).to_string());
    assert_eq!(load(&dir.0).state.settings.environments, [EnvId::Local]);
}

#[test]
fn the_list_the_shown_cloud_and_a_cloud_row_survive_a_save_and_a_load() {
    let dir = TempDir::new("cloud-round-trip");
    let mut state = sample();
    state.settings.environments = vec![EnvId::Local, EnvId::Cloud];
    state.settings.codex_cloud = CodexCloudSettings {
        environments: vec![env("env-demo-1", "Demo"), env("env-demo-2", "Staging")],
        default_environment: "env-demo-2".into(),
    };
    let inputs = CloudStart {
        prompt: "Fix the failing test".into(),
        environment: Some("env-demo-1".into()),
    };
    let request = LaunchRequest {
        agent: AgentId::Codex,
        env: EnvId::Cloud,
        folder: r"C:\Code\cloud".into(),
        repo: None,
        options: Default::default(),
        session: SessionMode::New,
        profile: None,
        keep_agent_model: false,
        docker_socket: false,
        ports: Vec::new(),
        cloud: Some(inputs.clone()),
        dev_drive: None,
    };
    recents::upsert(&mut state.recents, &request, chrono::Utc::now());
    save(&dir.0, &state).unwrap();
    let text = std::fs::read_to_string(path(&dir.0)).unwrap();
    let stored: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        stored["settings"]["codexCloud"],
        json!({
            "environments": [
                {"id": "env-demo-1", "name": "Demo"},
                {"id": "env-demo-2", "name": "Staging"}
            ],
            "defaultEnvironment": "env-demo-2"
        })
    );
    assert_eq!(
        stored["settings"]["environments"],
        json!(["local", "cloud"])
    );
    assert_eq!(
        stored["recents"][0]["cloud"],
        json!({"prompt": "Fix the failing test", "environment": "env-demo-1"})
    );
    let loaded = load(&dir.0).state;
    assert_eq!(loaded.settings.codex_cloud, state.settings.codex_cloud);
    assert_eq!(loaded.settings.environments, [EnvId::Local, EnvId::Cloud]);
    assert_eq!(loaded.recents[0].env, EnvId::Cloud);
    assert_eq!(loaded.recents[0].cloud, Some(inputs));
}

#[test]
fn a_tampered_list_loses_its_invalid_entries_and_an_unlisted_default() {
    let dir = TempDir::new("cloud-tampered");
    let settings = json!({
        "environments": ["cloud"],
        "defaultEnv": "cloud",
        "codexCloud": {
            "environments": [
                {"id": "env-demo-1", "name": " Demo "},
                {"id": "-flag", "name": "Bad id"},
                {"id": "env-demo-2"},
                "env-demo-3",
                {"id": "env-demo-1", "name": "Repeated"},
                {"id": "env-demo-4", "name": "a\u{202E}b"}
            ],
            "defaultEnvironment": "env-demo-4"
        }
    });
    dir.write(&json!({"version": 1, "settings": settings}).to_string());
    let loaded = load(&dir.0);
    assert!(loaded.read_only.is_none() && loaded.backup.is_none());
    let settings = loaded.state.settings;
    assert_eq!(
        settings.codex_cloud,
        CodexCloudSettings {
            environments: vec![env("env-demo-1", "Demo")],
            default_environment: String::new(),
        }
    );
    // A Cloud-only list loads as the default list, and Cloud is never the default.
    assert_eq!(settings.environments, settings::DEFAULT_ENVIRONMENTS);
    assert_eq!(settings.default_env, EnvId::Local);
    assert_eq!(settings::validate(&settings), Ok(()));
    for broken in [json!("env-demo-1"), json!({"environments": "none"})] {
        dir.write(&json!({"version": 1, "settings": {"codexCloud": broken}}).to_string());
        let settings = load(&dir.0).state.settings;
        assert_eq!(settings.codex_cloud, CodexCloudSettings::default());
    }
}

#[test]
fn cloud_inputs_load_only_on_cloud_rows() {
    let dir = TempDir::new("cloud-recents");
    let recent = |folder: &str, env: &str| {
        json!({
            "id": folder, "agent": "claude", "env": env, "folder": folder,
            "options": {}, "ports": [], "cloud": {"prompt": "Update the README"},
            "lastStartedAt": "2026-12-13T09:00:00Z", "starts": 1
        })
    };
    let recents = json!([recent("C:\\a", "cloud"), recent("C:\\b", "local")]);
    dir.write(&json!({"version": 1, "recents": recents}).to_string());
    let loaded = load(&dir.0).state.recents;
    let cloud = |folder: &str| {
        let row = loaded.iter().find(|recent| recent.folder == folder);
        row.unwrap().cloud.clone()
    };
    assert_eq!(cloud("C:\\a").unwrap().prompt, "Update the README");
    assert_eq!(cloud("C:\\b"), None);
}
