use super::*;

#[test]
fn lists_the_agents_in_contract_order() {
    let ids: Vec<_> = catalog().into_iter().map(|entry| entry.id).collect();
    assert_eq!(ids, AgentId::ALL);
    let labels: Vec<_> = catalog().into_iter().map(|entry| entry.label).collect();
    assert_eq!(labels, ["Claude Code", "OpenCode", "Codex", "Antigravity"]);
}

#[test]
fn every_entry_starts_with_default_and_supports_new_sessions() {
    for entry in catalog() {
        assert_eq!(entry.models[0].id, "default", "{:?}", entry.id);
        assert_eq!(entry.efforts[0].id, "default", "{:?}", entry.id);
        assert!(entry.sessions.contains(&SessionMode::New));
        // Cloud for every agent whose CLI has a cloud start (ADR-0018): all but OpenCode.
        let cloud = entry.id != AgentId::Opencode;
        assert_eq!(entry.environments[..2], [EnvId::Local, EnvId::Docker]);
        assert_eq!(
            entry.environments[2..],
            [EnvId::Cloud][..usize::from(cloud)]
        );
        assert!(entry.free_model);
        let efforts: Vec<_> = entry.efforts.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(
            efforts,
            ["default", "low", "medium", "high", "xhigh", "max"]
        );
    }
}

#[test]
fn permissions_are_ask_auto_bypass_with_german_labels() {
    for entry in catalog() {
        let ids: Vec<_> = entry.permissions.iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            [PermissionId::Ask, PermissionId::Auto, PermissionId::Bypass]
        );
        let labels: Vec<_> = entry.permissions.iter().map(|p| p.label.as_str()).collect();
        // The bypass choice is named the way the CLI names it.
        let bypass = match entry.id {
            AgentId::Claude | AgentId::Antigravity => "Bypass",
            AgentId::Opencode | AgentId::Codex => "YOLO",
        };
        assert_eq!(labels, ["Nachfragen", "Auto", bypass]);
        let danger: Vec<_> = entry.permissions.iter().map(|p| p.danger).collect();
        assert_eq!(danger, [false, false, true]);
        assert!(entry.permissions.iter().all(|p| !p.hint.is_empty()));
    }
}

#[test]
fn models_and_sessions_follow_the_recipes() {
    let claude: Vec<_> = entry(AgentId::Claude)
        .models
        .into_iter()
        .map(|m| m.id)
        .collect();
    assert_eq!(
        claude,
        ["default", "fable", "opus", "sonnet", "haiku", "opusplan"]
    );
    assert_eq!(entry(AgentId::Opencode).models.len(), 1);
    let codex = entry(AgentId::Codex).models;
    assert_eq!(codex.len(), 12);
    assert_eq!(codex[1].id, "gpt-6.2-sol");
    assert_eq!(codex[2].id, "gpt-6.2-astra");
    assert_eq!(codex[11].id, "gpt-5.5");
    assert_eq!(
        entry(AgentId::Opencode).sessions,
        [SessionMode::New, SessionMode::Continue]
    );
    let full = [SessionMode::New, SessionMode::Continue, SessionMode::Resume];
    assert_eq!(entry(AgentId::Claude).sessions, full);
    assert_eq!(entry(AgentId::Codex).sessions, full);
    let antigravity = entry(AgentId::Antigravity);
    assert_eq!(antigravity.models.len(), 9);
    assert_eq!(antigravity.models[1].id, "gemini-4-neon");
    assert_eq!(
        antigravity.models[1].efforts.as_deref(),
        Some(&["low".into(), "medium".into(), "high".into(), "xhigh".into()][..])
    );
    assert_eq!(
        antigravity
            .models
            .iter()
            .find(|m| m.id == "gemini-pro-orchestrator-neon")
            .unwrap()
            .efforts
            .as_deref(),
        Some(&[][..])
    );
    assert_eq!(
        antigravity.sessions,
        [SessionMode::New, SessionMode::Continue]
    );
    assert!(!antigravity.profiles);
}

#[test]
fn parses_live_antigravity_models_into_grouped_base_choices() {
    let raw = "\
Fetching available models...\n\
gemini-4-neon-high\tGemini 4 Neon (High)\n\
gemini-4-neon-xhigh\tGemini 4 Neon (XHigh)\n\
gemini-4-neon-medium\tGemini 4 Neon (Medium)\n\
gemini-4-neon-low\tGemini 4 Neon (Low)\n\
gemini-pro-orchestrator-neon\tOrchestrator (Neon)\n\
bad slug\tIgnored\n\
claude-opus-5-5-medium\tClaude Opus 5.5 (Medium)\n";
    let parsed = parse_antigravity_models(raw);
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].id, "gemini-4-neon");
    assert_eq!(parsed[0].label, "Gemini 4 Neon");
    assert_eq!(
        parsed[0].efforts.as_deref(),
        Some(&["low".into(), "medium".into(), "high".into(), "xhigh".into()][..])
    );
    assert_eq!(parsed[1].id, "gemini-pro-orchestrator-neon");
    assert_eq!(parsed[1].label, "Orchestrator (Neon)");
    assert_eq!(parsed[1].efforts.as_deref(), Some(&[][..]));
    assert_eq!(parsed[2].id, "claude-opus-5-5");
    assert_eq!(parsed[2].label, "Claude Opus 5.5");
    assert_eq!(parsed[2].efforts.as_deref(), Some(&["medium".into()][..]));

    let combined = catalog_with(Some(&parsed));
    let agy = combined
        .iter()
        .find(|e| e.id == AgentId::Antigravity)
        .unwrap();
    assert_eq!(agy.models.len(), 4);
    assert_eq!(agy.models[0].id, "default");
    assert_eq!(agy.models[1].id, "gemini-4-neon");
}

#[test]
fn install_commands_are_the_official_ones() {
    let claude = entry(AgentId::Claude).install;
    assert_eq!(claude.command, "irm https://claude.ai/install.ps1 | iex");
    assert_eq!(claude.update.as_deref(), Some("claude update"));
    let opencode = entry(AgentId::Opencode).install;
    assert_eq!(opencode.command, "npm install -g @opencode/cli@latest");
    assert_eq!(opencode.update.as_deref(), Some("opencode upgrade"));
    let codex = entry(AgentId::Codex).install;
    assert_eq!(
        codex.command,
        "irm https://chatgpt.com/codex/install.ps1 | iex"
    );
    assert_eq!(codex.update.as_deref(), Some("codex update"));
    let antigravity = entry(AgentId::Antigravity).install;
    assert_eq!(
        antigravity.command,
        "irm https://antigravity.google/cli/install.ps1 | iex"
    );
    assert_eq!(antigravity.update.as_deref(), Some("agy update"));
    assert_eq!(
        antigravity.docs_url,
        "https://antigravity.google/docs/cli/overview"
    );
    assert!(antigravity.requires.unwrap().contains("kein Workspace"));
    for entry in catalog() {
        assert!(entry.install.docs_url.starts_with("https://"));
        // Installs run inside a PowerShell -Command script passed through wt.exe.
        assert!(!entry.install.command.contains(['"', ';']));
    }
}
