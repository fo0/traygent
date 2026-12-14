//! The settings refusals in English (ADR-0019) — the production default. German is pinned
//! by the other tests; a user's value is quoted “…” here, as the log mask expects.
use super::*;
use crate::i18n::testing::english;
use crate::models::{AgentProfile, CodexCloudEnvironment, ProfileShare};

fn refused(settings: AppSettings) -> String {
    validate(&normalize(settings)).unwrap_err()
}

fn with_profiles(list: &[(&str, &str)]) -> AppSettings {
    let mut settings = AppSettings::default();
    settings.profiles.claude = list
        .iter()
        .map(|(id, label)| AgentProfile {
            id: id.to_string(),
            label: label.to_string(),
            icon: None,
        })
        .collect();
    settings
}

#[test]
fn app_and_agent_settings_refusals_are_english() {
    english(|| {
        let defaults = AppSettings::default;
        let cases = [
            (
                AppSettings {
                    default_env: EnvId::Cloud,
                    ..defaults()
                },
                "Cloud cannot be the default environment.",
            ),
            (
                AppSettings {
                    environments: vec![EnvId::Cloud],
                    ..defaults()
                },
                "At least one environment must be active.",
            ),
            (
                AppSettings {
                    environments: vec![EnvId::Docker],
                    ..defaults()
                },
                "The default environment is turned off.",
            ),
            (
                AppSettings {
                    shown_agents: vec![AgentId::Codex],
                    ..defaults()
                },
                "The default agent is hidden.",
            ),
            (
                AppSettings {
                    quota_refresh_minutes: 0,
                    ..defaults()
                },
                "The quota refresh interval must be between 1 and 60 minutes.",
            ),
        ];
        for (settings, expected) in cases {
            assert_eq!(refused(settings), expected);
        }
        let mut settings = AppSettings::default();
        settings.github.clone_root = "relative".into();
        assert_eq!(
            refused(settings),
            "Clone folder: Choose an absolute folder path."
        );
        let mut settings = AppSettings::default();
        settings.docker.images.codex = "-bad".into();
        assert_eq!(refused(settings), "Docker image for Codex is invalid.");
    });
}

#[test]
fn launch_option_refusals_are_english() {
    english(|| {
        let check = |agent, model: &str, effort: &str, extra: &str| {
            let options = LaunchOptions {
                model: model.into(),
                effort: effort.into(),
                extra_args: extra.into(),
                ..LaunchOptions::default()
            };
            validate_options(agent, &options).unwrap_err()
        };
        assert_eq!(
            check(AgentId::Claude, "default", "extreme", ""),
            "Unknown thinking level for Claude Code."
        );
        assert_eq!(
            check(AgentId::Claude, &"m".repeat(129), "default", ""),
            "Model for Claude Code is too long."
        );
        assert_eq!(
            check(AgentId::Codex, "-x", "default", ""),
            "Model for Codex contains invalid characters."
        );
        assert_eq!(
            check(AgentId::Opencode, "big-pickle", "default", ""),
            "Give the model for OpenCode as provider/model."
        );
        assert_eq!(
            check(AgentId::Antigravity, "a/b", "default", ""),
            "Give the model for Antigravity as a slug (agy models)."
        );
        assert_eq!(
            check(AgentId::Claude, "default", "default", &"x".repeat(1001)),
            "Extra arguments for Claude Code are too long."
        );
        assert_eq!(
            check(AgentId::Claude, "default", "default", "a\tb\u{7}"),
            "Extra arguments for Claude Code contain control characters."
        );
        assert_eq!(
            check(AgentId::Claude, "default", "default", "'x'"),
            "Extra arguments for Claude Code must not contain quotes."
        );
        assert_eq!(
            check_shim_args(AgentId::Codex, &["a&b".into()]).unwrap_err(),
            "Extra arguments for Codex must not contain any of the characters & | < > ^ % ! ( ) with an npm installation."
        );
    });
}

#[test]
fn profile_refusals_are_english_and_quote_the_users_value() {
    english(|| {
        assert_eq!(
            refused(with_profiles(&[("team", "Team"), ("team", "Other")])),
            "Profile ID “team” for Claude Code is used twice."
        );
        assert_eq!(
            refused(with_profiles(&[("a", "Team"), ("b", "team")])),
            "Profile name “team” for Claude Code is used twice."
        );
        assert_eq!(
            refused(with_profiles(&[("a", "Standard")])),
            "Profile name “Standard” is reserved for the default profile."
        );
        assert_eq!(
            refused(with_profiles(&[("a", "")])),
            "Profile name for Claude Code is missing."
        );
        assert_eq!(
            refused(with_profiles(&[("a", &"x".repeat(25))])),
            "Profile name for Claude Code is too long (at most 24 characters)."
        );
        assert_eq!(
            refused(with_profiles(&[("Bad", "Team")])),
            "Profile ID for Claude Code is invalid: only a–z, 0–9 and “-”, at most 24 characters, not “default”."
        );
        let mut settings = with_profiles(&[("a", "Team")]);
        settings.profiles.claude[0].icon = Some("abc".into());
        assert_eq!(
            refused(settings),
            "Profile initials for Claude Code are too long (at most 2 characters)."
        );
        let mut settings = AppSettings::default();
        settings.profiles.codex = with_profiles(&[("a", "Team")]).profiles.claude;
        assert_eq!(refused(settings), "Codex does not support profiles.");
        // The default profile reads in the app language; the reserved name stays „Standard“.
        assert_eq!(crate::models::DEFAULT_PROFILE_LABEL.to_string(), "Default");
    });
}

#[test]
fn share_and_cloud_environment_refusals_are_english() {
    english(|| {
        let shared = |dirs: &[&str]| {
            let mut settings = AppSettings::default();
            settings.profile_share.claude = ProfileShare {
                dirs: dirs.iter().map(|name| name.to_string()).collect(),
                files: Vec::new(),
            };
            refused(settings)
        };
        assert_eq!(shared(&["a b"]), "Name “a b” for Claude Code is invalid.");
        assert_eq!(
            shared(&["skills"]),
            "Name “skills” for Claude Code is already synced."
        );
        assert_eq!(
            shared(&["notes", "Notes"]),
            "Name “Notes” for Claude Code is used twice."
        );
        let mut settings = AppSettings::default();
        settings.profile_share.codex.dirs = vec!["notes".into()];
        assert_eq!(refused(settings), "Codex does not support profiles.");

        let cloud = |list: &[(&str, &str)], default: &str| {
            let mut settings = AppSettings::default();
            settings.codex_cloud.environments = list
                .iter()
                .map(|(id, name)| CodexCloudEnvironment {
                    id: id.to_string(),
                    name: name.to_string(),
                })
                .collect();
            settings.codex_cloud.default_environment = default.into();
            refused(settings)
        };
        assert_eq!(
            cloud(&[("env-1", "A"), ("env-1", "B")], ""),
            "Cloud environment ID “env-1” is used twice."
        );
        assert_eq!(
            cloud(&[("env-1", "")], ""),
            "The name of a cloud environment is missing."
        );
        assert_eq!(
            cloud(&[("-x", "A")], ""),
            "The ID of a cloud environment is invalid."
        );
        assert_eq!(
            cloud(&[("env-1", "A")], "env-2"),
            "The default cloud environment is not in the list."
        );
    });
}
