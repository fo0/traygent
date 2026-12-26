//! Traygent core: the IPC data model, the agent domain (catalog, settings, recent sessions,
//! detection, launch builder, `state.json`) and the platform-independent rules of the shell.
//! The browser preview serves its own demo snapshot (`src/lib/demo.ts`).

pub mod agent_updates;
pub mod app_log;
pub mod catalog;
pub mod chrome_bridge;
pub mod cloud_envs;
pub mod detect;
pub mod dev_drive;
pub mod github;
pub mod i18n;
pub mod launch;
pub mod models;
pub mod popup;
pub mod ports;
pub mod profiles;
pub mod quota;
pub mod quota_paths;
pub mod recents;
pub mod relocate;
pub mod repo;
pub mod service;
pub mod settings;
pub mod spawn;
pub mod startup;
pub mod store;
pub mod wsl;

#[cfg(test)]
pub(crate) mod testing;

pub use models::*;

#[cfg(feature = "updates")]
pub mod updates;
