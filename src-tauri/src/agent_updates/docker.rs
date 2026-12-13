//! One-shot Docker tools-volume updates for the agent CLIs (#26).
//!
//! Pure over [`Runner`]: checks that no Traygent container for the agent is running
//! (failing closed if `docker ps` fails), then runs a single `--rm` container mounting the
//! agent's tools volume to probe the version before and after its Linux update command.
use super::Runners;
use crate::detect::{self, Runner};
use crate::i18n::Text;
use crate::launch::docker::tools_volume;
use crate::models::{AgentDockerUpdate, AgentId, AgentUpdateState};
use crate::settings;

/// `by` when `docker ps` could not be read (fail closed).
pub const DOCKER_LIST_UNREADABLE: Text = Text::new(
    "Docker container list not readable",
    "Docker-Containerliste nicht lesbar",
);
/// `by` when at least one Traygent container for the agent is currently running.
pub const DOCKER_CONTAINER_RUNNING: Text =
    Text::new("Docker container running", "Docker-Container läuft");

const BEFORE_MARKER: &str = "TRAYGENT_BEFORE=";
const AFTER_MARKER: &str = "TRAYGENT_AFTER=";

/// Docker target for one agent's tools-volume update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockerTarget {
    /// Resolved `docker` executable path.
    pub docker: String,
    /// Validated Docker image configured for this agent.
    pub image: String,
}

/// Container mount point of the agent's tools volume (matching `launch::docker`).
pub fn tools_mount(agent: AgentId) -> &'static str {
    match agent {
        AgentId::Opencode => "/home/node/.opencode",
        AgentId::Claude | AgentId::Codex | AgentId::Antigravity => "/home/node/.local",
    }
}

/// `docker ps` arguments to find running Traygent containers for `agent`.
pub fn docker_ps_args(agent: AgentId) -> Vec<String> {
    vec![
        "ps".into(),
        "--filter".into(),
        format!("name=traygent-{}-", agent.id()),
        "--format".into(),
        "{{.Names}}".into(),
    ]
}

/// Whether a Traygent container for `agent` is running. Fails closed: any runner error or
/// non-success exit reports [`DOCKER_LIST_UNREADABLE`].
pub fn docker_in_use(agent: AgentId, docker: &str, runner: &dyn Runner) -> Option<String> {
    let args = docker_ps_args(agent);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = match runner.run(docker, &args) {
        Ok(output) if output.success => output.stdout,
        _ => return Some(DOCKER_LIST_UNREADABLE.to_string()),
    };
    if output.lines().any(|line| !line.trim().is_empty()) {
        return Some(DOCKER_CONTAINER_RUNNING.to_string());
    }
    None
}

/// Linux version probe and update commands inside the one-shot container (running as `node`).
fn commands(agent: AgentId) -> (&'static str, &'static str) {
    match agent {
        AgentId::Claude => (
            "/home/node/.local/bin/claude --version",
            "/home/node/.local/bin/claude update",
        ),
        AgentId::Opencode => (
            "/home/node/.opencode/bin/opencode --version",
            "/home/node/.opencode/bin/opencode upgrade",
        ),
        AgentId::Codex => (
            "/home/node/.local/bin/codex --version",
            "NPM_CONFIG_PREFIX=/home/node/.local npm install -g --include=optional @openai/codex@latest",
        ),
        AgentId::Antigravity => (
            "/home/node/.local/bin/agy --version",
            "/home/node/.local/bin/agy update",
        ),
    }
}

/// One-shot bash script run inside the container: prints `TRAYGENT_BEFORE=<ver>`, runs the
/// agent's update command as `node`, then prints `TRAYGENT_AFTER=<ver>`.
pub fn update_script(agent: AgentId) -> String {
    let (version_cmd, update_cmd) = commands(agent);
    [
        "as_node() { if [ \"$(id -u)\" = 0 ]; then runuser -u node -- \"$@\"; else \"$@\"; fi; }",
        "path=\"/home/node/.local/bin:/home/node/.opencode/bin:$PATH\"",
        &format!(
            "before=$(as_node env HOME=/home/node PATH=\"$path\" {version_cmd} 2>/dev/null | head -n 1 || true)"
        ),
        "printf 'TRAYGENT_BEFORE=%s\\n' \"$before\"",
        &format!("as_node env HOME=/home/node PATH=\"$path\" {update_cmd} || exit 1"),
        &format!(
            "after=$(as_node env HOME=/home/node PATH=\"$path\" {version_cmd} 2>/dev/null | head -n 1 || true)"
        ),
        "printf 'TRAYGENT_AFTER=%s\\n' \"$after\"",
    ]
    .join("\n")
}

/// Full `docker run` argv for updating `agent`'s tools volume in a one-shot container.
pub fn update_run_args(agent: AgentId, image: &str) -> Vec<String> {
    let volume = format!("{}:{}", tools_volume(agent), tools_mount(agent));
    vec![
        "run".into(),
        "--rm".into(),
        "--security-opt".into(),
        "no-new-privileges".into(),
        "-v".into(),
        volume,
        "-e".into(),
        "HOME=/home/node".into(),
        image.into(),
        "bash".into(),
        "-c".into(),
        update_script(agent),
    ]
}

fn parse_markers(stdout: &str) -> (Option<String>, Option<String>) {
    let mut before = None;
    let mut after = None;
    for line in stdout.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix(BEFORE_MARKER) {
            before = detect::parse_version(rest);
        } else if let Some(rest) = line.strip_prefix(AFTER_MARKER) {
            after = detect::parse_version(rest);
        }
    }
    (before, after)
}

fn failed() -> AgentDockerUpdate {
    AgentDockerUpdate {
        state: AgentUpdateState::Failed,
        version: None,
        from: None,
        by: None,
    }
}

/// Runs the one-shot Docker update container for `agent`.
pub fn update_docker_agent(
    agent: AgentId,
    target: &DockerTarget,
    runner: &dyn Runner,
) -> AgentDockerUpdate {
    if !settings::is_valid_image(&target.image) {
        return failed();
    }
    let args = update_run_args(agent, &target.image);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = match runner.run(&target.docker, &args) {
        Ok(output) if output.success => output.stdout,
        _ => return failed(),
    };
    let (before, after) = parse_markers(&output);
    let updated = before.is_some() && after.is_some() && before != after;
    AgentDockerUpdate {
        state: if updated {
            AgentUpdateState::Updated
        } else {
            AgentUpdateState::Current
        },
        version: after,
        from: before.filter(|_| updated),
        by: None,
    }
}

/// One agent's Docker tools-volume turn: `inUse` when a container for `agent` is running
/// (or `docker ps` fails), else the one-shot update container.
pub fn run_docker_agent(
    agent: AgentId,
    target: &DockerTarget,
    runners: &Runners,
) -> AgentDockerUpdate {
    if let Some(by) = docker_in_use(agent, &target.docker, runners.list) {
        return AgentDockerUpdate {
            state: AgentUpdateState::InUse,
            version: None,
            from: None,
            by: Some(by),
        };
    }
    update_docker_agent(agent, target, runners.update)
}
