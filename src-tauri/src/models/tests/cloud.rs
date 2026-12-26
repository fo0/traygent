//! The cloud group on the wire (ADR-0018): `cloud` on requests and recents, `codexCloud`.
use super::*;

fn request(env: EnvId, cloud: Option<CloudStart>) -> LaunchRequest {
    LaunchRequest {
        agent: AgentId::Codex,
        env,
        folder: r"C:\Code\demo".into(),
        repo: None,
        options: LaunchOptions::default(),
        session: SessionMode::New,
        ports: Vec::new(),
        profile: None,
        keep_agent_model: false,
        docker_socket: false,
        cloud,
        dev_drive: None,
    }
}

#[test]
fn cloud_is_the_fourth_environment_and_runs_through_the_host_cli() {
    assert_eq!(EnvId::Cloud.id(), "cloud");
    assert_eq!(EnvId::ALL[3], EnvId::Cloud);
    assert_eq!(serde_json::to_value(EnvId::Cloud).unwrap(), json!("cloud"));
    let host: Vec<_> = EnvId::ALL
        .into_iter()
        .filter(|env| env.uses_host_cli())
        .collect();
    assert_eq!(host, [EnvId::Local, EnvId::Cloud]);
}

#[test]
fn a_request_without_cloud_inputs_omits_the_field_and_reads_without_it() {
    let plain = serde_json::to_value(request(EnvId::Local, None)).unwrap();
    assert!(plain.get("cloud").is_none());
    let read: LaunchRequest = serde_json::from_value(plain).unwrap();
    assert_eq!(read.cloud, None);
}

#[test]
fn cloud_inputs_travel_as_prompt_and_optional_environment() {
    let standard = CloudStart {
        prompt: "Fix the failing test".into(),
        environment: None,
    };
    let sent = serde_json::to_value(request(EnvId::Cloud, Some(standard.clone()))).unwrap();
    assert_eq!(sent["env"], json!("cloud"));
    assert_eq!(sent["cloud"], json!({"prompt": "Fix the failing test"}));
    let read: LaunchRequest = serde_json::from_value(sent).unwrap();
    assert_eq!(read.cloud, Some(standard));
    let named = CloudStart {
        prompt: String::new(),
        environment: Some("env-demo-1".into()),
    };
    assert_eq!(
        serde_json::to_value(&named).unwrap(),
        json!({"prompt": "", "environment": "env-demo-1"})
    );
    // A missing prompt reads as none.
    let bare: CloudStart = serde_json::from_value(json!({"environment": "env-demo-1"})).unwrap();
    assert_eq!(bare, named);
}

#[test]
fn a_recent_carries_its_cloud_inputs_only_when_it_has_some() {
    let stored = json!({
        "id": "0123456789abcdef",
        "agent": "claude",
        "env": "cloud",
        "folder": "C:\\Code\\demo",
        "repo": {"owner": "demo-org", "name": "demo-app"},
        "options": LaunchOptions::default(),
        "ports": [],
        "cloud": {"prompt": "Update the README"},
        "lastStartedAt": "2026-12-13T09:00:00Z",
        "starts": 1
    });
    let recent: RecentSession = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(recent.env, EnvId::Cloud);
    assert_eq!(
        recent.cloud,
        Some(CloudStart {
            prompt: "Update the README".into(),
            environment: None
        })
    );
    assert_eq!(serde_json::to_value(&recent).unwrap(), stored);
    let local = RecentSession {
        env: EnvId::Local,
        cloud: None,
        ..recent
    };
    assert!(serde_json::to_value(local).unwrap().get("cloud").is_none());
}

#[test]
fn settings_serialize_codex_cloud_and_read_a_file_without_it() {
    let defaults = serde_json::to_value(AppSettings::default()).unwrap();
    assert_eq!(
        defaults["codexCloud"],
        json!({"environments": [], "defaultEnvironment": ""})
    );
    assert_eq!(defaults["environments"], json!(["local", "docker", "wsl"]));
    let read: AppSettings = serde_json::from_value(json!({
        "codexCloud": {"environments": [{"id": "env-demo-1", "name": "Demo"}]}
    }))
    .unwrap();
    assert_eq!(
        read.codex_cloud,
        CodexCloudSettings {
            environments: vec![CodexCloudEnvironment {
                id: "env-demo-1".into(),
                name: "Demo".into()
            }],
            default_environment: String::new(),
        }
    );
    let old: AppSettings = serde_json::from_value(json!({})).unwrap();
    assert_eq!(old.codex_cloud, CodexCloudSettings::default());
}
