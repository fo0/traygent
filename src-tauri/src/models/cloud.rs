//! The cloud group of the IPC contract (ADR-0018): what a cloud start carries and the saved
//! Codex Cloud environments. Mirrors `src/lib/cloudTypes.ts`.
use serde::{Deserialize, Serialize};

/// The inputs of a cloud start, on a [`super::LaunchRequest`] and a
/// [`super::RecentSession`]; absent outside [`super::EnvId::Cloud`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudStart {
    /// The prompt handed to the CLI; `''` = none. Stored in plain text with the row.
    #[serde(default)]
    pub prompt: String,
    /// The Codex Cloud environment id (`--env`); absent = „Standard“ (no `--env`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
}

/// One saved Codex Cloud environment; validated by [`crate::settings::codex_cloud`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexCloudEnvironment {
    /// 1–64 of `A-Z a-z 0-9 _ -`, starting with a letter or digit.
    pub id: String,
    /// Display text: trimmed, 1–60 characters, no control or format characters.
    pub name: String,
}

/// `settings.codexCloud`: the user-maintained list the composer's „Environment“ chip offers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CodexCloudSettings {
    /// Unique ids, at most [`crate::settings::codex_cloud::MAX_ENVIRONMENTS`].
    pub environments: Vec<CodexCloudEnvironment>,
    /// `''` = „Standard“ (no `--env`), else one of `environments`' ids.
    pub default_environment: String,
}
