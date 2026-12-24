//! Automatic app updates (ADR-0020): when a newer release that a background check found may
//! install by itself. Both rules are pure; the desktop shell gathers their inputs.
use serde::Serialize;
use std::time::Duration;

/// A session started this recently may still run its start script, which calls Traygent's
/// own executable (the Docker credential helper, the Claude hooks file); the installer
/// replaces that executable, so an automatic install waits this long after a start.
pub const LAUNCH_GRACE: Duration = Duration::from_secs(120);

/// What `auto_install_update` did. Mirrors `AutoInstall` in `src/lib/shellTypes.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoInstall {
    /// The installer runs; Traygent exits and the installer restarts it in the tray.
    Started,
    /// Not idle now (or another update task runs); ask again later.
    Deferred,
    /// Never for this candidate in this session: the setting is off, the version was
    /// attempted before, no unsigned release candidate, or the record could not be written.
    Declined,
}

/// Everything that holds an automatic install back; `Default` is idle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Activity {
    /// The tray popup is shown: the user is looking at Traygent.
    pub popup_visible: bool,
    /// The tray popup was shown since the panel asked: the dialog state it asked with is
    /// stale, and a dialog opened meanwhile may hold staged changes behind a hidden popup.
    pub popup_opened: bool,
    /// The panel has a dialog open, or a native folder dialog runs.
    pub dialog_open: bool,
    /// A session start is being prepared (`launch_session` runs).
    pub launching: bool,
    /// Time since the last session start ended; `None` without one since the app started.
    pub since_launch: Option<Duration>,
    /// An agent CLI update run is in progress.
    pub agent_updates: bool,
    /// A profile sync holds its turn.
    pub profile_sync: bool,
    /// A hidden profile sign-in runs; the exit would end it.
    pub sign_in: bool,
    /// A Docker session controls Chrome through this app (ADR-0022); the exit would cut its
    /// connection.
    pub chrome: bool,
}

/// Whether Traygent may restart now without interrupting the user. A session that already
/// runs is a detached terminal process that never uses Traygent's executable after its start
/// script (`spawn.rs`), so only a recent start counts ([`LAUNCH_GRACE`]) — and a session
/// that is connected to Chrome through this app.
pub fn idle(activity: &Activity) -> bool {
    let Activity {
        popup_visible,
        popup_opened,
        dialog_open,
        launching,
        since_launch,
        agent_updates,
        profile_sync,
        sign_in,
        chrome,
    } = *activity;
    !(popup_visible
        || popup_opened
        || dialog_open
        || launching
        || agent_updates
        || profile_sync
        || sign_in
        || chrome)
        && since_launch.is_none_or(|since| since >= LAUNCH_GRACE)
}

/// The loop guard: an automatic install of `candidate` may start only when it is newer than
/// the version an earlier automatic install was `attempted` for. An app that still runs an
/// older version than its attempt never retries that version by itself (the banner and
/// „Installieren“ still do); a newer release may be tried again. A candidate that is no
/// version is never installed automatically.
pub fn may_attempt(candidate: &str, attempted: Option<&str>) -> bool {
    let Ok(candidate) = semver::Version::parse(candidate) else {
        return false;
    };
    match attempted.map(semver::Version::parse) {
        None => true,
        Some(Ok(attempted)) => candidate > attempted,
        // The store keeps only version-shaped records; an unreadable one guards nothing.
        Some(Err(_)) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_needs_a_hidden_popup_and_nothing_in_flight() {
        assert!(idle(&Activity::default()));
        let busy = [
            Activity {
                popup_visible: true,
                ..Activity::default()
            },
            Activity {
                popup_opened: true,
                ..Activity::default()
            },
            Activity {
                dialog_open: true,
                ..Activity::default()
            },
            Activity {
                launching: true,
                ..Activity::default()
            },
            Activity {
                agent_updates: true,
                ..Activity::default()
            },
            Activity {
                profile_sync: true,
                ..Activity::default()
            },
            Activity {
                sign_in: true,
                ..Activity::default()
            },
            Activity {
                chrome: true,
                ..Activity::default()
            },
        ];
        for activity in busy {
            assert!(!idle(&activity), "{activity:?}");
        }
    }

    #[test]
    fn a_recent_start_waits_for_its_start_script() {
        let after = |secs| Activity {
            since_launch: Some(Duration::from_secs(secs)),
            ..Activity::default()
        };
        assert!(!idle(&after(0)));
        assert!(!idle(&after(LAUNCH_GRACE.as_secs() - 1)));
        assert!(idle(&after(LAUNCH_GRACE.as_secs())));
        assert!(idle(&after(3600)));
    }

    #[test]
    fn the_guard_never_retries_an_attempted_version() {
        assert!(may_attempt("2026.1101.905", None));
        // Still running the old version after the attempt: no retry of the same one.
        assert!(!may_attempt("2026.1101.905", Some("2026.1101.905")));
        assert!(!may_attempt("2026.1101.904", Some("2026.1101.905")));
        // A newer release than the failed one is tried again.
        assert!(may_attempt("2026.1101.906", Some("2026.1101.905")));
        assert!(may_attempt("2026.1102.5", Some("2026.1101.905")));
        // After a successful update every newer candidate is newer than the record.
        assert!(may_attempt("2026.1201.1", Some("2026.1101.905")));
        assert!(may_attempt("2026.1101.905", Some("garbage")));
        assert!(!may_attempt("not-a-version", None));
    }

    #[test]
    fn the_outcome_reaches_the_panel_in_camel_case() {
        let names: Vec<_> = [
            AutoInstall::Started,
            AutoInstall::Deferred,
            AutoInstall::Declined,
        ]
        .iter()
        .map(|outcome| serde_json::to_value(outcome).unwrap())
        .collect();
        assert_eq!(names, ["started", "deferred", "declined"]);
    }
}
