//! The app language through the service (ADR-0019): resolved from the setting and the
//! system, carried by every snapshot, applied to the service's own texts.
use super::*;
use crate::i18n::testing::{english, on_system};
use crate::i18n::{self, Lang};
use crate::models::Language;

fn with_language(language: Language) -> AppSettings {
    AppSettings {
        language,
        ..AppSettings::default()
    }
}

#[test]
fn a_fresh_install_is_english_and_german_on_a_german_system() {
    english(|| {
        let service = Service::open(&TempDir::new("language-fresh-en").0);
        assert_eq!(service.settings().language, Language::System);
        assert_eq!(service.snapshot().language, Lang::En);
        assert_eq!(i18n::current(), Lang::En);
        assert_eq!(Snapshot::native().language, Lang::En);
    });
    on_system(Lang::De, || {
        // Another thread's or an earlier service's language never leaks in.
        i18n::set_current(Lang::En);
        let service = Service::open(&TempDir::new("language-fresh-de").0);
        assert_eq!(service.snapshot().language, Lang::De);
        assert_eq!(i18n::current(), Lang::De);
    });
}

#[test]
fn a_saved_language_overrides_the_system_at_once_and_after_a_restart() {
    on_system(Lang::De, || {
        let dir = TempDir::new("language-saved");
        let mut service = Service::open(&dir.0);
        let saved = service.save_settings(with_language(Language::En)).unwrap();
        assert!(saved.language_changed);
        assert_eq!(saved.snapshot.language, Lang::En);
        assert_eq!(saved.snapshot.settings.language, Language::En);
        assert_eq!(i18n::current(), Lang::En);
        assert_eq!(saved.changed, "settings saved: changed=language");
        // A restart on the German system stays English.
        i18n::set_current(Lang::De);
        assert_eq!(Service::open(&dir.0).snapshot().language, Lang::En);
        assert_eq!(i18n::current(), Lang::En);
    });
}

#[test]
fn only_a_change_of_the_effective_language_reports_and_reprobes() {
    on_system(Lang::De, || {
        let mut service = Service::open(&TempDir::new("language-same").0);
        // „Deutsch“ on a German system: the setting changes, the language does not.
        let saved = service.save_settings(with_language(Language::De)).unwrap();
        assert!(!saved.language_changed && !saved.start_detection);
        assert_eq!(saved.snapshot.language, Lang::De);
        // The statuses' notes were rendered in the old language: a detection reruns.
        let saved = service.save_settings(with_language(Language::En)).unwrap();
        assert!(saved.language_changed && saved.start_detection);
        assert!(saved.snapshot.detecting);
    });
}

#[test]
fn a_refused_save_keeps_the_language() {
    on_system(Lang::De, || {
        let mut service = Service::open(&TempDir::new("language-refused").0);
        let mut settings = with_language(Language::En);
        settings.quota_refresh_minutes = 0;
        assert!(service.save_settings(settings).is_err());
        assert_eq!(i18n::current(), Lang::De);
        assert_eq!(service.snapshot().language, Lang::De);
    });
}

#[test]
fn the_services_own_errors_follow_the_language() {
    let edit = |service: &mut Service, id: &str, env: EnvId| {
        service.update_recent(
            id,
            AgentId::Opencode,
            env,
            LaunchOptions::default(),
            Vec::new(),
            None,
            false,
            false,
            None,
        )
    };
    let stored = |service: &mut Service| {
        let request = request(AgentId::Claude, EnvId::Local, r"C:\x");
        service.record_launch(&request, Utc::now()).id
    };
    // A fixed text ([`Text`]) and one with a value ([`crate::tr!`]), in both languages.
    on_system(Lang::De, || {
        let mut service = Service::open(&TempDir::new("language-errors-de").0);
        let gone = edit(&mut service, "missing", EnvId::Local).unwrap_err();
        assert_eq!(gone, RECENT_GONE);
        assert_eq!(gone, "Dieser Workspace steht nicht mehr in „Workspaces“.");
        let id = stored(&mut service);
        assert_eq!(
            edit(&mut service, &id, EnvId::Cloud).unwrap_err(),
            "OpenCode kann in dieser Umgebung nicht starten."
        );
    });
    english(|| {
        let mut service = Service::open(&TempDir::new("language-errors-en").0);
        let gone = edit(&mut service, "missing", EnvId::Local).unwrap_err();
        assert_eq!(gone, RECENT_GONE);
        assert_eq!(gone, "This workspace is no longer in “Workspaces”.");
        let id = stored(&mut service);
        assert_eq!(
            edit(&mut service, &id, EnvId::Cloud).unwrap_err(),
            "OpenCode cannot start in this environment."
        );
    });
}
