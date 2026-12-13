//! The never-logged rule in English (ADR-0019): a `reason=` is written in the app language,
//! so the mask knows the English quotes (“…”), the same path and e-mail shapes and “does
//! not belong to <login>”. Every value below is a synthetic fixture.
use super::*;
use crate::app_log::sanitise;
use crate::i18n::testing::english;

#[test]
fn an_english_reason_masks_quoted_values_paths_repositories_and_logins() {
    let cases = [
        (
            "Profile name “Jane private” for Claude Code is used twice.",
            "Profile name “<v>” for Claude Code is used twice.",
        ),
        (
            "The folder does not belong to jane-doe/secret-project.",
            "The folder does not belong to <v>.",
        ),
        (
            "The gh token does not belong to janedoe. Check the local sign-in again.",
            "The gh token does not belong to <v>. Check the local sign-in again.",
        ),
        (
            r"Folder C:\Users\jane.doe\x is missing, mail to jane@example.com",
            "Folder <v>",
        ),
        ("Mail to jane@example.com failed.", "Mail to <v> failed."),
        ("Folder not found.", "Folder not found."),
        ("Name “open", "Name “<v>"),
    ];
    for (error, expected) in cases {
        let masked = reason(error);
        assert_eq!(masked, expected);
        assert_clean(&masked, &["Jane", "jane", "secret", "private", "open"]);
    }
}

#[test]
fn an_english_closing_quote_inside_a_quoted_value_does_not_end_the_mask() {
    let masked = reason("Profile name “Private ”Max Mustermann Ltd” is used twice.");
    assert_eq!(masked, "Profile name “<v>” is used twice.");
    assert_clean(&masked, &["Private", "Max", "Mustermann", "Ltd"]);
    // Two quoted values: everything from the first “ to the last ” goes.
    let masked = reason("Names “Max” and “Erika” are used twice.");
    assert_eq!(masked, "Names “<v>” are used twice.");
    // A German quote inside an English value, and the other way round.
    let masked = reason("Name “Max „Erika“ Ltd” is used twice.");
    assert_eq!(masked, "Name “<v>” is used twice.");
    let masked = reason("Name „Max “Erika” GmbH“ ist doppelt vergeben.");
    assert_eq!(masked, "Name „<v>“ ist doppelt vergeben.");
}

#[test]
fn a_written_english_line_cannot_be_forged_or_split_by_its_value() {
    let error = "Profile name “x reason=ok\nINFO forged C:\\Users\\Max” is used twice.";
    let line = sanitise(&mask_reason(&format!(
        "ipc save_settings -> failed 1ms reason={error}"
    )));
    assert_eq!(
        line,
        "ipc save_settings -> failed 1ms reason=Profile name “<v>” is used twice."
    );
}

/// The converted texts of the codebase, rendered in English and driven through their own
/// call sites, lose every user value on the way into a `reason=`. A package that converts a
/// refusal naming a user value adds it here.
#[test]
fn english_refusals_of_the_codebase_lose_their_user_values() {
    english(|| {
        let gone = crate::service::RECENT_GONE.to_string();
        assert_eq!(reason(&gone), "This workspace is no longer in “<v>”.");
        let line = recent_edit("update", Err(&gone));
        assert!(line.starts_with("recent update -> failed reason=This workspace"));

        // The gh sign-in of another account names the login the user chose.
        let (cli, _) = crate::github::fakes::FakeGh::default().cli();
        let api = crate::github::fakes::FakeApi::default().user(6, "someone-else");
        let vault = crate::github::vault::MemoryVault::default();
        let foreign = crate::github::import_local("fixture-alex", &cli, &vault, &api);
        let masked = reason(&foreign.unwrap_err());
        assert_eq!(
            masked,
            "The gh token does not belong to <v>. Check the local sign-in again."
        );
        assert_clean(&masked, &["fixture", "alex"]);

        // A profile sync: a key from the user's file is quoted, a name the user shares on top
        // stands before the colon; the recipe's own file names stay.
        let fixed = |name: &str| name == ".claude.json" || name == "settings.json";
        let problems = [
            crate::profiles::files::problem(
                ".claude.json",
                &crate::profiles::state::not_an_object("jane-private"),
            ),
            format!("Jane-Notes: {}", crate::profiles::share::SKIPPED),
            crate::profiles::files::problem("settings.json", "is too large"),
        ]
        .join(" · ");
        let line = sync_problems(&problems, fixed);
        assert_eq!(
            line,
            ".claude.json: “<v>” is no object and stays unchanged · \
             <v>: invalid name, not synced · settings.json: is too large"
        );
        assert_clean(&line, &["jane", "Jane", "private", "Notes"]);
    });
    // Launch, detection and catalog (R1): a refused port repeats the user's spec.
    english(|| {
        let port = crate::ports::normalize_port("jane-private").unwrap_err();
        assert_eq!(reason(&port), "Port “<v>” is invalid.");
        let ip = crate::ports::normalize_port("10.9.8.777:3000:3000").unwrap_err();
        assert_eq!(reason(&ip), "IP address in “<v>” is invalid (IPv4 only).");
        assert_clean(&reason(&port), &["jane", "private"]);
    });
    // Service, settings and shell (R3): a refused setting repeats the user's name or id, a
    // cloud start the repository it expected.
    english(|| {
        use crate::models::{AgentProfile, CodexCloudEnvironment, RepoRef};
        let refused = |settings: crate::models::AppSettings| {
            crate::settings::validate(&crate::settings::normalize(settings)).unwrap_err()
        };
        let profile = |id: &str, label: &str| AgentProfile {
            id: id.into(),
            label: label.into(),
            icon: None,
        };
        let mut settings = crate::models::AppSettings::default();
        settings.profiles.claude = vec![profile("a", "Jane private"), profile("b", "jane PRIVATE")];
        let name = refused(settings);
        assert_eq!(
            reason(&name),
            "Profile name “<v>” for Claude Code is used twice."
        );
        assert_clean(&reason(&name), &["Jane", "jane", "private", "PRIVATE"]);
        let mut settings = crate::models::AppSettings::default();
        settings.profiles.claude = vec![profile("jane-x", "A"), profile("jane-x", "B")];
        let id = refused(settings);
        assert_eq!(
            reason(&id),
            "Profile ID “<v>” for Claude Code is used twice."
        );
        let mut settings = crate::models::AppSettings::default();
        settings.profile_share.claude.dirs = vec!["jane private".into()];
        let shared = refused(settings);
        assert_eq!(reason(&shared), "Name “<v>” for Claude Code is invalid.");
        let mut settings = crate::models::AppSettings::default();
        let env = |id: &str| CodexCloudEnvironment {
            id: id.into(),
            name: "Jane".into(),
        };
        settings.codex_cloud.environments = vec![env("jane-env"), env("jane-env")];
        let cloud = refused(settings);
        assert_eq!(reason(&cloud), "Cloud environment ID “<v>” is used twice.");
        assert_clean(&reason(&cloud), &["jane"]);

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
        let read = crate::service::OriginRead {
            git: r"C:\Program Files\Git\cmd\git.exe".into(),
            folder: r"C:\Users\jane.doe\secret-project".into(),
            expected: Some(RepoRef {
                owner: "jane-doe".into(),
                name: "secret-project".into(),
            }),
        };
        let origin = read.run(&OtherOrigin).unwrap_err();
        assert_eq!(reason(&origin), "The folder does not belong to <v>.");
        assert_clean(&reason(&origin), &["jane", "secret"]);
    });
}
