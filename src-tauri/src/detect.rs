//! Detection: which agent CLIs are installed locally and whether Docker can run them.
//!
//! Pure orchestration over [`Fs`] and [`Runner`]; every probe runs on its own thread, so a
//! full detection takes about one probe timeout (two when Docker is ready).
use crate::i18n::Text;
use crate::launch::docker::tools_volume;
use crate::models::{AgentId, AgentStatus, Choice, EnvId, EnvStatus, PerAgent, ProbeState};
use crate::settings;
use chrono::{DateTime, Utc};

pub mod host;
pub mod runner;

pub use host::{Candidate, Fs, Host, RealFs};
pub use runner::{RunError, RunOutput, Runner, SystemRunner, NO_BACKGROUND_UPDATE};

/// At most this many existing candidates get a `--version` probe (OpenCode V1 collisions).
const MAX_PROBES: usize = 3;
pub const SOON: Text = Text::new("Coming soon", "Bald verfügbar");
const NO_VERSION: Text = Text::new("Version unknown", "Version nicht ermittelbar");
const OPENCODE_V1_NPM: Text = Text::new(
    "OpenCode 1 found – run “npm uninstall -g opencode-ai” first, then install V2",
    "OpenCode 1 gefunden – zuerst „npm uninstall -g opencode-ai“ ausführen, dann V2 installieren",
);
const OPENCODE_V1: Text = Text::new(
    "OpenCode 1 found – remove the old installation, then install V2",
    "OpenCode 1 gefunden – alte Installation entfernen, dann V2 installieren",
);
const NOT_STARTABLE: Text = Text::new("CLI cannot be started", "CLI lässt sich nicht starten");
const GIT_RECOMMENDED: Text = Text::new("Git for Windows recommended", "Git for Windows empfohlen");
const DOCKER_MISSING: Text = Text::new("Docker not found", "Docker nicht gefunden");
const DOCKER_STOPPED: Text = Text::new("Docker is not running", "Docker läuft nicht");
const DOCKER_SILENT: Text = Text::new("Docker does not respond", "Docker antwortet nicht");
const DOCKER_WINDOWS: Text = Text::new(
    "Docker uses Windows containers – switch to Linux containers",
    "Docker nutzt Windows-Container – auf Linux-Container umschalten",
);
const IMAGE_INVALID: Text = Text::new("Docker image is invalid", "Docker-Image ist ungültig");
const FIRST_INSTALL: Text = Text::new(
    "CLI is installed on the first start",
    "CLI wird beim ersten Start installiert",
);
const FIRST_PULL: Text = Text::new(
    "Image is pulled on the first start",
    "Image wird beim ersten Start geladen",
);
const FIRST_BOTH: Text = Text::new(
    "Image and CLI are loaded on the first start",
    "Image und CLI werden beim ersten Start geladen",
);

/// Whether a stored note is `text` in either language — a note keeps the language of the
/// detection that wrote it.
fn is_note(detail: &str, text: Text) -> bool {
    text.matches(detail)
}

/// One finished detection: the panel's statuses plus the resolved executables for launching.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detection {
    pub agents: Vec<AgentStatus>,
    pub environments: Vec<EnvStatus>,
    /// The local CLI each agent launches with, when one is ready.
    pub clis: PerAgent<Option<Candidate>>,
    pub docker: Option<String>,
    /// Live `agy models` base choices when Antigravity is ready; `None` keeps static presets.
    pub antigravity_models: Option<Vec<Choice>>,
    pub checked_at: String,
}

impl Detection {
    /// Whether the Docker engine is ready and the agent's Docker tools volume exists.
    pub fn docker_tools_installed(&self, agent: AgentId) -> bool {
        if self.docker.is_none() {
            return false;
        }
        let engine_ready = self
            .environments
            .iter()
            .any(|env| env.env == EnvId::Docker && env.state == ProbeState::Ready);
        if !engine_ready {
            return false;
        }
        self.agents.iter().any(|status| {
            status.agent == agent
                && status.env == EnvId::Docker
                && status.state == ProbeState::Ready
                && !status.detail.as_deref().is_some_and(|note| {
                    let unless = [FIRST_INSTALL, FIRST_BOTH, DOCKER_SILENT];
                    unless.into_iter().any(|text| is_note(note, text))
                })
        })
    }
}

/// `\d+\.\d+\.\d+`, first match.
pub fn parse_version(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let digits_from = |mut at: usize| {
        let start = at;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        (at > start).then_some(at)
    };
    for start in 0..bytes.len() {
        if !bytes[start].is_ascii_digit() || (start > 0 && bytes[start - 1].is_ascii_digit()) {
            continue;
        }
        let mut end = start;
        let mut groups = 0;
        while let Some(after) = digits_from(end) {
            groups += 1;
            end = after;
            if groups == 3 {
                return Some(text[start..end].to_string());
            }
            if bytes.get(end) != Some(&b'.') {
                break;
            }
            end += 1;
        }
    }
    None
}

fn major(version: &str) -> Option<u64> {
    version.split('.').next()?.parse().ok()
}

pub fn status(agent: AgentId, env: EnvId, state: ProbeState) -> AgentStatus {
    AgentStatus {
        agent,
        env,
        state,
        version: None,
        path: None,
        detail: None,
    }
}

fn with_detail(mut status: AgentStatus, detail: Option<Text>) -> AgentStatus {
    status.detail = detail.map(Into::into);
    status
}

/// Resolves the agent's CLI and asks it for its version.
pub fn probe_local(
    agent: AgentId,
    host: &Host,
    fs: &dyn Fs,
    runner: &dyn Runner,
) -> (AgentStatus, Option<Candidate>) {
    let found: Vec<Candidate> = host::agent_candidates(agent, host)
        .into_iter()
        .filter(|candidate| fs.is_file(&candidate.path))
        .collect();
    if found.is_empty() {
        return (status(agent, EnvId::Local, ProbeState::Missing), None);
    }
    let mut outdated: Option<(Candidate, String)> = None;
    for candidate in found.iter().take(MAX_PROBES) {
        let version = match runner.run(&candidate.path, &["--version"]) {
            Ok(output) => parse_version(&output.stdout),
            Err(RunError::Missing) => continue,
            Err(_) => None,
        };
        if agent == AgentId::Opencode {
            if let Some(old) = version.as_ref().filter(|v| major(v).is_some_and(|m| m < 2)) {
                outdated.get_or_insert_with(|| (candidate.clone(), old.clone()));
                continue;
            }
        }
        let mut ready = status(agent, EnvId::Local, ProbeState::Ready);
        ready.path = Some(candidate.path.clone());
        ready.detail = if version.is_none() {
            Some(NO_VERSION.into())
        } else if agent == AgentId::Claude && host.windows {
            host::first(fs, host::git_candidates(host))
                .is_none()
                .then(|| GIT_RECOMMENDED.into())
        } else {
            None
        };
        ready.version = version;
        return (ready, Some(candidate.clone()));
    }
    let state = match outdated {
        Some((candidate, version)) => AgentStatus {
            version: Some(version),
            // V1's npm package `opencode-ai` owns the `opencode.cmd` V2 needs (npm EEXIST).
            detail: Some(
                if candidate.shim {
                    OPENCODE_V1_NPM
                } else {
                    OPENCODE_V1
                }
                .into(),
            ),
            path: Some(candidate.path),
            ..status(agent, EnvId::Local, ProbeState::Missing)
        },
        None => with_detail(
            status(agent, EnvId::Local, ProbeState::Unavailable),
            Some(NOT_STARTABLE),
        ),
    };
    (state, None)
}

fn env_status(env: EnvId, state: ProbeState, detail: Option<Text>) -> EnvStatus {
    EnvStatus {
        env,
        state,
        version: None,
        detail: detail.map(Into::into),
    }
}

/// The Docker engine: CLI present, daemon answering, Linux containers.
pub fn probe_engine(host: &Host, fs: &dyn Fs, runner: &dyn Runner) -> (EnvStatus, Option<String>) {
    let Some(docker) = host::first(fs, host::docker_candidates(host)) else {
        let missing = env_status(EnvId::Docker, ProbeState::Missing, Some(DOCKER_MISSING));
        return (missing, None);
    };
    let format = "{{.Server.Version}}/{{.Server.Os}}";
    let engine = match runner.run(&docker, &["version", "--format", format]) {
        Ok(output) if output.success => {
            let line = output.stdout.trim();
            let (version, os) = line.split_once('/').unwrap_or((line, ""));
            if version.trim().is_empty() {
                env_status(EnvId::Docker, ProbeState::Stopped, Some(DOCKER_STOPPED))
            } else if os.trim().eq_ignore_ascii_case("linux") {
                EnvStatus {
                    version: Some(version.trim().to_string()),
                    ..env_status(EnvId::Docker, ProbeState::Ready, None)
                }
            } else {
                EnvStatus {
                    version: Some(version.trim().to_string()),
                    ..env_status(EnvId::Docker, ProbeState::Unavailable, Some(DOCKER_WINDOWS))
                }
            }
        }
        Err(RunError::Missing) => {
            env_status(EnvId::Docker, ProbeState::Missing, Some(DOCKER_MISSING))
        }
        Err(RunError::Timeout) => {
            env_status(EnvId::Docker, ProbeState::Stopped, Some(DOCKER_SILENT))
        }
        _ => env_status(EnvId::Docker, ProbeState::Stopped, Some(DOCKER_STOPPED)),
    };
    (engine, Some(docker))
}

/// `None` when the engine is too slow to say.
fn exists(runner: &dyn Runner, docker: &str, kind: &str, name: &str) -> Option<bool> {
    match runner.run(docker, &[kind, "inspect", name]) {
        Err(RunError::Timeout) => None,
        answer => Some(answer.is_ok_and(|output| output.success)),
    }
}

/// Per-agent Docker readiness: the engine's state; when ready, a first-start note when the
/// image or the CLI volume does not exist yet.
pub fn probe_docker_agents(
    engine: &EnvStatus,
    docker: Option<&str>,
    runner: &dyn Runner,
    images: &PerAgent<String>,
) -> Vec<AgentStatus> {
    let (ProbeState::Ready, Some(docker)) = (engine.state, docker) else {
        return AgentId::ALL
            .into_iter()
            .map(|agent| {
                let mut state = status(agent, EnvId::Docker, engine.state);
                state.detail.clone_from(&engine.detail);
                state
            })
            .collect();
    };
    std::thread::scope(|scope| {
        let probes: Vec<_> = AgentId::ALL
            .into_iter()
            .map(|agent| {
                let image = images.get(agent).as_str();
                // Never hand a value that could read as a flag to `docker image inspect`.
                let valid = settings::is_valid_image(image);
                let volume =
                    scope.spawn(move || exists(runner, docker, "volume", tools_volume(agent)));
                let pulled =
                    valid.then(|| scope.spawn(move || exists(runner, docker, "image", image)));
                (agent, volume, pulled)
            })
            .collect();
        probes
            .into_iter()
            .map(|(agent, volume, pulled)| {
                let volume = volume.join().unwrap_or(None);
                let Some(pulled) = pulled else {
                    let invalid = status(agent, EnvId::Docker, ProbeState::Unavailable);
                    return with_detail(invalid, Some(IMAGE_INVALID));
                };
                let pulled = pulled.join().unwrap_or(None);
                let detail = match (pulled, volume) {
                    (Some(true), Some(true)) => None,
                    (Some(true), Some(false)) => Some(FIRST_INSTALL),
                    (Some(false), Some(true)) => Some(FIRST_PULL),
                    (Some(false), Some(false)) => Some(FIRST_BOTH),
                    _ => Some(DOCKER_SILENT),
                };
                with_detail(status(agent, EnvId::Docker, ProbeState::Ready), detail)
            })
            .collect()
    })
}

/// Runs every probe in parallel and assembles the statuses in contract order.
pub fn detect(
    host: &Host,
    fs: &dyn Fs,
    runner: &dyn Runner,
    images: &PerAgent<String>,
    now: DateTime<Utc>,
) -> Detection {
    let (locals, (engine, docker, docker_agents)) = std::thread::scope(|scope| {
        let locals: Vec<_> = AgentId::ALL
            .into_iter()
            .map(|agent| scope.spawn(move || probe_local(agent, host, fs, runner)))
            .collect();
        let docker = scope.spawn(|| {
            let (engine, docker) = probe_engine(host, fs, runner);
            let agents = probe_docker_agents(&engine, docker.as_deref(), runner, images);
            (engine, docker, agents)
        });
        let locals: Vec<_> = AgentId::ALL
            .into_iter()
            .zip(locals)
            .map(|(agent, probe)| {
                probe
                    .join()
                    .unwrap_or_else(|_| (status(agent, EnvId::Local, ProbeState::Unknown), None))
            })
            .collect();
        let docker = docker.join().unwrap_or_else(|_| {
            let unknown = env_status(EnvId::Docker, ProbeState::Unknown, None);
            let agents = probe_docker_agents(&unknown, None, runner, images);
            (unknown, None, agents)
        });
        (locals, docker)
    });
    let mut clis = PerAgent::default();
    let mut agents = Vec::new();
    for ((agent, (local, cli)), in_docker) in
        AgentId::ALL.into_iter().zip(locals).zip(docker_agents)
    {
        *clis.get_mut(agent) = cli;
        agents.push(local);
        agents.push(in_docker);
    }
    let antigravity_models = clis
        .antigravity
        .as_ref()
        .and_then(|cli| runner.run(&cli.path, &["models"]).ok())
        .filter(|output| output.success)
        .map(|output| crate::catalog::parse_antigravity_models(&output.stdout))
        .filter(|list| !list.is_empty());
    Detection {
        agents,
        environments: vec![
            env_status(EnvId::Local, ProbeState::Ready, None),
            engine,
            env_status(EnvId::Wsl, ProbeState::Unavailable, Some(SOON)),
        ],
        clis,
        docker,
        antigravity_models,
        checked_at: crate::recents::timestamp(now),
    }
}

#[cfg(test)]
mod tests;
