//! The launch builder's texts in both languages (ADR-0019): refusals that reach the panel
//! and the `[traygent]` lines a start script prints. A printed line holds neither `"` nor an
//! apostrophe in either language (ADR-0003); it is rendered when the plan is built.
use crate::i18n::Text;

pub const COMMAND_TOO_LONG: Text = Text::new(
    "The start command is too long. Choose a shorter folder path or fewer extra arguments.",
    "Der Startbefehl ist zu lang. Bitte einen kürzeren Ordnerpfad oder weniger Zusatzargumente wählen.",
);
pub const WSL_SOON: Text = Text::new("WSL is not available yet.", "WSL ist noch nicht verfügbar.");
pub const DOCKER_MISSING: Text =
    Text::new("Docker is not installed.", "Docker ist nicht installiert.");
pub const GIT_MISSING: Text = Text::new("Git is not installed.", "Git ist nicht installiert.");
pub const NO_REPO: Text = Text::new("No repository given.", "Kein Repository angegeben.");
pub const PROFILE_UNRESOLVED: Text = Text::new(
    "The profile folder was not resolved.",
    "Der Profilordner wurde nicht ermittelt.",
);
pub const PROFILE_NOT_ABSOLUTE: Text = Text::new(
    "The profile folder is not an absolute Windows path.",
    "Der Profilordner ist kein absoluter Windows-Pfad.",
);
pub const CLONE_FAILED: Text = Text::new(
    "[traygent] The repository could not be cloned. Check the messages above.",
    "[traygent] Das Repository konnte nicht geklont werden. Bitte die Meldungen oben prüfen.",
);
pub const DOCKER_NETWORK_PATH: Text = Text::new(
    "Docker cannot mount network paths. Choose a local folder or one in WSL.",
    "Docker kann keine Netzwerkpfade einbinden. Bitte einen lokalen Ordner oder einen in WSL wählen.",
);
pub const INSTALL_DONE: Text = Text::new(
    "[traygent] Done. Then refresh the detection in Traygent.",
    "[traygent] Fertig. Danach in Traygent die Erkennung aktualisieren.",
);
pub const INSTALL_FAILED: Text = Text::new(
    "[traygent] Installation failed. Check the messages above.",
    "[traygent] Installation fehlgeschlagen. Bitte die Meldungen oben prüfen.",
);
/// The two halves of the line around a code that ended the agent: `<head><code><tail>`.
pub const EXIT_TAIL: Text = Text::new(".", " beendet.");

pub fn wrong_environment(label: &str) -> String {
    crate::tr!(
        en: "{label} cannot start in this environment.",
        de: "{label} kann in dieser Umgebung nicht starten."
    )
}

pub fn unsupported_session(label: &str) -> String {
    crate::tr!(
        en: "{label} does not support this session mode.",
        de: "{label} unterstützt diesen Session-Modus nicht."
    )
}

pub fn not_installed(label: &str) -> String {
    crate::tr!(en: "{label} is not installed.", de: "{label} ist nicht installiert.")
}

/// `<tool>` is a program name (an agent, Docker, Git), never a user value.
pub fn not_absolute(tool: &str) -> String {
    crate::tr!(
        en: "The path to {tool} is not an absolute Windows path.",
        de: "Der Pfad zu {tool} ist kein absoluter Windows-Pfad."
    )
}

/// The start of the line after a code that left the terminal open ([`EXIT_TAIL`] ends it).
pub fn exit_head(label: &str) -> String {
    crate::tr!(
        en: "[traygent] {label} exited with code ",
        de: "[traygent] {label} wurde mit Code "
    )
}

/// Ends with the path of the finished clone; `name` is a validated repository name.
pub fn clone_not_renamed(name: &str) -> String {
    crate::tr!(
        en: "[traygent] The clone is complete, but its folder could not be renamed to {name}. Rename it or start again: ",
        de: "[traygent] Der Klon ist fertig, sein Ordner ließ sich aber nicht in {name} umbenennen. Bitte umbenennen oder erneut starten: "
    )
}

/// The clone's path follows; git has said above which file it could not write.
pub fn clone_not_checked_out(name: &str) -> String {
    crate::tr!(
        en: "[traygent] The checkout is incomplete. To use the clone anyway, rename its folder to {name}: ",
        de: "[traygent] Der Checkout ist unvollständig. Um den Klon trotzdem zu nutzen, seinen Ordner in {name} umbenennen: "
    )
}

pub fn install_title(label: &str) -> String {
    crate::tr!(en: "Install {label}", de: "{label} installieren")
}
