//! The quota settings in `state.json`: the refresh interval, the bars per agent and the
//! opt-in reads (ADR-0014) recover per value instead of resetting the whole file.
use super::*;

#[test]
fn an_unknown_or_missing_quota_interval_keeps_the_other_settings() {
    let dir = TempDir::new("quota-interval");
    for value in [json!("15"), json!(0), json!(61), Value::Null] {
        dir.write(
            &json!({"version": 1, "settings": {
                "logLevel": "debug", "quotaRefreshMinutes": value
            }})
            .to_string(),
        );
        let loaded = load(&dir.0).state.settings;
        assert_eq!(loaded.quota_refresh_minutes, 15);
        assert_eq!(loaded.log_level, crate::app_log::Level::Debug);
    }
    dir.write(r#"{"version":1,"settings":{}}"#);
    assert_eq!(load(&dir.0).state.settings.quota_refresh_minutes, 15);
}

#[test]
fn quota_bars_recover_individually_and_keep_the_selected_order() {
    use QuotaMetric::*;
    let dir = TempDir::new("quota-bars");
    dir.write(
        &json!({ "version": 1, "settings": { "quotaBars": {
            "claude": ["fable", 42, "new", "fable", "week", "sonnet", "spark"],
            "opencode": ["session", "month", "spark"],
            "codex": false,
            "antigravity": ["partner", "week", "partnerWeek", "fable"]
        }}})
        .to_string(),
    );
    let bars = load(&dir.0).state.settings.quota_bars;
    assert_eq!(bars.claude, [Fable, Week, Sonnet]);
    assert_eq!(bars.opencode, [Week, Session, Month]);
    assert_eq!(bars.codex, [Week]);
    assert_eq!(bars.antigravity, [Partner, Week, PartnerWeek]);

    dir.write(r#"{"version":1,"settings":{}}"#);
    let old = load(&dir.0).state.settings;
    for agent in AgentId::ALL {
        assert_eq!(old.quota_bars.get(agent).as_slice(), &[Week]);
    }
}

/// Hidden-while-empty bars load in the agent's own order, whatever order they were saved in;
/// a bar that is off may be listed, and a missing or unreadable list hides nothing.
#[test]
fn quota_hide_empty_recovers_individually_in_the_supported_order() {
    use QuotaMetric::*;
    let dir = TempDir::new("quota-hide-empty");
    dir.write(
        &json!({ "version": 1, "settings": {
            "quotaBars": { "claude": ["fable", "week"] },
            "quotaHideEmpty": {
                "claude": ["sonnet", 42, "new", "fable", "sonnet", "week", "spark"],
                "opencode": ["month"],
                "codex": false
            }
        }})
        .to_string(),
    );
    let settings = load(&dir.0).state.settings;
    let hidden = &settings.quota_hide_empty;
    assert_eq!(hidden.claude, [Week, Fable, Sonnet]);
    assert_eq!(hidden.opencode, [Month]);
    assert!(hidden.codex.is_empty());
    assert!(hidden.antigravity.is_empty());
    assert_eq!(settings.quota_bars.claude, [Fable, Week]);

    for text in [
        r#"{"version":1,"settings":{}}"#,
        r#"{"version":1,"settings":{"quotaHideEmpty":["week"]}}"#,
    ] {
        dir.write(text);
        let hidden = load(&dir.0).state.settings.quota_hide_empty;
        assert_eq!(hidden, Default::default());
    }
}

/// A file from before the setting reads only OpenCode Go; an unreadable value falls back
/// to that agent's default alone (ADR-0014).
#[test]
fn quota_reads_load_their_defaults_and_recover_per_agent() {
    let dir = TempDir::new("quota-reads");
    dir.write(r#"{"version":1,"settings":{}}"#);
    let reads = load(&dir.0).state.settings.quota_reads;
    assert_eq!(
        (reads.claude, reads.opencode, reads.codex),
        (false, true, false)
    );

    dir.write(
        &json!({ "version": 1, "settings": { "quotaReads": {
            "claude": true, "opencode": "yes", "codex": 1
        }}})
        .to_string(),
    );
    let reads = load(&dir.0).state.settings.quota_reads;
    assert_eq!(
        (reads.claude, reads.opencode, reads.codex),
        (true, true, false)
    );

    dir.write(r#"{"version":1,"settings":{"quotaReads":{"opencode":false}}}"#);
    let reads = load(&dir.0).state.settings.quota_reads;
    assert_eq!(
        (reads.claude, reads.opencode, reads.codex),
        (false, false, false)
    );

    dir.write(r#"{"version":1,"settings":{"quotaReads":true}}"#);
    let reads = load(&dir.0).state.settings.quota_reads;
    assert_eq!(
        (reads.claude, reads.opencode, reads.codex),
        (false, true, false)
    );
}
