use super::*;
use crate::settings;
use crate::store;
use crate::testing::TempDir;
use serde_json::json;

fn with(shown_agents: Vec<AgentId>, default_agent: AgentId) -> AppSettings {
    AppSettings {
        shown_agents,
        default_agent,
        ..AppSettings::default()
    }
}

#[test]
fn every_agent_is_shown_by_default() {
    assert_eq!(AppSettings::default().shown_agents, AgentId::ALL.to_vec());
}

#[test]
fn the_list_normalizes_to_each_agent_once_in_catalog_order() {
    let settings = with(
        vec![AgentId::Codex, AgentId::Claude, AgentId::Codex],
        AgentId::Claude,
    );
    assert_eq!(
        settings::normalize(settings).shown_agents,
        [AgentId::Claude, AgentId::Codex]
    );
}

#[test]
fn the_list_keeps_one_agent_and_the_default() {
    assert_eq!(
        settings::validate(&with(Vec::new(), AgentId::Claude)),
        Err("Mindestens ein Agent muss aktiv sein.".into())
    );
    assert_eq!(
        settings::validate(&with(vec![AgentId::Codex], AgentId::Claude)),
        Err("Der Standard-Agent ist ausgeblendet.".into())
    );
    assert_eq!(
        settings::validate(&with(vec![AgentId::Codex], AgentId::Codex)),
        Ok(())
    );
}

/// A hand-edited list: empty → every agent; a hidden default → the first shown agent.
#[test]
fn sanitize_repairs_the_list_and_its_default() {
    let clean = settings::sanitize(with(Vec::new(), AgentId::Codex));
    assert_eq!(clean.shown_agents, AgentId::ALL.to_vec());
    assert_eq!(clean.default_agent, AgentId::Codex);
    let clean = settings::sanitize(with(
        vec![AgentId::Codex, AgentId::Opencode],
        AgentId::Claude,
    ));
    assert_eq!(clean.shown_agents, [AgentId::Opencode, AgentId::Codex]);
    assert_eq!(clean.default_agent, AgentId::Opencode);
    assert_eq!(settings::validate(&clean), Ok(()));
}

/// A file from before the setting shows every agent; a newer id is dropped alone.
#[test]
fn the_list_loads_with_its_default_and_drops_unknown_ids() {
    let dir = TempDir::new("shown-agents");
    let load = |settings: serde_json::Value| {
        let text = json!({"version": 1, "settings": settings}).to_string();
        std::fs::write(store::path(&dir.0), text).unwrap();
        store::load(&dir.0).state.settings
    };
    let settings = load(json!({"defaultAgent": "codex"}));
    assert_eq!(settings.shown_agents, AgentId::ALL.to_vec());
    assert_eq!(settings.default_agent, AgentId::Codex);
    let settings = load(json!({
        "shownAgents": ["aider", "codex", "opencode", "codex"],
        "defaultAgent": "claude",
    }));
    assert_eq!(settings.shown_agents, [AgentId::Opencode, AgentId::Codex]);
    assert_eq!(settings.default_agent, AgentId::Opencode);
    let settings = load(json!({"shownAgents": [], "defaultAgent": "opencode"}));
    assert_eq!(settings.shown_agents, AgentId::ALL.to_vec());
    assert_eq!(settings.default_agent, AgentId::Opencode);
    let settings = load(json!({"shownAgents": "codex"}));
    assert_eq!(settings.shown_agents, AgentId::ALL.to_vec());
}

#[test]
fn the_list_round_trips_through_the_state_file() {
    let dir = TempDir::new("shown-agents-save");
    let state = store::Persisted {
        settings: with(vec![AgentId::Claude, AgentId::Codex], AgentId::Codex),
        ..store::Persisted::default()
    };
    store::save(&dir.0, &state).unwrap();
    let text = std::fs::read_to_string(store::path(&dir.0)).unwrap();
    assert!(text.contains(r#""shownAgents": ["#));
    assert_eq!(store::load(&dir.0).state, state);
}
