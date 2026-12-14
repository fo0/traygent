//! The detection's notes in English (ADR-0019); a stored note counts in either language.
use super::*;
use crate::i18n::testing::with_lang;
use crate::i18n::Lang;

fn detection(note: Option<Text>, lang: Lang) -> Detection {
    let mut ready = status(AgentId::Claude, EnvId::Docker, ProbeState::Ready);
    ready.detail = note.map(|note| note.in_lang(lang).to_string());
    Detection {
        agents: vec![ready],
        environments: vec![env_status(EnvId::Docker, ProbeState::Ready, None)],
        clis: PerAgent::default(),
        docker: Some("docker".into()),
        antigravity_models: None,
        checked_at: String::new(),
    }
}

#[test]
fn the_engine_notes_read_english() {
    with_lang(Lang::En, || {
        let (missing, _) = engine(&FakeRunner::default(), &[]);
        assert_eq!(missing.detail.as_deref(), Some("Docker not found"));
        assert_eq!(SOON.to_string(), "Coming soon");
        let invalid = probe_docker_agents(
            &env_status(EnvId::Docker, ProbeState::Ready, None),
            Some("docker"),
            &FakeRunner::default(),
            &PerAgent {
                claude: "--privileged".into(),
                ..PerAgent::default()
            },
        );
        assert_eq!(
            invalid[0].detail.as_deref(),
            Some("Docker image is invalid")
        );
    });
}

#[test]
fn a_first_start_note_counts_whatever_language_wrote_it() {
    for written in [Lang::En, Lang::De] {
        for current in [Lang::En, Lang::De] {
            with_lang(current, || {
                for note in [FIRST_INSTALL, FIRST_BOTH] {
                    let found = detection(Some(note), written);
                    assert!(!found.docker_tools_installed(AgentId::Claude));
                }
                let pulled = detection(Some(FIRST_PULL), written);
                assert!(pulled.docker_tools_installed(AgentId::Claude));
                assert!(detection(None, written).docker_tools_installed(AgentId::Claude));
            });
        }
    }
}
