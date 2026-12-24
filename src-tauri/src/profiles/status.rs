//! What the panel shows about each profile: its directory, whether it is signed in, the
//! account and plan the CLI recorded and the last sync.
use super::files::without_bom;
use super::json::{object, Entries as RawEntries};
use super::node::{get, Node};
use super::state::MAX_STATE_BYTES;
use super::sync::read_marker;
use super::{recipe, text, Homes};
use crate::models::{
    AgentId, AgentProfile, AppSettings, ProfileStatus, DEFAULT_PROFILE, DEFAULT_PROFILE_LABEL,
};
use serde_json::value::RawValue;
use std::collections::HashMap;
use std::path::Path;

const MAX_TEXT_CHARS: usize = 128;
/// A credentials file beyond this is not parsed; the sign-in then rests on its size alone.
const MAX_CREDENTIALS_BYTES: u64 = 1024 * 1024;

/// (agent, profile id).
pub type Key = (AgentId, String);

/// The host facts of one profile; everything else of a [`ProfileStatus`] comes from the
/// settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub signed_in: bool,
    pub account: Option<String>,
    pub organization: Option<String>,
    /// The subscription the credentials name (`max`, `team`, `pro`, …), signed in only.
    pub plan: Option<String>,
    pub synced_at: Option<String>,
}

/// The refresh token and the plan of a credentials file, the only two fields Traygent looks
/// at; `Ok(None)` without a `claudeAiOauth`, an error when it does not parse. A text may hold
/// half a surrogate pair ([`text`]). The token must never reach a log or an error text.
fn sign_in(bytes: &[u8]) -> Result<Option<[Option<String>; 2]>, ()> {
    let set = |raw: &&RawValue| raw.get() != "null";
    let file: RawEntries = serde_json::from_slice(without_bom(bytes)).map_err(drop)?;
    let Some(oauth) = file.get("claudeAiOauth").filter(set) else {
        return Ok(None);
    };
    let oauth = object(oauth).ok_or(())?;
    let field = |name: &str| match oauth.get(name).filter(set) {
        Some(raw) => text::read(raw.get()).map(Some).ok_or(()),
        None => Ok(None),
    };
    Ok(Some([field("refreshToken")?, field("subscriptionType")?]))
}

/// Text from a file the CLI wrote: control characters dropped, capped, blank → none.
fn shown(text: Option<String>) -> Option<String> {
    let text: String = text?
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT_CHARS)
        .collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The e-mail address and the organization the CLI recorded in its state file.
fn account(state_file: &Path) -> Option<[Option<String>; 2]> {
    let small = std::fs::metadata(state_file).is_ok_and(|meta| meta.len() <= MAX_STATE_BYTES);
    let bytes = small.then(|| std::fs::read(state_file).ok()).flatten()?;
    let state: RawEntries = serde_json::from_slice(without_bom(&bytes)).ok()?;
    let account = Node::from_raw(state.get("oauthAccount")?)?;
    let field = |name: &str| get(account.as_object()?, name)?.as_str().map(text::shown);
    Some(["emailAddress", "organizationName"].map(field))
}

/// Whether the credentials file holds a sign-in, and its plan (the CLI's own rule, #43): no
/// file, an empty one, no `claudeAiOauth` object or a blank `refreshToken` is signed out. A
/// file that does not parse (the CLI may be mid-write), cannot be read or is beyond
/// [`MAX_CREDENTIALS_BYTES`] counts as signed in while it is not empty, so a race never flips
/// the row. The token is dropped right after the presence check; only the plan leaves.
fn credentials(file: &Path) -> (bool, Option<String>) {
    let Ok(meta) = std::fs::metadata(file) else {
        return (false, None);
    };
    if !meta.is_file() || meta.len() == 0 {
        return (false, None);
    }
    let Some(bytes) = read_capped(file) else {
        return (true, None);
    };
    match sign_in(&bytes) {
        Err(()) => (true, None),
        Ok(None) => (false, None),
        Ok(Some([token, plan])) => {
            let signed_in = token.is_some_and(|token| !token.trim().is_empty());
            let plan = plan.filter(|_| signed_in);
            (signed_in, plan.map(|plan| text::shown(&plan)))
        }
    }
}

/// The file's bytes, or `None` when it cannot be read or holds more than
/// [`MAX_CREDENTIALS_BYTES`]. The cap holds while the file grows after the size check: never
/// more than one byte past it is read.
fn read_capped(file: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .ok()?
        .take(MAX_CREDENTIALS_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_CREDENTIALS_BYTES).then_some(bytes)
}

/// Reads one profile. Of the credentials file only `claudeAiOauth.refreshToken` (present and
/// not blank) and `claudeAiOauth.subscriptionType` are looked at ([`credentials`]); no token
/// leaves this function, and no CLI runs.
pub fn read(homes: &Homes, agent: AgentId, id: &str) -> Facts {
    let (Some(recipe), Some(dir)) = (recipe(agent), homes.dir(agent, id)) else {
        return Facts::default();
    };
    let dir = Path::new(&dir);
    let (signed_in, plan) = credentials(&dir.join(recipe.credentials));
    let [email, organization] = homes
        .state_file(agent, id)
        .and_then(|file| account(Path::new(&file)))
        .unwrap_or_default();
    let synced_at = (id != DEFAULT_PROFILE)
        .then(|| read_marker(dir)?.synced_at)
        .flatten()
        .filter(|at| chrono::DateTime::parse_from_rfc3339(at).is_ok());
    Facts {
        signed_in,
        account: shown(email),
        organization: shown(organization),
        plan: shown(plan),
        synced_at,
    }
}

/// Every profile of `agents`, the default one included.
pub fn read_all(
    homes: Option<&Homes>,
    agents: &[(AgentId, Vec<AgentProfile>)],
) -> HashMap<Key, Facts> {
    let mut facts = HashMap::new();
    let Some(homes) = homes else {
        return facts;
    };
    for (agent, profiles) in agents {
        let ids = profiles.iter().map(|profile| profile.id.as_str());
        for id in std::iter::once(DEFAULT_PROFILE).chain(ids) {
            facts.insert((*agent, id.to_string()), read(homes, *agent, id));
        }
    }
    facts
}

/// `Snapshot.profiles`: for every agent with profiles the default one („Standard“) first,
/// then the settings' order.
pub fn list(
    homes: Option<&Homes>,
    settings: &AppSettings,
    facts: &HashMap<Key, Facts>,
    errors: &HashMap<Key, String>,
) -> Vec<ProfileStatus> {
    let mut list = Vec::new();
    for agent in AgentId::ALL {
        if recipe(agent).is_none() {
            continue;
        }
        let standard = AgentProfile {
            id: DEFAULT_PROFILE.into(),
            label: DEFAULT_PROFILE_LABEL.into(),
            icon: None,
        };
        for profile in std::iter::once(&standard).chain(settings.profiles.get(agent)) {
            let key = (agent, profile.id.clone());
            let known = facts.get(&key).cloned().unwrap_or_default();
            list.push(ProfileStatus {
                agent,
                id: profile.id.clone(),
                label: profile.label.clone(),
                icon: profile.icon.clone(),
                dir: homes
                    .and_then(|homes| homes.dir(agent, &profile.id))
                    .unwrap_or_default(),
                signed_in: known.signed_in,
                account: known.account,
                organization: known.organization,
                plan: known.plan,
                synced_at: known.synced_at,
                sync_error: errors.get(&key).cloned(),
            });
        }
    }
    list
}
