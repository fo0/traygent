//! The answer of Antigravity CLI's `agy usage --json`: prints one JSON object whose
//! `command.data.groups` carry the remaining fraction and reset time per bucket.
use super::{AgentQuota, QuotaWindow};
use crate::i18n::Text;
use crate::models::QuotaMetric;
use crate::profiles::files::without_bom;
use chrono::{DateTime, SecondsFormat};
use serde::Deserialize;
use std::collections::BTreeMap;

pub(super) const UNREADABLE: Text = Text::new(
    "The output of the Antigravity CLI is not readable.",
    "Die Ausgabe der Antigravity-CLI ist nicht lesbar.",
);
pub(super) const NO_SUBSCRIPTION: Text = Text::new(
    "The Antigravity CLI reports no subscription quota for this sign-in.",
    "Die Antigravity-CLI meldet kein Abo-Kontingent für diese Anmeldung.",
);
pub(super) const SIGNED_OUT: Text = Text::new(
    "Sign in to Antigravity to see the quota.",
    "Bei Antigravity anmelden, um das Kontingent zu sehen.",
);
pub(super) const CLI_ERROR: Text = Text::new(
    "The Antigravity CLI reports an error.",
    "Die Antigravity-CLI meldet einen Fehler.",
);

#[derive(Deserialize)]
struct Printed {
    status: Option<String>,
    error: Option<String>,
    command: Option<Command>,
}

#[derive(Deserialize)]
struct Command {
    name: Option<String>,
    data: Option<Data>,
}

#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    name: Option<String>,
    #[serde(default)]
    buckets: Vec<Bucket>,
}

#[derive(Deserialize)]
struct Bucket {
    id: Option<String>,
    window: Option<String>,
    remaining_fraction: Option<f64>,
    reset_time: Option<String>,
}

/// Parses `agy usage --json` stdout into [`AgentQuota`]. A leading BOM or extra non-JSON
/// lines before the JSON object are skipped.
pub(super) fn parse(stdout: &[u8]) -> AgentQuota {
    let text = String::from_utf8_lossy(without_bom(stdout));
    let Some(printed) = parse_printed(&text) else {
        return AgentQuota::unavailable(UNREADABLE);
    };
    if printed.status.as_deref() == Some("ERROR") {
        let error = printed.error.as_deref().unwrap_or_default().to_lowercase();
        let auth = [
            "login",
            "sign in",
            "unauthenticated",
            "not authenticated",
            "auth",
        ]
        .iter()
        .any(|word| error.contains(word));
        return AgentQuota::unavailable(if auth { SIGNED_OUT } else { CLI_ERROR });
    }
    let Some(command) = printed
        .command
        .filter(|command| command.name.as_deref() == Some("usage"))
    else {
        return AgentQuota::unavailable(UNREADABLE);
    };
    let Some(data) = command.data else {
        return AgentQuota::unavailable(UNREADABLE);
    };
    let mut windows = BTreeMap::new();
    for group in &data.groups {
        let group_name = group.name.as_deref().unwrap_or_default();
        for bucket in &group.buckets {
            let Some(metric) = metric(group_name, bucket) else {
                continue;
            };
            let Some(remaining) = bucket
                .remaining_fraction
                .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
            else {
                continue;
            };
            let used = (((1.0 - remaining) * 1000.0).round() / 10.0).clamp(0.0, 100.0);
            let reset_at = bucket.reset_time.as_deref().and_then(reset_time);
            windows
                .entry(metric)
                .or_insert(QuotaWindow { used, reset_at });
        }
    }
    if windows.is_empty() {
        return AgentQuota::unavailable(NO_SUBSCRIPTION);
    }
    AgentQuota {
        windows,
        detail: None,
        retry_after_secs: None,
    }
}

fn parse_printed(text: &str) -> Option<Printed> {
    if let Ok(printed) = serde_json::from_str::<Printed>(text.trim()) {
        return Some(printed);
    }
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with('{') {
            if let Ok(printed) = serde_json::from_str::<Printed>(text[offset..].trim()) {
                return Some(printed);
            }
        }
        offset += line.len();
    }
    None
}

fn metric(group: &str, bucket: &Bucket) -> Option<QuotaMetric> {
    let id = bucket.id.as_deref().unwrap_or_default().to_lowercase();
    match id.as_str() {
        "gemini-weekly" => return Some(QuotaMetric::Week),
        "gemini-5h" => return Some(QuotaMetric::Session),
        "3p-weekly" => return Some(QuotaMetric::PartnerWeek),
        "3p-5h" => return Some(QuotaMetric::Partner),
        _ => {}
    }
    let group = group.to_lowercase();
    let window = bucket.window.as_deref().unwrap_or_default().to_lowercase();
    let gemini = group.contains("gemini");
    let partner = group.contains("claude")
        || group.contains("gpt")
        || group.contains("3p")
        || group.contains("partner");
    match (gemini, partner, window.as_str()) {
        (true, _, "weekly") => Some(QuotaMetric::Week),
        (true, _, "5h") => Some(QuotaMetric::Session),
        (_, true, "weekly") => Some(QuotaMetric::PartnerWeek),
        (_, true, "5h") => Some(QuotaMetric::Partner),
        _ => None,
    }
}

/// Unused 100%-remaining buckets carry epoch 0 (`1970-01-01T00:00:00Z`): treat as no reset
/// yet, so the panel shows `0 %` instead of an expired window.
fn reset_time(text: &str) -> Option<String> {
    let dt = DateTime::parse_from_rfc3339(text.trim()).ok()?;
    if dt.timestamp() <= 0 {
        return None;
    }
    Some(dt.to_utc().to_rfc3339_opts(SecondsFormat::AutoSi, true))
}

#[cfg(test)]
mod tests;
