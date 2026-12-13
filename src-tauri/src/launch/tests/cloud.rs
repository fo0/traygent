//! Cloud starts (ADR-0018). The plan itself is not built yet: the pair check and the
//! placeholder refusal.
use super::*;

#[test]
fn a_cloud_start_is_refused_until_its_plan_exists() {
    let settings = AppSettings::default();
    let ok = resolved(Some((CLAUDE, false)));
    for agent in [AgentId::Claude, AgentId::Codex, AgentId::Antigravity] {
        assert_eq!(
            plan(&request(agent, EnvId::Cloud, r"C:\x"), &settings, &ok),
            Err("Cloud ist noch nicht verfügbar.".into()),
            "{agent:?}"
        );
    }
}

#[test]
fn opencode_has_no_cloud_start() {
    let cloud = plan(
        &request(AgentId::Opencode, EnvId::Cloud, r"C:\x"),
        &AppSettings::default(),
        &resolved(Some((CLAUDE, false))),
    );
    assert_eq!(
        cloud,
        Err("OpenCode kann in dieser Umgebung nicht starten.".into())
    );
}

/// Ports are Docker's: a cloud start refuses them exactly as a local one does.
#[test]
fn a_cloud_start_publishes_no_ports() {
    let mut cloud = request(AgentId::Claude, EnvId::Cloud, r"C:\x");
    cloud.ports = vec!["3000".into()];
    assert_eq!(request_ports(&cloud), Err(ports::DOCKER_ONLY.into()));
    cloud.ports.clear();
    assert_eq!(request_ports(&cloud), Ok(Vec::new()));
}
