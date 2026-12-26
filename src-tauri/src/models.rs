//! The IPC data model, mirrored field by field from `src/lib/types.ts` (camelCase JSON).
//!
//! `src/lib/types.ts` is the contract; every enum here serializes to exactly the TS string
//! union, every optional TS field is an `Option` that is skipped when `None`.
use serde::{Deserialize, Serialize};

mod agent_updates;
mod cloud;
mod github;
mod profiles;
mod settings;
pub use agent_updates::*;
pub use cloud::*;
pub use github::*;
pub use profiles::*;
pub use settings::*;

/// The coding agents Traygent starts.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum AgentId {
    #[default]
    Claude,
    Opencode,
    Codex,
    Antigravity,
}

impl AgentId {
    pub const ALL: [AgentId; 4] = [Self::Claude, Self::Opencode, Self::Codex, Self::Antigravity];

    /// The contract id, as it appears in JSON.
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Opencode => "opencode",
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
        }
    }

    /// The product name shown in the panel, titles and errors.
    pub fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Opencode => "OpenCode",
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
        }
    }
}

/// Subscription limits that can appear on the agent selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QuotaMetric {
    Week,
    Session,
    Fable,
    Sonnet,
    Spark,
    SparkWeek,
    Month,
    Partner,
    PartnerWeek,
}

/// Where a session runs; `wsl` is reserved and never ready yet, `cloud` runs at the agent's
/// provider through the host CLI (ADR-0018).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EnvId {
    #[default]
    Local,
    Docker,
    Wsl,
    Cloud,
}

impl EnvId {
    pub const ALL: [EnvId; 4] = [Self::Local, Self::Docker, Self::Wsl, Self::Cloud];

    pub fn id(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Docker => "docker",
            Self::Wsl => "wsl",
            Self::Cloud => "cloud",
        }
    }

    /// The session runs the CLI installed on the host (Lokal, and Cloud, which hands the
    /// session to the provider through it), not one in a container.
    pub fn uses_host_cli(self) -> bool {
        match self {
            Self::Local | Self::Cloud => true,
            Self::Docker | Self::Wsl => false,
        }
    }
}

/// Unified permission mode; every agent maps it to its own flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PermissionId {
    Ask,
    #[default]
    Auto,
    Bypass,
}

/// Per start only, never a default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionMode {
    #[default]
    New,
    Continue,
    Resume,
}

/// The window a session opens in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TerminalId {
    #[default]
    WindowsTerminal,
    Console,
}

/// Result of a probe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProbeState {
    Ready,
    Missing,
    Stopped,
    Unavailable,
    #[default]
    Unknown,
}

/// One selectable value; `id` `default` sends no flag.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Supported reasoning effort ids when model-specific (e.g. Antigravity);
    /// `Some(vec![])` means fixed reasoning budget (no effort selectable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efforts: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionChoice {
    pub id: PermissionId,
    pub label: String,
    pub hint: String,
    /// Skips every prompt; the panel shows it in the warning colour.
    pub danger: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallInfo {
    /// Best-practice PowerShell one-liner, shown and copyable.
    pub command: String,
    pub docs_url: String,
    /// Update command, when the agent has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update: Option<String>,
    /// Prerequisite shown next to the command, e.g. „Node.js 20+“.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<String>,
}

/// Static per-agent capabilities, sent by Rust so the panel renders generically.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCatalogEntry {
    pub id: AgentId,
    pub label: String,
    /// First entry is `default` (no model flag).
    pub models: Vec<Choice>,
    /// Any model string is allowed besides the listed ones.
    pub free_model: bool,
    /// `[]` = no thinking level; `default` sends no flag.
    pub efforts: Vec<Choice>,
    pub permissions: Vec<PermissionChoice>,
    /// Supported session modes; always contains `new`.
    pub sessions: Vec<SessionMode>,
    /// Environments it can run in.
    pub environments: Vec<EnvId>,
    pub install: InstallInfo,
    /// Several profiles (sign-ins) of this CLI can be kept and started
    /// ([`crate::profiles::recipe`]).
    pub profiles: bool,
}

/// What a start uses; agent defaults and recent sessions store this.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchOptions {
    pub model: String,
    pub effort: String,
    pub permission: PermissionId,
    /// `''` = none; split on whitespace, validated, each part one literal.
    pub extra_args: String,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            model: "default".into(),
            effort: "default".into(),
            permission: PermissionId::Auto,
            extra_args: String::new(),
        }
    }
}

/// A GitHub repository, `github.com/<owner>/<name>` (docs/adr/0005); validated by
/// [`crate::repo::validate`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoRef {
    /// 1–39 of `A-Z a-z 0-9 -`, no leading or trailing `-`.
    pub owner: String,
    /// 1–100 of `A-Z a-z 0-9 . _ -`, not `.`/`..`, without a `.git` suffix.
    pub name: String,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub agent: AgentId,
    pub env: EnvId,
    /// Absolute Windows folder path. With `repo`: `''` derives `<cloneRoot>\<owner>\<name>`; a
    /// folder (a recent's restart) is reused while it exists, else derived as with `''`.
    pub folder: String,
    /// Start in this repository: an existing clone folder is reused, otherwise the session
    /// script clones it first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<RepoRef>,
    pub options: LaunchOptions,
    pub session: SessionMode,
    /// Published ports for a Docker session (`docker run -p`), normalized specs like
    /// `127.0.0.1:3000:3000`; always `[]` for any other environment (docs/SPEC.md → Ports).
    #[serde(default)]
    pub ports: Vec<String>,
    /// The agent profile to start with; absent or `default` = the CLI's own home. Ignored
    /// (normalized to none) for agents without profile support in the selected environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// A workspace row's start of a recent set to „Agent“ (#43): no model or effort flags,
    /// so the agent continues with what it last used. The composer always sends false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_agent_model: bool,
    /// Mount the host Docker socket into the container (docs/SPEC.md → Docker socket);
    /// Docker only, normalized to false for any other environment. The composer sends
    /// `settings.docker.socket`, a workspace row its stored value.
    #[serde(default, skip_serializing_if = "is_false")]
    pub docker_socket: bool,
    /// Prompt and Codex environment of a cloud start (ADR-0018); Cloud only, normalized to
    /// none for any other environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud: Option<CloudStart>,
    /// The letter of the Dev Drive the user chose (ADR-0023); Local only. A repository is used
    /// or cloned there instead of in the clone root; a folder must already be on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dev_drive: Option<char>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentSession {
    /// Stable per (lowercased folder, agent, env).
    pub id: String,
    pub agent: AgentId,
    pub env: EnvId,
    pub folder: String,
    /// The repository the folder was cloned from, when started from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<RepoRef>,
    pub options: LaunchOptions,
    /// The ports the last start published (Docker only, else `[]`).
    #[serde(default)]
    pub ports: Vec<String>,
    /// The profile the last start used; absent for the default one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// „Modell & Denken“ „Agent“ (#43): a row start sends no model or effort and keeps the
    /// stored ones; only „Bearbeiten …“ changes it. Absent (false) = Traygent sets them.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_agent_model: bool,
    /// The last start (or „Bearbeiten …“) passed the host Docker socket; Docker only.
    #[serde(default, skip_serializing_if = "is_false")]
    pub docker_socket: bool,
    /// Prompt and Codex environment the last cloud start used; Cloud only, else absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud: Option<CloudStart>,
    /// RFC 3339.
    pub last_started_at: String,
    pub starts: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatus {
    pub agent: AgentId,
    pub env: EnvId,
    pub state: ProbeState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Resolved CLI path (local only), for the tooltip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Short note in the app language, e.g. „CLI wird beim ersten Start installiert“.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvStatus {
    pub env: EnvId,
    pub state: ProbeState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// `Record<AgentId, T>`: one value per agent, keyed by the agent id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerAgent<T: Default> {
    pub claude: T,
    pub opencode: T,
    pub codex: T,
    pub antigravity: T,
}

impl<T: Default> PerAgent<T> {
    pub fn from_fn(mut value: impl FnMut(AgentId) -> T) -> Self {
        Self {
            claude: value(AgentId::Claude),
            opencode: value(AgentId::Opencode),
            codex: value(AgentId::Codex),
            antigravity: value(AgentId::Antigravity),
        }
    }

    pub fn get(&self, agent: AgentId) -> &T {
        match agent {
            AgentId::Claude => &self.claude,
            AgentId::Opencode => &self.opencode,
            AgentId::Codex => &self.codex,
            AgentId::Antigravity => &self.antigravity,
        }
    }

    pub fn get_mut(&mut self, agent: AgentId) -> &mut T {
        match agent {
            AgentId::Claude => &mut self.claude,
            AgentId::Opencode => &mut self.opencode,
            AgentId::Codex => &mut self.codex,
            AgentId::Antigravity => &mut self.antigravity,
        }
    }
}

/// Mirrors `Snapshot` in `src/lib/types.ts`; replaced wholesale on every change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// `true` only for the browser preview's simulated data; the native shell sends `false`.
    pub demo: bool,
    /// The effective language of `settings.language`, resolved here (ADR-0019): the panel
    /// shows its texts in it, and every text in this snapshot is rendered in it.
    #[serde(default)]
    pub language: crate::i18n::Lang,
    pub settings: AppSettings,
    pub catalog: Vec<AgentCatalogEntry>,
    /// Port checkboxes for Docker sessions, in display order.
    pub port_presets: Vec<PortPreset>,
    /// One per (agent, env) for `local` and `docker`.
    pub agents: Vec<AgentStatus>,
    /// `local` always ready, `docker` probed, `wsl` unavailable (soon); none for `cloud`,
    /// whose readiness is the local CLI's.
    pub environments: Vec<EnvStatus>,
    /// Newest first, at most 20.
    pub recents: Vec<RecentSession>,
    /// The GitHub account and its repository listing.
    pub github: GithubState,
    /// The last update run per agent in catalog order; only agents that had one since the
    /// app started.
    #[serde(default)]
    pub agent_updates: Vec<AgentUpdateStatus>,
    /// True while an agent update run is in progress.
    #[serde(default)]
    pub agent_updates_running: bool,
    /// For every agent with catalog `profiles: true`: `default` first, then settings order.
    #[serde(default)]
    pub profiles: Vec<ProfileStatus>,
    /// True while a detection runs; a `traygent:snapshot` event follows.
    pub detecting: bool,
    /// Increases with every native state change and every finished detection; the panel
    /// drops a snapshot older than the one it shows.
    pub revision: u64,
    /// Persistent warning in the app language, e.g. `state.json` is read-only and nothing is saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    /// RFC 3339 time of the last finished detection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOutcome {
    pub recent: RecentSession,
    pub snapshot: Snapshot,
    /// In the app language, non-fatal: the profiles could not be synced completely; the
    /// session started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

#[cfg(test)]
mod tests;
