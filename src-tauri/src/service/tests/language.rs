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

#[test]
fn stored_texts_of_a_run_and_a_listing_are_shown_in_the_current_language() {
    use crate::agent_updates::{self, LIST_UNREADABLE};
    use crate::models::{AgentDockerUpdate, AgentUpdateState};
    let mut service = Service::read_only(crate::store::NO_APP_DATA);
    let now = "2026-11-10T08:00:00Z".parse().unwrap();
    // Both written while English was current.
    let mut held = agent_updates::status(AgentId::Claude, AgentUpdateState::InUse, now);
    held.by = Some(LIST_UNREADABLE.in_lang(Lang::En).into());
    held.docker = Some(AgentDockerUpdate {
        state: AgentUpdateState::InUse,
        version: None,
        from: None,
        by: Some(
            agent_updates::DOCKER_CONTAINER_RUNNING
                .in_lang(Lang::En)
                .into(),
        ),
    });
    let mut path = agent_updates::status(AgentId::Codex, AgentUpdateState::InUse, now);
    path.by = Some(r"C:\tools\codex.exe".into());
    service.set_agent_update(held);
    service.set_agent_update(path);
    let shown = service.snapshot().agent_updates;
    assert_eq!(shown[0].by.as_deref(), Some("Prozessliste nicht lesbar"));
    let docker = shown[0].docker.as_ref().unwrap();
    assert_eq!(docker.by.as_deref(), Some("Docker-Container läuft"));
    // A process path is the process, not a text.
    assert_eq!(shown[1].by.as_deref(), Some(r"C:\tools\codex.exe"));
    // The GitHub listing's error, fixed or with its status.
    for (stored, shown) in [
        (
            crate::github::api::RATE_LIMITED.in_lang(Lang::En),
            "GitHub begrenzt gerade die Anfragen. Später erneut versuchen.",
        ),
        ("GitHub error 502.", "GitHub-Fehler 502."),
        ("Unbekannt.", "Unbekannt."),
    ] {
        service.github.error = Some(stored.into());
        assert_eq!(service.snapshot().github.error.as_deref(), Some(shown));
    }
    i18n::testing::with_lang(Lang::En, || {
        service.github.error = Some("GitHub-Fehler 418.".into());
        assert_eq!(
            service.snapshot().github.error.as_deref(),
            Some("GitHub error 418.")
        );
    });
}
