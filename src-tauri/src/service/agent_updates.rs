//! The agent update runs (#16): which run is in progress and each agent's last status.
//!
//! The process list and the update commands run in [`crate::agent_updates`] without the
//! service; these methods only commit their results, so the shell never holds the service
//! lock on a process. `updating` dedupes a run, every change bumps `revision`.
use super::Service;
use crate::agent_updates::{self, AgentUpdateTarget, DockerTarget};
use crate::i18n::Text;
use crate::models::{AgentId, AgentUpdateState, AgentUpdateStatus, EnvId};
use crate::settings;
use std::time::Instant;

/// `update_agents` while a run is in progress.
pub const UPDATE_RUNNING: Text = Text::new(
    "Agents are already being updated.",
    "Agenten werden bereits aktualisiert.",
);
/// `update_agents` before the local CLIs are known.
pub const UPDATE_DETECTING: Text = Text::new(
    "The agents are still being detected. Try again in a moment.",
    "Die Agenten werden noch gesucht. Bitte gleich noch einmal versuchen.",
);
/// `update_agents` when the last detection found neither a local CLI nor a Docker volume.
pub const NO_LOCAL_AGENT: Text = Text::new("No agent installed.", "Kein Agent installiert.");
/// Every `by` a run writes as a text rather than a process path, image name or `pkg` line.
const BY_TEXTS: [Text; 4] = [
    agent_updates::LIST_UNREADABLE,
    agent_updates::PROCESS_UNREADABLE,
    agent_updates::DOCKER_LIST_UNREADABLE,
    agent_updates::DOCKER_CONTAINER_RUNNING,
];

impl Service {
    /// The ready local CLIs and/or installed Docker tools volumes a run updates, in catalog
    /// order; `None` while a detection runs or before the first one finished (the caller
    /// retries later).
    pub fn agent_update_targets(&self) -> Option<Vec<AgentUpdateTarget>> {
        let detection = self.detection.as_ref().filter(|_| !self.detecting)?;
        let ready = AgentId::ALL
            .into_iter()
            .filter_map(|agent| {
                let local = detection.clis.get(agent).clone();
                let docker = detection
                    .docker
                    .as_ref()
                    .filter(|_| detection.docker_tools_installed(agent))
                    .and_then(|docker| {
                        let image = self.state.settings.docker.images.get(agent);
                        settings::is_valid_image(image).then(|| DockerTarget {
                            docker: docker.clone(),
                            image: image.clone(),
                        })
                    });
                (local.is_some() || docker.is_some()).then_some(AgentUpdateTarget {
                    agent,
                    local,
                    docker,
                })
            })
            .collect();
        Some(ready)
    }

    /// Marks an update run as in progress; `false` while one already is.
    pub fn begin_agent_updates(&mut self) -> bool {
        if std::mem::replace(&mut self.updating, true) {
            return false;
        }
        self.touch();
        true
    }

    /// Begins a run over the ready local CLIs and/or Docker tools volumes for the
    /// `update_agents` command; refused, beginning nothing, while one runs, while the CLIs
    /// are not known and without one.
    pub fn start_agent_updates(&mut self) -> Result<Vec<AgentUpdateTarget>, String> {
        if self.updating {
            return Err(UPDATE_RUNNING.into());
        }
        let targets = self.agent_update_targets().ok_or(UPDATE_DETECTING)?;
        if targets.is_empty() {
            return Err(NO_LOCAL_AGENT.into());
        }
        self.begin_agent_updates();
        Ok(targets)
    }

    /// The schedule's start, once [`Self::agent_updates_due`] agreed: `None` while the CLIs
    /// are not known (the next tick retries). Without a ready target nothing begins, but
    /// the attempt counts as a run ended at `now`, so the schedule waits the full interval
    /// instead of trying every tick.
    pub fn start_scheduled_agent_updates(
        &mut self,
        now: Instant,
    ) -> Option<Vec<AgentUpdateTarget>> {
        let targets = self.agent_update_targets()?;
        if targets.is_empty() {
            self.last_update_run = Some(now);
            return None;
        }
        self.begin_agent_updates().then_some(targets)
    }

    /// Replaces the agent's status with the one a run just reached.
    pub fn set_agent_update(&mut self, status: AgentUpdateStatus) {
        let agent = status.agent;
        *self.agent_updates.get_mut(agent) = Some(status);
        self.touch();
    }

    /// True while a run works on this agent's local CLI.
    pub fn agent_updating(&self, agent: AgentId) -> bool {
        let status = self.agent_updates.get(agent).as_ref();
        status
            .is_some_and(|status| !status.docker_only && status.state == AgentUpdateState::Running)
    }

    /// True while a run works on this agent's Docker tools volume.
    pub fn agent_docker_updating(&self, agent: AgentId) -> bool {
        self.agent_updates
            .get(agent)
            .as_ref()
            .and_then(|status| status.docker.as_ref())
            .is_some_and(|docker| docker.state == AgentUpdateState::Running)
    }

    /// True while a run works on this agent's CLI in `env`.
    pub fn agent_updating_in(&self, agent: AgentId, env: EnvId) -> bool {
        match env {
            // A cloud session starts through the host CLI the update replaces.
            EnvId::Local | EnvId::Cloud => self.agent_updating(agent),
            EnvId::Docker => self.agent_docker_updating(agent),
            EnvId::Wsl => false,
        }
    }

    /// Ends the run. A status still `running` belongs to a run that died (a panic): it ends
    /// as `failed`, so no start stays refused.
    pub fn finish_agent_updates(&mut self, now: Instant) {
        self.updating = false;
        self.last_update_run = Some(now);
        for agent in AgentId::ALL {
            if let Some(status) = self.agent_updates.get_mut(agent) {
                let mut crashed = false;
                if status.state == AgentUpdateState::Running {
                    status.state = AgentUpdateState::Failed;
                    crashed = true;
                }
                if let Some(docker) = status.docker.as_mut() {
                    if docker.state == AgentUpdateState::Running {
                        docker.state = AgentUpdateState::Failed;
                        crashed = true;
                    }
                }
                if crashed {
                    status.at = crate::recents::timestamp(chrono::Utc::now());
                }
            }
        }
        self.touch();
    }

    /// Clears a run that never started (its thread could not start); the schedule's wait
    /// is not reset.
    pub fn abort_agent_updates(&mut self) {
        self.updating = false;
        self.touch();
    }

    /// Whether the background schedule should start a run now: the setting is on, none is
    /// in progress and [`agent_updates::due`] agrees. `started` is the app's start.
    pub fn agent_updates_due(&self, started: Instant, now: Instant) -> bool {
        let since = |earlier: Instant| now.saturating_duration_since(earlier);
        !self.updating
            && agent_updates::due(
                self.state.settings.agent_updates,
                since(started),
                self.last_update_run.map(since),
            )
    }

    /// The statuses for the snapshot, in catalog order; a `by` that is one of the run's own
    /// texts is rendered in the current language, whichever one the run wrote it in.
    pub(super) fn agent_update_statuses(&self) -> Vec<AgentUpdateStatus> {
        let rerender = |by: &mut Option<String>| {
            if let Some(text) = by.as_deref().and_then(|by| Text::rerender(by, &BY_TEXTS)) {
                *by = Some(text.to_string());
            }
        };
        AgentId::ALL
            .into_iter()
            .filter_map(|agent| self.agent_updates.get(agent).clone())
            .map(|mut status| {
                rerender(&mut status.by);
                if let Some(docker) = status.docker.as_mut() {
                    rerender(&mut docker.by);
                }
                status
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
