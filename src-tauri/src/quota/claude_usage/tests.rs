use super::*;
use chrono::FixedOffset;
use serde_json::json;

const SUBSCRIPTION: &str = include_str!("../../../../fixtures/claude-usage/subscription.txt");
const API_KEY: &str = include_str!("../../../../fixtures/claude-usage/api-key.txt");
const PRINTED_API_KEY: &str = include_str!("../../../../fixtures/claude-usage/print-api-key.json");

/// Berlin in winter: UTC+1.
fn berlin(local: &str) -> DateTime<FixedOffset> {
    let zone = FixedOffset::east_opt(3600).unwrap();
    let at = NaiveDateTime::parse_from_str(local, "%Y-%m-%d %H:%M").unwrap();
    zone.from_local_datetime(&at).unwrap()
}

fn windows(text: &str, now: &DateTime<FixedOffset>) -> serde_json::Value {
    serde_json::to_value(parse(text, now)).unwrap()
}

#[test]
fn the_subscription_sample_gives_the_week_and_fable_windows() {
    let quota = windows(SUBSCRIPTION, &berlin("2026-11-27 18:00"));
    assert_eq!(
        quota,
        json!({"windows": {
            "week": {"used": 40.0, "resetAt": "2026-11-30T07:59:00Z"},
            "fable": {"used": 25.0, "resetAt": "2026-11-30T08:00:00Z"}
        }, "detail": null})
    );
}

#[test]
fn the_api_key_sample_has_no_subscription() {
    let now = berlin("2026-11-27 18:00");
    assert_eq!(
        parse(API_KEY, &now),
        AgentQuota::unavailable(NO_SUBSCRIPTION)
    );
    // The JSON object the CLI printed in a cloud container without a subscription.
    let text = result_text(PRINTED_API_KEY.as_bytes()).unwrap();
    assert!(text.starts_with("Estimated cost:"));
    assert_eq!(parse(&text, &now), AgentQuota::unavailable(NO_SUBSCRIPTION));
}

#[test]
fn reset_times_with_and_without_minutes_and_a_time_alone() {
    let now = berlin("2026-11-27 13:10");
    for (when, expected) in [
        (
            "Nov 29, 7:59am (Europe/Berlin)",
            Some("2026-11-29T06:59:00Z"),
        ),
        ("Nov 29, 8am (Europe/Berlin)", Some("2026-11-29T07:00:00Z")),
        ("Nov 29, 12am (Europe/Berlin)", Some("2026-11-28T23:00:00Z")),
        ("Nov 29, 12pm (Europe/Berlin)", Some("2026-11-29T11:00:00Z")),
        ("Nov 29, 15:30", Some("2026-11-29T14:30:00Z")),
        // A time alone: today's, tomorrow's once more than an hour past.
        ("3pm (Europe/Berlin)", Some("2026-11-27T14:00:00Z")),
        ("3:30pm (Europe/Berlin)", Some("2026-11-27T14:30:00Z")),
        ("12:30pm (Europe/Berlin)", Some("2026-11-27T11:30:00Z")),
        ("11am (Europe/Berlin)", Some("2026-11-28T10:00:00Z")),
        // Unreadable: the percentage still counts, without a reset.
        ("soon", None),
        ("Nov 31, 8am", None),
        ("Nov 29, 13pm", None),
        ("Nov 29, 8:5am", None),
        ("Smarch 29, 8am", None),
        ("", None),
    ] {
        let text = format!("Current week (all models): 10% used · resets {when}");
        let quota = parse(&text, &now);
        let week = &quota.windows[&QuotaMetric::Week];
        assert_eq!(week.used, 10.0, "{when}");
        assert_eq!(week.reset_at.as_deref(), expected, "{when}");
    }
}

#[test]
fn a_date_without_a_year_rolls_over_into_the_next_one() {
    let line = "Current week (all models): 5% used · resets Jan 2, 9am (Europe/Berlin)";
    let quota = parse(line, &berlin("2026-12-30 22:00"));
    assert_eq!(
        quota.windows[&QuotaMetric::Week].reset_at.as_deref(),
        Some("2027-01-02T08:00:00Z")
    );
    // A reset that passed less than a day ago stays in its own year.
    let line = "Current week (all models): 5% used · resets Dec 31, 11pm (Europe/Berlin)";
    let quota = parse(line, &berlin("2027-01-01 08:00"));
    assert_eq!(
        quota.windows[&QuotaMetric::Week].reset_at.as_deref(),
        Some("2026-12-31T22:00:00Z")
    );
}

/// A reset in another calendar year is printed with it (#264; the format is derived).
#[test]
fn a_date_with_a_year_is_taken_as_printed() {
    let now = berlin("2026-12-28 21:24");
    for (when, expected) in [
        (
            "Jan 3, 2027, 9am (Europe/Berlin)",
            Some("2027-01-03T08:00:00Z"),
        ),
        (
            "Jan 3, 2027, 8:59am (Europe/Berlin)",
            Some("2027-01-03T07:59:00Z"),
        ),
        ("Jan 3, 2027, 15:30", Some("2027-01-03T14:30:00Z")),
        // Another separator or a narrow space before the half of the day.
        ("Jan 3 2027, 9\u{202F}AM", Some("2027-01-03T08:00:00Z")),
        ("Jan 3, 2027 at 9am", Some("2027-01-03T08:00:00Z")),
        // The printed year counts, never the nearest one.
        ("Dec 27, 2026, 9am", Some("2026-12-27T08:00:00Z")),
        ("Jan 3, 2028, 9am", Some("2028-01-03T08:00:00Z")),
        ("Feb 29, 2027, 9am", None),
        ("Jan 3, 2027", None),
        ("Jan 3, soon, 9am", None),
        ("Jan 3, 2027, 9am, 5", None),
    ] {
        let text = format!("Current week (all models): 32% used · resets {when}");
        let week = parse(&text, &now).windows[&QuotaMetric::Week].clone();
        assert_eq!(week.used, 32.0, "{when}");
        assert_eq!(week.reset_at.as_deref(), expected, "{when}");
    }
}

/// Berlin's spring clock change: 2:00–2:59 on Mar 29, 2026 does not exist; UTC+1 before,
/// UTC+2 after.
fn spring_berlin(at: NaiveDateTime) -> LocalResult<DateTime<Utc>> {
    let change = NaiveDate::from_ymd_opt(2026, 3, 29).unwrap();
    let (gap_start, gap_end) = (
        change.and_hms_opt(2, 0, 0).unwrap(),
        change.and_hms_opt(3, 0, 0).unwrap(),
    );
    let hours = match at {
        at if at < gap_start => 1,
        at if at < gap_end => return LocalResult::None,
        _ => 2,
    };
    LocalResult::Single((at - TimeDelta::hours(hours)).and_utc())
}

#[test]
fn a_reset_at_a_skipped_local_time_gives_no_reset() {
    let local = NaiveDateTime::parse_from_str("2026-03-28 13:00", "%Y-%m-%d %H:%M").unwrap();
    let now = (local - TimeDelta::hours(1)).and_utc();
    let at = |when: &str| reset_at(when, now, local, spring_berlin);
    // Never next year's Mar 29 nor tomorrow's 2:30: no reset.
    assert_eq!(at("Mar 29, 2:30am (Europe/Berlin)"), None);
    let local = NaiveDateTime::parse_from_str("2026-03-29 01:30", "%Y-%m-%d %H:%M").unwrap();
    let now = (local - TimeDelta::hours(1)).and_utc();
    assert_eq!(reset_at("2:30am", now, local, spring_berlin), None);
    // Around the gap the zone's own offsets apply.
    assert_eq!(
        at("Mar 29, 3am (Europe/Berlin)").map(|at| at.to_rfc3339()),
        Some("2026-03-29T01:00:00+00:00".into())
    );
    assert_eq!(
        at("Mar 29, 1:59am (Europe/Berlin)").map(|at| at.to_rfc3339()),
        Some("2026-03-29T00:59:00+00:00".into())
    );
    // A skipped time before the floor is passed over as any past one: next year's counts.
    let local = NaiveDateTime::parse_from_str("2026-03-31 12:00", "%Y-%m-%d %H:%M").unwrap();
    let now = (local - TimeDelta::hours(2)).and_utc();
    assert_eq!(
        reset_at("Mar 29, 2:30am", now, local, spring_berlin).map(|at| at.to_rfc3339()),
        Some("2027-03-29T00:30:00+00:00".into())
    );
}

#[test]
fn labels_map_to_metrics_and_unknown_ones_are_skipped() {
    let text = "\
Current session: 12.5% used · resets 3pm (Europe/Berlin)
Current week (all models): 40% used
Current week (Sonnet only): 30% used
Current week (FABLE): 20% used
Current week (Haiku): 99% used
Current month: 50% used
Current week (all models): 77% used";
    let quota = parse(text, &berlin("2026-11-27 13:00"));
    let used: Vec<_> = quota.windows.iter().map(|(m, w)| (*m, w.used)).collect();
    assert_eq!(
        used,
        [
            (QuotaMetric::Week, 40.0),
            (QuotaMetric::Session, 12.5),
            (QuotaMetric::Fable, 20.0),
            (QuotaMetric::Sonnet, 30.0),
        ]
    );
    assert_eq!(quota.windows[&QuotaMetric::Week].reset_at, None);
    let five_hour = parse("Current 5-hour limit: 3% used", &berlin("2026-11-27 13:00"));
    assert_eq!(five_hour.windows[&QuotaMetric::Session].used, 3.0);
    let over = parse("Current week: 140% used", &berlin("2026-11-27 13:00"));
    assert_eq!(over.windows[&QuotaMetric::Week].used, 100.0);
}

#[test]
fn text_without_a_known_window_is_unreadable_or_has_no_subscription() {
    let now = berlin("2026-11-27 13:00");
    for text in [
        "",
        "garbage",
        "You are currently using your subscription to power your Claude Code usage",
        "Current week (Haiku): 99% used",
        "Current week (all models): many% used",
        "Current week (all models) 82% used",
        "Current week (all models): 82%",
        "Week (all models): 82% used",
    ] {
        assert_eq!(
            parse(text, &now),
            AgentQuota::unavailable(UNREADABLE),
            "{text}"
        );
    }
    assert_eq!(
        parse("Estimated cost: $1.20", &now),
        AgentQuota::unavailable(NO_SUBSCRIPTION)
    );
}

#[test]
fn the_printed_object_must_be_a_successful_result() {
    let printed = |value: serde_json::Value| value.to_string().into_bytes();
    let ok = printed(json!({
        "is_error": false, "result": "text", "num_turns": 0, "local_command": "usage"
    }));
    assert_eq!(result_text(&ok).as_deref(), Ok("text"));
    // A byte order mark and a line before the object are tolerated.
    let mut noisy = b"\xEF\xBB\xBFupdate available\r\n".to_vec();
    noisy.extend(&ok);
    noisy.extend(b"\r\n");
    assert_eq!(result_text(&noisy).as_deref(), Ok("text"));
    for (stdout, reason) in [
        (
            printed(json!({"is_error": true, "result": "private material"})),
            CLI_ERROR,
        ),
        (
            printed(json!({"is_error": false, "local_command": "usage"})),
            UNREADABLE,
        ),
        // Only the local command's answer: a model turn's text is never parsed.
        (
            printed(json!({"is_error": false, "result": "Current week: 1% used", "num_turns": 1})),
            UNREADABLE,
        ),
        (
            printed(json!({"result": "Current week: 1% used", "local_command": "cost"})),
            UNREADABLE,
        ),
        (printed(json!({"result": 42})), UNREADABLE),
        (printed(json!(["result"])), UNREADABLE),
        (b"{\"result\": \"cut".to_vec(), UNREADABLE),
        (b"private material".to_vec(), UNREADABLE),
        (Vec::new(), UNREADABLE),
    ] {
        assert_eq!(result_text(&stdout), Err(reason.get()));
    }
}
