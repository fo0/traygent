//! App settings: defaults, normalization and validation (errors reach the panel in the app
//! language, ADR-0019).
use crate::i18n::Text;
use crate::models::{
    AgentId, AppSettings, DockerSettings, EnvId, GithubSettings, LaunchOptions, PerAgent,
    QuotaMetric,
};
use crate::{catalog, launch, ports};

pub mod codex_cloud;
pub mod profiles;
pub mod quota_profiles;
pub mod share;
pub mod shown_agents;

/// Base image for every agent's container (docs/AGENT_RECIPES.md §5).
pub const DEFAULT_IMAGE: &str = "node:22-trixie";
const QUOTA_REFRESH_MINUTES: std::ops::RangeInclusive<u32> = 1..=60;
const MAX_MODEL_CHARS: usize = 128;
const MAX_EXTRA_ARGS_CHARS: usize = 1000;
const MAX_IMAGE_CHARS: usize = 255;
const NO_ENVIRONMENT: Text = Text::new(
    "At least one environment must be active.",
    "Mindestens eine Umgebung muss aktiv sein.",
);
const DEFAULT_ENV_OFF: Text = Text::new(
    "The default environment is turned off.",
    "Die Standard-Umgebung ist deaktiviert.",
);
const CLOUD_DEFAULT: Text = Text::new(
    "Cloud cannot be the default environment.",
    "Cloud kann nicht die Standard-Umgebung sein.",
);
const QUOTA_REFRESH_RANGE: Text = Text::new(
    "The quota refresh interval must be between 1 and 60 minutes.",
    "Das Aktualisierungsintervall für Kontingente muss zwischen 1 und 60 Minuten liegen.",
);
const OPENCODE_MODEL: Text = Text::new(
    "Give the model for OpenCode as provider/model.",
    "Modell für OpenCode als provider/model angeben.",
);
const ANTIGRAVITY_MODEL: Text = Text::new(
    "Give the model for Antigravity as a slug (agy models).",
    "Modell für Antigravity als Slug angeben (agy models).",
);
/// The environments a fresh install offers: all but Cloud, which the user turns on
/// (ADR-0018) — so a `state.json` from before Cloud stays without it.
pub const DEFAULT_ENVIRONMENTS: [EnvId; 3] = [EnvId::Local, EnvId::Docker, EnvId::Wsl];
/// Characters cmd.exe re-parses when a `.cmd` shim forwards its arguments (BatBadBut class);
/// `(` `)` close the `IF EXIST … ( … %* )` block npm shims forward the arguments in.
const SHIM_UNSAFE: [char; 9] = ['&', '|', '<', '>', '^', '%', '!', '(', ')'];
/// ASCII and the typographic quotes PowerShell also treats as string delimiters.
const QUOTES: [char; 10] = [
    '"', '\'', '`', '\u{2018}', '\u{2019}', '\u{201A}', '\u{201B}', '\u{201C}', '\u{201D}',
    '\u{201E}',
];
/// The double quotes a cloud prompt refuses (its only user): the one character no native
/// argv element may hold (ADR-0003), the typographic ones among [`QUOTES`] and the fullwidth
/// quote, double prime modifier and combining double vertical line a best-fit ANSI code page
/// may map to it. Single quotes are doubled inside the prompt's literal.
pub(crate) const DOUBLE_QUOTES: [char; 7] = [
    '"', '\u{201C}', '\u{201D}', '\u{201E}', '\u{FF02}', '\u{02BA}', '\u{030E}',
];

impl Default for DockerSettings {
    fn default() -> Self {
        Self {
            images: PerAgent::from_fn(|_| DEFAULT_IMAGE.to_string()),
            gh_token: false,
            ports: Vec::new(),
            socket: false,
            manage_node: true,
            chrome: false,
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            default_agent: AgentId::Claude,
            default_env: EnvId::Local,
            environments: DEFAULT_ENVIRONMENTS.to_vec(),
            shown_agents: AgentId::ALL.to_vec(),
            terminal: Default::default(),
            shared_window: false,
            agents: PerAgent::from_fn(|_| LaunchOptions::default()),
            quota_bars: PerAgent::from_fn(|agent| normalize_quota_bars(agent, &[])),
            quota_hide_empty: PerAgent::default(),
            quota_reads: PerAgent::from_fn(default_quota_read),
            quota_refresh_minutes: 15,
            quota_profiles: PerAgent::default(),
            docker: DockerSettings::default(),
            github: GithubSettings::default(),
            codex_cloud: Default::default(),
            agent_updates: false,
            auto_install_updates: true,
            profiles: PerAgent::default(),
            agent_profile: PerAgent::from_fn(|_| crate::models::DEFAULT_PROFILE.to_string()),
            profile_share: PerAgent::default(),
            log_level: crate::app_log::Level::Info,
            language: Default::default(),
        }
    }
}

/// Trims user-typed text and fills blank values with their defaults.
pub fn normalize(mut settings: AppSettings) -> AppSettings {
    for agent in AgentId::ALL {
        let bars = settings.quota_bars.get_mut(agent);
        *bars = normalize_quota_bars(agent, bars);
        let hidden = settings.quota_hide_empty.get_mut(agent);
        *hidden = normalize_quota_hide_empty(agent, hidden);
        let options = settings.agents.get_mut(agent);
        *options = normalize_options(options.clone());
        let image = settings.docker.images.get_mut(agent);
        *image = image.trim().to_string();
        if image.is_empty() {
            *image = DEFAULT_IMAGE.to_string();
        }
    }
    settings.environments = normalize_environments(&settings.environments);
    shown_agents::normalize(&mut settings);
    // Canonical when valid; an invalid list stays as typed for `validate` to name.
    if let Ok(ports) = ports::normalize_ports(&settings.docker.ports) {
        settings.docker.ports = ports;
    }
    // Canonical when valid, like the ports; `''` means the default clone root.
    let root = settings.github.clone_root.trim();
    settings.github.clone_root = launch::normalize_folder(root).unwrap_or_else(|_| root.into());
    codex_cloud::normalize(&mut settings);
    profiles::normalize(&mut settings);
    quota_profiles::normalize(&mut settings);
    share::normalize(&mut settings);
    settings
}

/// Opt-in where the read reuses a CLI subscription sign-in against an undocumented
/// endpoint (Claude, Codex); on for OpenCode Go, which uses the user's own API key (ADR-0014).
pub fn default_quota_read(agent: AgentId) -> bool {
    agent == AgentId::Opencode
}

/// The quota windows `agent`'s provider reports, in their catalog order.
fn supported_metrics(agent: AgentId) -> &'static [QuotaMetric] {
    use QuotaMetric::*;
    match agent {
        AgentId::Claude => &[Week, Session, Fable, Sonnet],
        AgentId::Opencode => &[Week, Session, Month],
        AgentId::Codex => &[Week, Session, Spark, SparkWeek],
        AgentId::Antigravity => &[Week, Session, Partner, PartnerWeek],
    }
}

/// Each supported metric once, in catalog order: the order of clicking never counts.
fn normalize_quota_hide_empty(agent: AgentId, list: &[QuotaMetric]) -> Vec<QuotaMetric> {
    supported_metrics(agent)
        .iter()
        .copied()
        .filter(|metric| list.contains(metric))
        .collect()
}

fn normalize_quota_bars(agent: AgentId, bars: &[QuotaMetric]) -> Vec<QuotaMetric> {
    let supported = supported_metrics(agent);
    let mut ordered = Vec::new();
    for &metric in bars {
        if supported.contains(&metric) && !ordered.contains(&metric) {
            ordered.push(metric);
        }
    }
    if !ordered.contains(&QuotaMetric::Week) {
        ordered.insert(0, QuotaMetric::Week);
    }
    ordered
}

/// Each environment once, in [`EnvId::ALL`] order; an empty list stays for `validate`.
pub fn normalize_environments(list: &[EnvId]) -> Vec<EnvId> {
    EnvId::ALL
        .into_iter()
        .filter(|env| list.contains(env))
        .collect()
}

/// Lokal and Docker keep the list valid and can be the default. WSL is listed but not
/// available yet; Cloud starts sessions but cannot start every agent in any folder, so it
/// never counts toward „one must stay on“ (ADR-0018).
fn can_start(env: EnvId) -> bool {
    match env {
        EnvId::Local | EnvId::Docker => true,
        EnvId::Wsl | EnvId::Cloud => false,
    }
}

/// Trims the free-text fields; a blank model or effort means `default`.
pub fn normalize_options(mut options: LaunchOptions) -> LaunchOptions {
    options.model = options.model.trim().to_string();
    options.effort = options.effort.trim().to_string();
    options.extra_args = options.extra_args.trim().to_string();
    if options.model.is_empty() {
        options.model = "default".into();
    }
    if options.effort.is_empty() {
        options.effort = "default".into();
    }
    options
}

/// Settings read from `state.json`: normalized, then every invalid field takes its default
/// and the rest is kept, so a tampered or outdated file can neither reach a launch nor
/// block later saves.
pub fn sanitize(settings: AppSettings) -> AppSettings {
    let mut settings = normalize(settings);
    let defaults = AppSettings::default();
    if !QUOTA_REFRESH_MINUTES.contains(&settings.quota_refresh_minutes) {
        settings.quota_refresh_minutes = defaults.quota_refresh_minutes;
    }
    if !settings.environments.iter().copied().any(can_start) {
        settings.environments = defaults.environments.clone();
    }
    if !can_start(settings.default_env) || !settings.environments.contains(&settings.default_env) {
        let first = settings
            .environments
            .iter()
            .copied()
            .find(|&env| can_start(env));
        settings.default_env = first.unwrap_or(defaults.default_env);
    }
    shown_agents::sanitize(&mut settings);
    for agent in AgentId::ALL {
        let options = settings.agents.get_mut(agent);
        let fallback = LaunchOptions::default();
        if validate_model(agent, &options.model).is_err() {
            options.model = fallback.model;
        }
        if !is_catalog_effort(agent, &options.effort) {
            options.effort = fallback.effort;
        }
        if extra_args(agent, &options.extra_args).is_err() {
            options.extra_args = fallback.extra_args;
        }
        let image = settings.docker.images.get_mut(agent);
        if validate_image(agent, image).is_err() {
            *image = DEFAULT_IMAGE.to_string();
        }
    }
    if ports::normalize_ports(&settings.docker.ports).is_err() {
        settings.docker.ports = defaults.docker.ports;
    }
    if validate_clone_root(&settings.github.clone_root).is_err() {
        settings.github.clone_root = defaults.github.clone_root;
    }
    codex_cloud::sanitize(&mut settings);
    profiles::sanitize(&mut settings);
    quota_profiles::sanitize(&mut settings);
    share::sanitize(&mut settings);
    settings
}

pub fn validate(settings: &AppSettings) -> Result<(), String> {
    if settings.default_env == EnvId::Wsl {
        return Err(launch::WSL_SOON.into());
    }
    if settings.default_env == EnvId::Cloud {
        return Err(CLOUD_DEFAULT.into());
    }
    validate_environments(&settings.environments, settings.default_env)?;
    shown_agents::validate(settings)?;
    if !QUOTA_REFRESH_MINUTES.contains(&settings.quota_refresh_minutes) {
        return Err(QUOTA_REFRESH_RANGE.into());
    }
    for agent in AgentId::ALL {
        validate_options(agent, settings.agents.get(agent))?;
        validate_image(agent, settings.docker.images.get(agent))?;
    }
    ports::normalize_ports(&settings.docker.ports).map(drop)?;
    validate_clone_root(&settings.github.clone_root)?;
    codex_cloud::validate(settings)?;
    profiles::validate(settings)?;
    quota_profiles::validate(settings)?;
    share::validate(settings)
}

/// Lokal or Docker among them, and the default one of the list. A list of WSL alone names
/// WSL; Cloud alone (or with WSL) counts as no environment.
pub fn validate_environments(list: &[EnvId], default_env: EnvId) -> Result<(), String> {
    if !list.iter().copied().any(can_start) {
        return Err(match list {
            [EnvId::Wsl] => launch::WSL_SOON.into(),
            _ => NO_ENVIRONMENT.into(),
        });
    }
    if !list.contains(&default_env) {
        return Err(DEFAULT_ENV_OFF.into());
    }
    Ok(())
}

/// `''` (the default clone root) or an absolute folder [`normalize`] stores normalized; it
/// need not exist yet, a start creates it.
pub fn validate_clone_root(root: &str) -> Result<(), String> {
    if root.is_empty() {
        return Ok(());
    }
    launch::normalize_folder(root)
        .map(drop)
        .map_err(|error| crate::tr!(en: "Clone folder: {error}", de: "Klon-Ordner: {error}"))
}

/// Checks model, effort and extra arguments against the agent's catalog entry.
pub fn validate_options(agent: AgentId, options: &LaunchOptions) -> Result<(), String> {
    validate_model(agent, &options.model)?;
    if !is_catalog_effort(agent, &options.effort) {
        return Err(crate::tr!(
            en: "Unknown thinking level for {}.",
            de: "Unbekannte Denkstufe für {}.",
            agent.label()
        ));
    }
    extra_args(agent, &options.extra_args).map(drop)
}

fn is_catalog_effort(agent: AgentId, effort: &str) -> bool {
    catalog::entry(agent)
        .efforts
        .iter()
        .any(|choice| choice.id == effort)
}

fn validate_model(agent: AgentId, model: &str) -> Result<(), String> {
    if model == "default" {
        return Ok(());
    }
    let label = agent.label();
    if model.chars().count() > MAX_MODEL_CHARS {
        return Err(crate::tr!(
            en: "Model for {label} is too long.",
            de: "Modell für {label} ist zu lang."
        ));
    }
    // `#` stays out: OpenCode's `#variant` is built from the effort.
    let safe = |c: char| c.is_ascii_alphanumeric() || "._:/@[]-".contains(c);
    // A leading `-` would turn the value into a flag of its own.
    if model.is_empty() || model.starts_with('-') || !model.chars().all(safe) {
        return Err(crate::tr!(
            en: "Model for {label} contains invalid characters.",
            de: "Modell für {label} enthält unzulässige Zeichen."
        ));
    }
    if agent == AgentId::Opencode && !is_provider_model(model) {
        return Err(OPENCODE_MODEL.into());
    }
    if agent == AgentId::Antigravity && !is_slug(model) {
        return Err(ANTIGRAVITY_MODEL.into());
    }
    Ok(())
}

/// Antigravity's model slugs (`^[A-Za-z0-9][A-Za-z0-9._:-]*$`); display names do not work.
pub(crate) fn is_slug(model: &str) -> bool {
    model.starts_with(|c: char| c.is_ascii_alphanumeric())
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c))
}

/// OpenCode's `provider/model` form (`^[\w.-]+/[\w.:@/-]+$`); the variant is Traygent's effort.
fn is_provider_model(model: &str) -> bool {
    let Some((provider, name)) = model.split_once('/') else {
        return false;
    };
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    !provider.is_empty()
        && provider.chars().all(|c| word(c) || ".-".contains(c))
        && !name.is_empty()
        && name.chars().all(|c| word(c) || ".:@/-".contains(c))
}

/// Splits the extra CLI arguments on whitespace; every part becomes one quoted literal.
pub fn extra_args(agent: AgentId, raw: &str) -> Result<Vec<String>, String> {
    let label = agent.label();
    if raw.chars().count() > MAX_EXTRA_ARGS_CHARS {
        return Err(crate::tr!(
            en: "Extra arguments for {label} are too long.",
            de: "Zusatzargumente für {label} sind zu lang."
        ));
    }
    if raw.chars().any(char::is_control) {
        return Err(crate::tr!(
            en: "Extra arguments for {label} contain control characters.",
            de: "Zusatzargumente für {label} enthalten Steuerzeichen."
        ));
    }
    if raw.contains(QUOTES) {
        return Err(crate::tr!(
            en: "Extra arguments for {label} must not contain quotes.",
            de: "Zusatzargumente für {label} dürfen keine Anführungszeichen enthalten."
        ));
    }
    Ok(raw.split_whitespace().map(str::to_string).collect())
}

/// Whether an argv element holds a character cmd.exe re-parses behind a `.cmd` shim.
pub(crate) fn is_shim_unsafe(arg: &str) -> bool {
    arg.contains(SHIM_UNSAFE)
}

/// A `.cmd` shim hands its arguments to cmd.exe, which would execute these characters.
pub fn check_shim_args(agent: AgentId, args: &[String]) -> Result<(), String> {
    if args.iter().any(|arg| is_shim_unsafe(arg)) {
        return Err(crate::tr!(
            en: "Extra arguments for {} must not contain any of the characters & | < > ^ % ! ( ) with an npm installation.",
            de: "Zusatzargumente für {} dürfen bei einer npm-Installation keines der Zeichen & | < > ^ % ! ( ) enthalten.",
            agent.label()
        ));
    }
    Ok(())
}

/// A Docker image reference: ASCII `[A-Za-z0-9._/:@-]`, starting alphanumeric (never a flag).
pub fn is_valid_image(image: &str) -> bool {
    let safe = |c: char| c.is_ascii_alphanumeric() || "._/:@-".contains(c);
    let starts_ok = image
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric());
    image.len() <= MAX_IMAGE_CHARS && starts_ok && image.chars().all(safe)
}

pub fn validate_image(agent: AgentId, image: &str) -> Result<(), String> {
    if !is_valid_image(image) {
        return Err(crate::tr!(
            en: "Docker image for {} is invalid.",
            de: "Docker-Image für {} ist ungültig.",
            agent.label()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
