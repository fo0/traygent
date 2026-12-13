//! The log lines of one „Environments abrufen“ read, in the shape of `quota/read_log.rs`: a
//! debug line for every read, an info line when a request was sent and the read failed. Only
//! the status code, the duration, the entry counts (kept and listed) and the reason (in the
//! app language) are written — never the token, the account id, a cursor, a `Location` header or the response
//! body.
use super::pages::Trace;
use crate::models::CodexCloudEnvironment;
use std::fmt::Write as _;
use std::time::Duration;

const WHO: &str = "cloud-envs codex";

pub(super) fn lines(
    trace: &Trace,
    result: &Result<Vec<CodexCloudEnvironment>, String>,
    took: Duration,
) -> (String, Option<String>) {
    let status = trace
        .status
        .map_or_else(|| "no-response".to_string(), |status| status.to_string());
    let mut debug = format!("{WHO} -> {status} {}ms", took.as_millis());
    let _ = match result {
        Ok(found) => write!(debug, " count={} listed={}", found.len(), trace.listed),
        Err(reason) => write!(debug, " reason={reason}"),
    };
    let info = match (trace.status, result) {
        (Some(status), Err(reason)) if !(200..300).contains(&status) => {
            Some(format!("{WHO} refused: status={status} reason={reason}"))
        }
        (Some(status), Err(reason)) => {
            Some(format!("{WHO} failed: status={status} reason={reason}"))
        }
        (None, Err(reason)) if trace.requested => {
            Some(format!("{WHO} failed: no-response reason={reason}"))
        }
        _ => None,
    };
    (debug, info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud_envs::pages::Failure;

    const MS: Duration = Duration::from_millis(42);

    fn trace(requested: bool, status: Option<u16>) -> Trace {
        Trace {
            requested,
            status,
            listed: 3,
        }
    }

    #[test]
    fn a_good_read_writes_the_debug_line_with_the_count_only() {
        let found = vec![CodexCloudEnvironment {
            id: "env-secret-id".into(),
            name: "Secret name".into(),
        }];
        let (debug, info) = lines(&trace(true, Some(200)), &Ok(found), MS);
        assert_eq!(debug, "cloud-envs codex -> 200 42ms count=1 listed=3");
        assert_eq!(info, None);
    }

    #[test]
    fn a_refused_redirect_logs_the_status_only() {
        let result = Err(Failure::Status(302).reason());
        let (debug, info) = lines(&trace(true, Some(302)), &result, MS);
        assert_eq!(
            debug,
            "cloud-envs codex -> 302 42ms reason=Der Anbieter hat die Abfrage umgeleitet (HTTP 302)."
        );
        assert_eq!(
            info.as_deref(),
            Some("cloud-envs codex refused: status=302 reason=Der Anbieter hat die Abfrage umgeleitet (HTTP 302).")
        );
    }

    #[test]
    fn failures_after_a_request_reach_the_info_level() {
        let result = Err(Failure::Unreadable.reason());
        let (_, info) = lines(&trace(true, Some(200)), &result, MS);
        assert_eq!(
            info.as_deref(),
            Some("cloud-envs codex failed: status=200 reason=Die Antwort des Anbieters konnte nicht gelesen werden.")
        );
        let result = Err(Failure::Unreachable.reason());
        let (debug, info) = lines(&trace(true, None), &result, MS);
        assert_eq!(
            debug,
            "cloud-envs codex -> no-response 42ms reason=Der Anbieter ist nicht erreichbar."
        );
        assert_eq!(
            info.as_deref(),
            Some("cloud-envs codex failed: no-response reason=Der Anbieter ist nicht erreichbar.")
        );
    }

    #[test]
    fn a_read_without_a_request_stays_at_the_debug_level() {
        let result = Err("Bitte in Codex mit einem ChatGPT-Konto anmelden.".to_string());
        let (debug, info) = lines(&trace(false, None), &result, MS);
        assert!(debug.ends_with(
            "-> no-response 42ms reason=Bitte in Codex mit einem ChatGPT-Konto anmelden."
        ));
        assert_eq!(info, None);
    }
}
