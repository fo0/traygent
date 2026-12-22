//! Cloud starts (ADR-0018): a local start's plan around the agent's cloud argv, and the
//! rules the builder enforces on every start.
use super::*;
use crate::models::{CloudStart, RepoRef};

const CODEX: &str = r"C:\Users\max\AppData\Local\Programs\OpenAI\Codex\bin\codex.exe";
const CODEX_SHIM: &str = r"C:\Users\max\AppData\Roaming\npm\codex.cmd";
const AGY: &str = r"C:\Users\max\AppData\Local\agy\bin\agy.exe";
const GIT: &str = r"C:\Program Files\Git\cmd\git.exe";

fn inputs(prompt: &str, environment: Option<&str>) -> CloudStart {
    CloudStart {
        prompt: prompt.into(),
        environment: environment.map(str::to_string),
    }
}

fn cloud(agent: AgentId, prompt: &str, environment: Option<&str>) -> LaunchRequest {
    LaunchRequest {
        repo: Some(RepoRef {
            owner: "fo0".into(),
            name: "traygent".into(),
        }),
        cloud: Some(inputs(prompt, environment)),
        ..request(agent, EnvId::Cloud, r"C:\Code\traygent")
    }
}

fn cli(agent: AgentId) -> &'static str {
    match agent {
        AgentId::Codex => CODEX,
        AgentId::Antigravity => AGY,
        _ => CLAUDE,
    }
}

fn built(req: &LaunchRequest) -> Result<String, String> {
    let resolved = resolved(Some((cli(req.agent), false)));
    plan(req, &console(), &resolved).map(|plan| script(&plan))
}

/// The browser step behind a Claude Code cloud call, with its separator.
fn opened() -> String {
    format!("; {}", crate::launch::cloud::open_created())
}

/// The CLI call of the script, from the call operator to the end of its literals.
fn call(script: &str, cli: &str) -> String {
    let start = script.find(&format!("& '{cli}'")).expect(script);
    let rest = &script[start..];
    let end = rest
        .find("; $tgCode=$LASTEXITCODE")
        .or_else(|| rest.find(&opened()))
        .unwrap_or(rest.len());
    rest[..end].to_string()
}

#[test]
fn claude_code_sends_cloud_and_the_prompt_and_keeps_its_terminal_open() {
    let script = built(&cloud(AgentId::Claude, "  Fix the failing test  ", None)).unwrap();
    // The created session then opens in the browser (#191).
    let script = script.strip_suffix(&opened()).expect(&script);
    let statements: Vec<_> = script.split("; ").collect();
    assert_eq!(
        statements,
        [
            "$Host.UI.RawUI.WindowTitle='\u{2733} traygent'",
            r"Set-Location -LiteralPath 'C:\Code\traygent' -ErrorAction Stop",
            "$env:CLAUDE_CODE_DISABLE_TERMINAL_TITLE='1'",
            &format!("& '{CLAUDE}' '--cloud' 'Fix the failing test'"),
        ]
    );
    // The closing rule's `try … finally … Exit` is not there: the start returns.
    assert!(!script.contains("[Environment]::Exit"));
    // Any other session mode has no cloud form.
    for session in [SessionMode::Continue, SessionMode::Resume] {
        let mut req = cloud(AgentId::Claude, "x", None);
        req.session = session;
        assert_eq!(
            built(&req),
            Err("Claude Code unterstützt diesen Session-Modus nicht.".into())
        );
    }
}

#[test]
fn codex_argv_per_session_mode() {
    let mut req = cloud(AgentId::Codex, "Fix it", Some("env-demo-1"));
    req.options.model = "gpt-5.5".into();
    let argv = |req: &LaunchRequest| call(&built(req).unwrap(), CODEX);
    assert_eq!(
        argv(&req),
        format!("& '{CODEX}' '--cloud' '--env' 'env-demo-1' '-m' 'gpt-5.5' 'Fix it'")
    );
    // Every part is optional: „Standard“, the agent's model, no prompt.
    assert_eq!(
        argv(&cloud(AgentId::Codex, "", None)),
        format!("& '{CODEX}' '--cloud'")
    );
    assert_eq!(
        argv(&cloud(AgentId::Codex, "Fix it", Some(" "))),
        format!("& '{CODEX}' '--cloud' 'Fix it'")
    );
    let mut kept = req.clone();
    kept.keep_agent_model = true;
    assert_eq!(
        argv(&kept),
        format!("& '{CODEX}' '--cloud' '--env' 'env-demo-1' 'Fix it'")
    );
    // A resume sends neither environment, model nor prompt.
    req.session = SessionMode::Continue;
    assert_eq!(
        argv(&req),
        format!("& '{CODEX}' 'resume' '--last' '--cloud'")
    );
    req.session = SessionMode::Resume;
    assert_eq!(argv(&req), format!("& '{CODEX}' 'resume' '--cloud'"));
    // An interactive session follows the closing rule.
    assert!(built(&req).unwrap().contains("[Environment]::Exit(0)"));
}

#[test]
fn antigravity_starts_its_remote_agent_without_a_prompt() {
    let mut req = cloud(AgentId::Antigravity, "ignored", Some("env-demo-1"));
    let script = built(&req).unwrap();
    assert_eq!(call(&script, AGY), format!("& '{AGY}' '--remote-agent'"));
    assert!(script.contains("[Environment]::Exit(0)"));
    req.session = SessionMode::Continue;
    assert_eq!(
        call(&built(&req).unwrap(), AGY),
        format!("& '{AGY}' '--remote-agent' '-c'")
    );
    req.session = SessionMode::Resume;
    assert_eq!(
        built(&req),
        Err("Antigravity unterstützt diesen Session-Modus nicht.".into())
    );
}

/// Permission, sandbox and extra arguments of the options never reach a cloud argv; an
/// effort only Claude Code's (#189).
#[test]
fn a_cloud_argv_carries_no_local_options() {
    for agent in [AgentId::Claude, AgentId::Codex, AgentId::Antigravity] {
        let mut req = cloud(agent, "Fix it", None);
        req.options.permission = PermissionId::Bypass;
        req.options.effort = "high".into();
        req.options.extra_args = "--verbose --add-dir x".into();
        let script = built(&req).unwrap();
        for sent in [
            "permission",
            "dangerously",
            "sandbox",
            "approv",
            "--mode",
            "--verbose",
            "--add-dir",
            "'--'",
        ] {
            assert!(!script.contains(sent), "{agent:?}: {sent} in {script}");
        }
        assert_eq!(
            script.contains("effort"),
            agent == AgentId::Claude,
            "{agent:?}: {script}"
        );
    }
    // The prompt is the last element, also when it looks like text with quotes of its own.
    let script = built(&cloud(AgentId::Codex, "don't stop", Some("e1"))).unwrap();
    assert!(call(&script, CODEX).ends_with("'--env' 'e1' 'don''t stop'"));
}

#[test]
fn every_prompt_rule_is_refused_by_the_builder() {
    let refused = |prompt: &str| built(&cloud(AgentId::Codex, prompt, None)).unwrap_err();
    assert_eq!(
        built(&cloud(AgentId::Claude, "  ", None)),
        Err("Prompt fehlt".into())
    );
    let mut absent = cloud(AgentId::Claude, "", None);
    absent.cloud = None;
    assert_eq!(built(&absent), Err("Prompt fehlt".into()));
    assert_eq!(
        refused(&"x".repeat(2001)),
        "Der Prompt ist zu lang (höchstens 2000 Zeichen)."
    );
    assert!(built(&cloud(AgentId::Codex, &"ä".repeat(2000), None)).is_ok());
    for control in [
        "a\nb",
        "a\r\nb",
        "a\tb",
        "a\u{0}b",
        "a\u{1b}[0m",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{2029}b",
    ] {
        assert_eq!(
            refused(control),
            "Der Prompt darf keine Zeilenumbrüche oder Steuerzeichen enthalten.",
            "{control:?}"
        );
    }
    for format in ["a\u{200B}b", "a\u{202E}b", "\u{FEFF}a", "a\u{AD}b"] {
        assert_eq!(
            refused(format),
            "Der Prompt darf keine unsichtbaren Formatzeichen enthalten.",
            "{format:?}"
        );
    }
    for quote in [
        "say \"hi\"",
        "a\u{201C}b",
        "a\u{201D}b",
        "a\u{201E}b",
        "a\u{FF02}b",
        "a\u{02BA}b",
        "a\u{030E}b",
    ] {
        assert_eq!(
            refused(quote),
            "Der Prompt darf keine doppelten Anführungszeichen enthalten.",
            "{quote:?}"
        );
    }
    assert_eq!(refused("--help"), "Der Prompt darf nicht mit „-“ beginnen.");
    assert_eq!(refused("  -x"), "Der Prompt darf nicht mit „-“ beginnen.");
    for dash in ["\u{2010}x", "\u{2011}x", " \u{2212}x"] {
        assert_eq!(
            refused(dash),
            "Der Prompt darf nicht mit „-“ beginnen.",
            "{dash:?}"
        );
    }
    assert_eq!(
        refused(r"path C:\"),
        "Der Prompt darf nicht mit „\\“ enden."
    );
    // A resume does not send the prompt, yet a row with a broken one does not start.
    let mut resume = cloud(AgentId::Codex, "a\"b", None);
    resume.session = SessionMode::Continue;
    assert!(built(&resume).is_err());
    // Single quotes and a dash or backslash inside are fine.
    assert!(built(&cloud(AgentId::Codex, r"it's a\b - done", None)).is_ok());
    assert!(built(&cloud(
        AgentId::Codex,
        "a \u{2010} \u{2011} \u{2212} b",
        None
    ))
    .is_ok());
    // The ASCII and typographic double quotes are among the quotes extra arguments refuse.
    assert!(settings::DOUBLE_QUOTES[..4]
        .iter()
        .all(|quote| settings::extra_args(AgentId::Codex, &quote.to_string()).is_err()));
}

#[test]
fn an_environment_id_must_keep_its_format() {
    for id in ["-x", "a b", "a'b", "a;b", "ä", &"a".repeat(65)] {
        assert_eq!(
            built(&cloud(AgentId::Codex, "", Some(id))),
            Err("Die ID des Cloud-Environments ist ungültig.".into()),
            "{id}"
        );
    }
    assert!(built(&cloud(AgentId::Codex, "", Some("env_1-a"))).is_ok());
    // Only Codex has environments: any other agent neither sends nor checks one.
    assert!(built(&cloud(AgentId::Claude, "x", Some("-x"))).is_ok());
}

#[test]
fn an_npm_shim_refuses_cmd_metacharacters_and_names_the_prompt() {
    let shim = resolved(Some((CODEX_SHIM, true)));
    for prompt in ["a & b", "50%", "(x)", "a|b", "a<b", "a>b", "a^b", "wow!"] {
        let error = plan(&cloud(AgentId::Codex, prompt, None), &console(), &shim).unwrap_err();
        assert_eq!(
            error,
            "Der Prompt für Codex darf bei einer npm-Installation keines der Zeichen & | < > ^ % ! ( ) enthalten.",
            "{prompt}"
        );
    }
    assert!(plan(&cloud(AgentId::Codex, "a, b", None), &console(), &shim).is_ok());
    // A resume sends no prompt, so the shim rule has nothing to refuse.
    let mut resume = cloud(AgentId::Codex, "a & b", None);
    resume.session = SessionMode::Resume;
    assert!(plan(&resume, &console(), &shim).is_ok());
    // A native executable takes the characters as they are; extra arguments keep their line.
    assert!(built(&cloud(AgentId::Codex, "a & b", None)).is_ok());
    let mut local = request(AgentId::Codex, EnvId::Local, r"C:\x");
    local.options.extra_args = "a&b".into();
    let error = plan(&local, &console(), &shim).unwrap_err();
    assert!(error.starts_with("Zusatzargumente für Codex"), "{error}");
}

#[test]
fn a_cloud_start_needs_a_local_folder_and_a_repository() {
    let mut unc = cloud(AgentId::Claude, "x", None);
    unc.folder = r"\\nas\share\traygent".into();
    assert_eq!(
        built(&unc),
        Err("Cloud braucht einen lokalen Ordner.".into())
    );
    let mut plain = cloud(AgentId::Claude, "x", None);
    plain.repo = None;
    assert_eq!(
        built(&plain),
        Err("Cloud braucht ein GitHub-Repository.".into())
    );
    let missing = plan(
        &cloud(AgentId::Claude, "x", None),
        &console(),
        &resolved(None),
    );
    assert_eq!(missing, Err("Claude Code ist nicht installiert.".into()));
}

#[test]
fn a_cloud_repository_start_clones_first_like_a_local_one() {
    let root = r"C:\Users\max\Traygent";
    let folder = r"C:\Users\max\Traygent\fo0\traygent";
    let mut req = cloud(AgentId::Claude, "Fix it", None);
    req.folder = folder.into();
    let resolved = Resolved {
        git: Some(GIT.into()),
        ..resolved(Some((CLAUDE, false)))
    };
    let plan = clone_plan(&req, &AppSettings::default(), &resolved, root).unwrap();
    assert_eq!((plan.program.as_str(), plan.cwd.as_str()), (WT, root));
    let script = script(&plan);
    let script = script.strip_suffix(&opened()).expect(&script);
    let enter = format!("; Set-Location -LiteralPath '{folder}' -ErrorAction Stop; ");
    let (clone, rest) = script.split_once(&enter).unwrap();
    assert!(clone.contains(&format!("& '{GIT}' 'clone' '--' ")));
    assert!(rest.ends_with(&format!("& '{CLAUDE}' '--cloud' 'Fix it'")));
    let mut local = req.clone();
    (local.env, local.cloud) = (EnvId::Local, None);
    let local = clone_plan(&local, &AppSettings::default(), &resolved, root).unwrap();
    let local = super::script(&local);
    assert_eq!(local.split_once(&enter).unwrap().0, clone);
    for arg in plan.args.iter().chain([&plan.program, &plan.cwd]) {
        assert!(!arg.is_empty() && !arg.contains('"'), "{arg}");
    }
}

#[test]
fn opencode_has_no_cloud_start() {
    assert_eq!(
        built(&cloud(AgentId::Opencode, "x", None)),
        Err("OpenCode kann in dieser Umgebung nicht starten.".into())
    );
}

/// Ports are Docker's: a cloud start refuses them exactly as a local one does.
#[test]
fn a_cloud_start_publishes_no_ports() {
    let mut cloud = cloud(AgentId::Claude, "x", None);
    cloud.ports = vec!["3000".into()];
    assert_eq!(request_ports(&cloud), Err(ports::DOCKER_ONLY.into()));
    assert_eq!(built(&cloud), Err(ports::DOCKER_ONLY.into()));
    cloud.ports.clear();
    assert_eq!(request_ports(&cloud), Ok(Vec::new()));
}

mod options;

/// #191: Claude Code's cloud start returns after creating the session, so the script
/// opens the session's own address — and only that one — once the CLI ended with 0. Codex
/// and Antigravity stay in their session and get no such step.
#[test]
fn only_a_created_claude_code_session_opens_in_the_browser() {
    let step = crate::launch::cloud::open_created();
    assert!(step.starts_with("if ($? -and $LASTEXITCODE -eq 0) { try {"));
    assert!(step.ends_with("} catch { } }"));
    assert!(step.contains(r"'https://claude\.ai/code/session_[A-Za-z0-9]+'"));
    assert!(step.contains("Start-Process $tgUrl.Value"));
    // ADR-0003: no double quote in the script either.
    assert!(!step.contains('"'));
    assert!(built(&cloud(AgentId::Claude, "Fix it", None))
        .unwrap()
        .ends_with(&step));
    for agent in [AgentId::Codex, AgentId::Antigravity] {
        let script = built(&cloud(agent, "", None)).unwrap();
        assert!(!script.contains("Start-Process"), "{script}");
    }
}
