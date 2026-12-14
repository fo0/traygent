//! What the automatic app update (ADR-0020) reads from and writes to the service: its
//! attempt record in `state.json` and whether an agent CLI update run is in progress.
use super::Service;
use crate::store::Persisted;

impl Service {
    /// The version an automatic update last started the installer for, if any.
    pub fn app_update_attempt(&self) -> Option<&str> {
        self.state.app_update_attempt.as_deref()
    }

    /// Records `version` as attempted before its installer starts. A state that cannot be
    /// written refuses: without the record a failing installer could be started again and
    /// again, so the automatic update does not run.
    pub fn record_app_update_attempt(&mut self, version: &str) -> Result<(), String> {
        let next = Persisted {
            app_update_attempt: Some(version.to_string()),
            ..self.state.clone()
        };
        self.persist(&next)?;
        self.state = next;
        Ok(())
    }

    /// True while an agent CLI update run is in progress.
    pub fn agent_updates_running(&self) -> bool {
        self.updating
    }
}

#[cfg(test)]
mod tests {
    use crate::service::Service;
    use crate::store;
    use crate::testing::TempDir;

    #[test]
    fn the_attempt_record_survives_a_restart_and_settings_saves() {
        let dir = TempDir::new("app-update-attempt");
        let mut service = Service::open(&dir.0);
        assert_eq!(service.app_update_attempt(), None);
        assert!(service.settings().auto_install_updates);
        service.record_app_update_attempt("2026.1101.905").unwrap();
        assert_eq!(service.app_update_attempt(), Some("2026.1101.905"));
        // A later settings save keeps the record; the setting itself is the user's.
        let mut settings = service.settings().clone();
        settings.auto_install_updates = false;
        service.save_settings(settings).unwrap();
        let reopened = Service::open(&dir.0);
        assert_eq!(reopened.app_update_attempt(), Some("2026.1101.905"));
        assert!(!reopened.settings().auto_install_updates);
        assert!(!reopened.agent_updates_running());
    }

    #[test]
    fn a_read_only_state_refuses_the_record() {
        let mut service = Service::read_only(store::NO_APP_DATA);
        assert!(service.record_app_update_attempt("2026.1101.905").is_err());
        assert_eq!(service.app_update_attempt(), None);
    }
}
