//! The network side of „Environments abrufen“: the Codex quota read's sign-in file, its
//! `login` and its client (ADR-0014; reused, not copied), and one request per page to the
//! pinned host. The token is sent as it is: never refreshed, written, logged or returned.
use super::pages::{self, Answer, Backend, Failure, Scope, Trace};
use crate::detect::Host;
use crate::github::http::read_within;
use crate::i18n::Text;
use crate::models::{AgentId, AppSettings, CodexCloudEnvironment, EnvId};
use crate::quota::{self, Login};
use crate::quota_paths::{quota_source, QuotaSource};
use reqwest::blocking::{Client, Request};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The listing endpoint of the Codex CLI. Read from `openai/codex` at commit `6837a0f`
/// (`codex-rs/cloud-client/src/environments.rs`; the origin in
/// `codex-rs/app-server-client/src/cloud_backend/auth.rs`) — a private, undocumented
/// interface, UNVERIFIED on a live account: `docs/VALIDATION.md` item 31 confirms host, path
/// and headers before a release sends a token there. A constant: nothing the user, the
/// settings or the server supplies ever becomes part of scheme, host or path.
const ENDPOINT: &str = "https://codex-cloud-backend.chatgpt.com/v2/environment-configs";
const HOST: &str = "codex-cloud-backend.chatgpt.com";
const PATH: &str = "/v2/environment-configs";
const UNREADABLE_SIGN_IN: Text = Text::new(
    "The sign-in file could not be read.",
    "Die Anmeldedatei konnte nicht gelesen werden.",
);
/// Replaces the quota read's wording for the same refusal, which names the quota read.
const OTHER_STORE: Text = Text::new(
    "The configured Codex sign-in store does not support reading the environments through auth.json.",
    "Der konfigurierte Codex-Anmeldespeicher unterstützt das Abrufen der Environments über auth.json nicht.",
);

/// One read: sign-in, then the pages within the deadline that began at `started`.
pub(super) fn read(
    settings: &AppSettings,
    started: Instant,
    trace: &mut Trace,
) -> Result<Vec<CodexCloudEnvironment>, String> {
    let path = sign_in_file(settings, &Host::current())?;
    let login = sign_in(&path)?;
    let client = quota::client()?;
    // Surfaces a sign-in whose account id is no header value before anything is sent.
    // The token needs no such check: `quota::login` admits only 1–8 KiB of printable ASCII.
    quota::check_account(&login)?;
    let mut backend = Https { client, login };
    pages::collect(&mut backend, &|| started.elapsed(), trace).map_err(Failure::reason)
}

/// Exactly the Codex quota read's source: the „Standard“ sign-in of the host CLI — never a
/// named profile, never `cloud` (which resolves to nothing by design). `CODEX_HOME`, the
/// network-path refusal and the `CODEX_ACCESS_TOKEN` refusal apply through `quota_source`.
fn sign_in_file(settings: &AppSettings, host: &Host) -> Result<PathBuf, &'static str> {
    match quota_source(AgentId::Codex, None, EnvId::Local, settings, host)? {
        QuotaSource::File(path) => Ok(path),
        QuotaSource::ClaudeCli { .. } | QuotaSource::AntigravityCli => {
            Err(UNREADABLE_SIGN_IN.get())
        }
    }
}

/// The quota read's `login` for Codex, its refusals in the words of this read: a sign-in
/// store other than `auth.json` is named as such, not as a missing quota read.
fn sign_in(path: &std::path::Path) -> Result<Login, &'static str> {
    quota::login(AgentId::Codex, path).map_err(|error| {
        if error == quota::CODEX_OTHER_STORE.get() {
            OTHER_STORE.get()
        } else {
            error
        }
    })
}

struct Https {
    client: Client,
    login: Login,
}

impl Backend for Https {
    fn get(
        &mut self,
        scope: Scope,
        cursor: Option<&str>,
        budget: Duration,
        max_bytes: usize,
    ) -> Result<Answer, Failure> {
        let deadline = Instant::now() + budget;
        let request = request(&self.client, &self.login, scope, cursor, budget)?;
        let response = self.client.execute(request).map_err(|error| {
            if error.is_timeout() {
                Failure::Timeout
            } else {
                Failure::Unreachable
            }
        })?;
        let status = response.status().as_u16();
        // A refusal or a refused redirect: neither its body nor its `Location` is read.
        if !response.status().is_success() {
            return Ok(Answer {
                status,
                body: Vec::new(),
            });
        }
        let left = deadline.saturating_duration_since(Instant::now());
        let body = read_within(response, max_bytes + 1, left).map_err(|error| {
            if error.kind() == ErrorKind::TimedOut {
                Failure::Timeout
            } else {
                Failure::Unreachable
            }
        })?;
        Ok(Answer { status, body })
    }
}

/// The request of one page, bounded by `budget` as a whole. Headers as the CLI sends them
/// (UNVERIFIED, see [`ENDPOINT`]), except the `User-Agent`, which stays the client's own
/// `Traygent/<version>`.
fn request(
    client: &Client,
    login: &Login,
    scope: Scope,
    cursor: Option<&str>,
    budget: Duration,
) -> Result<Request, Failure> {
    let builder = client
        .get(page_url(scope, cursor))
        .header("x-openai-product-sku", "codex")
        .timeout(budget);
    let request = quota::authorize(builder, login)
        .map_err(|_| Failure::Unreachable)?
        .build()
        .map_err(|_| Failure::Unreachable)?;
    // Re-checked on the built request so the token cannot leave for another place.
    let url = request.url();
    let pinned = url.scheme() == "https"
        && url.host_str() == Some(HOST)
        && url.port().is_none()
        && url.path() == PATH
        && url.username().is_empty()
        && url.password().is_none();
    pinned.then_some(request).ok_or(Failure::Unreachable)
}

/// The constant endpoint plus the query; the cursor enters as a query value only.
fn page_url(scope: Scope, cursor: Option<&str>) -> String {
    let mut url = format!("{ENDPOINT}?scope={}&limit=100&omitDraft=true", scope.id());
    if let Some(cursor) = cursor {
        url.push_str("&cursor=");
        url.push_str(&query_value(cursor));
    }
    url
}

/// Percent-encodes everything but the unreserved characters of RFC 3986, so that no byte of
/// `value` can end the value, start another parameter or a fragment, or reach the path.
fn query_value(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    encoded
}

#[cfg(test)]
mod tests;
