//! The saved Codex Cloud environments (`settings.codexCloud`, ADR-0018): a user-maintained
//! list of `{ id, name }` and its default. Errors reach the panel in the app language.
use crate::i18n::Text;
use crate::models::{AppSettings, CodexCloudEnvironment, CodexCloudSettings};

pub const MAX_ENVIRONMENTS: usize = 50;
const MAX_ID_CHARS: usize = 64;
const MAX_NAME_CHARS: usize = 60;
const NAME_MISSING: Text = Text::new(
    "The name of a cloud environment is missing.",
    "Der Name eines Cloud-Environments fehlt.",
);
const NAME_INVALID: Text = Text::new(
    "The name of a cloud environment contains invalid characters.",
    "Der Name eines Cloud-Environments enthält unzulässige Zeichen.",
);
const ID_INVALID: Text = Text::new(
    "The ID of a cloud environment is invalid.",
    "Die ID eines Cloud-Environments ist ungültig.",
);
const DEFAULT_MISSING: Text = Text::new(
    "The default cloud environment is not in the list.",
    "Das Standard-Cloud-Environment steht nicht in der Liste.",
);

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
        return Err(NAME_MISSING.into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(crate::tr!(
            en: "The name of a cloud environment is too long (at most {MAX_NAME_CHARS} characters).",
            de: "Der Name eines Cloud-Environments ist zu lang (höchstens {MAX_NAME_CHARS} Zeichen)."
        ));
    }
    if name
        .chars()
        .any(|c| c.is_control() || super::profiles::is_format(c))
    {
        return Err(NAME_INVALID.into());
    }
    Ok(())
}

/// One entry, already trimmed; its id is unique within a list only ([`validate`]).
pub fn validate_entry(entry: &CodexCloudEnvironment) -> Result<(), String> {
    if !is_valid_id(&entry.id) {
        return Err(ID_INVALID.into());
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
        return Err(crate::tr!(
            en: "At most {MAX_ENVIRONMENTS} cloud environments allowed.",
            de: "Höchstens {MAX_ENVIRONMENTS} Cloud-Environments möglich."
        ));
    }
    for (index, entry) in list.iter().enumerate() {
        validate_entry(entry)?;
        if list[..index].iter().any(|other| other.id == entry.id) {
            return Err(crate::tr!(
                en: "Cloud environment ID “{}” is used twice.",
                de: "Cloud-Environment-ID „{}“ ist doppelt vergeben.",
                entry.id
            ));
        }
    }
    let default = &cloud.default_environment;
    if !default.is_empty() && list.iter().all(|entry| &entry.id != default) {
        return Err(DEFAULT_MISSING.into());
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
