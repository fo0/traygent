//! The agents the composer offers (`settings.shownAgents`, #132). A display preference like
//! `environments` (ADR-0016): recents of a hidden agent restart unchanged, and detection,
//! quota commands and CLI updates still cover every agent. Errors reach the panel in the app
//! language.
use crate::i18n::Text;
use crate::models::{AgentId, AppSettings};

const NO_AGENT: Text = Text::new(
    "At least one agent must be active.",
    "Mindestens ein Agent muss aktiv sein.",
);
const DEFAULT_AGENT_OFF: Text = Text::new(
    "The default agent is hidden.",
    "Der Standard-Agent ist ausgeblendet.",
);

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

/// The agents a `state.json` without `knownAgents` was written with: every Traygent before
/// Antigravity (#143).
pub const LEGACY_AGENTS: [AgentId; 3] = [AgentId::Claude, AgentId::Opencode, AgentId::Codex];

/// Loaded settings: an agent this Traygent added since the file was written (`known`, the
/// file's `knownAgents`) is shown once; one the user hid after it was known stays hidden.
/// An empty list stays empty: [`sanitize`] shows every agent then.
pub fn reveal_new(settings: &mut AppSettings, known: &[AgentId]) {
    if settings.shown_agents.is_empty() {
        return;
    }
    for agent in AgentId::ALL {
        if !known.contains(&agent) && !settings.shown_agents.contains(&agent) {
            settings.shown_agents.push(agent);
        }
    }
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
