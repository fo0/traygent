//! The paged read and its limits (ADR-0018 → Transport, Response as untrusted input), free of
//! any network code: the exchange sits behind [`Backend`], the clock behind a closure. Both
//! scopes are read, user first; entries are validated, filtered and de-duplicated by id in
//! server order. Any failure — also on a later page — discards everything already read.
use crate::i18n::Text;
use crate::models::CodexCloudEnvironment;
use crate::profiles::files::without_bom;
use crate::quota::RATE_LIMITED;
use crate::settings::codex_cloud::validate_entry;
use serde_json::Value;
use std::time::Duration;

/// One deadline over all requests of a click.
pub(super) const DEADLINE: Duration = Duration::from_secs(10);
pub(super) const MAX_PAGE_BYTES: usize = 1024 * 1024;
pub(super) const MAX_TOTAL_BYTES: usize = 2 * 1024 * 1024;
pub(super) const MAX_PAGES_PER_SCOPE: usize = 5;
pub(super) const MAX_CURSOR_BYTES: usize = 512;
/// The CLI's `DEFAULT_ENVIRONMENT_CONFIG_ID`: „Standard“ already leaves that choice to it.
const BASE_ID: &str = "asenvcfg_base";
const STATUSES: [&str; 3] = ["ready", "pending", "failed"];

const UNREACHABLE: Text = Text::new(
    "The provider cannot be reached.",
    "Der Anbieter ist nicht erreichbar.",
);
const TIMEOUT: Text = Text::new(
    "The provider did not answer in time.",
    "Der Anbieter hat nicht rechtzeitig geantwortet.",
);
const TOO_LARGE: Text = Text::new(
    "The answer from the provider is too large.",
    "Die Antwort des Anbieters ist zu groß.",
);
const UNREADABLE: Text = Text::new(
    "The answer from the provider could not be read.",
    "Die Antwort des Anbieters konnte nicht gelesen werden.",
);
const EXPIRED: Text = Text::new(
    "Sign-in expired or invalid. Please sign in again in the CLI.",
    "Anmeldung abgelaufen oder ungültig. Bitte im CLI erneut anmelden.",
);
const FORBIDDEN: Text = Text::new(
    "The provider denies access to the cloud environments.",
    "Der Anbieter verweigert den Zugriff auf die Cloud-Environments.",
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    User,
    Workspace,
}

impl Scope {
    pub(super) const ALL: [Scope; 2] = [Scope::User, Scope::Workspace];

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Workspace => "workspace",
        }
    }
}

/// Why a read ended without a list. Carries nothing of the exchange but the status code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    Unreachable,
    Timeout,
    TooLarge,
    Unreadable,
    Status(u16),
}

impl Failure {
    /// The line, in the app language, for the panel and the log.
    pub(super) fn reason(self) -> String {
        match self {
            Self::Unreachable => UNREACHABLE.into(),
            Self::Timeout => TIMEOUT.into(),
            Self::TooLarge => TOO_LARGE.into(),
            Self::Unreadable => UNREADABLE.into(),
            Self::Status(401) => EXPIRED.into(),
            Self::Status(403) => FORBIDDEN.into(),
            Self::Status(429) => RATE_LIMITED.into(),
            // A refused redirect: the status only, never its `Location`.
            Self::Status(status @ 300..=399) => {
                crate::tr!(
                    en: "The provider redirected the request (HTTP {status}).",
                    de: "Der Anbieter hat die Abfrage umgeleitet (HTTP {status}).",
                )
            }
            Self::Status(status) => {
                crate::tr!(
                    en: "The cloud environments could not be fetched (HTTP {status}).",
                    de: "Cloud-Environments konnten nicht abgerufen werden (HTTP {status}).",
                )
            }
        }
    }
}

/// What the provider answered to one request. `body` is read only for a 2xx status and
/// holds at most one byte more than the limit it was asked for.
pub(super) struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

/// The HTTP exchange of one page. `budget` is what is left of [`DEADLINE`], `max_bytes` the
/// most this page may hold; an implementation reads one byte more at most, so that
/// [`collect`] can tell a page at the limit from one over it.
pub(super) trait Backend {
    fn get(
        &mut self,
        scope: Scope,
        cursor: Option<&str>,
        budget: Duration,
        max_bytes: usize,
    ) -> Result<Answer, Failure>;
}

/// For the log line: whether a request was sent and the last status code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Trace {
    pub requested: bool,
    pub status: Option<u16>,
    /// Entries the provider listed over all pages, before the filter: it tells an empty
    /// account from a list the filter emptied (#191).
    pub listed: usize,
}

/// Reads both scopes. `elapsed` is the time since the click's read started.
pub(super) fn collect(
    backend: &mut dyn Backend,
    elapsed: &dyn Fn() -> Duration,
    trace: &mut Trace,
) -> Result<Vec<CodexCloudEnvironment>, Failure> {
    let mut found = Vec::new();
    let mut total = 0;
    for scope in Scope::ALL {
        let mut cursor: Option<String> = None;
        let mut sent: Vec<String> = Vec::new();
        let mut pages = 0;
        loop {
            // More pages than the limit: an error, nothing is cut silently.
            if pages == MAX_PAGES_PER_SCOPE {
                return Err(Failure::TooLarge);
            }
            pages += 1;
            let budget = DEADLINE
                .checked_sub(elapsed())
                .filter(|left| !left.is_zero())
                .ok_or(Failure::Timeout)?;
            let max_bytes = MAX_PAGE_BYTES.min(MAX_TOTAL_BYTES - total);
            if max_bytes == 0 {
                return Err(Failure::TooLarge);
            }
            trace.requested = true;
            let answer = backend.get(scope, cursor.as_deref(), budget, max_bytes)?;
            trace.status = Some(answer.status);
            if !(200..300).contains(&answer.status) {
                return Err(Failure::Status(answer.status));
            }
            if answer.body.len() > max_bytes {
                return Err(Failure::TooLarge);
            }
            total += answer.body.len();
            if elapsed() > DEADLINE {
                return Err(Failure::Timeout);
            }
            let Some(next) = parse_page(&answer.body, &mut found, &mut trace.listed)? else {
                break;
            };
            // A cursor the server already handed out for this scope would loop.
            if sent.contains(&next) {
                return Err(Failure::Unreadable);
            }
            sent.push(next.clone());
            cursor = Some(next);
        }
    }
    Ok(found)
}

/// Appends the page's valid entries to `found` and returns its `nextCursor`, an opaque
/// string that is never parsed. A missing, `null` or empty cursor ends the scope.
fn parse_page(
    body: &[u8],
    found: &mut Vec<CodexCloudEnvironment>,
    listed: &mut usize,
) -> Result<Option<String>, Failure> {
    let page: Value = serde_json::from_slice(without_bom(body)).map_err(|_| Failure::Unreadable)?;
    let entries = page
        .get("data")
        .and_then(Value::as_array)
        .ok_or(Failure::Unreadable)?;
    *listed += entries.len();
    for entry in entries.iter().filter_map(usable) {
        if found.iter().all(|known| known.id != entry.id) {
            found.push(entry);
        }
    }
    match page.get("nextCursor") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(cursor)) if cursor.is_empty() => Ok(None),
        Some(Value::String(cursor)) if cursor.len() <= MAX_CURSOR_BYTES => Ok(Some(cursor.clone())),
        Some(_) => Err(Failure::Unreadable),
    }
}

/// An entry the CLI's own picker would offer (read from `openai/codex` at `6837a0f`,
/// `codex-rs/cloud-client/src/environments.rs`; UNVERIFIED, `docs/VALIDATION.md` item 31)
/// and whose id and trimmed name pass Traygent's own rules. Anything else is skipped.
fn usable(entry: &Value) -> Option<CodexCloudEnvironment> {
    let text = |field: &str| entry.get(field).and_then(Value::as_str);
    let published = entry.get("versionRevision").and_then(Value::as_u64)? > 1;
    let ready_version = text("latestReadyVersionId").is_some();
    let status = STATUSES.contains(&text("status")?);
    let entry = CodexCloudEnvironment {
        id: text("id")?.to_string(),
        name: text("name")?.trim().to_string(),
    };
    (published && ready_version && status && entry.id != BASE_ID && validate_entry(&entry).is_ok())
        .then_some(entry)
}

#[cfg(test)]
mod tests;
