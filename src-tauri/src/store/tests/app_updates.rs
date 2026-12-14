//! `settings.autoInstallUpdates` and the store-internal `appUpdateAttempt` (ADR-0020): on by
//! default, also for a file from before the setting; an explicit off stays off; only a
//! version-shaped attempt record is read.
use super::*;

#[test]
fn automatic_updates_default_on_and_keep_an_explicit_off() {
    assert!(AppSettings::default().auto_install_updates);
    let dir = TempDir::new("auto-install-updates");
    // A file from before the setting reads on, its other settings untouched.
    dir.write(r#"{"version":1,"settings":{"sharedWindow":true,"agentUpdates":true}}"#);
    let settings = load(&dir.0).state.settings;
    assert!(settings.auto_install_updates && settings.shared_window && settings.agent_updates);
    // An unreadable value resets only itself to on; an explicit off stays off.
    dir.write(r#"{"version":1,"settings":{"autoInstallUpdates":"no","sharedWindow":true}}"#);
    let settings = load(&dir.0).state.settings;
    assert!(settings.auto_install_updates && settings.shared_window);
    dir.write(r#"{"version":1,"settings":{"autoInstallUpdates":false}}"#);
    assert!(!load(&dir.0).state.settings.auto_install_updates);
    // The agent CLI updates stay a separate, opt-in setting (ADR-0008).
    assert!(!AppSettings::default().agent_updates);
}

#[test]
fn only_a_version_shaped_attempt_record_is_read() {
    let dir = TempDir::new("app-update-attempt-load");
    let attempt = |value: Value| {
        dir.write(&json!({"version": 1, "appUpdateAttempt": value}).to_string());
        load(&dir.0).state.app_update_attempt
    };
    assert_eq!(
        attempt(json!("2026.1101.905")),
        Some("2026.1101.905".into())
    );
    for bad in [
        json!(""),
        json!("v2026.1101.905"),
        json!("2026.1101"),
        json!("2026.1101.905-rc.1"),
        json!("1.2.3.4"),
        json!(42),
        json!(null),
        json!("9".repeat(49)),
    ] {
        assert_eq!(attempt(bad.clone()), None, "{bad}");
    }
    // A file without one has none, and saving it writes none.
    dir.write(r#"{"version":1}"#);
    let state = load(&dir.0).state;
    assert_eq!(state.app_update_attempt, None);
    save(&dir.0, &state).unwrap();
    let text = std::fs::read_to_string(path(&dir.0)).unwrap();
    assert!(!text.contains("appUpdateAttempt"));
}
