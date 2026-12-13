//! The reasons a skipped agent names, in English (ADR-0019).
use super::*;

#[test]
fn a_skipped_agent_names_its_reason_in_english() {
    crate::i18n::testing::english(|| {
        let host = windows_host();
        let unreadable = in_use(&host, &FakeRunner::default(), CODEX);
        assert_eq!(
            unreadable.get(AgentId::Codex).as_deref(),
            Some("process list not readable")
        );
        let list = "exe claude.exe\npkg unknown\ntraygent-end\n";
        assert_eq!(
            held(list, AgentId::Codex).as_deref(),
            Some("node or bun process without a readable command line")
        );
        let failing = FakeRunner::default().exit_failure(&docker_ps_call(AgentId::Codex));
        assert_eq!(
            docker::docker_in_use(AgentId::Codex, DOCKER, &failing).as_deref(),
            Some("Docker container list not readable")
        );
    });
}
