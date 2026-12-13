//! The agent-update part of the IPC data model (#16), mirrored from `src/lib/agentUpdateTypes.ts`.
use super::AgentId;
use serde::{Deserialize, Serialize};

/// Where an agent's last update run stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentUpdateState {
    /// The run works on this agent right now; a local start is refused meanwhile.
    Running,
    /// The update command installed another version.
    Updated,
    /// The update command succeeded and the version stayed.
    Current,
    /// A session (or an unreadable process list) kept the update from running.
    InUse,
    Failed,
}

/// The Docker tools-volume part of an agent's update run (#26).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentDockerUpdate {
    pub state: AgentUpdateState,
    /// The CLI version in the Docker volume after the run, when known (`updated`, `current`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The version before the run; only for `updated`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// What kept the Docker update from running; only for `inUse`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The last update run of one agent's CLI (local and/or Docker volume) since the app started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentUpdateStatus {
    pub agent: AgentId,
    pub state: AgentUpdateState,
    /// The CLI version after the run, when known (`updated`, `current`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The version before the run; only for `updated`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// What kept the update from running; only for `inUse`: the process's path, image name
    /// or `pkg` line, or a reason in the app language when the process list could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Result of updating the agent's Docker tools volume, when a volume existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docker: Option<AgentDockerUpdate>,
    /// True when no local CLI was present and only the Docker tools volume ran.
    #[serde(default, skip_serializing_if = "is_false")]
    pub docker_only: bool,
    /// RFC 3339 time the state was reached.
    pub at: String,
}
