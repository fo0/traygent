//! `state.json` in the app data dir: settings, recent sessions, the connected GitHub
//! account's metadata (never its token), the automatic update's attempt record and the network
//! folders the user agreed to, in one versioned file.
//!
//! Writes are atomic (temp file + rename). A file from a newer Traygent is read but never
//! overwritten; a corrupt file is renamed to `state.json.corrupt-<timestamp>` and replaced
//! by defaults. Unknown fields are ignored; missing, unreadable or invalid ones take their
//! default ([`settings::sanitize`]).
use crate::i18n::Text;
use crate::models::{
    AgentId, AgentProfile, AppSettings, GithubAccount, LaunchOptions, RecentSession,
    DEFAULT_PROFILE,
};
use crate::{app_log::Level, github, launch, recents, settings};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub const FILE: &str = "state.json";
pub const VERSION: u64 = 1;
// The read-only notices double as the error of every refused save. Kept as `Text`, so a
// notice follows the language it is shown in (ADR-0019).
pub const NEWER_VERSION: Text = Text::new(
    "Settings and sessions are not saved: state.json comes from a newer Traygent version. Update Traygent.",
    "Einstellungen und Sessions werden nicht gespeichert: state.json stammt aus einer neueren Traygent-Version. Bitte Traygent aktualisieren.",
);
pub const UNREADABLE: Text = Text::new(
    "Settings and sessions are not saved: state.json could not be read and stays unchanged.",
    "Einstellungen und Sessions werden nicht gespeichert: state.json konnte nicht gelesen werden und bleibt unverändert.",
);
pub const NO_APP_DATA: Text = Text::new(
    "Settings and sessions are not saved: no app data folder available.",
    "Einstellungen und Sessions werden nicht gespeichert: kein App-Datenordner verfügbar.",
);
const SAVE_FAILED: Text = Text::new(
    "Settings could not be saved.",
    "Einstellungen konnten nicht gespeichert werden.",
);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Persisted {
    pub settings: AppSettings,
    pub recents: Vec<RecentSession>,
    /// Login, id and source of the connected account; its token lives in the OS vault.
    pub github: Option<GithubAccount>,
    /// The Traygent version an automatic update last started the installer for (ADR-0020);
    /// store-internal, never part of the IPC contract. The loop guard reads it.
    pub app_update_attempt: Option<String>,
    /// The folders on another machine the user agreed to start in (`service/network.rs`);
    /// store-internal, too.
    pub network_folders: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Loaded {
    pub state: Persisted,
    /// The notice when the file must not be written (newer version, unreadable).
    pub read_only: Option<Text>,
    /// Where a corrupt file was moved.
    pub backup: Option<PathBuf>,
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Read-only lookup for the credential helper. An unreadable or incompatible state
/// refuses forwarding; a helper never repairs, moves or writes the settings file.
pub(crate) fn docker_github_account_id(dir: &Path) -> Option<u64> {
    let bytes = std::fs::read(path(dir)).ok()?;
    let state: Value = serde_json::from_slice(without_bom(&bytes)).ok()?;
    if state.get("version")?.as_u64()? != VERSION
        || !state.pointer("/settings/docker/ghToken")?.as_bool()?
    {
        return None;
    }
    parse_account(state.get("github")?).map(|account| account.id)
}

pub fn load(dir: &Path) -> Loaded {
    let file = path(dir);
    let text = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Loaded::default(),
        Err(_) => {
            return Loaded {
                read_only: Some(UNREADABLE),
                ..Loaded::default()
            }
        }
    };
    let parsed = serde_json::from_slice::<Value>(without_bom(&text)).ok();
    let object = parsed.as_ref().and_then(Value::as_object);
    let version = object.and_then(|object| object.get("version")?.as_u64());
    match (object, version) {
        (Some(object), Some(version)) if version >= 1 => Loaded {
            state: parse(object),
            read_only: (version > VERSION).then_some(NEWER_VERSION),
            backup: None,
        },
        _ => back_up(&file),
    }
}

/// Windows PowerShell 5.1 and some editors start a UTF-8 file with a byte order mark, which
/// JSON does not allow; the content behind it is whole (#173).
fn without_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)
}

/// Moves a corrupt file aside; if that fails, defaults are used but nothing is written.
fn back_up(file: &Path) -> Loaded {
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let mut backup = file.with_file_name(format!("{FILE}.corrupt-{stamp}"));
    let mut counter = 1;
    while backup.exists() {
        counter += 1;
        backup = file.with_file_name(format!("{FILE}.corrupt-{stamp}-{counter}"));
    }
    match std::fs::rename(file, &backup) {
        Ok(()) => Loaded {
            backup: Some(backup),
            ..Loaded::default()
        },
        Err(_) => Loaded {
            read_only: Some(UNREADABLE),
            ..Loaded::default()
        },
    }
}

fn parse(object: &Map<String, Value>) -> Persisted {
    let mut settings = object
        .get("settings")
        .and_then(Value::as_object)
        .map(parse_settings)
        .unwrap_or_default();
    // Store-internal, never part of the IPC contract (#143).
    let known = known_items(object.get("knownAgents"))
        .unwrap_or_else(|| settings::shown_agents::LEGACY_AGENTS.to_vec());
    settings::shown_agents::reveal_new(&mut settings, &known);
    let recents = object
        .get("recents")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(parse_recent).collect())
        .unwrap_or_default();
    Persisted {
        settings: settings::sanitize(settings),
        recents: recents::tidy(recents),
        github: object.get("github").and_then(parse_account),
        app_update_attempt: object
            .get("appUpdateAttempt")
            .and_then(Value::as_str)
            .filter(|version| version_like(version))
            .map(str::to_string),
        network_folders: names(object.get("networkFolders"))
            .iter()
            .filter_map(|folder| launch::normalize_folder(folder).ok())
            .filter(|folder| launch::is_remote_folder(folder))
            .collect(),
    }
}

/// A `MAJOR.MINOR.PATCH` of digits; anything else is no attempt record. `updates::auto`
/// compares it.
fn version_like(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    value.len() <= 48
        && parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

/// An account with an unusable login or id is dropped; the user connects again.
fn parse_account(value: &Value) -> Option<GithubAccount> {
    serde_json::from_value::<GithubAccount>(value.clone())
        .ok()
        .filter(|account| account.id != 0 && github::valid_login(&account.login))
}

/// Field by field, so one unknown value (e.g. a terminal a newer version added) only resets
/// that field instead of every setting.
fn parse_settings(object: &Map<String, Value>) -> AppSettings {
    let defaults = AppSettings::default();
    let agents = object.get("agents").and_then(Value::as_object);
    let quota_bars = object.get("quotaBars").and_then(Value::as_object);
    let quota_hide_empty = object.get("quotaHideEmpty").and_then(Value::as_object);
    let quota_reads = object.get("quotaReads").and_then(Value::as_object);
    let quota_profiles = object.get("quotaProfiles").and_then(Value::as_object);
    let docker = object.get("docker").and_then(Value::as_object);
    let images = docker.and_then(|docker| docker.get("images")?.as_object().cloned());
    let profiles = object.get("profiles").and_then(Value::as_object);
    let agent_profile = object.get("agentProfile").and_then(Value::as_object);
    let share = object.get("profileShare").and_then(Value::as_object);
    let mut settings = AppSettings {
        default_agent: field(object, "defaultAgent", defaults.default_agent),
        default_env: field(object, "defaultEnv", defaults.default_env),
        environments: known_items(object.get("environments"))
            .unwrap_or_else(|| defaults.environments.clone()),
        shown_agents: known_items(object.get("shownAgents"))
            .unwrap_or_else(|| defaults.shown_agents.clone()),
        terminal: field(object, "terminal", defaults.terminal),
        shared_window: field(object, "sharedWindow", defaults.shared_window),
        agent_updates: field(object, "agentUpdates", defaults.agent_updates),
        // Absent (a file from before the setting) or unreadable: on, like a fresh install.
        auto_install_updates: field(object, "autoInstallUpdates", defaults.auto_install_updates),
        quota_refresh_minutes: field(
            object,
            "quotaRefreshMinutes",
            defaults.quota_refresh_minutes,
        ),
        log_level: log_level(object),
        // Absent (a file from before the setting) or a newer build's language: `system`.
        language: field(object, "language", defaults.language),
        ..defaults.clone()
    };
    for agent in AgentId::ALL {
        if let Some(options) = agents.and_then(|agents| agents.get(agent.id())?.as_object()) {
            *settings.agents.get_mut(agent) = parse_options(options);
        }
        if let Some(list) = known_items(quota_bars.and_then(|bars| bars.get(agent.id()))) {
            *settings.quota_bars.get_mut(agent) = list;
        }
        // Absent (a file from before the setting) or unreadable: no bar is hidden.
        if let Some(list) = known_items(quota_hide_empty.and_then(|hide| hide.get(agent.id()))) {
            *settings.quota_hide_empty.get_mut(agent) = list;
        }
        // Absent (a file from before the setting) or unreadable: the agent's default.
        if let Some(reads) = quota_reads {
            let fallback = *defaults.quota_reads.get(agent);
            *settings.quota_reads.get_mut(agent) = field(reads, agent.id(), fallback);
        }
        // Absent (a file from before the setting): the start profile only.
        if let Some(list) = quota_profiles.and_then(|shown| shown.get(agent.id())) {
            *settings.quota_profiles.get_mut(agent) = names(Some(list));
        }
        if let Some(images) = &images {
            let fallback = defaults.docker.images.get(agent).clone();
            *settings.docker.images.get_mut(agent) = field(images, agent.id(), fallback);
        }
        // A file from before the profiles has neither: no extra profile, `default` chosen.
        if let Some(list) = profiles.and_then(|profiles| profiles.get(agent.id())?.as_array()) {
            *settings.profiles.get_mut(agent) = list.iter().filter_map(parse_profile).collect();
        }
        // Absent (a file from before the setting): nothing extra is shared.
        if let Some(share) = share.and_then(|share| share.get(agent.id())?.as_object()) {
            let shared = settings.profile_share.get_mut(agent);
            shared.dirs = names(share.get("dirs"));
            shared.files = names(share.get("files"));
        }
        if let Some(chosen) = agent_profile {
            *settings.agent_profile.get_mut(agent) =
                field(chosen, agent.id(), DEFAULT_PROFILE.to_string());
        }
    }
    if let Some(docker) = docker {
        settings.docker.gh_token = field(docker, "ghToken", false);
        settings.docker.ports = field(docker, "ports", Vec::new());
        settings.docker.socket = field(docker, "socket", false);
        // Absent (a file from before the setting) or unreadable: on, like a fresh install.
        settings.docker.manage_node = field(docker, "manageNode", defaults.docker.manage_node);
        settings.docker.chrome = field(docker, "chrome", false);
    }
    if let Some(github) = object.get("github").and_then(Value::as_object) {
        settings.github.clone_root = field(github, "cloneRoot", String::new());
    }
    // Absent (a file from before Cloud): no saved environment; entry by entry, so one
    // unreadable entry is dropped alone. [`settings::sanitize`] validates the rest.
    if let Some(cloud) = object.get("codexCloud").and_then(Value::as_object) {
        settings.codex_cloud.environments =
            known_items(cloud.get("environments")).unwrap_or_default();
        settings.codex_cloud.default_environment =
            field(cloud, "defaultEnvironment", String::new());
    }
    settings
}

/// A „Workspaces“ row; one without a readable folder, agent, environment or start is dropped,
/// an unknown option costs only itself.
fn parse_recent(item: &Value) -> Option<RecentSession> {
    let mut row = item.as_object()?.clone();
    let options = parse_options(row.get("options")?.as_object()?);
    row.insert("options".into(), serde_json::to_value(options).ok()?);
    serde_json::from_value(Value::Object(row)).ok()
}

/// The options of an agent's defaults or a row: an unknown value (e.g. a permission a newer
/// build added) resets only itself (#173).
fn parse_options(object: &Map<String, Value>) -> LaunchOptions {
    let defaults = LaunchOptions::default();
    LaunchOptions {
        model: field(object, "model", defaults.model),
        effort: field(object, "effort", defaults.effort),
        permission: field(object, "permission", defaults.permission),
        extra_args: field(object, "extraArgs", defaults.extra_args),
    }
}

/// `logLevel` (#109); a file from before it keeps a stored „Debug“ (`debug: true`, #41) as
/// `debug`. An unknown value (a newer build's level) reads as `info`.
fn log_level(object: &Map<String, Value>) -> Level {
    match object.get("logLevel") {
        Some(value) => serde_json::from_value(value.clone()).unwrap_or_default(),
        None if object.get("debug") == Some(&Value::Bool(true)) => Level::Debug,
        None => Level::Info,
    }
}

/// The strings of a list; anything else in it is dropped. [`settings::sanitize`] validates.
fn names(value: Option<&Value>) -> Vec<String> {
    let list = value.and_then(Value::as_array).into_iter().flatten();
    list.filter_map(|name| name.as_str().map(str::to_string))
        .collect()
}

/// One malformed entry is dropped, the other profiles kept; [`settings::sanitize`] validates.
fn parse_profile(value: &Value) -> Option<AgentProfile> {
    serde_json::from_value(value.clone()).ok()
}

/// Drop unknown list entries individually. Missing or non-list fields use their default.
fn known_items<T: DeserializeOwned>(value: Option<&Value>) -> Option<Vec<T>> {
    let list = value?.as_array()?;
    let known = list
        .iter()
        .filter_map(|item| serde_json::from_value(item.clone()).ok());
    Some(known.collect())
}

fn field<T: DeserializeOwned>(object: &Map<String, Value>, key: &str, fallback: T) -> T {
    object
        .get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or(fallback)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct File<'a> {
    version: u64,
    /// The agents this Traygent knows; on load, one missing here is new and shown once.
    known_agents: &'a [AgentId],
    settings: &'a AppSettings,
    recents: &'a [RecentSession],
    #[serde(skip_serializing_if = "Option::is_none")]
    github: Option<&'a GithubAccount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    app_update_attempt: Option<&'a str>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    network_folders: &'a [String],
}

/// Writes the whole state atomically: a sibling temp file, flushed, then renamed over.
pub fn save(dir: &Path, state: &Persisted) -> Result<(), String> {
    let file = File {
        version: VERSION,
        known_agents: &AgentId::ALL,
        settings: &state.settings,
        recents: &state.recents,
        github: state.github.as_ref(),
        app_update_attempt: state.app_update_attempt.as_deref(),
        network_folders: &state.network_folders,
    };
    let mut text = serde_json::to_vec_pretty(&file).map_err(|_| SAVE_FAILED)?;
    text.push(b'\n');
    std::fs::create_dir_all(dir).map_err(|_| SAVE_FAILED)?;
    let temp = dir.join(format!("{FILE}.tmp-{}", std::process::id()));
    let written = write_synced(&temp, &text).and_then(|()| std::fs::rename(&temp, path(dir)));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
        return Err(SAVE_FAILED.into());
    }
    Ok(())
}

fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests;
