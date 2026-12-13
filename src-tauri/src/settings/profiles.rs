//! The profile settings (#33): extra profiles per agent and the one a new session starts
//! with. German errors reach the panel.
use crate::models::{AgentId, AgentProfile, AppSettings, DEFAULT_PROFILE, DEFAULT_PROFILE_LABEL};
use crate::profiles::{self, MAX_PROFILES};

const MAX_LABEL_CHARS: usize = 24;
/// A profile's mark (#119): one or two characters, counted as characters, not bytes.
const MAX_ICON_CHARS: usize = 2;

/// Trims ids, labels and marks (a blank mark is none); a default profile that is not (or no longer) listed becomes
/// `default`, so removing a profile never blocks the save.
pub fn normalize(settings: &mut AppSettings) {
    for agent in AgentId::ALL {
        for profile in settings.profiles.get_mut(agent).iter_mut() {
            profile.id = profile.id.trim().to_string();
            profile.label = profile.label.trim().to_string();
            profile.icon = profile
                .icon
                .as_deref()
                .map(str::trim)
                .filter(|icon| !icon.is_empty())
                .map(str::to_string);
        }
        let chosen = settings.agent_profile.get(agent).trim().to_string();
        let listed = settings
            .profiles
            .get(agent)
            .iter()
            .any(|profile| profile.id == chosen);
        *settings.agent_profile.get_mut(agent) = if listed {
            chosen
        } else {
            DEFAULT_PROFILE.into()
        };
    }
}

pub fn validate(settings: &AppSettings) -> Result<(), String> {
    for agent in AgentId::ALL {
        validate_list(agent, settings.profiles.get(agent))?;
    }
    Ok(())
}

fn validate_list(agent: AgentId, list: &[AgentProfile]) -> Result<(), String> {
    let name = agent.label();
    if list.is_empty() {
        return Ok(());
    }
    if profiles::recipe(agent).is_none() {
        return Err(format!("{name} unterstützt keine Profile."));
    }
    if list.len() > MAX_PROFILES {
        return Err(format!(
            "Höchstens {MAX_PROFILES} Profile für {name} möglich."
        ));
    }
    for (index, profile) in list.iter().enumerate() {
        validate_profile(agent, profile)?;
        let earlier = &list[..index];
        if earlier.iter().any(|other| other.id == profile.id) {
            return Err(format!(
                "Profil-ID „{}“ für {name} ist doppelt vergeben.",
                profile.id
            ));
        }
        let label = profile.label.to_lowercase();
        if earlier
            .iter()
            .any(|other| other.label.to_lowercase() == label)
        {
            return Err(format!(
                "Profilname „{}“ für {name} ist doppelt vergeben.",
                profile.label
            ));
        }
    }
    Ok(())
}

fn validate_profile(agent: AgentId, profile: &AgentProfile) -> Result<(), String> {
    let name = agent.label();
    if !profiles::is_valid_id(&profile.id) {
        return Err(format!(
            "Profil-ID für {name} ist ungültig: nur a–z, 0–9 und „-“, höchstens 24 Zeichen, nicht „default“."
        ));
    }
    let label = &profile.label;
    if label.is_empty() {
        return Err(format!("Profilname für {name} fehlt."));
    }
    if label.chars().count() > MAX_LABEL_CHARS {
        return Err(format!(
            "Profilname für {name} ist zu lang (höchstens {MAX_LABEL_CHARS} Zeichen)."
        ));
    }
    if label.chars().any(char::is_control) {
        return Err(format!("Profilname für {name} enthält Steuerzeichen."));
    }
    if label.to_lowercase() == DEFAULT_PROFILE_LABEL.to_lowercase() {
        return Err(format!(
            "Profilname „{DEFAULT_PROFILE_LABEL}“ ist für das Standard-Profil reserviert."
        ));
    }
    validate_icon(agent, profile.icon.as_deref())
}

/// Unicode's format characters (general category `Cf`, Unicode 17): invisible, so a mark of
/// them shows an empty tile (zero-width space, bidi controls, soft hyphen, tags).
const FORMAT: &[(char, char)] = &[
    ('\u{AD}', '\u{AD}'),
    ('\u{600}', '\u{605}'),
    ('\u{61C}', '\u{61C}'),
    ('\u{6DD}', '\u{6DD}'),
    ('\u{70F}', '\u{70F}'),
    ('\u{890}', '\u{891}'),
    ('\u{8E2}', '\u{8E2}'),
    ('\u{180E}', '\u{180E}'),
    ('\u{200B}', '\u{200F}'),
    ('\u{202A}', '\u{202E}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{206F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFF9}', '\u{FFFB}'),
    ('\u{110BD}', '\u{110BD}'),
    ('\u{110CD}', '\u{110CD}'),
    ('\u{13430}', '\u{1343F}'),
    ('\u{1BCA0}', '\u{1BCA3}'),
    ('\u{1D173}', '\u{1D17A}'),
    ('\u{E0001}', '\u{E0001}'),
    ('\u{E0020}', '\u{E007F}'),
];

pub(crate) fn is_format(c: char) -> bool {
    FORMAT
        .iter()
        .any(|&(first, last)| (first..=last).contains(&c))
}

/// A profile's mark, already normalized: none, or 1–2 characters without control or format
/// characters.
fn validate_icon(agent: AgentId, icon: Option<&str>) -> Result<(), String> {
    let Some(icon) = icon else {
        return Ok(());
    };
    let name = agent.label();
    if icon.trim().is_empty() {
        return Err(format!("Profilkürzel für {name} ist leer."));
    }
    if icon.chars().count() > MAX_ICON_CHARS {
        return Err(format!(
            "Profilkürzel für {name} ist zu lang (höchstens {MAX_ICON_CHARS} Zeichen)."
        ));
    }
    if icon.chars().any(|c| c.is_control() || is_format(c)) {
        return Err(format!("Profilkürzel für {name} enthält Steuerzeichen."));
    }
    Ok(())
}

/// Loaded settings (already normalized): an invalid mark falls back to the initial, every
/// profile that would still not validate is dropped, the rest kept in order; the default
/// profile follows.
pub fn sanitize(settings: &mut AppSettings) {
    for agent in AgentId::ALL {
        let mut kept: Vec<AgentProfile> = Vec::new();
        for mut profile in std::mem::take(settings.profiles.get_mut(agent)) {
            if validate_icon(agent, profile.icon.as_deref()).is_err() {
                profile.icon = None;
            }
            kept.push(profile);
            if validate_list(agent, &kept).is_err() {
                kept.pop();
            }
        }
        *settings.profiles.get_mut(agent) = kept;
    }
    normalize(settings);
}

#[cfg(test)]
mod tests;
