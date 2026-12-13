//! „Environments abrufen“ (ADR-0018 → Codex Cloud environments): the on-click read of the
//! Codex Cloud environments the signed-in Codex CLI account can use. Writes nothing; the
//! panel merges the answer into the staged `settings.codexCloud`.
use crate::models::{AppSettings, CodexCloudEnvironment};

/// Until the read exists (P3).
pub const NOT_AVAILABLE: &str = "Environments abrufen ist noch nicht verfügbar.";

/// The environments of the Codex CLI's ChatGPT sign-in, validated and de-duplicated.
/// `settings` are the saved ones: the read is refused unless they list Cloud.
pub fn read(settings: &AppSettings) -> Result<Vec<CodexCloudEnvironment>, String> {
    // P3: environment read — replace this body (gate, sign-in, request, validation).
    let _ = settings;
    Err(NOT_AVAILABLE.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_read_is_not_available_yet() {
        assert_eq!(read(&AppSettings::default()), Err(NOT_AVAILABLE.into()));
    }
}
