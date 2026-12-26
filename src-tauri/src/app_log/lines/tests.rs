//! The #193 line builders: each test feeds secrets, paths, prompts, logins, repositories and
//! names in and proves they are absent from the line. Every value below is a synthetic fixture.
use super::*;
use crate::detect::Candidate;
use crate::i18n::Lang;
use crate::models::{
    AgentStatus, CloudStart, EnvStatus, LaunchOptions, PerAgent, PermissionId, RepoRef,
    SessionMode, TerminalId,
};

const PATH: &str = r"C:\Users\jane.doe\code\secret-project";
const PROMPT: &str = "fix the login bug for jane.doe";
const TOKEN: &str = "ghp_FIXTUREfixtureFIXTUREfixture000000";
const CLOUD_ENV: &str = "env-hidden-4711";
const MS: Duration = Duration::from_millis(42);

fn assert_clean(line: &str, forbidden: &[&str]) {
    for value in forbidden {
        assert!(!line.contains(value), "{value:?} leaked into {line:?}");
    }
}

fn request() -> LaunchRequest {
    LaunchRequest {
        agent: AgentId::Claude,
        env: EnvId::Cloud,
        folder: PATH.into(),
        repo: Some(RepoRef {
            owner: "jane-doe".into(),
            name: "secret-project".into(),
        }),
        options: LaunchOptions {
            model: "my-private-finetune".into(),
            effort: "high".into(),
            permission: PermissionId::Auto,
            extra_args: format!("--add-dir {PATH} --api-key={TOKEN} --verbose"),
        },
        session: SessionMode::New,
        ports: vec!["127.0.0.1:3000:3000".into(), "8080:80".into()],
        profile: Some("work".into()),
        keep_agent_model: false,
        docker_socket: false,
        cloud: Some(CloudStart {
            prompt: PROMPT.into(),
            environment: Some(CLOUD_ENV.into()),
        }),
        dev_drive: None,
    }
}

fn plan(start: StartFacts) -> LaunchPlan {
    LaunchPlan {
        program: r"C:\Users\jane.doe\AppData\Local\Microsoft\WindowsApps\wt.exe".into(),
        args: vec![PATH.into(), PROMPT.into()],
        cwd: PATH.into(),
        title: "secret-project".into(),
        terminal: TerminalId::WindowsTerminal,
        start,
    }
}

#[test]
fn a_reason_masks_quoted_values_paths_repositories_and_logins() {
    let cases = [
        (
            "Profilname „Jane privat“ für Claude Code ist doppelt vergeben.",
            "Profilname „<v>“ für Claude Code ist doppelt vergeben.",
        ),
        (
            "Der Ordner gehört nicht zu jane-doe/secret-project.",
            "Der Ordner gehört nicht zu <v>.",
        ),
        (
            "Das gh-Token gehört nicht zu janedoe. Lokale Anmeldung erneut prüfen.",
            "Das gh-Token gehört nicht zu <v>. Lokale Anmeldung erneut prüfen.",
        ),
        (
            r"Ordner C:\Users\jane.doe\x fehlt, Mail an jane@example.com",
            "Ordner <v>",
        ),
        ("Mail an jane@example.com fehlt.", "Mail an <v> fehlt."),
        ("Ordner nicht gefunden.", "Ordner nicht gefunden."),
        ("Name „offen", "Name „<v>"),
    ];
    for (error, expected) in cases {
        assert_eq!(reason(error), expected);
    }
}

#[test]
fn an_argv_shape_keeps_only_traygents_own_flags_and_masks_every_value() {
    let argv: Vec<String> = [
        "--model",
        "sonnet",
        "--permission-mode",
        "auto",
        "--add-dir",
        PATH,
        &format!("--api-key={TOKEN}"),
        "-c",
        "resume",
        "--cloud",
        PROMPT,
        r"-C:\Users\jane.doe",
        "---triple",
        "-1",
    ]
    .iter()
    .map(|arg| arg.to_string())
    .collect();
    let shape = argv_shape(&argv, 0);
    assert_eq!(
        shape,
        "--model <v> --permission-mode <v> <v> <v> <v> -c <v> --cloud <v> <v> <v> <v>"
    );
    assert_clean(&shape, &[PATH, TOKEN, PROMPT, "sonnet", "jane", "add-dir"]);
    assert_eq!(argv_shape(&[], 3), "");
}

#[test]
fn an_ipc_success_is_debug_and_a_failure_is_info_with_its_masked_reason() {
    assert_eq!(
        ipc("snapshot", Ok(()), MS, false),
        (Level::Debug, "ipc snapshot -> ok 42ms".into())
    );
    let (level, line) = ipc(
        "save_settings",
        Err("Profil-ID „jane“ für Claude Code ist doppelt vergeben."),
        MS,
        false,
    );
    assert_eq!(level, Level::Info);
    assert_eq!(
        line,
        "ipc save_settings -> failed 42ms reason=Profil-ID „<v>“ für Claude Code ist doppelt vergeben."
    );
    // A command with its own failure line writes no second reason.
    assert_eq!(
        ipc("launch_session", Err("Ordner nicht gefunden."), MS, true),
        (Level::Debug, "ipc launch_session -> failed 42ms".into())
    );
}

#[test]
fn a_session_start_logs_its_shape_but_no_prompt_path_repo_model_or_argument() {
    let request = request();
    let start = StartFacts {
        clone: true,
        shim: true,
        flags: "--model <v> --cloud <v>".into(),
    };
    let plan = plan(start);
    let line = session_start(&request, Some(&plan), Ok(()));
    assert_eq!(
        line,
        format!(
            "session start: agent=claude env=cloud session=new model=custom effort=high \
             profile=work terminal=windowsTerminal repo=yes clone=yes prompt={} cloudEnv=yes \
             args=4 ports=2 shim=yes -> ok",
            PROMPT.chars().count()
        )
    );
    let forbidden = [
        PATH,
        PROMPT,
        TOKEN,
        CLOUD_ENV,
        "jane",
        "secret-project",
        "my-private-finetune",
        "3000",
    ];
    assert_clean(&line, &forbidden);
    assert_clean(&session_argv(request.agent, request.env, &plan), &forbidden);
}

#[test]
fn a_start_that_failed_before_its_plan_reads_unknown_facts_and_the_masked_reason() {
    let request = LaunchRequest {
        options: LaunchOptions {
            model: "opus".into(),
            ..LaunchOptions::default()
        },
        env: EnvId::Local,
        repo: None,
        cloud: None,
        ports: Vec::new(),
        profile: Some("  ".into()),
        ..request()
    };
    let line = session_start(
        &request,
        None,
        Err("Der Ordner gehört nicht zu jane-doe/secret-project."),
    );
    assert_eq!(
        line,
        "session start: agent=claude env=local session=new model=opus effort=default \
         profile=default terminal=? repo=no clone=? prompt=0 cloudEnv=no args=0 ports=0 \
         shim=? -> failed reason=Der Ordner gehört nicht zu <v>."
    );
    let kept = LaunchRequest {
        keep_agent_model: true,
        profile: Some("Jane Doe".into()),
        ..request
    };
    let line = session_start(&kept, None, Ok(()));
    assert!(line.contains("model=agent"), "{line}");
    assert!(line.contains("profile=<invalid>"), "{line}");
    assert_clean(&line, &["Jane"]);
}

#[test]
fn an_argv_line_without_flags_says_none() {
    let line = session_argv(AgentId::Codex, EnvId::Local, &plan(StartFacts::default()));
    assert_eq!(line, "session argv: agent=codex env=local flags=none");
}

fn status(agent: AgentId, state: ProbeState, version: Option<&str>) -> AgentStatus {
    AgentStatus {
        agent,
        env: EnvId::Local,
        state,
        version: version.map(str::to_string),
        path: Some(format!(r"{PATH}\{}.exe", agent.id())),
        detail: Some("Hinweis".into()),
    }
}

#[test]
fn a_detection_logs_state_version_and_install_kind_but_no_path() {
    let clis = PerAgent::<Option<Candidate>> {
        claude: Some(Candidate {
            path: format!(r"{PATH}\claude.exe"),
            shim: false,
        }),
        codex: Some(Candidate {
            path: format!(r"{PATH}\codex.cmd"),
            shim: true,
        }),
        ..Default::default()
    };
    let found = Detection {
        agents: vec![
            status(AgentId::Claude, ProbeState::Ready, Some("2.1.3")),
            status(AgentId::Codex, ProbeState::Ready, Some("0.40.0 C:\\x")),
            status(AgentId::Opencode, ProbeState::Missing, None),
            AgentStatus {
                env: EnvId::Docker,
                ..status(AgentId::Antigravity, ProbeState::Ready, Some("9.9.9"))
            },
        ],
        environments: vec![EnvStatus {
            env: EnvId::Docker,
            state: ProbeState::Ready,
            version: Some("27.3.1".into()),
            detail: None,
        }],
        clis,
        docker: Some(format!(r"{PATH}\docker.exe")),
        antigravity_models: None,
        checked_at: "2026-12-13T10:00:00Z".into(),
    };
    let line = detection(Some(&found));
    assert_eq!(
        line,
        "detection: claude=found(2.1.3,exe) opencode=missing codex=found(0.40.0,shim) \
         antigravity=unknown docker=ready(27.3.1)"
    );
    assert_clean(&line, &[PATH, "jane", "Hinweis", r"\"]);
    assert_eq!(super::detection(None), "detection: failed");
}

#[test]
fn a_settings_save_names_the_changed_fields_without_their_values() {
    let before = AppSettings::default();
    let mut after = before.clone();
    assert_eq!(
        settings_saved(&before, &after),
        "settings saved: changed=none"
    );
    after.agents.claude.extra_args = format!("--api-key={TOKEN} --add-dir {PATH}");
    after.shared_window = !before.shared_window;
    after.github.clone_root = PATH.into();
    let line = settings_saved(&before, &after);
    assert_eq!(line, "settings saved: changed=agents,github,sharedWindow");
    assert_clean(&line, &[PATH, TOKEN, "jane"]);
}

#[test]
fn row_edits_and_listings_log_outcome_and_count_only() {
    assert_eq!(recent_edit("remove", Ok(())), "recent remove -> ok");
    let line = recent_edit("update", Err(r"Ordner C:\Users\jane.doe fehlt."));
    assert_eq!(line, "recent update -> failed reason=Ordner <v>.");
    assert_eq!(
        github_listing(Ok(12), true, MS),
        "github repos -> ok count=12 42ms"
    );
    assert_eq!(
        github_listing(Ok(12), false, MS),
        "github repos -> superseded 42ms"
    );
    let line = github_listing(Err("Das gh-Token gehört nicht zu janedoe."), true, MS);
    assert_eq!(
        line,
        "github repos -> failed 42ms reason=Das gh-Token gehört nicht zu <v>."
    );
    assert_eq!(popup(true, "tray"), "popup show cause=tray");
    assert_eq!(popup(false, "blur"), "popup hide cause=blur");
}

#[test]
fn the_start_line_carries_the_language_the_windows_build_and_the_autostart_flag() {
    let os = OsVersion {
        build: "26100.2894".into(),
        release: "24H2".into(),
    };
    assert_eq!(
        started("0.9.0", Level::Info, Lang::De, Some(&os), true),
        "traygent 0.9.0 started, log level=info lang=de os=windows build=26100.2894 release=24H2 autostart=yes"
    );
    let odd = OsVersion {
        build: format!("{PATH} 1"),
        release: String::new(),
    };
    let line = started("0.9.0", Level::Debug, Lang::En, Some(&odd), false);
    assert_clean(&line, &[PATH, r"\", "jane", " 1 "]);
    assert!(line.ends_with("release=? autostart=no"), "{line}");
    assert_eq!(
        started("0.9.0", Level::Info, Lang::En, None, false),
        "traygent 0.9.0 started, log level=info lang=en os=unknown autostart=no"
    );
}

mod english;
mod masking;
