use super::*;
use crate::settings::{normalize, sanitize, validate as validate_settings};

fn env(id: &str, name: &str) -> CodexCloudEnvironment {
    CodexCloudEnvironment {
        id: id.into(),
        name: name.into(),
    }
}

fn with(list: Vec<CodexCloudEnvironment>, default: &str) -> AppSettings {
    AppSettings {
        codex_cloud: CodexCloudSettings {
            environments: list,
            default_environment: default.into(),
        },
        ..AppSettings::default()
    }
}

#[test]
fn the_list_is_empty_by_default_and_valid() {
    let settings = AppSettings::default();
    assert_eq!(settings.codex_cloud, CodexCloudSettings::default());
    assert!(settings.codex_cloud.environments.is_empty());
    assert_eq!(settings.codex_cloud.default_environment, "");
    assert_eq!(validate_settings(&settings), Ok(()));
}

#[test]
fn ids_are_1_to_64_of_the_safe_charset_starting_alphanumeric() {
    let longest = "a".repeat(64);
    for id in ["a", "0", "env_demo-1", "Demo_ENV", longest.as_str()] {
        assert!(is_valid_id(id), "{id}");
    }
    let too_long = "a".repeat(65);
    let invalid = [
        "",
        "-env",
        "_env",
        "a b",
        "a.b",
        "a/b",
        "a'b",
        "a\"b",
        "a&b",
        "ä",
        "a\nb",
        too_long.as_str(),
    ];
    for id in invalid {
        assert!(!is_valid_id(id), "{id:?}");
        assert_eq!(
            validate_settings(&with(vec![env(id, "Demo")], "")),
            Err("Die ID eines Cloud-Environments ist ungültig.".into()),
            "{id:?}"
        );
    }
}

#[test]
fn names_are_1_to_60_characters_without_control_or_format_characters() {
    let longest = "ä".repeat(60);
    for name in [
        "Demo",
        "Demo-Umgebung (Test)",
        "\"quoted\" & more",
        &longest,
    ] {
        assert_eq!(validate_name(name), Ok(()), "{name}");
    }
    assert_eq!(
        validate_name(""),
        Err("Der Name eines Cloud-Environments fehlt.".into())
    );
    assert_eq!(
        validate_name(&"a".repeat(61)),
        Err("Der Name eines Cloud-Environments ist zu lang (höchstens 60 Zeichen).".into())
    );
    // A tab, a line break, a C1 control, a zero-width space and a bidi override.
    for name in ["a\tb", "a\nb", "a\u{85}b", "a\u{200B}b", "a\u{202E}b"] {
        assert_eq!(
            validate_name(name),
            Err("Der Name eines Cloud-Environments enthält unzulässige Zeichen.".into()),
            "{name:?}"
        );
    }
}

#[test]
fn ids_and_names_are_trimmed_before_they_are_checked() {
    let settings = normalize(with(vec![env("  env-1 ", "  Demo  ")], " env-1 "));
    assert_eq!(settings.codex_cloud.environments, [env("env-1", "Demo")]);
    assert_eq!(settings.codex_cloud.default_environment, "env-1");
    assert_eq!(validate_settings(&settings), Ok(()));
    let blank = normalize(with(vec![env("env-1", "   ")], ""));
    assert_eq!(
        validate_settings(&blank),
        Err("Der Name eines Cloud-Environments fehlt.".into())
    );
}

#[test]
fn ids_are_unique_and_names_may_repeat() {
    let twice = with(vec![env("env-1", "Demo"), env("env-1", "Other")], "");
    assert_eq!(
        validate_settings(&twice),
        Err("Cloud-Environment-ID „env-1“ ist doppelt vergeben.".into())
    );
    // Ids are case-sensitive; a repeated name is told apart by its id in the panel.
    let same_name = with(vec![env("env-1", "Demo"), env("ENV-1", "Demo")], "ENV-1");
    assert_eq!(validate_settings(&same_name), Ok(()));
}

#[test]
fn at_most_50_entries() {
    let list = |count: usize| {
        (0..count)
            .map(|i| env(&format!("env-{i}"), "Demo"))
            .collect()
    };
    assert_eq!(validate_settings(&with(list(50), "env-49")), Ok(()));
    assert_eq!(
        validate_settings(&with(list(51), "")),
        Err("Höchstens 50 Cloud-Environments möglich.".into())
    );
}

#[test]
fn the_default_is_standard_or_a_listed_id() {
    let list = vec![env("env-1", "Demo")];
    assert_eq!(validate_settings(&with(list.clone(), "")), Ok(()));
    assert_eq!(validate_settings(&with(list.clone(), "env-1")), Ok(()));
    for default in ["env-2", "ENV-1"] {
        assert_eq!(
            validate_settings(&with(list.clone(), default)),
            Err("Das Standard-Cloud-Environment steht nicht in der Liste.".into())
        );
    }
    assert_eq!(
        validate_settings(&with(Vec::new(), "env-1")),
        Err("Das Standard-Cloud-Environment steht nicht in der Liste.".into())
    );
}

/// A tampered or outdated `state.json`: every invalid entry is dropped alone, the rest stays.
#[test]
fn sanitize_drops_invalid_entries_and_an_unlisted_default() {
    let list = vec![
        env("env-1", " Demo "),
        env("-flag", "Bad id"),
        env("env-2", ""),
        env("env-1", "Repeated id"),
        env("env-3", "a\u{202E}b"),
        env("env-4", "Other"),
    ];
    let clean = sanitize(with(list, "env-2"));
    assert_eq!(
        clean.codex_cloud.environments,
        [env("env-1", "Demo"), env("env-4", "Other")]
    );
    assert_eq!(clean.codex_cloud.default_environment, "");
    assert_eq!(validate_settings(&clean), Ok(()));
    let kept = sanitize(with(vec![env("env-1", "Demo")], "env-1"));
    assert_eq!(kept.codex_cloud.default_environment, "env-1");
}

#[test]
fn sanitize_cuts_the_list_to_50_and_keeps_a_default_among_them() {
    let list: Vec<_> = (0..60).map(|i| env(&format!("env-{i}"), "Demo")).collect();
    let clean = sanitize(with(list.clone(), "env-49"));
    assert_eq!(clean.codex_cloud.environments, list[..50]);
    assert_eq!(clean.codex_cloud.default_environment, "env-49");
    let cut = sanitize(with(list, "env-55"));
    assert_eq!(cut.codex_cloud.default_environment, "");
    assert_eq!(validate_settings(&cut), Ok(()));
}
