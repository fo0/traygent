//! The agent-profile part of the IPC data model (#33), mirrored from `src/lib/types.ts`.
use super::AgentId;
use crate::i18n::Text;
use serde::{Deserialize, Serialize};

/// The id of the profile every agent has: the CLI's own home.
pub const DEFAULT_PROFILE: &str = "default";
/// The label of the default profile, in the app language.
pub const DEFAULT_PROFILE_LABEL: Text = Text::new("Default", "Standard");
/// The name no extra profile may carry, whatever the language: the default profile's German
/// label, reserved since before English (ADR-0019) — so no saved profile is dropped when the
/// language changes; the panel reserves the same (`profiles.ts → RESERVED_LABEL`).
pub const RESERVED_PROFILE_LABEL: &str = "Standard";

/// An extra profile of an agent: its own sign-in, everything else kept in sync.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentProfile {
    /// `^[a-z0-9][a-z0-9-]{0,23}$`, never `default`; names the profile directory.
    pub id: String,
    /// Trimmed, 1–24 characters, unique per agent (case-insensitive).
    pub label: String,
    /// The profile's mark (#119): trimmed, 1–2 characters, no control characters; absent
    /// (or blank, normalized away) for the label's first letter. Shown upper case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// What an agent's profiles share on top of its recipe: plain names inside the config
/// directory ([`crate::profiles::share::check_name`]), at most 16 each, unique together.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProfileShare {
    /// Directories linked into the default home.
    pub dirs: Vec<String>,
    /// Files synced whole, the newest winning.
    pub files: Vec<String>,
}

/// What Traygent knows about one profile on this host; read at detection, after a sync and
/// after a settings save.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStatus {
    pub agent: AgentId,
    /// `default` or an [`AgentProfile::id`].
    pub id: String,
    pub label: String,
    /// The [`AgentProfile::icon`]; absent for „Standard“ and a profile without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The profile's config directory; `''` when the host has no usable user profile.
    pub dir: String,
    /// The profile's credentials file holds a sign-in: a non-blank
    /// `claudeAiOauth.refreshToken`, or a non-empty file that does not parse (mid-write). No
    /// token is ever read out of it.
    pub signed_in: bool,
    /// The signed-in account's e-mail address, when the CLI recorded one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// The subscription the credentials name (`claudeAiOauth.subscriptionType`, e.g. `max`),
    /// while signed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// RFC 3339 time of the last sync without an error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synced_at: Option<String>,
    /// In the app language: what the last sync could not do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_error: Option<String>,
}
