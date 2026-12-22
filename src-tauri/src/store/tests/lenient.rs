//! A `state.json` edited by hand or by another build (#173): a byte order mark and one
//! invalid agent option cost nothing else.
use super::*;

#[test]
fn a_byte_order_mark_does_not_reset_the_file() {
    let dir = TempDir::new("bom");
    save(&dir.0, &sample()).unwrap();
    let plain = load(&dir.0).state;
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend(std::fs::read(path(&dir.0)).unwrap());
    std::fs::write(path(&dir.0), bytes).unwrap();
    let loaded = load(&dir.0);
    assert!(loaded.backup.is_none());
    assert!(loaded.read_only.is_none());
    assert_eq!(loaded.state, plain);
    assert_ne!(plain, Persisted::default());
}

#[test]
fn an_invalid_agent_option_resets_only_itself() {
    let good = json!({
        "model": "opus", "effort": "high", "permission": "bypass", "extraArgs": "--verbose"
    });
    let load_with = |key: &str, value: Value| {
        let dir = TempDir::new("agent-option");
        let mut options = good.clone();
        options[key] = value;
        dir.write(&json!({"version": 1, "settings": {"agents": {"claude": options}}}).to_string());
        load(&dir.0)
            .state
            .settings
            .agents
            .get(AgentId::Claude)
            .clone()
    };
    let expected: LaunchOptions = serde_json::from_value(good.clone()).unwrap();
    let defaults = LaunchOptions::default();
    assert_eq!(
        load_with("permission", json!("plan")),
        LaunchOptions {
            permission: defaults.permission,
            ..expected.clone()
        }
    );
    assert_eq!(
        load_with("model", json!(42)),
        LaunchOptions {
            model: defaults.model.clone(),
            ..expected.clone()
        }
    );
    assert_eq!(
        load_with("effort", json!(null)),
        LaunchOptions {
            effort: defaults.effort.clone(),
            ..expected.clone()
        }
    );
    assert_eq!(
        load_with("extraArgs", json!(["--verbose"])),
        LaunchOptions {
            extra_args: defaults.extra_args.clone(),
            ..expected
        }
    );
}

#[test]
fn an_invalid_option_does_not_drop_the_workspaces_row() {
    let dir = TempDir::new("row-option");
    save(&dir.0, &sample()).unwrap();
    let mut state: Value = serde_json::from_slice(&std::fs::read(path(&dir.0)).unwrap()).unwrap();
    let row = state["recents"][0].clone();
    state["recents"][0]["options"]["permission"] = json!("plan");
    dir.write(&state.to_string());
    let recents = load(&dir.0).state.recents;
    let mut expected: RecentSession = serde_json::from_value(row).unwrap();
    expected.options.permission = LaunchOptions::default().permission;
    assert_eq!(recents.first(), Some(&expected));
}
