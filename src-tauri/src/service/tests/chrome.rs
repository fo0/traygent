//! Chrome on this PC (#235) through the service: which starts get a ticket, and the warning
//! of one that could not. Nothing connects here (`chrome_bridge/tests`).
use super::*;

const NPX: &str = r"C:\Program Files\nodejs\npx.cmd";
const FOLDER: &str = r"C:\Code\Shop";

fn service(dir: &TempDir, chrome: bool) -> Service {
    let mut service = Service::open(&dir.0);
    let mut settings = service.settings().clone();
    settings.docker.chrome = chrome;
    service.save_settings(settings).unwrap();
    service
}

/// The `--chrome=…` argument of a start, and its warning.
fn start(
    service: &Service,
    agent: AgentId,
    env: EnvId,
    files: &[&str],
) -> (Option<String>, Option<String>) {
    let fs = FakeFs::with(&[&[DOCKER, CLAUDE_EXE], files].concat()).dir(FOLDER);
    let request = request(agent, env, FOLDER);
    let prepared = service
        .prepare_launch(&request, &windows_host(), &fs, "n")
        .unwrap();
    let text = script(&prepared.plan);
    let chrome = text.split_once("'--chrome=").map(|(_, rest)| {
        let (argument, rest) = rest.split_once('\'').unwrap();
        assert!(!rest.contains("--chrome"), "once");
        argument.to_string()
    });
    (chrome, prepared.warning)
}

#[test]
fn every_docker_start_of_claude_gets_its_own_ticket_on_one_port() {
    let dir = TempDir::new("service-chrome-on");
    let service = service(&dir, true);
    let ticket = || {
        let (chrome, warning) = start(&service, AgentId::Claude, EnvId::Docker, &[NPX]);
        assert_eq!(warning, None);
        let chrome = chrome.unwrap();
        let (port, token) = chrome.split_once(':').unwrap();
        (port.to_string(), token.to_string())
    };
    let ((port, first), (same, second)) = (ticket(), ticket());
    assert_eq!(port, same);
    assert_ne!(first, second);
    assert_eq!((first.len(), second.len()), (32, 32));
    assert!(!service.chrome_in_use(), "a ticket alone holds nothing");
}

#[test]
fn no_other_start_gets_one() {
    let dir = TempDir::new("service-chrome-other");
    let on = service(&dir, true);
    for (agent, env) in [
        (AgentId::Claude, EnvId::Local),
        (AgentId::Codex, EnvId::Docker),
        (AgentId::Opencode, EnvId::Docker),
        (AgentId::Antigravity, EnvId::Docker),
    ] {
        // Nor a warning about a missing Node.js.
        assert_eq!(start(&on, agent, env, &[]), (None, None), "{agent:?}");
    }
    let off = service(&TempDir::new("service-chrome-off"), false);
    let claude = |files: &[&str]| start(&off, AgentId::Claude, EnvId::Docker, files);
    assert_eq!(claude(&[NPX]), (None, None));
    assert_eq!(claude(&[]), (None, None));
}

#[test]
fn a_start_without_npx_goes_on_and_says_so() {
    let dir = TempDir::new("service-chrome-no-npx");
    let service = service(&dir, true);
    let (chrome, warning) = start(&service, AgentId::Claude, EnvId::Docker, &[]);
    assert_eq!(chrome, None);
    assert_eq!(
        warning.unwrap(),
        "Ohne Chrome auf diesem PC gestartet: Node.js (npx) wurde unter Windows nicht gefunden."
    );
}

#[test]
fn the_console_fallback_holds_the_same_ticket() {
    let dir = TempDir::new("service-chrome-fallback");
    let service = service(&dir, true);
    let fs = FakeFs::with(&[DOCKER, NPX, WT]).dir(FOLDER);
    let request = request(AgentId::Claude, EnvId::Docker, FOLDER);
    let prepared = service
        .prepare_launch(&request, &windows_host(), &fs, "n")
        .unwrap();
    let ticket = |plan: &launch::LaunchPlan| {
        let text = script(plan);
        let (_, rest) = text.split_once("'--chrome=").unwrap();
        rest.split_once('\'').unwrap().0.to_string()
    };
    let fallback = prepared.fallback.unwrap();
    assert_eq!(ticket(&prepared.plan), ticket(&fallback));
}
