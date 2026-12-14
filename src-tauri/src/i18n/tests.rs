use super::testing::{english, on_system, with_lang};
use super::*;

const GREETING: Text = Text::new("Folder missing.", "Ordner fehlt.");

#[test]
fn english_is_the_default_language() {
    assert_eq!(Lang::default(), Lang::En);
    assert_eq!(Language::default(), Language::System);
    assert_eq!(serde_json::to_string(&Lang::En).unwrap(), r#""en""#);
    assert_eq!(serde_json::to_string(&Lang::De).unwrap(), r#""de""#);
    assert_eq!((Lang::En.id(), Lang::De.id()), ("en", "de"));
}

#[test]
fn system_follows_what_windows_reports_and_falls_back_to_english() {
    on_system(Lang::De, || {
        assert_eq!(resolve(Language::System), Lang::De);
    });
    on_system(Lang::En, || {
        assert_eq!(resolve(Language::System), Lang::En);
    });
}

#[test]
fn an_explicit_language_overrides_the_system() {
    on_system(Lang::De, || {
        assert_eq!(resolve(Language::En), Lang::En);
        assert_eq!(apply(Language::En), Lang::En);
        assert_eq!(current(), Lang::En);
    });
    english(|| {
        assert_eq!(resolve(Language::De), Lang::De);
        assert_eq!(apply(Language::De), Lang::De);
        assert_eq!(current(), Lang::De);
    });
}

#[test]
fn only_a_german_locale_name_is_german() {
    for name in [
        "de",
        "DE",
        "de-DE",
        "de-AT",
        "de_CH",
        "de_DE.UTF-8",
        " de-LI ",
    ] {
        assert_eq!(Lang::from_locale(name), Lang::De, "{name}");
    }
    for name in ["", "en", "en-US", "fr-FR", "nl-DE", "den", "C", "POSIX"] {
        assert_eq!(Lang::from_locale(name), Lang::En, "{name}");
    }
}

#[test]
fn only_a_german_langid_is_german() {
    // de-DE, de-CH, de-AT, de-LU, de-LI and the neutral German id.
    for id in [0x0407, 0x0807, 0x0c07, 0x1007, 0x1407, 0x0007] {
        assert_eq!(Lang::from_langid(id), Lang::De, "{id:#06x}");
    }
    // en-US, en-GB, fr-FR, nl-NL, and no language at all.
    for id in [0x0409, 0x0809, 0x040c, 0x0413, 0x0000] {
        assert_eq!(Lang::from_langid(id), Lang::En, "{id:#06x}");
    }
}

#[test]
fn a_text_renders_in_the_current_language() {
    english(|| {
        assert_eq!(GREETING.get(), "Folder missing.");
        assert_eq!(GREETING.to_string(), "Folder missing.");
        assert_eq!(String::from(GREETING), "Folder missing.");
        assert_eq!(format!("x: {GREETING}"), "x: Folder missing.");
    });
    with_lang(Lang::De, || {
        assert_eq!(GREETING.get(), "Ordner fehlt.");
        assert_eq!(format!("x: {GREETING}"), "x: Ordner fehlt.");
    });
    assert_eq!(GREETING.in_lang(Lang::En), "Folder missing.");
    assert_eq!(GREETING.in_lang(Lang::De), "Ordner fehlt.");
}

#[test]
fn a_text_keeps_the_call_sites_of_a_string_constant() {
    fn refuse() -> Result<(), String> {
        Err(GREETING.into())
    }
    fn missing() -> Result<u8, String> {
        Ok(None.ok_or(GREETING)?)
    }
    assert_eq!(refuse(), Err(GREETING.into()));
    let error = missing().unwrap_err();
    assert_eq!(error, GREETING);
    assert_eq!(error.as_str(), GREETING);
    assert_eq!(GREETING, error);
    assert_eq!(GREETING, "Ordner fehlt.");
    english(|| assert_eq!(missing().unwrap_err(), "Folder missing."));
}

#[test]
fn tr_formats_the_current_language_with_the_same_arguments() {
    let agent = "Codex";
    let text = || tr!(en: "{agent} failed {} times.", de: "{agent} ist {}-mal gescheitert.", 3);
    assert_eq!(text(), "Codex ist 3-mal gescheitert.");
    english(|| assert_eq!(text(), "Codex failed 3 times."));
    assert_eq!(tr!(en: "Stopped.", de: "Beendet."), "Beendet.");
}

#[test]
fn tests_start_german_on_every_thread_and_switches_stay_on_their_thread() {
    assert_eq!((current(), system()), (Lang::De, Lang::De));
    english(|| {
        let other = std::thread::spawn(|| (current(), system())).join().unwrap();
        assert_eq!(other, (Lang::De, Lang::De));
        assert_eq!((current(), system()), (Lang::En, Lang::En));
    });
    assert_eq!((current(), system()), (Lang::De, Lang::De));
}

#[test]
fn a_switch_ends_with_its_closure_even_after_a_panic() {
    let caught = std::panic::catch_unwind(|| english(|| panic!("inside")));
    assert!(caught.is_err());
    assert_eq!((current(), system()), (Lang::De, Lang::De));
}

#[test]
fn a_rendered_text_is_recognised_and_rerendered_whatever_language_built_it() {
    let english = with_lang(Lang::En, || GREETING.to_string());
    // German is current now: `get()` would no longer match the English rendering.
    assert!(GREETING.matches(&english) && GREETING.matches("Ordner fehlt."));
    assert!(!GREETING.matches("Ordner fehlt"));
    let other = Text::new("Gone.", "Weg.");
    assert_eq!(
        Text::rerender(&english, &[other, GREETING]),
        Some("Ordner fehlt.")
    );
    assert_eq!(
        with_lang(Lang::En, || Text::rerender("Weg.", &[other, GREETING])),
        Some("Gone.")
    );
    assert_eq!(
        Text::rerender("C:\\tools\\claude.exe", &[other, GREETING]),
        None
    );
}
