//! Owner decision #189 in the cloud argv: what Claude Code's cloud start takes from the
//! options and the profile, and what Codex and Antigravity still never send.
use super::*;

/// Owner decision #189: Claude Code's cloud start sends model and effort as a local start
/// does, ahead of `--cloud`, whose prompt stays the last element.
#[test]
fn claude_code_sends_model_and_effort_ahead_of_cloud() {
    let argv = |model: &str, effort: &str| {
        let mut req = cloud(AgentId::Claude, "Fix it", None);
        req.options.model = model.into();
        req.options.effort = effort.into();
        built(&req).map(|script| call(&script, CLAUDE))
    };
    assert_eq!(
        argv("opus", "high"),
        Ok(format!(
            "& '{CLAUDE}' '--model' 'opus' '--effort' 'high' '--cloud' 'Fix it'"
        ))
    );
    // „Standard“ sends nothing, each on its own.
    assert_eq!(
        argv("default", "default"),
        Ok(format!("& '{CLAUDE}' '--cloud' 'Fix it'"))
    );
    assert_eq!(
        argv("sonnet", "default"),
        Ok(format!(
            "& '{CLAUDE}' '--model' 'sonnet' '--cloud' 'Fix it'"
        ))
    );
    assert_eq!(
        argv("default", "low"),
        Ok(format!("& '{CLAUDE}' '--effort' 'low' '--cloud' 'Fix it'"))
    );
    // The same fragment and the same validation as a local start.
    let mut local = request(AgentId::Claude, EnvId::Local, r"C:\Code\traygent");
    local.options.model = "opus".into();
    local.options.effort = "high".into();
    let local = script(&plan(&local, &console(), &resolved(Some((CLAUDE, false)))).unwrap());
    assert!(local.contains("'--model' 'opus' '--effort' 'high'"));
    assert_eq!(
        argv("-x", "default"),
        Err("Modell für Claude Code enthält unzulässige Zeichen.".into())
    );
    assert_eq!(
        argv("default", "turbo"),
        Err("Unbekannte Denkstufe für Claude Code.".into())
    );
    // „Modell & Denken“ „Agent“ (#43) sends neither, as locally.
    let mut kept = cloud(AgentId::Claude, "Fix it", None);
    kept.options.model = "opus".into();
    kept.options.effort = "high".into();
    kept.keep_agent_model = true;
    assert_eq!(
        call(&built(&kept).unwrap(), CLAUDE),
        format!("& '{CLAUDE}' '--cloud' 'Fix it'")
    );
}

/// Codex's `--cloud` rejects every `-c` override but `model`, Antigravity's remote agent
/// takes no option: an effort, and for Antigravity a model, are never sent.
#[test]
fn codex_and_antigravity_send_no_effort_and_antigravity_no_model() {
    let mut codex = cloud(AgentId::Codex, "Fix it", None);
    codex.options.model = "gpt-5.5".into();
    codex.options.effort = "high".into();
    assert_eq!(
        call(&built(&codex).unwrap(), CODEX),
        format!("& '{CODEX}' '--cloud' '-m' 'gpt-5.5' 'Fix it'")
    );
    let mut agy = cloud(AgentId::Antigravity, "", None);
    agy.options.model = "gemini-3-pro".into();
    agy.options.effort = "high".into();
    assert_eq!(
        call(&built(&agy).unwrap(), AGY),
        format!("& '{AGY}' '--remote-agent'")
    );
}

/// The one table of the per-agent rule (`cloudStart.ts → cloudControls` mirrors it).
#[test]
fn the_controls_table_names_what_each_agent_takes() {
    use crate::launch::cloud::{controls, takes_profile, Controls};
    let none = Controls {
        model: false,
        effort: false,
        profile: false,
        environment: false,
        prompt: false,
    };
    assert_eq!(
        controls(AgentId::Claude, SessionMode::New),
        Controls {
            model: true,
            effort: true,
            profile: true,
            environment: false,
            prompt: true,
        }
    );
    let codex = Controls {
        model: true,
        environment: true,
        prompt: true,
        ..none
    };
    assert_eq!(controls(AgentId::Codex, SessionMode::New), codex);
    for session in [SessionMode::Continue, SessionMode::Resume] {
        assert_eq!(controls(AgentId::Codex, session), none);
    }
    for agent in [AgentId::Antigravity, AgentId::Opencode] {
        assert_eq!(controls(agent, SessionMode::New), none);
    }
    assert!(takes_profile(AgentId::Claude));
    assert!(!takes_profile(AgentId::Codex));
}

fn team_settings() -> AppSettings {
    let mut settings = console();
    settings.profiles.claude = vec![crate::models::AgentProfile {
        id: "team".into(),
        label: "Team".into(),
        icon: None,
    }];
    settings
}

/// „Standard“ gets the line a local „Standard“ start gets.
#[test]
fn a_standard_cloud_start_clears_the_config_dir() {
    let req = cloud(AgentId::Claude, "Fix it", None);
    let script = script(&plan(&req, &team_settings(), &resolved(Some((CLAUDE, false)))).unwrap());
    // A stray value of the terminal is removed.
    assert!(script.contains("Remove-Item Env:CLAUDE_CONFIG_DIR -ErrorAction SilentlyContinue"));
    assert!(!script.contains("$env:CLAUDE_CONFIG_DIR="));
}

/// Owner decision #189: a named profile sets `CLAUDE_CONFIG_DIR` exactly as a local start
/// with that profile does, before the call.
#[test]
fn a_claude_code_cloud_start_runs_in_its_profile() {
    const TEAM_DIR: &str = r"C:\Users\max\.claude-team";
    let in_team = Resolved {
        profile_dir: Some(TEAM_DIR.into()),
        ..resolved(Some((CLAUDE, false)))
    };
    let lines = |env: EnvId| {
        let mut req = cloud(AgentId::Claude, "Fix it", None);
        req.env = env;
        req.profile = Some("team".into());
        if env != EnvId::Cloud {
            req.cloud = None;
        }
        let plan = plan(&req, &team_settings(), &in_team).unwrap();
        let script = script(&plan);
        script
            .split("; ")
            .filter(|line| line.contains("CLAUDE_CONFIG_DIR"))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let cloud_lines = lines(EnvId::Cloud);
    assert_eq!(
        cloud_lines,
        [r"$env:CLAUDE_CONFIG_DIR='C:\Users\max\.claude-team'"]
    );
    assert_eq!(cloud_lines, lines(EnvId::Local), "the local start's line");
    let mut req = cloud(AgentId::Claude, "Fix it", None);
    req.profile = Some("team".into());
    let script = script(&plan(&req, &team_settings(), &in_team).unwrap());
    let env = script.find("$env:CLAUDE_CONFIG_DIR=").unwrap();
    assert!(env < script.find("'--cloud'").unwrap());
    // A wanted profile without its resolved directory never starts under another account.
    assert!(plan(&req, &team_settings(), &resolved(Some((CLAUDE, false)))).is_err());
}
