//! The settings group of the IPC contract: `AppSettings` (saved in `state.json`, edited in the
//! Settings dialog), its parts and the Docker port presets. Mirrors
//! `src/lib/settingsTypes.ts`.
use super::{
    AgentId, AgentProfile, CodexCloudSettings, EnvId, LaunchOptions, PerAgent, ProfileShare,
    QuotaMetric, TerminalId,
};
use serde::{Deserialize, Serialize};

/// A missing agent takes its own default, not `false`: a partial object must not switch
/// OpenCode Go off.
fn quota_reads<'de, D: serde::Deserializer<'de>>(source: D) -> Result<PerAgent<bool>, D::Error> {
    let given = PerAgent::<Option<bool>>::deserialize(source)?;
    Ok(PerAgent::from_fn(|agent| {
        given
            .get(agent)
            .unwrap_or_else(|| crate::settings::default_quota_read(agent))
    }))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DockerSettings {
    /// Base image per agent.
    pub images: PerAgent<String>,
    /// Forward the connected Traygent account's vault token by name as GH_TOKEN.
    pub gh_token: bool,
    /// Ports every new Docker session starts with; the composer can change them per start.
    pub ports: Vec<String>,
    /// Mount the host Docker socket into every new Docker session, so the agent can drive
    /// the host's Docker (docs/SPEC.md → Docker socket).
    pub socket: bool,
    /// Let mise supply the container's Linux Node for project version files and Claude's NVM
    /// hooks; off uses the Node of the chosen image. On by default, also for files saved
    /// before the setting.
    pub manage_node: bool,
    /// Let Claude Code in Docker use Chrome on Windows through the Playwright extension, with
    /// every sign-in of the user (ADR-0022). Off by default.
    pub chrome: bool,
}

/// A well-known dev-server port the panel offers as a checkbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortPreset {
    /// Container and host port, e.g. 3000.
    pub port: u16,
    /// Frameworks that use it, e.g. „Next.js · Node“.
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GithubSettings {
    /// Folder repositories are cloned into as `<cloneRoot>\<owner>\<name>`;
    /// `''` = [`super::GithubState::default_clone_root`].
    pub clone_root: String,
}

/// „Sprache“ (ADR-0019): `system` follows the language Windows reports for the user —
/// German there is German, anything else or unreadable English.
/// [`crate::i18n::resolve`] turns it into the effective [`crate::i18n::Lang`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    System,
    En,
    De,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub default_agent: AgentId,
    /// Always one of `environments`, never `wsl` or `cloud` ([`crate::settings::validate`]).
    pub default_env: EnvId,
    /// The environments the composer offers, in [`EnvId::ALL`] order; at least one of them
    /// is Lokal or Docker; `cloud` is off by default. A display preference: recents keep
    /// their environment and restart unchanged.
    pub environments: Vec<EnvId>,
    /// The agents the composer offers, in [`AgentId::ALL`] order; at least one, the default
    /// among them. A display preference (ADR-0016): recents keep their agent and restart
    /// unchanged; detection, quota commands and CLI updates still cover every agent.
    pub shown_agents: Vec<AgentId>,
    pub terminal: TerminalId,
    /// Windows Terminal only: every start opens a tab in the one window named `traygent`
    /// (`wt -w traygent`) instead of a new window. No effect on the console.
    pub shared_window: bool,
    /// Defaults per agent.
    pub agents: PerAgent<LaunchOptions>,
    /// Enabled quota bars per agent in display order. Every list includes the week.
    pub quota_bars: PerAgent<Vec<QuotaMetric>>,
    /// Bars per agent the dashboard leaves out of a profile while that profile's figure is
    /// 0 % or missing, in the agent's own metric order; empty by default.
    pub quota_hide_empty: PerAgent<Vec<QuotaMetric>>,
    /// Whether the panel reads the agent's subscription quota at all (ADR-0014): off for
    /// Claude and Codex (undocumented endpoints, CLI sign-in), on for OpenCode Go.
    #[serde(deserialize_with = "quota_reads")]
    pub quota_reads: PerAgent<bool>,
    /// Minutes between scheduled quota reads for enabled agents.
    pub quota_refresh_minutes: u32,
    /// Profile ids per agent the dashboard's quota tile shows (#94): `default` or one of
    /// `profiles`' ids, each once, at most [`crate::settings::quota_profiles::MAX`]. The
    /// start profile is always shown; empty = the start profile only.
    pub quota_profiles: PerAgent<Vec<String>>,
    pub docker: DockerSettings,
    pub github: GithubSettings,
    /// The saved Codex Cloud environments and their default (ADR-0018); empty by default.
    pub codex_cloud: CodexCloudSettings,
    /// Update the local agent CLIs in the background while no session uses them.
    pub agent_updates: bool,
    /// Install a newer Traygent release that a background check found by itself, silently and
    /// only while the app is idle (ADR-0020). On by default, also for files saved before it.
    pub auto_install_updates: bool,
    /// Extra profiles per agent, besides the CLI's own home (`default`); `[]` for an agent
    /// whose catalog entry has `profiles: false`.
    pub profiles: PerAgent<Vec<AgentProfile>>,
    /// The profile a new session starts with: `default` or one of `profiles`' ids.
    pub agent_profile: PerAgent<String>,
    /// Extra shared directories and files per agent; empty for an agent whose catalog
    /// entry has `profiles: false`.
    pub profile_share: PerAgent<ProfileShare>,
    /// The local log's level (#109). `debug` also opens a profile sign-in in the visible
    /// terminal instead of running it hidden (#41).
    pub log_level: crate::app_log::Level,
    /// The app language; a file from before the setting reads as `system` (ADR-0019).
    pub language: Language,
}
