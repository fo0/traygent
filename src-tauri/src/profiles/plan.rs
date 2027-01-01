//! What a profile sync or a read of the profiles' facts covers, taken from the settings so that
//! the file system work ([`super::sync`]) runs without the service lock.
use super::status::{self, Facts, Key};
use super::sync::{failed, sync_agent, ProfileReport, NO_HOME};
use super::{recipe, Homes, Linker};
use crate::models::{AgentId, AgentProfile, AppSettings, PerAgent, ProfileShare};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// What to sync or read, taken from the settings under the service lock; the file system
/// work then runs without it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncPlan {
    pub homes: Option<Homes>,
    /// Every agent with a recipe and its extra profiles (possibly none).
    pub agents: Vec<(AgentId, Vec<AgentProfile>)>,
    /// What each agent's profiles share on top of its recipe; checked again by the sync.
    pub share: PerAgent<ProfileShare>,
}

/// The result of a [`SyncPlan`]: the reports of the agents that were synced and every
/// profile's facts, read afterwards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncOutcome {
    /// `None`: the plan only read the facts.
    pub reports: Option<Vec<(AgentId, Vec<ProfileReport>)>>,
    pub facts: HashMap<Key, Facts>,
}

impl SyncPlan {
    pub fn of(homes: Option<&Homes>, settings: &AppSettings) -> Self {
        let agents = AgentId::ALL
            .into_iter()
            .filter(|agent| recipe(*agent).is_some())
            .map(|agent| (agent, settings.profiles.get(agent).clone()))
            .collect();
        Self {
            homes: homes.cloned(),
            agents,
            share: settings.profile_share.clone(),
        }
    }

    /// The same plan for one agent.
    pub fn only(mut self, agent: AgentId) -> Self {
        self.agents.retain(|(listed, _)| *listed == agent);
        self
    }

    /// Reads every profile's facts without syncing.
    pub fn read(&self) -> SyncOutcome {
        SyncOutcome {
            reports: None,
            facts: status::read_all(self.homes.as_ref(), &self.agents),
        }
    }

    /// Syncs every agent that has an extra profile, then reads the facts. An agent without
    /// one is not touched: nothing is created for it.
    pub fn run(&self, linker: &dyn Linker, now: DateTime<Utc>) -> SyncOutcome {
        let reports = self
            .agents
            .iter()
            .map(|(agent, profiles)| {
                let reports = match &self.homes {
                    Some(homes) => {
                        let share = self.share.get(*agent);
                        sync_agent(homes, *agent, profiles, share, linker, now)
                    }
                    None => failed(profiles, NO_HOME.get(), false),
                };
                (*agent, reports)
            })
            .collect();
        SyncOutcome {
            reports: Some(reports),
            ..self.read()
        }
    }
}
