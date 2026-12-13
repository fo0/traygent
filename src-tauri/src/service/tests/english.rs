//! The service's own texts in English (ADR-0019) — the production default: the notices the
//! snapshot carries, which follow a language change, and the refusals of a start, a sign-in,
//! a quota read, an edit and a cloud start. German is pinned by the other tests.
use super::*;
use crate::i18n::testing::{english, with_lang};
use crate::i18n::Lang;
use crate::models::RepoRef;

#[test]
fn the_read_only_notice_is_shown_in_the_language_of_the_moment() {
    let dir = TempDir::new("english-read-only");
    std::fs::write(dir.0.join("state.json"), r#"{"version":9}"#).unwrap();
    let service = Service::open(&dir.0);
    let newer = "Settings and sessions are not saved: state.json comes from a newer Traygent version. Update Traygent.";
    // Stored as a `Text`, not as the wording of the moment the file was read.
    assert_eq!(service.notice(), Some(store::NEWER_VERSION));
    with_lang(Lang::En, || {
        assert_eq!(service.snapshot().notice.as_deref(), Some(newer));
    });
    assert!(service
        .snapshot()
        .notice
        .unwrap()
        .starts_with("Einstellungen und Sessions"));
    english(|| {
        let mut fallback = Service::read_only(store::NO_APP_DATA);
        assert_eq!(
            fallback.save_settings(AppSettings::default()),
            Err("Settings and sessions are not saved: no app data folder available.".into())
        );
        assert_eq!(
            store::UNREADABLE.to_string(),
            "Settings and sessions are not saved: state.json could not be read and stays unchanged."
        );
    });
}

#[test]
fn a_failed_save_after_a_start_is_an_english_notice() {
    english(|| {
        let dir = TempDir::new("english-save-failed");
        let mut service = Service::open(&dir.0);
        std::fs::create_dir(dir.0.join("state.json")).unwrap();
        service.record_launch(&request(AgentId::Claude, EnvId::Local, r"C:\a"), Utc::now());
        assert_eq!(
            service.snapshot().notice.as_deref(),
            Some("Settings and sessions are not saved: state.json could not be written.")
        );
        // A later German screen shows the same notice in German.
        with_lang(Lang::De, || {
            assert_eq!(
                service.snapshot().notice.as_deref(),
                Some("Einstellungen und Sessions werden nicht gespeichert: state.json konnte nicht geschrieben werden.")
            );
        });
    });
}

#[test]
fn start_sign_in_and_quota_refusals_are_english() {
    english(|| {
        let dir = TempDir::new("english-refusals");
        let mut service = Service::open(&dir.0);
        let host = windows_host();
        let app_dir = dir.0.to_str().unwrap().to_string();
        let none = FakeFs::default().dir(&app_dir);
        assert_eq!(
            service.prepare_launch(
                &request(AgentId::Claude, EnvId::Local, r"C:\gone"),
                &host,
                &none,
                "n"
            ),
            Err("Folder not found.".into())
        );
        assert_eq!(
            service
                .prepare_quota_read(AgentId::Codex, None, &host, &none)
                .unwrap_err(),
            "Codex does not read its quota through the CLI."
        );
        assert_eq!(
            service
                .prepare_quota_read(AgentId::Claude, None, &host, &none)
                .unwrap_err(),
            "Claude Code is not installed."
        );
        assert_eq!(
            service
                .prepare_login(AgentId::Codex, "team", &host, &none)
                .unwrap_err(),
            "Codex does not support profiles."
        );
        assert_eq!(
            service
                .prepare_login(AgentId::Claude, "nobody", &host, &none)
                .unwrap_err(),
            "Profile not found."
        );
        let with_claude = FakeFs::with(&[CLAUDE_EXE]).dir(&app_dir);
        assert_eq!(
            service
                .prepare_quota_read(
                    AgentId::Claude,
                    Some(r"C:\Users\max\.claude-team".into()),
                    &host,
                    &with_claude
                )
                .unwrap_err(),
            "This profile is not signed in yet."
        );
        assert_eq!(
            service.start_agent_updates(),
            Err("The agents are still being detected. Try again in a moment.".into())
        );
        assert_eq!(
            UPDATE_RUNNING.to_string(),
            "Agents are already being updated."
        );
        assert_eq!(NO_LOCAL_AGENT.to_string(), "No agent installed.");
        assert_eq!(
            SYNC_WARNING.to_string(),
            "Profiles could not be synced completely."
        );
        assert!(service.save_settings(AppSettings::default()).is_ok());
    });
}

#[test]
fn cloud_refusals_are_english() {
    english(|| {
        let mut service = Service::open(&TempDir::new("english-cloud").0);
        let mut row =
            service.record_launch(&request(AgentId::Codex, EnvId::Local, r"C:\x"), Utc::now());
        assert_eq!(
            super::super::cloud::edited(&row, AgentId::Codex, EnvId::Cloud, None),
            Err("A workspace cannot be switched to Cloud afterwards.".into())
        );
        row.env = EnvId::Cloud;
        assert_eq!(
            super::super::cloud::edited(&row, AgentId::Codex, EnvId::Local, None),
            Err("A cloud workspace cannot change its environment.".into())
        );
        let read = OriginRead {
            git: r"C:\Program Files\Git\cmd\git.exe".into(),
            folder: r"C:\Code\demo".into(),
            expected: Some(RepoRef {
                owner: "fo0".into(),
                name: "traygent".into(),
            }),
        };
        assert_eq!(
            read.run(&OtherOrigin),
            Err("The folder does not belong to fo0/traygent.".into())
        );
    });
}

/// Git answering the `origin` read with another repository.
struct OtherOrigin;

impl crate::detect::Runner for OtherOrigin {
    fn run(
        &self,
        _: &str,
        _: &[&str],
    ) -> Result<crate::detect::RunOutput, crate::detect::RunError> {
        Ok(crate::detect::RunOutput {
            success: true,
            stdout: "https://github.com/someone/other.git\n".into(),
        })
    }
}
