//! The saved Codex Cloud environments (`settings.codexCloud`, ADR-0018): a user-maintained
//! list of `{ id, name }` and its default. German errors reach the panel.
use crate::models::{AppSettings, CodexCloudEnvironment, CodexCloudSettings};

pub const MAX_ENVIRONMENTS: usize = 50;
const MAX_ID_CHARS: usize = 64;
const MAX_NAME_CHARS: usize = 60;

/// An environment id: 1–64 of `A-Z a-z 0-9 _ -`, starting with a letter or digit, so it can
/// neither break its argv literal nor be read as a flag.
pub fn is_valid_id(id: &str) -> bool {
    id.len() <= MAX_ID_CHARS
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// A name, already trimmed: 1–60 characters without control or format characters.
pub fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Der Name eines Cloud-Environments fehlt.".into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!(
            "Der Name eines Cloud-Environments ist zu lang (höchstens {MAX_NAME_CHARS} Zeichen)."
        ));
    }
    if name
        .chars()
        .any(|c| c.is_control() || super::profiles::is_format(c))
    {
        return Err("Der Name eines Cloud-Environments enthält unzulässige Zeichen.".into());
    }
    Ok(())
}

/// One entry, already trimmed; its id is unique within a list only ([`validate`]).
pub fn validate_entry(entry: &CodexCloudEnvironment) -> Result<(), String> {
    if !is_valid_id(&entry.id) {
        return Err("Die ID eines Cloud-Environments ist ungültig.".into());
    }
    validate_name(&entry.name)
}

/// Trims ids, names and the default.
pub fn normalize(settings: &mut AppSettings) {
    let cloud = &mut settings.codex_cloud;
    for entry in &mut cloud.environments {
        entry.id = entry.id.trim().to_string();
        entry.name = entry.name.trim().to_string();
    }
    cloud.default_environment = cloud.default_environment.trim().to_string();
}

pub fn validate(settings: &AppSettings) -> Result<(), String> {
    validate_list(&settings.codex_cloud)
}

fn validate_list(cloud: &CodexCloudSettings) -> Result<(), String> {
    let list = &cloud.environments;
    if list.len() > MAX_ENVIRONMENTS {
        return Err(format!(
            "Höchstens {MAX_ENVIRONMENTS} Cloud-Environments möglich."
        ));
    }
    for (index, entry) in list.iter().enumerate() {
        validate_entry(entry)?;
        if list[..index].iter().any(|other| other.id == entry.id) {
            return Err(format!(
                "Cloud-Environment-ID „{}“ ist doppelt vergeben.",
                entry.id
            ));
        }
    }
    let default = &cloud.default_environment;
    if !default.is_empty() && list.iter().all(|entry| &entry.id != default) {
        return Err("Das Standard-Cloud-Environment steht nicht in der Liste.".into());
    }
    Ok(())
}

/// Loaded settings, already normalized: an invalid entry and a repeated id are dropped, the
/// list is cut to [`MAX_ENVIRONMENTS`], a default that is not listed becomes `''`.
pub fn sanitize(settings: &mut AppSettings) {
    let cloud = &mut settings.codex_cloud;
    let mut kept: Vec<CodexCloudEnvironment> = Vec::new();
    for entry in cloud.environments.drain(..) {
        let known = kept.iter().any(|other| other.id == entry.id);
        if kept.len() < MAX_ENVIRONMENTS && !known && validate_entry(&entry).is_ok() {
            kept.push(entry);
        }
    }
    cloud.environments = kept;
    let default = &cloud.default_environment;
    if cloud.environments.iter().all(|entry| &entry.id != default) {
        cloud.default_environment.clear();
    }
}

#[cfg(test)]
mod tests;
