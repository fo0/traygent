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
    // Legacy file: Antigravity is new to it and shows up too.
    assert_eq!(
        settings.shown_agents,
        [AgentId::Opencode, AgentId::Codex, AgentId::Antigravity]
    );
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

/// #143: an agent added after the file was written shows up once; one the user hid after
/// it was known stays hidden.
#[test]
fn a_newly_added_agent_shows_up_once() {
    let dir = TempDir::new("shown-agents-new");
    let load = |state: serde_json::Value| {
        std::fs::write(store::path(&dir.0), state.to_string()).unwrap();
        store::load(&dir.0).state.settings.shown_agents
    };
    let hidden = json!({"shownAgents": ["claude", "codex"], "defaultAgent": "claude"});
    // Legacy file without `knownAgents`: claude, opencode and codex were known.
    let shown = load(json!({"version": 1, "settings": hidden}));
    assert_eq!(
        shown,
        [AgentId::Claude, AgentId::Codex, AgentId::Antigravity]
    );
    // Known since the file was written, then hidden: stays hidden, OpenCode too.
    let known = json!(["claude", "opencode", "codex", "antigravity"]);
    let shown = load(json!({"version": 1, "knownAgents": known, "settings": hidden}));
    assert_eq!(shown, [AgentId::Claude, AgentId::Codex]);
    // A newer build's unknown id in the list is ignored; a missing known agent still shows.
    let known = json!(["claude", "opencode", "codex", "aider"]);
    let shown = load(json!({"version": 1, "knownAgents": known, "settings": hidden}));
    assert_eq!(
        shown,
        [AgentId::Claude, AgentId::Codex, AgentId::Antigravity]
    );
}

#[test]
fn the_state_file_records_every_known_agent_outside_the_settings() {
    let dir = TempDir::new("shown-agents-known");
    let state = store::Persisted {
        settings: with(vec![AgentId::Claude, AgentId::Codex], AgentId::Claude),
        ..store::Persisted::default()
    };
    store::save(&dir.0, &state).unwrap();
    let text = std::fs::read_to_string(store::path(&dir.0)).unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        file["knownAgents"],
        json!(["claude", "opencode", "codex", "antigravity"])
    );
    assert!(file["settings"].get("knownAgents").is_none());
    // Saved hidden after it was known: the next load keeps it hidden.
    assert_eq!(store::load(&dir.0).state, state);
}
