//! The line builders of the troubleshooting log (#193): small pure functions from a command's
//! outcome, a start's shape, a detection, a settings change or the startup facts to one line.
//! They take only what may be written — ids, counts, booleans, durations, versions and the
//! German error — and mask the rest, so a prompt, a path, an extra argument's value, a
//! repository, a login, a cloud environment or a profile name cannot reach the log through
//! them. [`super::sanitise`] still runs on every line when it is written.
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
/// The longest flag name an argv shape keeps.
const MAX_FLAG_CHARS: usize = 40;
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
    /// The agent's argv as [`argv_shape`]: flags only.
    pub flags: String,
}

/// A German error as `reason=` text: a quoted value („…“), every word that holds a path, an
/// `owner/name`, a URL or an e-mail, and the word after „gehört nicht zu“ (a login or a
/// repository) become `<v>`.
pub fn reason(error: &str) -> String {
    let mut unquoted = String::with_capacity(error.len());
    let mut rest = error;
    while let Some(open) = rest.find('„') {
        unquoted.push_str(&rest[..open + '„'.len_utf8()]);
        unquoted.push_str(VALUE);
        rest = &rest[open + '„'.len_utf8()..];
        match rest.find('“') {
            Some(close) => rest = &rest[close..],
            None => rest = "",
        }
    }
    unquoted.push_str(rest);
    let mut words: Vec<String> = Vec::new();
    for word in unquoted.split_whitespace() {
        let owner = words.len() >= 3
            && words[words.len() - 3..]
                .iter()
                .map(|word| word.to_lowercase())
                .eq(["gehört", "nicht", "zu"]);
        let masked = owner || word.contains(['\\', '/', '@']);
        words.push(if masked {
            let end = word.trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
            format!("{VALUE}{}", &word[end.len()..])
        } else {
            word.to_string()
        });
    }
    words.join(" ")
}

/// The argv of a start as flags only: an element that is a plain flag (`-x`, `--name`, cut
/// at `=`) stays, every other one — a value, a subcommand, a prompt — becomes `<v>`.
pub fn argv_shape(argv: &[String]) -> String {
    let shape: Vec<String> = argv.iter().map(|arg| flag(arg)).collect();
    shape.join(" ")
}

fn flag(arg: &str) -> String {
    let (name, valued) = match arg.split_once('=') {
        Some((name, _)) => (name, true),
        None => (arg, false),
    };
    let body = name.trim_start_matches('-');
    let dashes = name.len() - body.len();
    let plain = (1..=2).contains(&dashes)
        && body.len() <= MAX_FLAG_CHARS
        && body.starts_with(|c: char| c.is_ascii_alphabetic())
        && body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    match (plain, valued) {
        (false, _) => VALUE.into(),
        (true, true) => format!("{name}={VALUE}"),
        (true, false) => name.into(),
    }
}

/// The debug line of every IPC command and, at `info`, its failure with the German reason.
/// A command that writes its own failure line (`own_line`) fails at `debug` only.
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

/// One session start: its shape as ids, booleans and counts, then `ok` or the German error.
/// `plan` is the built plan once the start got that far; before it, its facts read `?`.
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

/// One read of the GitHub repository list: the count or the reason, never a name or login.
pub fn github_listing(outcome: Result<usize, &str>, took: Duration) -> String {
    let ms = took.as_millis();
    match outcome {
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

/// The first line of a run: version, level, the Windows build and whether a login start
/// (`--autostart`) launched it.
pub fn started(version: &str, level: Level, os: Option<&OsVersion>, autostart: bool) -> String {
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
        "traygent {} started, log level={} os={os} autostart={}",
        token(Some(version)),
        level.label(),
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
