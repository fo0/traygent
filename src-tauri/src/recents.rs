//! Recent sessions: one entry per (folder, agent, env), newest first, at most [`MAX_RECENTS`].
use crate::i18n::Text;
use crate::models::{
    AgentId, CloudStart, EnvId, LaunchRequest, RecentSession, RepoRef, SessionMode,
};
use crate::ports;
use chrono::{DateTime, SecondsFormat, Utc};
use sha2::{Digest, Sha256};

pub const MAX_RECENTS: usize = 20;
const NOT_RESTORABLE: Text = Text::new(
    "The entry cannot be restored.",
    "Eintrag kann nicht wiederhergestellt werden.",
);
const ALREADY_LISTED: Text = Text::new(
    "This workspace is already in “Workspaces”.",
    "Dieser Workspace steht schon in „Workspaces“.",
);

/// Stable id: the first 16 hex digits of SHA-256 over the lowercased folder, agent and env.
pub fn recent_id(folder: &str, agent: AgentId, env: EnvId) -> String {
    let key = format!("{}\n{}\n{}", folder.to_lowercase(), agent.id(), env.id());
    hex_prefix(&Sha256::digest(key.as_bytes()), 16)
}

pub(crate) fn hex_prefix(bytes: &[u8], digits: usize) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .take(digits)
        .map(|nibble| char::from_digit(u32::from(nibble), 16).unwrap_or('0'))
        .collect()
}

pub fn timestamp(now: DateTime<Utc>) -> String {
    now.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn started(recent: &RecentSession) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(&recent.last_started_at)
        .ok()
        .map(|time| time.with_timezone(&Utc))
}

/// Newest first; entries with an unreadable time sink to the end.
fn sort(list: &mut [RecentSession]) {
    list.sort_by_key(|recent| std::cmp::Reverse(started(recent)));
}

/// Records a start: bumps `starts` and `lastStartedAt`, replaces the options, ports, Docker
/// socket and profile (stored normalized), moves it first. A start of the same folder by path
/// keeps the repository the entry was cloned from. The entry's `keep_agent_model` never
/// changes here (only „Bearbeiten …“ sets it); a start that kept the agent's model keeps the
/// stored model and effort too (#43). A resumed cloud session („Fortsetzen“, „Auswahl“) sends
/// no prompt, environment or model — the CLI takes none on a resume — so an existing entry
/// keeps its stored cloud inputs and model; only a new session replaces them.
pub fn upsert(
    list: &mut Vec<RecentSession>,
    request: &LaunchRequest,
    now: DateTime<Utc>,
) -> RecentSession {
    let id = recent_id(&request.folder, request.agent, request.env);
    let previous = list
        .iter()
        .position(|recent| recent.id == id)
        .map(|index| list.remove(index));
    let starts = previous.as_ref().map_or(0, |recent| recent.starts);
    let keep_agent_model = previous
        .as_ref()
        .is_some_and(|recent| recent.keep_agent_model);
    let mut options = request.options.clone();
    if let Some(stored) = previous.as_ref().filter(|_| request.keep_agent_model) {
        options.model = stored.options.model.clone();
        options.effort = stored.options.effort.clone();
    }
    let resumed = previous
        .as_ref()
        .filter(|_| request.env == EnvId::Cloud && request.session != SessionMode::New);
    if let Some(stored) = resumed {
        options.model = stored.options.model.clone();
    }
    let inputs = resumed.map_or(request.cloud.as_ref(), |stored| stored.cloud.as_ref());
    let cloud = stored_cloud(request.agent, request.env, inputs);
    let repo = stored_repo(request.repo.as_ref())
        .or_else(|| previous.and_then(|recent| stored_repo(recent.repo.as_ref())));
    let recent = RecentSession {
        id,
        agent: request.agent,
        env: request.env,
        folder: request.folder.clone(),
        repo,
        options,
        ports: stored_ports(request.env, &request.ports),
        profile: stored_profile(request.agent, request.env, request.profile.as_deref()),
        keep_agent_model,
        docker_socket: stored_socket(request.env, request.docker_socket),
        cloud,
        last_started_at: timestamp(now),
        starts: starts.saturating_add(1),
    };
    list.insert(0, recent.clone());
    list.truncate(MAX_RECENTS);
    recent
}

pub fn remove(list: &mut Vec<RecentSession>, id: &str) -> Option<RecentSession> {
    let index = list.iter().position(|recent| recent.id == id)?;
    Some(list.remove(index))
}

/// Undo of [`remove`]: re-inserts the entry in time order, never silently without it. In a
/// full list the oldest entry of another folder makes room: an undone switch brings two rows
/// of one folder back, and neither may push out the other. An id held since the removal by
/// another start — the entry started again, or another row switched to it — keeps its holder
/// and is refused; the same start, edited since or back already, becomes the given entry.
pub fn restore(list: &mut Vec<RecentSession>, recent: RecentSession) -> Result<(), String> {
    if started(&recent).is_none() || recent.starts == 0 {
        return Err(NOT_RESTORABLE.into());
    }
    let recent = RecentSession {
        id: recent_id(&recent.folder, recent.agent, recent.env),
        ..recent
    };
    if let Some(holder) = list.iter_mut().find(|entry| entry.id == recent.id) {
        if holder.last_started_at != recent.last_started_at || holder.starts != recent.starts {
            return Err(ALREADY_LISTED.into());
        }
        *holder = recent;
        return Ok(());
    }
    sort(list);
    let folder = recent.folder.to_lowercase();
    while list.len() >= MAX_RECENTS {
        let other = list
            .iter()
            .rposition(|entry| entry.folder.to_lowercase() != folder);
        list.remove(other.unwrap_or(list.len() - 1));
    }
    list.push(recent);
    sort(list);
    Ok(())
}

/// What follows `folder` in `path` (empty for the folder itself); none when `path` is not in
/// it. Windows ignores case.
pub(crate) fn below<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    let folder = folder.trim_end_matches('\\');
    let head = path.get(..folder.len())?;
    let rest = &path[folder.len()..];
    (head.to_lowercase() == folder.to_lowercase() && (rest.is_empty() || rest.starts_with('\\')))
        .then_some(rest)
}

/// The rows after the folder `from` moved to `to`: each row in it follows, under its new id.
/// A row that already named the new place gives way to the one started last.
pub fn moved(mut list: Vec<RecentSession>, from: &str, to: &str) -> Vec<RecentSession> {
    for recent in &mut list {
        if let Some(rest) = below(&recent.folder, from) {
            recent.folder = format!("{to}{rest}");
            recent.id = recent_id(&recent.folder, recent.agent, recent.env);
        }
    }
    tidy(list)
}

/// Ports as a recent keeps them: normalized, Docker only; an invalid list is dropped, so a
/// tampered `state.json` never hands one to a restart.
pub fn stored_ports(env: EnvId, list: &[String]) -> Vec<String> {
    (env == EnvId::Docker)
        .then(|| ports::normalize_ports(list).ok())
        .flatten()
        .unwrap_or_default()
}

/// The Docker socket as a recent keeps it: Docker only, false for any other environment.
pub fn stored_socket(env: EnvId, socket: bool) -> bool {
    socket && env == EnvId::Docker
}

/// The cloud inputs as a recent keeps them: on every Cloud row (empty inputs without any),
/// none for any other environment, and only what the agent takes
/// ([`crate::launch::cloud::normalized`]) — no environment unless the agent is Codex, no
/// prompt for Antigravity. A prompt over the length limit becomes empty and an environment id
/// of the wrong format is dropped, so a tampered `state.json` never carries either into a
/// snapshot. The launch plan validates prompt and environment id on every start.
pub fn stored_cloud(agent: AgentId, env: EnvId, cloud: Option<&CloudStart>) -> Option<CloudStart> {
    use crate::launch::cloud::{normalized, MAX_PROMPT_CHARS};
    (env == EnvId::Cloud).then(|| {
        let mut cloud = normalized(agent, cloud);
        if cloud.prompt.chars().count() > MAX_PROMPT_CHARS {
            cloud.prompt.clear();
        }
        cloud.environment = cloud
            .environment
            .filter(|id| crate::settings::codex_cloud::is_valid_id(id));
        cloud
    })
}

/// The profile as a recent keeps it: an id of an extra profile of a supported agent; the
/// default profile, another environment and a malformed id are stored as none. Whether the
/// profile still exists is checked at the start.
pub fn stored_profile(agent: AgentId, env: EnvId, profile: Option<&str>) -> Option<String> {
    profile
        .filter(|id| crate::profiles::supported(agent, env) && crate::profiles::is_valid_id(id))
        .map(str::to_string)
}

/// The repository as a recent keeps it: validated, an invalid one dropped (the folder still
/// starts).
pub fn stored_repo(repo: Option<&RepoRef>) -> Option<RepoRef> {
    repo.and_then(|repo| crate::repo::validate(repo).ok())
}

/// Loaded lists: ports ([`stored_ports`]), the Docker socket ([`stored_socket`]), cloud
/// inputs ([`stored_cloud`]), repositories ([`stored_repo`]) and profiles
/// ([`stored_profile`]) sanitized, duplicates dropped (first wins after sorting) and the cap kept.
pub fn tidy(mut list: Vec<RecentSession>) -> Vec<RecentSession> {
    for recent in &mut list {
        recent.ports = stored_ports(recent.env, &recent.ports);
        recent.docker_socket = stored_socket(recent.env, recent.docker_socket);
        recent.repo = stored_repo(recent.repo.as_ref());
        recent.cloud = stored_cloud(recent.agent, recent.env, recent.cloud.as_ref());
        recent.profile = stored_profile(recent.agent, recent.env, recent.profile.as_deref());
    }
    sort(&mut list);
    let mut seen = std::collections::HashSet::new();
    list.retain(|recent| seen.insert(recent.id.clone()));
    list.truncate(MAX_RECENTS);
    list
}

#[cfg(test)]
mod tests;
