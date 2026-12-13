use super::*;
use crate::launch::tests::decode_command;
use crate::testing::{windows_host, FakeFs};
use std::collections::HashMap;
use std::sync::Mutex;

const POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const CLAUDE: &str = r"C:\Users\max\.local\bin\claude.exe";
const CODEX: &str = r"C:\Users\max\AppData\Roaming\npm\codex.cmd";

/// Replies per `<program> <args…>`, consumed in order (the last one repeats); anything
/// else fails like a crashing process.
#[derive(Default)]
struct FakeRunner {
    replies: Mutex<HashMap<String, Vec<Result<RunOutput, RunError>>>>,
    calls: Mutex<Vec<String>>,
}

use crate::detect::RunOutput;

impl FakeRunner {
    fn result(self, call: &str, result: Result<RunOutput, RunError>) -> Self {
        let mut replies = self.replies.lock().unwrap();
        replies.entry(call.into()).or_default().push(result);
        drop(replies);
        self
    }
    fn reply(self, call: &str, stdout: &str) -> Self {
        let output = RunOutput {
            success: true,
            stdout: stdout.into(),
        };
        self.result(call, Ok(output))
    }
    fn exit_failure(self, call: &str) -> Self {
        self.result(call, Ok(RunOutput::default()))
    }
    /// The process list answers with these lines.
    fn processes(self, stdout: &str) -> Self {
        self.reply(&list_call(), stdout)
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Runner for FakeRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, RunError> {
        let call = format!("{program} {}", args.join(" "));
        self.calls.lock().unwrap().push(call.clone());
        let mut replies = self.replies.lock().unwrap();
        match replies.get_mut(&call) {
            Some(list) if list.len() > 1 => list.remove(0),
            Some(list) => list[0].clone(),
            None => Err(RunError::Failed),
        }
    }
}

fn list_call() -> String {
    format!("{POWERSHELL} {}", list_args().join(" "))
}

fn cli(path: &str) -> Candidate {
    Candidate {
        path: path.into(),
        shim: path.ends_with(".cmd"),
    }
}

fn clock() -> DateTime<Utc> {
    "2026-11-10T08:00:00Z".parse().unwrap()
}

fn used(stdout: &str) -> [bool; 4] {
    AgentId::ALL.map(|agent| held(stdout, agent).is_some())
}

/// What holds the agent's CLI with this process list.
fn held(stdout: &str, agent: AgentId) -> Option<String> {
    let runner = FakeRunner::default().processes(stdout);
    in_use(&windows_host(), &runner, CODEX).get(agent).clone()
}

/// `update_agent` / `run_agent` with one runner in every role.
fn run(agent: AgentId, path: &str, runner: &FakeRunner) -> AgentUpdateStatus {
    let runners = Runners {
        list: runner,
        probe: runner,
        update: runner,
    };
    let fs = FakeFs::with(&[path]);
    run_agent(agent, &cli(path), &windows_host(), &fs, &runners, &clock)
}

#[test]
fn the_process_list_is_an_encoded_powershell_script_without_double_quotes() {
    let args = list_args();
    assert_eq!(
        args[..3],
        ["-NoProfile", "-NonInteractive", "-EncodedCommand"]
    );
    let script = decode_command(&args[3]);
    assert_eq!(script, LIST_SCRIPT);
    assert!(!script.contains('"'));
    assert!(script.contains("Get-CimInstance Win32_Process"));
    assert!(script.trim_end().ends_with(&format!("'{END_MARKER}'")));
}

#[test]
fn update_commands_are_the_catalog_ones() {
    for entry in crate::catalog::catalog() {
        let command = entry.install.update.expect("an update command");
        let args = update_args(entry.id);
        assert_eq!(args.len(), 1);
        assert!(command.ends_with(&format!(" {}", args[0])), "{command}");
    }
}

#[test]
fn a_running_cli_binary_marks_only_its_agent() {
    assert_eq!(used("traygent-end\n"), [false, false, false, false]);
    assert_eq!(
        used("exe claude.exe\r\ntraygent-end\r\n"),
        [true, false, false, false]
    );
    assert_eq!(
        used("exe opencode.exe\ntraygent-end\n"),
        [false, true, false, false]
    );
    assert_eq!(
        used("exe opencode2.exe\ntraygent-end\n"),
        [false, true, false, false]
    );
    assert_eq!(
        used("exe codex.exe\ntraygent-end\n"),
        [false, false, true, false]
    );
    assert_eq!(
        used("exe agy.exe\ntraygent-end\n"),
        [false, false, false, true]
    );
    assert!(LIST_SCRIPT.contains("'^(claude|opencode2?|codex|agy)\\.exe$'"));
    // Shims of the Antigravity desktop app never reach the list: only `.exe` images count.
    assert_eq!(read_line("exe agy.cmd", CODEX), None);
}

#[test]
fn a_node_shim_naming_the_package_marks_only_its_agent() {
    assert_eq!(
        used("pkg claude-code\ntraygent-end\n"),
        [true, false, false, false]
    );
    assert_eq!(
        used("pkg @opencode\ntraygent-end\n"),
        [false, true, false, false]
    );
    assert_eq!(
        used("pkg opencode-ai\ntraygent-end\n"),
        [false, true, false, false]
    );
    assert_eq!(
        used("pkg @openai\\codex\ntraygent-end\n"),
        [false, false, true, false]
    );
    assert_eq!(
        used("pkg @openai/codex\ntraygent-end\n"),
        [false, false, true, false]
    );
    assert_eq!(
        used("pkg codex.js\ntraygent-end\n"),
        [false, false, true, false]
    );
    assert_eq!(
        used("exe claude.exe\npkg codex.js\n\ntraygent-end\n"),
        [true, false, true, false]
    );
}

#[test]
fn an_unreadable_process_list_counts_every_agent_as_in_use() {
    let all = [true, true, true, true];
    // No end marker: cut output or a script that stopped.
    assert_eq!(used(""), all);
    assert_eq!(used("exe claude.exe\n"), all);
    assert_eq!(used("traygent-end\nexe claude.exe\n"), all);
    // A line the script never prints.
    assert_eq!(used("Get-CimInstance : Access denied\ntraygent-end\n"), all);
    let host = windows_host();
    let flags = |runner: &FakeRunner| {
        AgentId::ALL.map(|agent| {
            in_use(&host, runner, CODEX).get(agent).as_deref() == Some(LIST_UNREADABLE.get())
        })
    };
    assert_eq!(flags(&FakeRunner::default()), all);
    for error in [RunError::Missing, RunError::Timeout, RunError::Failed] {
        let runner = FakeRunner::default().result(&list_call(), Err(error));
        assert_eq!(flags(&runner), all, "{error:?}");
    }
    let failed = RunOutput {
        success: false,
        stdout: "traygent-end\n".into(),
    };
    let runner = FakeRunner::default().result(&list_call(), Ok(failed));
    assert_eq!(flags(&runner), all);
    // No Windows process list on another host: unknown, so in use; nothing is run.
    let runner = FakeRunner::default().processes("traygent-end\n");
    let other = Host::default();
    assert_eq!(
        AgentId::ALL.map(|agent| in_use(&other, &runner, CODEX).get(agent).is_some()),
        all
    );
    assert!(runner.calls().is_empty());
}

#[test]
fn a_node_process_with_an_unreadable_command_line_counts_for_every_agent() {
    assert!(LIST_SCRIPT.contains("IsNullOrWhiteSpace($line)) { 'pkg unknown' }"));
    assert_eq!(read_line("pkg unknown", CODEX), Some(Line::Unknown));
    assert_eq!(
        used("pkg unknown\ntraygent-end\n"),
        [true, true, true, true]
    );
    assert_eq!(
        used("exe claude.exe\npkg unknown\ntraygent-end\n"),
        [true, true, true, true]
    );
    // A process that is known keeps its name; the others get the reason.
    let list = "exe claude.exe\npkg unknown\ntraygent-end\n";
    assert_eq!(held(list, AgentId::Claude).as_deref(), Some("claude.exe"));
    assert_eq!(
        held(list, AgentId::Codex).as_deref(),
        Some(PROCESS_UNREADABLE.get())
    );
}

#[test]
fn a_binary_another_program_bundles_does_not_hold_the_cli() {
    let bundles = [
        r"exe claude.exe C:\Users\max\AppData\Local\AnthropicClaude\app-1.2.3\claude.exe",
        r"exe claude.exe C:\Program Files\WindowsApps\Claude_1.2.3.0_x64__pzs8sxrjxfjjc\app\Claude.exe",
        r"exe claude.exe c:\users\max\.vscode\extensions\anthropic.claude-code-2.1.330-win32-x64\resources\native-binary\claude.exe",
        r"exe codex.exe C:\Program Files\WindowsApps\OpenAI.Codex_26.1118.0.0_x64__2p2nqsd0c76g0\app\resources\codex.exe",
        r"exe codex.exe C:\Users\max\.vscode\extensions\openai.chatgpt-0.5.44-win32-x64\bin\windows-x86_64\codex.exe",
        r"exe codex.exe C:\Users\Max Muster\.cursor\extensions\OpenAI.ChatGPT-0.5.44\bin\codex.exe",
    ];
    for line in bundles {
        assert_eq!(read_line(line, CODEX), Some(Line::Bundled), "{line}");
    }
    let list = format!("{}\ntraygent-end\n", bundles.join("\n"));
    assert_eq!(used(&list), [false, false, false, false]);
    // The CLI next to a bundled copy still counts, named by its path.
    let cli = r"C:\Users\Max Muster\AppData\Local\Programs\OpenAI\Codex\bin\codex.exe";
    let list = format!("{}\nexe codex.exe {cli}\ntraygent-end\n", bundles[4]);
    assert_eq!(used(&list), [false, false, true, false]);
    assert_eq!(held(&list, AgentId::Codex).as_deref(), Some(cli));
    // Without a readable path nothing says it is a bundle: it counts, named by its image.
    assert_eq!(
        held("exe codex.exe\ntraygent-end\n", AgentId::Codex).as_deref(),
        Some("codex.exe")
    );
    assert_eq!(
        held("pkg codex.js\ntraygent-end\n", AgentId::Codex).as_deref(),
        Some("pkg codex.js")
    );
    // A CR before the line break is no part of the path.
    assert_eq!(
        held(
            "exe codex.exe C:\\x\\codex.exe\r\ntraygent-end\r\n",
            AgentId::Codex
        )
        .as_deref(),
        Some(r"C:\x\codex.exe")
    );
    assert!(LIST_SCRIPT.contains("('exe ' + $name + ' ' + [string]$process.ExecutablePath).Trim()"));
    // The CLI the run updates is never a bundle, and a Store-installed CLI trusts no
    // Store package.
    let package = r"C:\Program Files\WindowsApps\OpenAI.Codex_1.0.0.0_x64__x\codex.exe";
    let line = format!("exe codex.exe {package}");
    assert_eq!(read_line(&line, CODEX), Some(Line::Bundled));
    assert_eq!(
        read_line(&line, &package.to_uppercase()),
        Some(Line::Holds(AgentId::Codex, package))
    );
    let alias = r"C:\Users\max\AppData\Local\Microsoft\WindowsApps\codex.exe";
    assert_eq!(
        read_line(&line, alias),
        Some(Line::Holds(AgentId::Codex, package))
    );
    assert_eq!(read_line(bundles[4], alias), Some(Line::Bundled));
    // An image the script never prints fails closed, whatever its path.
    assert_eq!(
        used("exe other.exe C:\\x\\other.exe\ntraygent-end\n"),
        [true, true, true, true]
    );
}

#[test]
fn an_agent_in_use_is_skipped_without_running_its_update() {
    let runner = FakeRunner::default()
        .processes("exe claude.exe\ntraygent-end\n")
        .reply(&format!("{CLAUDE} --version"), "2.1.317 (Claude Code)")
        .reply(&format!("{CLAUDE} update"), "");
    let status = run(AgentId::Claude, CLAUDE, &runner);
    let skipped = AgentUpdateStatus {
        by: Some("claude.exe".into()),
        ..super::status(AgentId::Claude, AgentUpdateState::InUse, clock())
    };
    assert_eq!(status, skipped);
    assert_eq!(runner.calls(), [list_call()]);
}

#[test]
fn a_running_claude_does_not_block_codex() {
    let runner = FakeRunner::default()
        .processes("exe claude.exe\npkg claude-code\ntraygent-end\n")
        .reply(&format!("{CODEX} --version"), "codex-cli 0.166.0")
        .reply(&format!("{CODEX} --version"), "codex-cli 0.167.0")
        .reply(&format!("{CODEX} update"), "updated");
    let status = run(AgentId::Codex, CODEX, &runner);
    assert_eq!(status.state, AgentUpdateState::Updated);
    assert_eq!(status.from.as_deref(), Some("0.166.0"));
    assert_eq!(status.version.as_deref(), Some("0.167.0"));
    assert_eq!(status.at, "2026-11-10T08:00:00Z");
    assert_eq!(
        runner.calls()[1..],
        [
            format!("{CODEX} --version"),
            format!("{CODEX} update"),
            format!("{CODEX} --version")
        ]
    );
}

#[test]
fn an_unchanged_version_is_current() {
    let runner = FakeRunner::default()
        .processes("traygent-end\n")
        .reply(&format!("{CLAUDE} --version"), "2.1.317 (Claude Code)")
        .reply(&format!("{CLAUDE} update"), "up to date");
    let status = run(AgentId::Claude, CLAUDE, &runner);
    assert_eq!(status.state, AgentUpdateState::Current);
    assert_eq!(status.version.as_deref(), Some("2.1.317"));
    assert_eq!(status.from, None);
    // A version that cannot be read on either side is not an update.
    let runner = FakeRunner::default()
        .processes("traygent-end\n")
        .reply(&format!("{CLAUDE} --version"), "?")
        .reply(&format!("{CLAUDE} --version"), "2.1.317")
        .reply(&format!("{CLAUDE} update"), "");
    let status = run(AgentId::Claude, CLAUDE, &runner);
    assert_eq!(status.state, AgentUpdateState::Current);
    assert_eq!(
        (status.version.as_deref(), status.from),
        (Some("2.1.317"), None)
    );
}

#[test]
fn a_failing_update_command_is_failed() {
    let version = format!("{CLAUDE} --version");
    let update = format!("{CLAUDE} update");
    let base = || {
        FakeRunner::default()
            .processes("traygent-end\n")
            .reply(&version, "2.1.317")
    };
    let cases = [
        base().exit_failure(&update),
        base().result(&update, Err(RunError::Timeout)),
        base().result(&update, Err(RunError::Missing)),
        base(),
    ];
    for runner in cases {
        let status = run(AgentId::Claude, CLAUDE, &runner);
        assert_eq!(
            status,
            super::status(AgentId::Claude, AgentUpdateState::Failed, clock())
        );
    }
}

#[test]
fn opencode_upgrades_and_a_moved_cli_is_resolved_again() {
    let old = r"C:\Users\max\AppData\Roaming\npm\opencode2.cmd";
    let new = r"C:\Users\max\.opencode\bin\opencode.exe";
    let runner = FakeRunner::default()
        .processes("traygent-end\n")
        .reply(&format!("{old} --version"), "opencode v2.2.5")
        .result(&format!("{old} --version"), Err(RunError::Missing))
        .reply(&format!("{old} upgrade"), "")
        .reply(&format!("{new} --version"), "opencode v2.3.0");
    let runners = Runners {
        list: &runner,
        probe: &runner,
        update: &runner,
    };
    let fs = FakeFs::with(&[new]);
    let host = windows_host();
    let status = run_agent(AgentId::Opencode, &cli(old), &host, &fs, &runners, &clock);
    assert_eq!(status.state, AgentUpdateState::Updated);
    assert_eq!(status.from.as_deref(), Some("2.2.5"));
    assert_eq!(status.version.as_deref(), Some("2.3.0"));
}

#[test]
fn the_schedule_waits_for_the_setting_the_start_and_the_interval() {
    let minute = Duration::from_secs(60);
    let hour = 60 * minute;
    // Off: never, whatever the clock says.
    assert!(!due(false, 10 * hour, None));
    assert!(!due(false, 10 * hour, Some(5 * hour)));
    // First run: one startup delay after the app started.
    assert!(!due(true, Duration::ZERO, None));
    assert!(!due(true, STARTUP_DELAY - Duration::from_secs(1), None));
    assert!(due(true, STARTUP_DELAY, None));
    // Then every four hours after the last run ended.
    assert!(!due(true, 5 * hour, Some(Duration::ZERO)));
    assert!(!due(true, 5 * hour, Some(4 * hour - minute)));
    assert!(due(true, 5 * hour, Some(4 * hour)));
    assert!(due(true, 9 * hour, Some(5 * hour)));
}

#[test]
fn each_step_of_a_run_is_one_log_line_without_the_user_path() {
    let at = |state| status(AgentId::Claude, state, clock());
    assert_eq!(
        log_line(&at(AgentUpdateState::Running)),
        "agent update: claude started"
    );
    let updated = AgentUpdateStatus {
        version: Some("2.1.1".into()),
        from: Some("2.1.0".into()),
        ..at(AgentUpdateState::Updated)
    };
    assert_eq!(
        log_line(&updated),
        "agent update: claude updated 2.1.0 -> 2.1.1"
    );
    let current = AgentUpdateStatus {
        version: Some("2.1.1".into()),
        ..at(AgentUpdateState::Current)
    };
    assert_eq!(log_line(&current), "agent update: claude current 2.1.1");
    let held = AgentUpdateStatus {
        by: Some(r"C:\Users\someone\.local\bin\claude.exe".into()),
        ..at(AgentUpdateState::InUse)
    };
    assert_eq!(
        log_line(&held),
        "agent update: claude skipped, in use by claude.exe"
    );
    assert_eq!(
        log_line(&at(AgentUpdateState::Failed)),
        "agent update: claude failed"
    );
    let combined = AgentUpdateStatus {
        version: Some("0.166.0".into()),
        docker: Some(AgentDockerUpdate {
            state: AgentUpdateState::Updated,
            version: Some("0.167.0".into()),
            from: Some("0.166.0".into()),
            by: None,
        }),
        ..status(AgentId::Codex, AgentUpdateState::Current, clock())
    };
    assert_eq!(
        log_line(&combined),
        "agent update: codex current 0.166.0; docker: updated 0.166.0 -> 0.167.0"
    );
    let docker_only = AgentUpdateStatus {
        docker_only: true,
        docker: Some(AgentDockerUpdate {
            state: AgentUpdateState::InUse,
            version: None,
            from: None,
            by: Some(DOCKER_CONTAINER_RUNNING.into()),
        }),
        ..status(AgentId::Codex, AgentUpdateState::InUse, clock())
    };
    assert_eq!(
        log_line(&docker_only),
        "agent update: codex (docker) skipped, in use by Docker-Container läuft"
    );
}

const DOCKER: &str = r"C:\Program Files\Docker\Docker\resources\bin\docker.exe";
const IMAGE: &str = "node:22-bookworm";

fn docker_target() -> DockerTarget {
    DockerTarget {
        docker: DOCKER.into(),
        image: IMAGE.into(),
    }
}

fn docker_ps_call(agent: AgentId) -> String {
    format!("{DOCKER} {}", docker::docker_ps_args(agent).join(" "))
}

fn docker_run_call(agent: AgentId) -> String {
    format!(
        "{DOCKER} {}",
        docker::update_run_args(agent, IMAGE).join(" ")
    )
}

#[test]
fn docker_update_commands_and_mounts_match_each_agent_without_disabling_agy_update() {
    let expected = [
        (
            AgentId::Claude,
            "claude-code-tools:/home/node/.local",
            "/home/node/.local/bin/claude update",
        ),
        (
            AgentId::Opencode,
            "traygent-opencode-bin:/home/node/.opencode",
            "/home/node/.opencode/bin/opencode upgrade",
        ),
        (
            AgentId::Codex,
            "traygent-codex-tools:/home/node/.local",
            "NPM_CONFIG_PREFIX=/home/node/.local npm install -g --include=optional @openai/codex@latest",
        ),
        (
            AgentId::Antigravity,
            "traygent-antigravity-tools:/home/node/.local",
            "/home/node/.local/bin/agy update",
        ),
    ];
    for (agent, mount, cmd) in expected {
        let args = docker::update_run_args(agent, IMAGE);
        assert_eq!(args[0], "run");
        assert!(args.contains(&"--rm".to_string()));
        assert!(args
            .windows(2)
            .any(|w| w == ["--security-opt", "no-new-privileges"]));
        assert!(
            args.windows(2).any(|w| w == ["-v", mount]),
            "{agent:?}: {args:?}"
        );
        assert!(args.windows(2).any(|w| w == ["-e", "HOME=/home/node"]));
        let script = args.last().unwrap();
        assert!(script.contains(cmd), "{agent:?}: {script}");
        assert!(script.contains("TRAYGENT_BEFORE="));
        assert!(script.contains("TRAYGENT_AFTER="));
        assert!(!script.contains("AGY_CLI_DISABLE_AUTO_UPDATE"));
        assert!(!args
            .iter()
            .any(|arg| arg.contains("AGY_CLI_DISABLE_AUTO_UPDATE")));
    }
}

#[test]
fn docker_in_use_fails_closed_and_detects_running_containers() {
    let empty = FakeRunner::default().reply(&docker_ps_call(AgentId::Codex), "\n");
    assert_eq!(docker::docker_in_use(AgentId::Codex, DOCKER, &empty), None);

    let running = FakeRunner::default().reply(
        &docker_ps_call(AgentId::Codex),
        "traygent-codex-demo-12345678-abc\n",
    );
    assert_eq!(
        docker::docker_in_use(AgentId::Codex, DOCKER, &running).as_deref(),
        Some(DOCKER_CONTAINER_RUNNING.get())
    );

    // Fail closed on error, timeout, or non-zero exit.
    for runner in [
        FakeRunner::default().exit_failure(&docker_ps_call(AgentId::Codex)),
        FakeRunner::default().result(&docker_ps_call(AgentId::Codex), Err(RunError::Timeout)),
        FakeRunner::default().result(&docker_ps_call(AgentId::Codex), Err(RunError::Missing)),
    ] {
        assert_eq!(
            docker::docker_in_use(AgentId::Codex, DOCKER, &runner).as_deref(),
            Some(DOCKER_LIST_UNREADABLE.get())
        );
    }
}

#[test]
fn docker_agent_update_reports_updated_current_in_use_and_failed() {
    let target = docker_target();
    let run_with = |runner: &FakeRunner| {
        let runners = Runners {
            list: runner,
            probe: runner,
            update: runner,
        };
        docker::run_docker_agent(AgentId::Codex, &target, &runners)
    };

    // Updated when before and after differ.
    let updated = FakeRunner::default()
        .reply(&docker_ps_call(AgentId::Codex), "")
        .reply(
            &docker_run_call(AgentId::Codex),
            "TRAYGENT_BEFORE=codex-cli 0.165.0\nadded 1 package\nTRAYGENT_AFTER=codex-cli 0.166.0\n",
        );
    assert_eq!(
        run_with(&updated),
        AgentDockerUpdate {
            state: AgentUpdateState::Updated,
            version: Some("0.166.0".into()),
            from: Some("0.165.0".into()),
            by: None,
        }
    );

    // Current when version is unchanged.
    let current = FakeRunner::default()
        .reply(&docker_ps_call(AgentId::Codex), "")
        .reply(
            &docker_run_call(AgentId::Codex),
            "TRAYGENT_BEFORE=codex-cli 0.166.0\nTRAYGENT_AFTER=codex-cli 0.166.0\n",
        );
    assert_eq!(
        run_with(&current),
        AgentDockerUpdate {
            state: AgentUpdateState::Current,
            version: Some("0.166.0".into()),
            from: None,
            by: None,
        }
    );

    // InUse skips `docker run` completely.
    let in_use_runner = FakeRunner::default()
        .reply(&docker_ps_call(AgentId::Codex), "traygent-codex-demo-1\n")
        .reply(&docker_run_call(AgentId::Codex), "");
    assert_eq!(
        run_with(&in_use_runner),
        AgentDockerUpdate {
            state: AgentUpdateState::InUse,
            version: None,
            from: None,
            by: Some(DOCKER_CONTAINER_RUNNING.into()),
        }
    );
    assert_eq!(in_use_runner.calls(), [docker_ps_call(AgentId::Codex)]);

    // Failed on non-zero exit or invalid image.
    let failed = FakeRunner::default()
        .reply(&docker_ps_call(AgentId::Codex), "")
        .exit_failure(&docker_run_call(AgentId::Codex));
    assert_eq!(run_with(&failed).state, AgentUpdateState::Failed);

    let bad_image = DockerTarget {
        docker: DOCKER.into(),
        image: "--privileged".into(),
    };
    let empty_runner = FakeRunner::default().reply(&docker_ps_call(AgentId::Codex), "");
    let runners = Runners {
        list: &empty_runner,
        probe: &empty_runner,
        update: &empty_runner,
    };
    assert_eq!(
        docker::run_docker_agent(AgentId::Codex, &bad_image, &runners).state,
        AgentUpdateState::Failed
    );
    assert_eq!(empty_runner.calls(), [docker_ps_call(AgentId::Codex)]);
}

#[test]
fn run_target_handles_combined_local_and_docker_and_docker_only() {
    let runner = FakeRunner::default()
        .processes("traygent-end\n")
        .reply(&format!("{CODEX} --version"), "codex-cli 0.166.0")
        .reply(&format!("{CODEX} update"), "up to date")
        .reply(&docker_ps_call(AgentId::Codex), "")
        .reply(
            &docker_run_call(AgentId::Codex),
            "TRAYGENT_BEFORE=0.165.0\nTRAYGENT_AFTER=0.166.0\n",
        );
    let runners = Runners {
        list: &runner,
        probe: &runner,
        update: &runner,
    };
    let fs = FakeFs::with(&[CODEX]);
    let host = windows_host();

    let combined = run_target(
        &AgentUpdateTarget {
            agent: AgentId::Codex,
            local: Some(cli(CODEX)),
            docker: Some(docker_target()),
        },
        &host,
        &fs,
        &runners,
        &clock,
    );
    assert_eq!(combined.state, AgentUpdateState::Current);
    assert_eq!(combined.version.as_deref(), Some("0.166.0"));
    assert!(!combined.docker_only);
    assert_eq!(
        combined.docker,
        Some(AgentDockerUpdate {
            state: AgentUpdateState::Updated,
            version: Some("0.166.0".into()),
            from: Some("0.165.0".into()),
            by: None,
        })
    );

    let docker_only = run_target(
        &AgentUpdateTarget {
            agent: AgentId::Codex,
            local: None,
            docker: Some(docker_target()),
        },
        &host,
        &fs,
        &runners,
        &clock,
    );
    assert!(docker_only.docker_only);
    assert_eq!(docker_only.state, AgentUpdateState::Updated);
    assert_eq!(docker_only.version, None);
    assert_eq!(
        docker_only.docker,
        Some(AgentDockerUpdate {
            state: AgentUpdateState::Updated,
            version: Some("0.166.0".into()),
            from: Some("0.165.0".into()),
            by: None,
        })
    );
}

mod english;
