use super::*;
use crate::models::QuotaMetric;
use serde_json::json;

const SUBSCRIPTION: &[u8] =
    include_bytes!("../../../../fixtures/antigravity-usage/subscription.json");

#[test]
fn parses_the_real_subscription_fixture_with_epoch_zero_omitted() {
    let quota = parse(SUBSCRIPTION);
    assert_eq!(quota.detail, None);
    assert_eq!(quota.retry_after_secs, None);
    assert_eq!(quota.windows.len(), 4);
    assert_eq!(quota.windows[&QuotaMetric::Week].used, 3.7);
    assert_eq!(
        quota.windows[&QuotaMetric::Week].reset_at.as_deref(),
        Some("2026-12-13T16:41:06Z")
    );
    assert_eq!(quota.windows[&QuotaMetric::Session].used, 2.6);
    assert_eq!(
        quota.windows[&QuotaMetric::Session].reset_at.as_deref(),
        Some("2026-12-07T03:22:48Z")
    );
    // Epoch-0 reset times (`1970-01-01T00:00:00Z`) are dropped so unused buckets stay `0 %`.
    assert_eq!(quota.windows[&QuotaMetric::PartnerWeek].used, 0.0);
    assert_eq!(quota.windows[&QuotaMetric::PartnerWeek].reset_at, None);
    assert_eq!(quota.windows[&QuotaMetric::Partner].used, 0.0);
    assert_eq!(quota.windows[&QuotaMetric::Partner].reset_at, None);
}

#[test]
fn handles_bom_and_preamble_lines() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(b"Fetching usage...\n");
    bytes.extend_from_slice(SUBSCRIPTION);
    let quota = parse(&bytes);
    assert_eq!(quota.windows.len(), 4);
}

#[test]
fn maps_group_and_window_fallbacks_and_skips_unknown_or_invalid_buckets() {
    let payload = json!({
        "status": "SUCCESS",
        "command": {
            "name": "usage",
            "data": {
                "groups": [
                    {
                        "name": "Gemini Models",
                        "buckets": [
                            {"id": "custom-1", "window": "weekly", "remaining_fraction": 0.0, "reset_time": "2026-12-14T00:00:00+02:00"},
                            {"id": "custom-2", "window": "5h", "remaining_fraction": 1.5}
                        ]
                    },
                    {
                        "name": "Partner Models",
                        "buckets": [
                            {"id": "other-5h", "window": "5h", "remaining_fraction": 0.4567, "reset_time": "bad"},
                            {"id": "other-1h", "window": "1h", "remaining_fraction": 0.5}
                        ]
                    }
                ]
            }
        }
    })
    .to_string();
    let quota = parse(payload.as_bytes());
    assert_eq!(quota.windows.len(), 2);
    assert_eq!(quota.windows[&QuotaMetric::Week].used, 100.0);
    assert_eq!(
        quota.windows[&QuotaMetric::Week].reset_at.as_deref(),
        Some("2026-12-13T22:00:00Z")
    );
    assert_eq!(quota.windows[&QuotaMetric::Partner].used, 54.3);
    assert_eq!(quota.windows[&QuotaMetric::Partner].reset_at, None);
}

#[test]
fn distinguishes_signed_out_cli_errors_empty_subscriptions_and_unreadable_output() {
    let auth_error =
        json!({"status": "ERROR", "error": "Not authenticated. Please sign in."}).to_string();
    assert_eq!(
        parse(auth_error.as_bytes()),
        AgentQuota::unavailable(SIGNED_OUT)
    );

    let other_error = json!({"status": "ERROR", "error": "Backend unavailable"}).to_string();
    assert_eq!(
        parse(other_error.as_bytes()),
        AgentQuota::unavailable(CLI_ERROR)
    );

    let empty_groups =
        json!({"status": "SUCCESS", "command": {"name": "usage", "data": {"groups": []}}})
            .to_string();
    assert_eq!(
        parse(empty_groups.as_bytes()),
        AgentQuota::unavailable(NO_SUBSCRIPTION)
    );

    let wrong_cmd =
        json!({"status": "SUCCESS", "command": {"name": "models", "data": {"groups": []}}})
            .to_string();
    assert_eq!(
        parse(wrong_cmd.as_bytes()),
        AgentQuota::unavailable(UNREADABLE)
    );

    assert_eq!(parse(b"not json"), AgentQuota::unavailable(UNREADABLE));
}
