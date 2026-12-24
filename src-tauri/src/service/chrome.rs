//! Chrome on this PC for Claude Code in Docker (ADR-0022): the ticket a start gets.
use super::Service;
use crate::chrome_bridge::Access;
use crate::detect::{host, Fs, Host};
use crate::i18n::Text;
use crate::launch::docker::AgentHome;
use crate::models::{AgentId, EnvId, LaunchRequest};

/// The start goes on without Chrome in both cases.
pub const CHROME_NO_NODE: Text = Text::new(
    "Started without Chrome on this PC: Node.js (npx) was not found on Windows.",
    "Ohne Chrome auf diesem PC gestartet: Node.js (npx) wurde unter Windows nicht gefunden.",
);
pub const CHROME_FAILED: Text = Text::new(
    "Started without Chrome on this PC: the connection could not be prepared.",
    "Ohne Chrome auf diesem PC gestartet: Die Verbindung konnte nicht vorbereitet werden.",
);

impl Service {
    /// The access of a start that qualifies, or the warning why it has none; neither for any
    /// other start.
    pub(super) fn chrome_access(
        &self,
        request: &LaunchRequest,
        home: Option<&AgentHome>,
        host: &Host,
        fs: &dyn Fs,
    ) -> (Option<Access>, Option<Text>) {
        let qualifies = self.state.settings.docker.chrome
            && request.agent == AgentId::Claude
            && request.env == EnvId::Docker;
        let Some(home) = home.filter(|_| qualifies) else {
            return (None, None);
        };
        if host::first(fs, host::npx_candidates(host)).is_none() {
            return (None, Some(CHROME_NO_NODE));
        }
        match self.chrome.admit(&request.folder, &home.state_file()) {
            Some(access) => (Some(access), None),
            None => (None, Some(CHROME_FAILED)),
        }
    }

    /// Whether a running session controls Chrome through this app: its exit would cut it off.
    pub fn chrome_in_use(&self) -> bool {
        self.chrome.in_use()
    }
}
