//! The native service behind the IPC commands: owns settings, recent sessions and the last
//! detection, persists through [`store`] and builds every [`Snapshot`] the panel receives.
//! Every state change bumps `revision`, so the panel can drop a snapshot that arrives late.
use crate::detect::Detection;
use crate::i18n::{self, Text};
use crate::launch;
use crate::models::{
    AgentId, AgentStatus, AgentUpdateStatus, AppSettings, CloudStart, EnvId, EnvStatus,
    GithubState, LaunchOptions, LaunchRequest, PerAgent, ProbeState, RecentSession, Snapshot,
};
use crate::store::{self, Persisted};
use crate::{catalog, ports, recents, settings};
use chrono::{DateTime, Utc};
use std::path::PathBuf;

mod agent_updates;
mod app_updates;
mod chrome;
mod cloud;
mod dev_drive;
mod github;
mod launch_prep;
mod network;
mod profiles;
mod relocate;
mod texts;
pub use agent_updates::{NO_LOCAL_AGENT, UPDATE_DETECTING, UPDATE_RUNNING};
pub use chrome::{CHROME_FAILED, CHROME_NO_NODE};
pub use cloud::OriginRead;
pub use github::Listing;
pub use launch_prep::{Prepared, PROFILE_MISSING};
pub use profiles::{SignIn, PROFILE_SYNC_INTERVAL, PROFILE_SYNC_TICK, SYNC_WARNING};
pub use relocate::{Destination, Goal, Movable, MovePlan};
pub use texts::{RECENT_GONE, SAVE_FAILED};

pub struct Service {
    dir: PathBuf,
    state: Persisted,
    /// The notice when `state.json` must not be written; a `Text`, so it is shown in the
    /// language of the moment (ADR-0019).
    read_only: Option<Text>,
    /// The notice after a failed write behind a start; the next successful write clears it.
    save_failed: Option<Text>,
    detection: Option<Detection>,
    detecting: bool,
    /// The running detection probes Docker images that changed since; it runs again.
    stale: bool,
    revision: u64,
    /// The account and listing the snapshot shows; `defaultCloneRoot` is the host's.
    github: GithubState,
    /// Increases whenever the account changes; a listing begun before is dropped.
    github_generation: u64,
    /// The last update run per agent since the app started (`service/agent_updates.rs`).
    agent_updates: PerAgent<Option<AgentUpdateStatus>>,
    /// True while an update run is in progress.
    updating: bool,
    /// When the last update run ended; in memory only.
    last_update_run: Option<std::time::Instant>,
    /// Where profiles live on this host, the facts last read about them and what the last
    /// sync could not do (`service/profiles.rs`).
    profiles: profiles::ProfileState,
    /// Lets Docker sessions control Chrome on this PC (`service/chrome.rs`).
    chrome: crate::chrome_bridge::Bridge,
    /// The folder a move is copying, and its new place (`service/relocate.rs`).
    moving: Option<[String; 2]>,
}

/// A saved settings change; `start_detection` asks the caller to start one (the Docker
/// images changed and none ran; a running one was marked stale and reruns by itself).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub snapshot: Snapshot,
    pub start_detection: bool,
    /// The profile lists changed, or the language did while a profile shows a sync problem
    /// (rendered in the old one): the caller syncs the profiles.
    pub profiles_changed: bool,
    /// The effective language changed: the caller rebuilds what it rendered itself (the
    /// tray menu).
    pub language_changed: bool,
    /// The `settings saved` line; the caller writes it once the service lock is released.
    pub changed: String,
}

/// How a detection run ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DetectionEnd {
    Finished(Box<Snapshot>),
    /// The settings it probed changed: its result is dropped, `detecting` stays on and the
    /// caller probes again with the current images.
    Rerun,
}

impl Service {
    /// Loads `state.json` from `dir` (the app data dir; tests pass a temp dir).
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let loaded = store::load(&dir);
        if let Some(backup) = &loaded.backup {
            eprintln!("Traygent: unreadable state moved to {}", backup.display());
        }
        Self::with(dir, loaded.state, loaded.read_only)
    }

    /// Defaults that are never written, e.g. when no app data dir exists.
    pub fn read_only(notice: Text) -> Self {
        Self::with(PathBuf::new(), Persisted::default(), Some(notice))
    }

    fn with(dir: PathBuf, state: Persisted, read_only: Option<Text>) -> Self {
        // The stored level applies from the first line on (#109).
        crate::app_log::set_level(state.settings.log_level);
        // And the stored language from the first text on (ADR-0019).
        i18n::apply(state.settings.language);
        Self {
            dir,
            read_only,
            save_failed: None,
            detection: None,
            detecting: false,
            stale: false,
            revision: 0,
            github: GithubState {
                account: state.github.clone(),
                ..GithubState::default()
            },
            github_generation: 0,
            agent_updates: PerAgent::default(),
            updating: false,
            last_update_run: None,
            profiles: profiles::ProfileState::default(),
            chrome: Default::default(),
            moving: None,
            state,
        }
    }

    pub fn github(&self) -> &GithubState {
        &self.github
    }

    /// The snapshot's `defaultCloneRoot`, resolved from the host once at startup
    /// ([`crate::repo::default_clone_root`]); a launch resolves it from its own host.
    pub fn set_default_clone_root(&mut self, root: String) {
        self.github.default_clone_root = root;
        self.touch();
    }

    pub fn settings(&self) -> &AppSettings {
        &self.state.settings
    }

    /// The persistent warning the panel shows: read-only state, or the last write failed.
    pub fn notice(&self) -> Option<Text> {
        self.read_only.or(self.save_failed)
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut snapshot = build_snapshot(
            &self.state.settings,
            &self.state.recents,
            self.detection.as_ref(),
            self.detecting,
        );
        snapshot.revision = self.revision;
        snapshot.github = self.github.clone();
        // A stored listing error keeps the language of its listing; shown in today's.
        snapshot.github.error =
            (self.github.error.as_deref()).map(crate::github::rerender_listing_error);
        snapshot.agent_updates = self.agent_update_statuses();
        snapshot.agent_updates_running = self.updating;
        snapshot.profiles = self.profile_statuses();
        snapshot.notice = self.notice().map(Into::into);
        snapshot
    }

    fn touch(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    /// Marks a detection as running; `false` when one already runs (no second probe storm).
    pub fn begin_detection(&mut self) -> bool {
        if std::mem::replace(&mut self.detecting, true) {
            return false;
        }
        self.touch();
        true
    }

    /// Asks for a fresh detection: a running one is marked stale and reruns by itself
    /// ([`DetectionEnd::Rerun`]), else one begins and `true` tells the caller to start it.
    pub fn begin_or_rerun_detection(&mut self) -> bool {
        if self.detecting {
            self.stale = true;
            return false;
        }
        self.begin_detection()
    }

    /// Ends the running detection; `None` (a failed run) keeps the previous results.
    pub fn finish_detection(&mut self, detection: Option<Detection>) -> DetectionEnd {
        if std::mem::take(&mut self.stale) {
            return DetectionEnd::Rerun;
        }
        self.detecting = false;
        if detection.is_some() {
            self.detection = detection;
        }
        self.touch();
        DetectionEnd::Finished(Box::new(self.snapshot()))
    }

    /// Clears a detection that never ran (its thread could not start).
    pub fn abort_detection(&mut self) {
        self.detecting = false;
        self.stale = false;
        self.touch();
    }

    fn persist(&mut self, next: &Persisted) -> Result<(), String> {
        if let Some(notice) = self.read_only {
            return Err(notice.into());
        }
        store::save(&self.dir, next)?;
        self.save_failed = None;
        Ok(())
    }

    /// Persists a change that already happened outside (a spawned terminal, a vault entry):
    /// a failed save only loses it on disk and becomes the snapshot's notice.
    fn persist_or_notice(&mut self, next: &Persisted) {
        if let Err(error) = self.persist(next) {
            eprintln!("Traygent: {error}");
            if self.read_only.is_none() {
                self.save_failed = Some(SAVE_FAILED);
            }
        }
    }

    pub fn save_settings(&mut self, settings: AppSettings) -> Result<Saved, String> {
        let settings = settings::normalize(settings);
        settings::validate(&settings)?;
        let next = Persisted {
            settings,
            ..self.state.clone()
        };
        self.persist(&next)?;
        let changed = crate::app_log::lines::settings_saved(&self.state.settings, &next.settings);
        let level = next.settings.log_level;
        if level != self.state.settings.log_level {
            crate::app_log::set_level(level);
            crate::app_log::info(&format!("settings: log level={}", level.label()));
        }
        // Every text rendered from here on, this save's snapshot included, is in the new
        // language.
        let language_changed =
            i18n::resolve(self.state.settings.language) != i18n::apply(next.settings.language);
        let images_changed = next.settings.docker.images != self.state.settings.docker.images;
        let profiles_changed = next.settings.profiles != self.state.settings.profiles
            || next.settings.profile_share != self.state.settings.profile_share
            || (language_changed && self.has_profile_errors());
        self.state = next;
        self.touch();
        // The Docker statuses depend on the images; a detection with the old ones is stale.
        // So do the statuses' notes, which a detection rendered in the language of its time.
        let start_detection =
            (images_changed || language_changed) && self.begin_or_rerun_detection();
        Ok(Saved {
            snapshot: self.snapshot(),
            start_detection,
            profiles_changed,
            language_changed,
            changed,
        })
    }

    fn commit_recents(&mut self, recents: Vec<RecentSession>) -> Result<Snapshot, String> {
        let next = Persisted {
            recents,
            ..self.state.clone()
        };
        self.persist(&next)?;
        self.state = next;
        self.touch();
        Ok(self.snapshot())
    }

    /// Removing an id that is not listed changes nothing.
    pub fn remove_recent(&mut self, id: &str) -> Result<Snapshot, String> {
        let mut list = self.state.recents.clone();
        if recents::remove(&mut list, id).is_none() {
            return Ok(self.snapshot());
        }
        self.commit_recents(list)
    }

    pub fn restore_recent(&mut self, recent: RecentSession) -> Result<Snapshot, String> {
        if recent.env == EnvId::Wsl {
            return Err(launch::WSL_SOON.into());
        }
        let folder = launch::normalize_folder(&recent.folder)?;
        let options = settings::normalize_options(recent.options.clone());
        settings::validate_options(recent.agent, &options)?;
        let ports = ports::normalize_ports(&recent.ports)?;
        if !ports.is_empty() && recent.env != EnvId::Docker {
            return Err(ports::DOCKER_ONLY.into());
        }
        let repo = recent
            .repo
            .as_ref()
            .map(crate::repo::validate)
            .transpose()?;
        // A cloud row's prompt and environment id are checked like a start's.
        if recent.env == EnvId::Cloud {
            let inputs = launch::cloud::normalized(recent.agent, recent.cloud.as_ref());
            launch::cloud::validate(recent.agent, &inputs)?;
        }
        let mut list = self.state.recents.clone();
        let profile = recents::stored_profile(recent.agent, recent.env, recent.profile.as_deref());
        let docker_socket = recents::stored_socket(recent.env, recent.docker_socket);
        let cloud = recents::stored_cloud(recent.agent, recent.env, recent.cloud.as_ref());
        let recent = RecentSession {
            cloud,
            folder,
            repo,
            options,
            ports,
            profile,
            docker_socket,
            ..recent
        };
        recents::restore(&mut list, recent)?;
        self.commit_recents(list)
    }

    /// „Bearbeiten …“ of a „Workspaces“ row (and the row's agent/profile shortcuts): replaces the
    /// agent, environment, options, ports, profile, „Modell & Denken“ mode (`keep_agent_model`,
    /// #43) and Docker socket (#46) the next restart sends, validated and normalized like a start
    /// (the profile none for „Standard“ and for unsupported agents, the socket false outside
    /// Docker); the entry keeps its place, start time and count. When switching agent or
    /// environment changes `id`, any other existing entry with that target id is dropped so
    /// `(folder, agent, env)` stays unique. `cloud` replaces a cloud row's prompt and
    /// environment (absent: the row keeps its own); no edit moves a row into or out of Cloud
    /// ([`cloud::edited`]).
    #[allow(clippy::too_many_arguments)]
    pub fn update_recent(
        &mut self,
        id: &str,
        agent: AgentId,
        env: EnvId,
        options: LaunchOptions,
        ports: Vec<String>,
        profile: Option<String>,
        keep_agent_model: bool,
        docker_socket: bool,
        cloud: Option<CloudStart>,
    ) -> Result<Snapshot, String> {
        let mut list = self.state.recents.clone();
        let index = list
            .iter()
            .position(|recent| recent.id == id)
            .ok_or(RECENT_GONE)?;
        if env == EnvId::Wsl {
            return Err(launch::WSL_SOON.into());
        }
        if !catalog::entry(agent).environments.contains(&env) {
            return Err(texts::wrong_environment(agent));
        }
        let cloud = cloud::edited(&list[index], agent, env, cloud)?;
        let options = settings::normalize_options(options);
        settings::validate_options(agent, &options)?;
        let ports = ports::normalize_ports(&ports)?;
        if !ports.is_empty() && env != EnvId::Docker {
            return Err(ports::DOCKER_ONLY.into());
        }
        let profile = self.launch_profile(agent, env, profile.as_deref())?;
        let new_id = recents::recent_id(&list[index].folder, agent, env);
        {
            let recent = &mut list[index];
            recent.id = new_id.clone();
            recent.agent = agent;
            recent.env = env;
            recent.options = options;
            recent.ports = ports;
            recent.profile = profile;
            recent.keep_agent_model = keep_agent_model;
            recent.docker_socket = recents::stored_socket(env, docker_socket);
            recent.cloud = cloud;
        }
        if new_id != id {
            let mut pos = 0;
            list.retain(|entry| {
                let keep = pos == index || entry.id != new_id;
                pos += 1;
                keep
            });
        }
        self.commit_recents(list)
    }

    /// Records a start after its terminal spawned. A failed save only loses the history
    /// entry on disk; the session already runs, so it becomes the snapshot's notice.
    pub fn record_launch(&mut self, request: &LaunchRequest, now: DateTime<Utc>) -> RecentSession {
        let mut next = self.state.clone();
        let recent = recents::upsert(&mut next.recents, request, now);
        self.persist_or_notice(&next);
        self.state = next;
        self.touch();
        recent
    }
}

/// Statuses before any detection: probes `unknown`, `local` ready, `wsl` soon.
pub fn initial_statuses() -> (Vec<AgentStatus>, Vec<EnvStatus>) {
    let agents = AgentId::ALL
        .into_iter()
        .flat_map(|agent| {
            [EnvId::Local, EnvId::Docker]
                .map(|env| crate::detect::status(agent, env, ProbeState::Unknown))
        })
        .collect();
    let env = |env, state, detail: Option<String>| EnvStatus {
        env,
        state,
        version: None,
        detail,
    };
    let environments = vec![
        env(EnvId::Local, ProbeState::Ready, None),
        env(EnvId::Docker, ProbeState::Unknown, None),
        env(
            EnvId::Wsl,
            ProbeState::Unavailable,
            Some(crate::detect::SOON.to_string()),
        ),
    ];
    (agents, environments)
}

pub fn build_snapshot(
    settings: &AppSettings,
    recents: &[RecentSession],
    detection: Option<&Detection>,
    detecting: bool,
) -> Snapshot {
    let (agents, environments) = match detection {
        Some(found) => (found.agents.clone(), found.environments.clone()),
        None => initial_statuses(),
    };
    Snapshot {
        demo: false,
        language: i18n::resolve(settings.language),
        settings: settings.clone(),
        catalog: catalog::catalog_with(
            detection.and_then(|found| found.antigravity_models.as_deref()),
        ),
        port_presets: ports::presets(),
        agents,
        environments,
        recents: recents.to_vec(),
        github: GithubState::default(),
        agent_updates: Vec::new(),
        agent_updates_running: false,
        profiles: crate::profiles::status::list(
            None,
            settings,
            &Default::default(),
            &Default::default(),
        ),
        detecting,
        revision: 0,
        notice: None,
        checked_at: detection.map(|found| found.checked_at.clone()),
    }
}

impl Snapshot {
    /// The native shell's snapshot before any detection ran: defaults, no recents.
    pub fn native() -> Self {
        build_snapshot(&AppSettings::default(), &[], None, false)
    }
}

/// Six hex digits for a container name; uniqueness, not secrecy.
pub fn nonce() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    hasher.write_u128(now);
    format!("{:06x}", hasher.finish() & 0x00ff_ffff)
}

#[cfg(test)]
mod tests;
