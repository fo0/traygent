//! The cloud start (docs/adr/0018 → Launch, docs/SPEC.md → Cloud sessions): the agent's own
//! cloud argv and the rules its inputs must keep. The plan around it is a local start's.
//!
//! Rust is the authority: [`argv`] validates the prompt and the environment id on every
//! start — composer, ▶ and „Bearbeiten …“ alike — and [`controls`] is the one table of what
//! an agent's cloud start takes. No permission, sandbox or extra argument is ever part of a
//! cloud argv; the prompt, when sent, is its last element, with no `--` before it
//! (unconfirmed for every CLI).
use super::agents;
use crate::i18n::Text;
use crate::models::{AgentId, CloudStart, EnvId, LaunchOptions, LaunchRequest, SessionMode};
use crate::settings;

pub const MAX_PROMPT_CHARS: usize = 2000;
/// Claude Code creates the session from its prompt; without one there is nothing to start.
const PROMPT_MISSING: Text = Text::new("Prompt missing", "Prompt fehlt");
pub const NEEDS_LOCAL_FOLDER: Text = Text::new(
    "Cloud needs a local folder.",
    "Cloud braucht einen lokalen Ordner.",
);
pub const NEEDS_GITHUB_REPO: Text = Text::new(
    "Cloud needs a GitHub repository.",
    "Cloud braucht ein GitHub-Repository.",
);
const PROMPT_TOO_LONG: Text = Text::new(
    "The prompt is too long (at most 2000 characters).",
    "Der Prompt ist zu lang (höchstens 2000 Zeichen).",
);
const PROMPT_CONTROL: Text = Text::new(
    "The prompt must not contain line breaks or control characters.",
    "Der Prompt darf keine Zeilenumbrüche oder Steuerzeichen enthalten.",
);
const PROMPT_FORMAT: Text = Text::new(
    "The prompt must not contain invisible format characters.",
    "Der Prompt darf keine unsichtbaren Formatzeichen enthalten.",
);
const PROMPT_QUOTES: Text = Text::new(
    "The prompt must not contain double quotes.",
    "Der Prompt darf keine doppelten Anführungszeichen enthalten.",
);
const PROMPT_LEADING_DASH: Text = Text::new(
    "The prompt must not start with “-”.",
    "Der Prompt darf nicht mit „-“ beginnen.",
);
const PROMPT_TRAILING_BACKSLASH: Text = Text::new(
    "The prompt must not end with “\\”.",
    "Der Prompt darf nicht mit „\\“ enden.",
);
const INVALID_ENVIRONMENT: Text = Text::new(
    "The cloud environment ID is invalid.",
    "Die ID des Cloud-Environments ist ungültig.",
);
/// What [`open_created`] prints once the session opened in the browser.
const OPENED: Text = Text::new(
    "[traygent] Cloud session opened in the browser.",
    "[traygent] Cloud-Session im Browser geöffnet.",
);
/// Line and paragraph separator: no control characters (`Zl`, `Zp`), yet line breaks to
/// PowerShell, so they fall under the control-character rule.
const LINE_BREAKS: [char; 2] = ['\u{2028}', '\u{2029}'];
/// `-` and the hyphen, non-breaking hyphen and minus sign a best-fit code page or a CLI's
/// own parsing may read as one: none may start a prompt.
const LEADING_DASHES: [char; 4] = ['-', '\u{2010}', '\u{2011}', '\u{2212}'];

/// What a cloud start of an agent takes besides its cloud flag (owner decision #189).
/// Mirrors `src/lib/cloudStart.ts → cloudControls`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Controls {
    /// „Modell“: Claude Code `--model`, Codex `-m`; a new session only.
    pub model: bool,
    /// „Denken“: Claude Code `--effort`. Codex's `--cloud` rejects every `-c` override but
    /// `model`, so its `model_reasoning_effort` is never sent.
    pub effort: bool,
    /// „Profil“: the account profile, as a local start sets it (`CLAUDE_CONFIG_DIR`).
    pub profile: bool,
    /// „Environment“ (`--env`): Codex on a new session.
    pub environment: bool,
    /// The prompt: Claude Code (required) and Codex (optional) on a new session;
    /// `agy --remote-agent` is not known to take one.
    pub prompt: bool,
}

/// The one table of the per-agent cloud rule. A resumed session sends no model, effort,
/// environment or prompt (the Codex CLI rejects them); the profile is the account and holds
/// for every session mode.
pub fn controls(agent: AgentId, session: SessionMode) -> Controls {
    let fresh = session == SessionMode::New;
    let (model, effort, profile, environment, prompt) = match agent {
        AgentId::Claude => (true, true, true, false, true),
        AgentId::Codex => (true, false, false, true, true),
        AgentId::Antigravity | AgentId::Opencode => (false, false, false, false, false),
    };
    Controls {
        model: model && fresh,
        effort: effort && fresh,
        profile,
        environment: environment && fresh,
        prompt: prompt && fresh,
    }
}

/// Whether a cloud start of the agent runs under an account profile ([`controls`]).
pub fn takes_profile(agent: AgentId) -> bool {
    controls(agent, SessionMode::New).profile
}

/// A CLI that creates the cloud session and returns (Claude Code) keeps its terminal open,
/// so what it printed stays readable; an interactive one follows the closing rule.
pub fn returns(agent: AgentId) -> bool {
    agent == AgentId::Claude
}

/// What follows a CLI that [`returns`]: the session it just created opens in the browser,
/// so the start ends in the session and not at a prompt (owner feedback, #191). The CLI
/// keeps its console — nothing is piped —; the address is read back from the screen
/// buffer (wrapped rows join without a gap), the last one printed wins, and only an
/// `https://claude.ai/code/session_<id>` address without its query is ever opened. A failed
/// start, a missing address or a host without a readable buffer opens nothing; only the
/// last 200 rows above the cursor are read, so a long console buffer costs no time.
pub fn open_created() -> String {
    let opened = format!("Write-Host {} }}", super::quote::ps_literal(OPENED.get()));
    [
        "if ($? -and $LASTEXITCODE -eq 0) { try {",
        "$tgRaw=$Host.UI.RawUI;",
        "$tgRect=New-Object System.Management.Automation.Host.Rectangle",
        "0,([Math]::Max(0,$tgRaw.CursorPosition.Y-200)),($tgRaw.BufferSize.Width-1),$tgRaw.CursorPosition.Y;",
        "$tgText=-join ($tgRaw.GetBufferContents($tgRect) | ForEach-Object { $_.Character });",
        "$tgUrl=[regex]::Matches($tgText,'https://claude\\.ai/code/session_[A-Za-z0-9]+')",
        "| Select-Object -Last 1;",
        "if ($tgUrl) { Start-Process $tgUrl.Value; Write-Host '';",
        &opened,
        "} catch { } }",
    ]
    .join(" ")
}

/// The inputs as a start sends and a row keeps them: the prompt trimmed and only for an
/// agent that takes one, the environment trimmed, `None` when empty and only for Codex.
pub fn normalized(agent: AgentId, cloud: Option<&CloudStart>) -> CloudStart {
    let takes = controls(agent, SessionMode::New);
    let prompt = cloud
        .filter(|_| takes.prompt)
        .map(|cloud| cloud.prompt.trim().to_string())
        .unwrap_or_default();
    let environment = cloud
        .filter(|_| takes.environment)
        .and_then(|cloud| cloud.environment.as_deref())
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string);
    CloudStart {
        prompt,
        environment,
    }
}

/// What a request keeps of its cloud inputs: [`normalized`] under Cloud, none elsewhere.
pub fn request_inputs(request: &LaunchRequest) -> Option<CloudStart> {
    (request.env == EnvId::Cloud).then(|| normalized(request.agent, request.cloud.as_ref()))
}

/// A prompt, already trimmed; `''` is none and passes. It becomes one single-quoted argv
/// literal: no control character or [`LINE_BREAKS`], no `"` (ADR-0003) and none of the other
/// [`settings::DOUBLE_QUOTES`], nothing that reads as a flag ([`LEADING_DASHES`]), and no
/// trailing `\`, which PowerShell 5.1 does not double before the closing quote of a native
/// argument.
pub fn validate_prompt(prompt: &str) -> Result<(), String> {
    if prompt.chars().count() > MAX_PROMPT_CHARS {
        return Err(PROMPT_TOO_LONG.into());
    }
    if prompt
        .chars()
        .any(|c| c.is_control() || LINE_BREAKS.contains(&c))
    {
        return Err(PROMPT_CONTROL.into());
    }
    if prompt.chars().any(settings::profiles::is_format) {
        return Err(PROMPT_FORMAT.into());
    }
    if prompt.contains(settings::DOUBLE_QUOTES) {
        return Err(PROMPT_QUOTES.into());
    }
    if prompt.starts_with(LEADING_DASHES) {
        return Err(PROMPT_LEADING_DASH.into());
    }
    if prompt.ends_with('\\') {
        return Err(PROMPT_TRAILING_BACKSLASH.into());
    }
    Ok(())
}

/// The [`normalized`] inputs of `agent` checked: the prompt's rules, a prompt at all for
/// Claude Code, the environment id's format (the saved list is a naming aid, not a ban).
pub fn validate(agent: AgentId, cloud: &CloudStart) -> Result<(), String> {
    validate_prompt(&cloud.prompt)?;
    if agent == AgentId::Claude && cloud.prompt.is_empty() {
        return Err(PROMPT_MISSING.into());
    }
    match &cloud.environment {
        Some(id) if !settings::codex_cloud::is_valid_id(id) => Err(INVALID_ENVIRONMENT.into()),
        _ => Ok(()),
    }
}

/// A cloud argv and whether its last element is the prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argv {
    pub args: Vec<String>,
    pub prompt: bool,
}

impl Argv {
    fn of(args: &[&str]) -> Self {
        Self {
            args: args.iter().map(|arg| arg.to_string()).collect(),
            prompt: false,
        }
    }

    /// The npm-shim rule over the whole argv (cmd.exe re-parses what a `.cmd` shim
    /// forwards), with a line that names the prompt when the prompt is what breaks it.
    pub fn check_shim(&self, agent: AgentId) -> Result<(), String> {
        let prompt = self.args.last().filter(|_| self.prompt);
        if prompt.is_some_and(|prompt| settings::is_shim_unsafe(prompt)) {
            return Err(crate::tr!(
                en: "With an npm installation, the prompt for {} must not contain any of the characters & | < > ^ % ! ( ).",
                de: "Der Prompt für {} darf bei einer npm-Installation keines der Zeichen & | < > ^ % ! ( ) enthalten.",
                agent.label()
            ));
        }
        settings::check_shim_args(agent, &self.args)
    }
}

/// The agent's cloud argv for this session mode, its inputs validated first — also those a
/// resume does not send, so a stored row with a broken prompt or id never starts.
///
/// - Claude Code: `[--model <m>] [--effort <e>] --cloud <prompt>`, model and effort as a
///   local start sends them ([`agents::claude_model`]); „Neu“ only.
/// - Codex: `--cloud [--env <id>] [-m <slug>] [<prompt>]`, never an effort; „Fortsetzen“ is
///   `resume --last --cloud`, „Auswahl“ `resume --cloud`, both without `--env`, `-m` and
///   prompt (the CLI rejects them on a resume).
/// - Antigravity: `--remote-agent`, with `-c` for „Fortsetzen“; no model, no effort.
pub fn argv(
    agent: AgentId,
    options: &LaunchOptions,
    session: SessionMode,
    cloud: Option<&CloudStart>,
) -> Result<Argv, String> {
    let label = agent.label();
    let cloud = normalized(agent, cloud);
    validate(agent, &cloud)?;
    let unsupported = || super::texts::unsupported_session(label);
    match (agent, session) {
        (AgentId::Claude, SessionMode::New) => {
            let mut args = agents::claude_model(options);
            args.extend(["--cloud".into(), cloud.prompt]);
            Ok(Argv { args, prompt: true })
        }
        (AgentId::Codex, SessionMode::New) => {
            let mut args = vec!["--cloud".to_string()];
            if let Some(id) = cloud.environment {
                args.extend(["--env".into(), id]);
            }
            if options.model != "default" {
                args.extend(["-m".into(), options.model.clone()]);
            }
            let prompt = !cloud.prompt.is_empty();
            if prompt {
                args.push(cloud.prompt);
            }
            Ok(Argv { args, prompt })
        }
        (AgentId::Codex, SessionMode::Continue) => Ok(Argv::of(&["resume", "--last", "--cloud"])),
        (AgentId::Codex, SessionMode::Resume) => Ok(Argv::of(&["resume", "--cloud"])),
        (AgentId::Antigravity, SessionMode::New) => Ok(Argv::of(&["--remote-agent"])),
        (AgentId::Antigravity, SessionMode::Continue) => Ok(Argv::of(&["--remote-agent", "-c"])),
        (AgentId::Claude | AgentId::Antigravity, _) => Err(unsupported()),
        (AgentId::Opencode, _) => Err(super::texts::wrong_environment(label)),
    }
}

/// The cloud argv of a request about to start in `folder` (normalized). A cloud session
/// runs for a GitHub repository in a local clone: a request without a validated `repo` —
/// the caller sets it from the folder's `origin` for a plain folder
/// ([`crate::repo::origin`]) — and a network path are refused.
pub fn checked(
    request: &LaunchRequest,
    folder: &str,
    options: &LaunchOptions,
) -> Result<Argv, String> {
    if super::is_network_path(folder) {
        return Err(NEEDS_LOCAL_FOLDER.into());
    }
    if request.repo.is_none() {
        return Err(NEEDS_GITHUB_REPO.into());
    }
    argv(
        request.agent,
        options,
        request.session,
        request.cloud.as_ref(),
    )
}
