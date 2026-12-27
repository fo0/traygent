//! The service's texts in both languages (ADR-0019): the refusals of a start, a sign-in and
//! a quota read, and the notices the snapshot carries. A user's value is quoted „…“ / “…”.
use crate::i18n::Text;
use crate::models::AgentId;

pub const RECENT_GONE: Text = Text::new(
    "This workspace is no longer in “Workspaces”.",
    "Dieser Workspace steht nicht mehr in „Workspaces“.",
);
pub const SAVE_FAILED: Text = Text::new(
    "Settings and sessions are not saved: state.json could not be written.",
    "Einstellungen und Sessions werden nicht gespeichert: state.json konnte nicht geschrieben werden.",
);
pub const FOLDER_MISSING: Text = Text::new("Folder not found.", "Ordner nicht gefunden.");
pub const NETWORK_FOLDER: Text = Text::new(
    "This network folder has not been confirmed yet.",
    "Dieser Netzwerkordner ist noch nicht bestätigt.",
);
pub const NO_CLONE_ROOT: Text = Text::new(
    "No clone folder available. Choose one in the settings under GitHub.",
    "Kein Klon-Ordner verfügbar. Bitte in den Einstellungen unter GitHub einen Klon-Ordner wählen.",
);
pub const CLONE_ROOT_FAILED: Text = Text::new(
    "The clone folder could not be created.",
    "Der Klon-Ordner konnte nicht angelegt werden.",
);
pub const NO_PROFILE_HOME: Text = Text::new(
    "The profile folder is not available: no user folder found.",
    "Der Profilordner ist nicht verfügbar: kein Benutzerordner gefunden.",
);
pub const PROFILE_DIR_FAILED: Text = Text::new(
    "The profile folder could not be created.",
    "Der Profilordner konnte nicht angelegt werden.",
);
pub const PROFILE_SIGNED_OUT: Text = Text::new(
    "This profile is not signed in yet.",
    "Dieses Profil ist noch nicht angemeldet.",
);
pub const NO_APP_DIR: Text = Text::new(
    "The quota is not read: no app data folder available.",
    "Das Kontingent wird nicht gelesen: kein App-Datenordner verfügbar.",
);

/// A start, sign-in or quota read while an update replaces the agent's CLI.
pub fn updating(agent: AgentId) -> String {
    crate::tr!(
        en: "{} is being updated.",
        de: "{} wird gerade aktualisiert.",
        agent.label()
    )
}

pub fn not_installed(agent: AgentId) -> String {
    crate::tr!(
        en: "{} is not installed.",
        de: "{} ist nicht installiert.",
        agent.label()
    )
}

pub fn no_profiles(agent: AgentId) -> String {
    crate::tr!(
        en: "{} does not support profiles.",
        de: "{} unterstützt keine Profile.",
        agent.label()
    )
}

pub fn no_cli_quota(agent: AgentId) -> String {
    crate::tr!(
        en: "{} does not read its quota through the CLI.",
        de: "{} liest sein Kontingent nicht über die CLI.",
        agent.label()
    )
}

/// The profile's directory exists and is someone else's: never written into.
pub fn foreign_profile(agent: AgentId) -> String {
    crate::tr!(
        en: "The profile folder does not belong to {}.",
        de: "Der Profilordner gehört nicht zu {}.",
        agent.label()
    )
}

/// A cloud start's folder is a clone of another repository than the one named.
pub fn foreign_origin(owner: &str, name: &str) -> String {
    crate::tr!(
        en: "The folder does not belong to {}/{}.",
        de: "Der Ordner gehört nicht zu {}/{}.",
        owner,
        name
    )
}

pub fn wrong_environment(agent: AgentId) -> String {
    crate::tr!(
        en: "{} cannot start in this environment.",
        de: "{} kann in dieser Umgebung nicht starten.",
        agent.label()
    )
}
