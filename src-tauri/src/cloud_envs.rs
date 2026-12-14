//! „Environments abrufen“ (ADR-0018 → Codex Cloud environments): the on-click read of the
//! Codex Cloud environments the signed-in Codex CLI account can use. Writes nothing; the
//! panel merges the answer into the staged `settings.codexCloud`.
//!
//! Order of one read: the gate (`gate.rs`), the sign-in file of the Codex quota read
//! (`quota_paths::quota_source`, `quota::login`), the paged request (`pages.rs` over
//! `http.rs`), one log line (`log.rs`). Without the `updates` feature there is no network
//! client and the read ends after the gate.
use crate::i18n::Text;
use crate::models::{AppSettings, CodexCloudEnvironment, EnvId};
use gate::Gate;
use std::time::Instant;

mod gate;
#[cfg(feature = "updates")]
mod http;
#[cfg(feature = "updates")]
mod log;
#[cfg(feature = "updates")]
mod pages;

/// The saved settings do not list Cloud: the consent for this read is missing.
pub const CLOUD_OFF: Text = Text::new(
    "Turn on Cloud and save first.",
    "Erst Cloud aktivieren und speichern.",
);
/// A read is still running.
pub const BUSY: Text = Text::new(
    "The cloud environments are already being fetched.",
    "Die Cloud-Environments werden bereits abgerufen.",
);
/// The previous read started less than ten seconds ago.
pub const TOO_SOON: Text = Text::new(
    "Please wait a moment before fetching the cloud environments again.",
    "Bitte kurz warten, bevor die Cloud-Environments erneut abgerufen werden.",
);
#[cfg(not(feature = "updates"))]
const UNSUPPORTED: Text = Text::new(
    "This build does not support fetching the cloud environments.",
    "Dieses Build unterstützt kein Abrufen der Cloud-Environments.",
);

/// One gate for the process: the command has no other entry point.
static GATE: Gate = Gate::new();

/// The environments of the Codex CLI's ChatGPT sign-in, validated and de-duplicated.
/// `settings` are the saved ones: the read is refused unless they list Cloud, while another
/// read runs and within ten seconds of the previous one's start.
pub fn read(settings: &AppSettings) -> Result<Vec<CodexCloudEnvironment>, String> {
    read_with(settings, &GATE, Instant::now(), || fetch(settings))
}

/// The gate (ADR-0018 → Consent and gate). Unless it passes it returns before `fetch` runs:
/// no path is resolved, no sign-in file is opened, no request is built and nothing is logged.
fn read_with<T>(
    settings: &AppSettings,
    gate: &Gate,
    now: Instant,
    fetch: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    if !settings.environments.contains(&EnvId::Cloud) {
        return Err(CLOUD_OFF.into());
    }
    let _running = gate.enter(now)?;
    fetch()
}

/// The read itself, logged with one debug line and, for a failed request, an info line.
#[cfg(feature = "updates")]
fn fetch(settings: &AppSettings) -> Result<Vec<CodexCloudEnvironment>, String> {
    let started = Instant::now();
    let mut trace = pages::Trace::default();
    let result = http::read(settings, started, &mut trace);
    let (debug, info) = log::lines(&trace, &result, started.elapsed());
    crate::app_log::debug(|| debug);
    if let Some(info) = info {
        crate::app_log::info(&info);
    }
    result
}

#[cfg(not(feature = "updates"))]
fn fetch(_: &AppSettings) -> Result<Vec<CodexCloudEnvironment>, String> {
    Err(UNSUPPORTED.into())
}

#[cfg(test)]
mod tests;
