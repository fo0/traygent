//! The agents the composer offers (`settings.shownAgents`, #132). A display preference like
//! `environments` (ADR-0016): recents of a hidden agent restart unchanged, and detection,
//! quota commands and CLI updates still cover every agent. German errors reach the panel.
use crate::models::{AgentId, AppSettings};

const NO_AGENT: &str = "Mindestens ein Agent muss aktiv sein.";
const DEFAULT_AGENT_OFF: &str = "Der Standard-Agent ist ausgeblendet.";

/// Each agent once, in [`AgentId::ALL`] order; an empty list stays for `validate`.
pub fn normalize(settings: &mut AppSettings) {
    let list = &settings.shown_agents;
    settings.shown_agents = AgentId::ALL
        .into_iter()
        .filter(|agent| list.contains(agent))
        .collect();
}

/// At least one shown agent, the default among them.
pub fn validate(settings: &AppSettings) -> Result<(), String> {
    if settings.shown_agents.is_empty() {
        return Err(NO_AGENT.into());
    }
    if !settings.shown_agents.contains(&settings.default_agent) {
        return Err(DEFAULT_AGENT_OFF.into());
    }
    Ok(())
}

/// Loaded settings: an empty list shows every agent, a hidden default becomes the first
/// shown agent.
pub fn sanitize(settings: &mut AppSettings) {
    normalize(settings);
    if settings.shown_agents.is_empty() {
        settings.shown_agents = AgentId::ALL.to_vec();
    }
    if !settings.shown_agents.contains(&settings.default_agent) {
        settings.default_agent = settings.shown_agents[0];
    }
}

#[cfg(test)]
mod tests;
