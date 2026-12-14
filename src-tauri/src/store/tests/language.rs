//! `settings.language` in `state.json` (ADR-0019): a file from before the setting follows
//! the system, an unknown value too, and a chosen language survives a save.
use super::*;
use crate::models::Language;

#[test]
fn a_file_without_a_language_follows_the_system() {
    let dir = TempDir::new("language-absent");
    dir.write(&json!({"version": 1, "settings": {"sharedWindow": true}}).to_string());
    let loaded = load(&dir.0).state.settings;
    assert_eq!(loaded.language, Language::System);
    assert!(loaded.shared_window);
    assert_eq!(AppSettings::default().language, Language::System);
}

#[test]
fn a_stored_language_is_read_and_an_unknown_one_follows_the_system() {
    let dir = TempDir::new("language-stored");
    let language = |value: Value| {
        dir.write(
            &json!({"version": 1, "settings": {"language": value, "sharedWindow": true}})
                .to_string(),
        );
        let loaded = load(&dir.0).state.settings;
        // One unreadable field never resets the others.
        assert!(loaded.shared_window);
        loaded.language
    };
    assert_eq!(language(json!("en")), Language::En);
    assert_eq!(language(json!("de")), Language::De);
    assert_eq!(language(json!("system")), Language::System);
    for unknown in [json!("fr"), json!("EN"), json!(1), Value::Null] {
        assert_eq!(language(unknown), Language::System);
    }
}

#[test]
fn a_chosen_language_survives_a_save() {
    let dir = TempDir::new("language-saved");
    let mut state = Persisted::default();
    state.settings.language = Language::De;
    save(&dir.0, &state).unwrap();
    assert_eq!(load(&dir.0).state.settings.language, Language::De);
    let text = std::fs::read_to_string(path(&dir.0)).unwrap();
    assert!(text.contains(r#""language": "de""#), "{text}");
}
