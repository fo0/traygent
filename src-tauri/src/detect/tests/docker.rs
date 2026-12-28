//! What a slow Docker engine leaves unsaid.
use super::*;

#[test]
fn an_inspect_without_an_answer_is_no_first_start() {
    let images = PerAgent::from_fn(|_| "node:22-trixie".to_string());
    let runner = |kind: &str, name: &str| {
        let answers = [("volume", "claude-code-tools"), ("image", "node:22-trixie")];
        let answers = answers
            .iter()
            .fold(FakeRunner::default(), |runner, (of, it)| {
                runner.reply(&format!("{DOCKER_EXE} {of} inspect {it}"), "[]")
            });
        answers
            .reply(&format!("{DOCKER_EXE} {DOCKER_VERSION}"), "27.5.1/linux")
            .fail(
                &format!("{DOCKER_EXE} {kind} inspect {name}"),
                Err(RunError::Timeout),
            )
    };
    let fs = FakeFs::with(&[DOCKER_EXE]);
    for (kind, name) in [("volume", "claude-code-tools"), ("image", "node:22-trixie")] {
        let now = chrono::Utc::now();
        let found = detect(&windows_host(), &fs, &runner(kind, name), &images, now);
        let claude = &found.agents[1];
        assert_eq!((claude.agent, claude.env), (AgentId::Claude, EnvId::Docker));
        assert_eq!(claude.state, ProbeState::Ready);
        assert_eq!(claude.detail.as_deref(), Some("Docker antwortet nicht"));
        // Nothing is updated in a volume nobody has seen.
        assert!(!found.docker_tools_installed(AgentId::Claude));
    }
}
