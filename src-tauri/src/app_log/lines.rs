//! The line builders of the troubleshooting log (#193): small pure functions from a command's
//! outcome, a start's shape, a detection, a settings change or the startup facts to one line.
//! They take only what may be written — ids, counts, booleans, durations, versions and the
//! error in the app language — and mask the rest, so a prompt, a path, an extra argument's
//! value, a repository, a login, a cloud environment or a profile name cannot reach the log
//! through them. [`super::sanitise`] still runs on every line when it is written.
use super::Level;
use crate::catalog;
use crate::detect::Detection;
use crate::launch::LaunchPlan;
use crate::models::{AgentId, AppSettings, EnvId, LaunchRequest, ProbeState, DEFAULT_PROFILE};
use serde::Serialize;
use std::fmt::Write as _;
use std::time::Duration;

/// What a masked value reads as.
const VALUE: &str = "<v>";
/// The quotes a text opens a user's value with: German „, English “.
const OPENING: [char; 2] = ['„', '“'];
/// And closes it with: German “, English ”.
const CLOSING: [char; 2] = ['“', '”'];
/// The three words before a login, lowercased: „gehört nicht zu <login>“ and “does not
/// belong to <login>”.
const OWNER_PHRASES: [[&str; 3]; 2] = [["gehört", "nicht", "zu"], ["not", "belong", "to"]];
/// The longest version or build token kept.
const MAX_TOKEN_CHARS: usize = 32;

/// What only the built plan of a start knows; [`crate::launch`] fills it for an agent start
/// and leaves it empty for every other plan (install, sign-in, usage read).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartFacts {
    /// The session script clones the repository first.
    pub clone: bool,
    /// The local CLI is an npm `.cmd` shim.
    pub shim: bool,
    /// The agent's argv as [`argv_shape`]: Traygent's own flags only.
    pub flags: String,
}

/// An error in the app language (German or English, ADR-0019) as `reason=` text. Masked as
/// `<v>`, over-masking rather than leaking:
/// - a quoted value: from the first opening quote — German „ or English “ — to the last
///   closing one of the text — “ or ” — (to its end without one), so a quote inside the
///   value cannot end the mask early;
/// - from the first word that holds `\` or `/` (a path with spaces, a UNC path, an
///   `owner/name`, a URL) to the end of the text, only its closing punctuation kept;
/// - every word that holds an `@` (an e-mail) and the word after „gehört nicht zu“ /
///   “not belong to” (a login).
pub fn reason(error: &str) -> String {
    let unquoted = match error.find(OPENING) {
        Some(open) => {
            let quote = error[open..].chars().next().map_or(0, char::len_utf8);
            let (head, rest) = error.split_at(open + quote);
            match rest.rfind(CLOSING) {
                Some(close) => format!("{head}{VALUE}{}", &rest[close..]),
                None => format!("{head}{VALUE}"),
            }
        }
        None => error.to_string(),
    };
    let mut words: Vec<String> = Vec::new();
    let all: Vec<&str> = unquoted.split_whitespace().collect();
    for (at, word) in all.iter().enumerate() {
        if word.contains(['\\', '/']) {
            words.push(masked(all[all.len() - 1]));
            break;
        }
        let owner = at >= 3 && {
            let before = all[at - 3..at].iter().map(|word| word.to_lowercase());
            OWNER_PHRASES
                .iter()
                .any(|phrase| before.clone().eq(phrase.iter().copied()))
        };
        words.push(match owner || word.contains('@') {
            true => masked(word),
            false => word.to_string(),
        });
    }
    words.join(" ")
}

/// `<v>` plus the closing punctuation of `word`.
fn masked(word: &str) -> String {
    let end = word.trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
    format!("{VALUE}{}", &word[end.len()..])
}

/// The masked `reason=` of a written line: everything after the line's first `reason=`
/// passes [`reason`], so a call site that pastes a raw error still logs no value. The log's
/// write point applies it to every line ([`super::Logger`]).
pub fn mask_reason(line: &str) -> std::borrow::Cow<'_, str> {
    const MARK: &str = "reason=";
    match line.find(MARK) {
        Some(at) => {
            let (head, tail) = line.split_at(at + MARK.len());
            format!("{head}{}", reason(tail)).into()
        }
        None => line.into(),
    }
}

/// The problems of a profile sync (`<name>: <problem> · …`) for the log: a name stays only
/// when `fixed` knows it (the recipe's own files), a name the user added to what the
/// profiles share becomes `<v>`; each problem passes [`reason`].
pub fn sync_problems(problems: &str, fixed: impl Fn(&str) -> bool) -> String {
    let entries: Vec<String> = problems
        .split(" · ")
        .map(|entry| match entry.split_once(": ") {
            Some((name, what)) if fixed(name) => format!("{name}: {}", reason(what)),
            Some((_, what)) => format!("{VALUE}: {}", reason(what)),
            None => reason(entry),
        })
        .collect();
    entries.join(" · ")
}

/// The flags Traygent itself puts into an agent's argv (`launch/agents.rs`,
/// `launch/cloud.rs`; the Docker builder wraps that argv unchanged). Pinned by
/// `launch/tests/log_shape.rs` against every argv the builders emit.
pub const OWN_FLAGS: [&str; 20] = [
    "--permission-mode",
    "--allow-dangerously-skip-permissions",
    "--dangerously-skip-permissions",
    "--model",
    "--effort",
    "--continue",
    "--resume",
    "--standalone",
    "--auto",
    "--last",
    "--sandbox",
    "--ask-for-approval",
    "--approve-for-me",
    "-c",
    "--dangerously-bypass-approvals-and-sandbox",
    "-m",
    "--mode",
    "--cloud",
    "--env",
    "--remote-agent",
];

impl StartFacts {
    /// The facts of an agent start whose argv ends in `user` elements of the user's extra
    /// arguments.
    pub fn new(clone: bool, argv: &[String], user: usize) -> Self {
        Self {
            clone,
            shim: false,
            flags: argv_shape(argv, user),
        }
    }
}

/// The argv of a start as Traygent's own flags only: the last `user` elements (the user's
/// extra arguments) are `<v>` whatever they look like; of the rest an exact [`OWN_FLAGS`]
/// entry stays and every other element — a value, a subcommand, a prompt — is `<v>`.
pub fn argv_shape(argv: &[String], user: usize) -> String {
    let own = argv.len().saturating_sub(user);
    let shape: Vec<&str> = argv
        .iter()
        .enumerate()
        .map(
            |(at, arg)| match at < own && OWN_FLAGS.contains(&arg.as_str()) {
                true => arg.as_str(),
                false => VALUE,
            },
        )
        .collect();
    shape.join(" ")
}

/// The debug line of every IPC command and, at `info`, its failure with the reason in the app
/// language. A command that writes its own failure line (`own_line`) fails at `debug` only.
pub fn ipc(
    command: &str,
    outcome: Result<(), &str>,
    took: Duration,
    own_line: bool,
) -> (Level, String) {
    let ms = took.as_millis();
    match outcome {
        Ok(()) => (Level::Debug, format!("ipc {command} -> ok {ms}ms")),
        Err(_) if own_line => (Level::Debug, format!("ipc {command} -> failed {ms}ms")),
        Err(error) => (
            Level::Info,
            format!("ipc {command} -> failed {ms}ms reason={}", reason(error)),
        ),
    }
}

/// One session start: its shape as ids, booleans and counts, then `ok` or the error in the
/// app language. `plan` is the built plan once the start got that far; before it, its facts read `?`.
pub fn session_start(
    request: &LaunchRequest,
    plan: Option<&LaunchPlan>,
    outcome: Result<(), &str>,
) -> String {
    let options = &request.options;
    let cloud = request.cloud.as_ref();
    let model = match request.keep_agent_model {
        true => "agent".to_string(),
        false => choice(request.agent, &options.model, Kind::Model),
    };
    let profile = request
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .unwrap_or(DEFAULT_PROFILE);
    let mut line = format!(
        "session start: agent={} env={} session={} model={model} effort={} profile={}",
        request.agent.id(),
        request.env.id(),
        id(&request.session),
        choice(request.agent, &options.effort, Kind::Effort),
        crate::profiles::log_id(profile),
    );
    let facts = plan.map(|plan| (id(&plan.terminal), &plan.start));
    let _ = write!(
        line,
        " terminal={} repo={} clone={} prompt={} cloudEnv={} args={} ports={} shim={}",
        facts
            .as_ref()
            .map_or("?", |(terminal, _)| terminal.as_str()),
        yes(request.repo.is_some()),
        facts.as_ref().map_or("?", |(_, start)| yes(start.clone)),
        cloud.map_or(0, |cloud| cloud.prompt.trim().chars().count()),
        yes(cloud.is_some_and(|cloud| cloud.environment.is_some())),
        options.extra_args.split_whitespace().count(),
        request.ports.len(),
        facts.as_ref().map_or("?", |(_, start)| yes(start.shim)),
    );
    let _ = match outcome {
        Ok(()) => write!(line, " -> ok"),
        Err(error) => write!(line, " -> failed reason={}", reason(error)),
    };
    line
}

/// The debug line of a start's argv: the agent and its flags only.
pub fn session_argv(agent: AgentId, env: EnvId, plan: &LaunchPlan) -> String {
    format!(
        "session argv: agent={} env={} flags={}",
        agent.id(),
        env.id(),
        match plan.start.flags.as_str() {
            "" => "none",
            flags => flags,
        }
    )
}

enum Kind {
    Model,
    Effort,
}

/// A built-in model or effort id as itself; `default` stays, anything typed is `custom`.
fn choice(agent: AgentId, value: &str, kind: Kind) -> String {
    let value = value.trim();
    let entry = catalog::entry(agent);
    let choices = match kind {
        Kind::Model => &entry.models,
        Kind::Effort => &entry.efforts,
    };
    if value == "default" || choices.iter().any(|choice| choice.id == value) {
        value.to_string()
    } else {
        "custom".into()
    }
}

/// The result of one detection run: per agent `found(<version>,<exe|shim>)` or its state,
/// then the Docker engine's state and version. Never a path.
pub fn detection(detection: Option<&Detection>) -> String {
    let Some(detection) = detection else {
        return "detection: failed".into();
    };
    let mut line = String::from("detection:");
    for agent in AgentId::ALL {
        let status = detection
            .agents
            .iter()
            .find(|status| status.agent == agent && status.env == EnvId::Local);
        let state = status.map_or(ProbeState::Unknown, |status| status.state);
        let _ = write!(line, " {}=", agent.id());
        if state != ProbeState::Ready {
            line.push_str(&id(&state));
            continue;
        }
        let kind = match detection.clis.get(agent) {
            Some(cli) if cli.shim => "shim",
            Some(_) => "exe",
            None => "?",
        };
        let version = status.and_then(|status| status.version.as_deref());
        let _ = write!(line, "found({},{kind})", token(version));
    }
    let docker = detection
        .environments
        .iter()
        .find(|env| env.env == EnvId::Docker);
    let _ = match docker {
        Some(env) if env.state == ProbeState::Ready => {
            write!(line, " docker=ready({})", token(env.version.as_deref()))
        }
        Some(env) => write!(line, " docker={}", id(&env.state)),
        None => write!(line, " docker=unknown"),
    };
    line
}

/// The names of the top-level settings fields a save changed — never their values.
pub fn settings_saved(before: &AppSettings, after: &AppSettings) -> String {
    let (Ok(serde_json::Value::Object(before)), Ok(serde_json::Value::Object(after))) =
        (serde_json::to_value(before), serde_json::to_value(after))
    else {
        return "settings saved: changed=?".into();
    };
    let mut changed: Vec<&str> = after
        .iter()
        .filter(|(name, value)| before.get(*name) != Some(*value))
        .map(|(name, _)| name.as_str())
        .chain(
            before
                .keys()
                .filter(|name| !after.contains_key(*name))
                .map(String::as_str),
        )
        .collect();
    changed.sort_unstable();
    match changed.is_empty() {
        true => "settings saved: changed=none".into(),
        false => format!("settings saved: changed={}", changed.join(",")),
    }
}

/// A row edit of the workspace list (`update`, `remove`, `restore`): `ok` or the reason.
pub fn recent_edit(action: &str, outcome: Result<(), &str>) -> String {
    match outcome {
        Ok(()) => format!("recent {action} -> ok"),
        Err(error) => format!("recent {action} -> failed reason={}", reason(error)),
    }
}

/// A Dev Drive created or a project moved onto one (ADR-0023): counts or the reason, never a
/// path.
pub fn dev_drive(action: &str, outcome: Result<&str, &str>, took: Duration) -> String {
    let ms = took.as_millis();
    match outcome {
        Ok(facts) => format!("dev drive {action} -> ok{facts} {ms}ms"),
        Err(error) => format!(
            "dev drive {action} -> failed {ms}ms reason={}",
            reason(error)
        ),
    }
}

/// One read of the GitHub repository list: the count or the reason, never a name or login;
/// `superseded` when the account changed meanwhile and the listing was dropped (`current`
/// false).
pub fn github_listing(outcome: Result<usize, &str>, current: bool, took: Duration) -> String {
    let ms = took.as_millis();
    match outcome {
        _ if !current => format!("github repos -> superseded {ms}ms"),
        Ok(count) => format!("github repos -> ok count={count} {ms}ms"),
        Err(error) => format!("github repos -> failed {ms}ms reason={}", reason(error)),
    }
}

/// The panel shown or hidden, with its cause (`tray`, `menu`, `blur`, …).
pub fn popup(shown: bool, cause: &str) -> String {
    format!(
        "popup {} cause={cause}",
        if shown { "show" } else { "hide" }
    )
}

/// The Windows release the app runs on, as read from the registry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OsVersion {
    /// `CurrentBuild.UBR`, e.g. `26100.2894`.
    pub build: String,
    /// `DisplayVersion`, e.g. `24H2`.
    pub release: String,
}

/// The first line of a run: version, level, the app language — the one every `reason=` of
/// the run is written in until a save changes it —, the Windows build and whether a login
/// start (`--autostart`) launched it.
pub fn started(
    version: &str,
    level: Level,
    lang: crate::i18n::Lang,
    os: Option<&OsVersion>,
    autostart: bool,
) -> String {
    let os = os.map_or_else(
        || "unknown".to_string(),
        |os| {
            format!(
                "windows build={} release={}",
                token(Some(&os.build)),
                token(Some(&os.release))
            )
        },
    );
    format!(
        "traygent {} started, log level={} lang={} os={os} autostart={}",
        token(Some(version)),
        level.label(),
        lang.id(),
        yes(autostart)
    )
}

/// A version-like token: its leading letters, digits, `.`, `-`, `+` and `_`, bounded; `?`
/// when there are none.
fn token(value: Option<&str>) -> String {
    let kept: String = value
        .unwrap_or_default()
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
        .take(MAX_TOKEN_CHARS)
        .collect();
    if kept.is_empty() {
        "?".into()
    } else {
        kept
    }
}

/// The contract id of a serialized enum (`new`, `windowsTerminal`, `missing`).
fn id(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(id)) => id,
        _ => "?".into(),
    }
}

fn yes(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

#[cfg(test)]
mod tests;
