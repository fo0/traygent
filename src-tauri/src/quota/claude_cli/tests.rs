use super::*;
use crate::models::QuotaMetric;
use chrono::{FixedOffset, NaiveDateTime};
use serde_json::json;
use std::sync::Mutex;

const SUBSCRIPTION: &str = include_str!("../../../../fixtures/claude-usage/subscription.txt");

/// Answers every run with `end` and records the plans it was given.
struct Fake {
    end: CliEnd,
    runs: Mutex<Vec<(HiddenLogin, Duration)>>,
}

impl Fake {
    fn new(end: CliEnd) -> Self {
        Self {
            end,
            runs: Mutex::new(Vec::new()),
        }
    }
}

impl CliRunner for Fake {
    fn run(&self, plan: &HiddenLogin, limit: Duration) -> CliEnd {
        self.runs.lock().unwrap().push((plan.clone(), limit));
        self.end.clone()
    }
}

fn plan() -> HiddenLogin {
    HiddenLogin {
        program: r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe".into(),
        args: vec!["-NoLogo".into()],
        cwd: r"C:\Users\max\AppData\Roaming\io.github.fo0.traygent".into(),
    }
}

fn now() -> DateTime<FixedOffset> {
    let at = NaiveDateTime::parse_from_str("2026-11-27 18:00", "%Y-%m-%d %H:%M").unwrap();
    let zone = FixedOffset::east_opt(3600).unwrap();
    zone.from_local_datetime(&at).unwrap()
}

fn printed(result: &str) -> Vec<u8> {
    json!({
        "type": "result", "is_error": false, "num_turns": 0, "result": result,
        "local_command": "usage"
    })
    .to_string()
    .into_bytes()
}

fn exited(code: i32, stdout: Vec<u8>) -> CliEnd {
    CliEnd::Exited {
        code: Some(code),
        stdout,
    }
}

#[test]
fn a_good_run_gives_the_windows_once_within_the_limit() {
    let fake = Fake::new(exited(0, printed(SUBSCRIPTION)));
    let quota = read(
        AgentId::Claude,
        &fake,
        "team",
        &CliRead::new(plan()),
        &now(),
    );
    assert_eq!(quota.detail, None);
    assert_eq!(quota.retry_after_secs, None);
    assert_eq!(quota.windows[&QuotaMetric::Week].used, 40.0);
    assert_eq!(quota.windows[&QuotaMetric::Fable].used, 25.0);
    assert_eq!(*fake.runs.lock().unwrap(), [(plan(), READ_LIMIT)]);

    let agy_sub = include_bytes!("../../../../fixtures/antigravity-usage/subscription.json");
    let fake_agy = Fake::new(exited(0, agy_sub.to_vec()));
    let agy_quota = read(
        AgentId::Antigravity,
        &fake_agy,
        "default",
        &CliRead::new(plan()),
        &now(),
    );
    assert_eq!(agy_quota.detail, None);
    assert_eq!(agy_quota.windows[&QuotaMetric::Week].used, 12.3);
    assert_eq!(agy_quota.windows[&QuotaMetric::Session].used, 25.7);
    assert_eq!(agy_quota.windows[&QuotaMetric::PartnerWeek].used, 0.0);
    assert_eq!(agy_quota.windows[&QuotaMetric::Partner].used, 0.0);
}

#[test]
fn every_failed_run_has_its_german_reason_and_no_retry_wait() {
    for (end, reason) in [
        (CliEnd::TimedOut, TIMED_OUT),
        (CliEnd::NotStarted, NOT_STARTED),
        (exited(1, printed(SUBSCRIPTION)), FAILED),
        (
            CliEnd::Exited {
                code: None,
                stdout: Vec::new(),
            },
            FAILED,
        ),
        // Oversized output is no `/usage` answer, even when it would parse.
        (
            exited(0, {
                let mut big = printed(SUBSCRIPTION);
                big.resize(MAX_OUTPUT + 1, b' ');
                big
            }),
            claude_usage::UNREADABLE,
        ),
        (exited(0, b"not json".to_vec()), claude_usage::UNREADABLE),
        (
            exited(0, br#"{"is_error":true,"result":"x"}"#.to_vec()),
            claude_usage::CLI_ERROR,
        ),
        (
            exited(0, printed("Estimated cost: $0.0000")),
            claude_usage::NO_SUBSCRIPTION,
        ),
    ] {
        let quota = read(
            AgentId::Claude,
            &Fake::new(end.clone()),
            "default",
            &CliRead::new(plan()),
            &now(),
        );
        assert_eq!(quota, AgentQuota::unavailable(reason), "{end:?}");
    }
    // Exactly the cap still counts.
    let mut full = printed(SUBSCRIPTION);
    full.resize(MAX_OUTPUT, b' ');
    let quota = answer(AgentId::Claude, &exited(0, full), &now());
    assert_eq!(quota.windows.len(), 2);
}

#[test]
fn the_log_names_the_exit_the_windows_and_never_the_output() {
    let took = Duration::from_millis(1500);
    let good = exited(0, printed(SUBSCRIPTION));
    let quota = answer(AgentId::Claude, &good, &now());
    let (debug, info) = lines(AgentId::Claude, "team", &good, &quota, took);
    assert_eq!(
        debug,
        "quota claude profile=team -> cli exit=0 1500ms windows=2 week=40 fable=25"
    );
    assert_eq!(info, None);
    for (end, exit) in [
        (CliEnd::TimedOut, "timeout"),
        (CliEnd::NotStarted, "not-started"),
        (exited(3, Vec::new()), "3"),
        (
            CliEnd::Exited {
                code: None,
                stdout: Vec::new(),
            },
            "signal",
        ),
    ] {
        let quota = answer(AgentId::Claude, &end, &now());
        let (debug, info) = lines(AgentId::Claude, "default", &end, &quota, took);
        assert_eq!(
            debug,
            format!("quota claude profile=default -> cli exit={exit} 1500ms windows=0")
        );
        let reason = quota.detail.unwrap();
        assert_eq!(
            info,
            Some(format!(
                "quota claude profile=default failed: cli exit={exit} reason={reason}"
            ))
        );
    }
    // No subscription is a lasting state: the debug line names it, the info level stays quiet.
    let api_key = exited(0, printed("Estimated cost: $0.0000"));
    let quota = answer(AgentId::Claude, &api_key, &now());
    let (debug, info) = lines(AgentId::Claude, "default", &api_key, &quota, took);
    assert_eq!(
        debug,
        format!(
            "quota claude profile=default -> cli exit=0 1500ms windows=0 reason={}",
            claude_usage::NO_SUBSCRIPTION
        )
    );
    assert_eq!(info, None);
    let private = exited(0, printed("Top skills: /private-skill 1%"));
    let quota = answer(AgentId::Claude, &private, &now());
    let (debug, info) = lines(AgentId::Claude, "default", &private, &quota, took);
    assert!(!format!("{debug}{info:?}").contains("private"));
}

#[test]
fn a_counted_read_holds_the_update_until_it_is_dropped() {
    // Other tests may hold reads meanwhile; this one only waits for its own.
    let read = CliRead::new(plan());
    assert!(!wait_for_cli_reads(Duration::from_millis(60)));
    let released = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        drop(read);
    });
    assert!(wait_for_cli_reads(Duration::from_secs(10)));
    released.join().unwrap();
}

#[cfg(unix)]
#[test]
fn the_process_runner_captures_stdout_caps_it_and_ends_a_late_one() {
    let shell = |script: &str| HiddenLogin {
        program: "/bin/sh".into(),
        args: vec!["-c".into(), script.into()],
        cwd: "/".into(),
    };
    let end = ProcessCliRunner.run(
        &shell("printf '{\"result\":\"ok\"}'; echo oops >&2"),
        READ_LIMIT,
    );
    assert_eq!(
        end,
        CliEnd::Exited {
            code: Some(0),
            stdout: br#"{"result":"ok"}"#.to_vec()
        }
    );
    let end = ProcessCliRunner.run(&shell("head -c 70000 /dev/zero; exit 4"), READ_LIMIT);
    let CliEnd::Exited { code, stdout } = end else {
        panic!("{end:?}");
    };
    assert_eq!((code, stdout.len()), (Some(4), MAX_OUTPUT + 1));
    let started = Instant::now();
    let end = ProcessCliRunner.run(&shell("sleep 5"), Duration::from_millis(200));
    assert_eq!(end, CliEnd::TimedOut);
    assert!(started.elapsed() < Duration::from_secs(4));
    // A grandchild that keeps the pipe open after the shell exited: what came counts.
    let started = Instant::now();
    let end = ProcessCliRunner.run(
        &shell("printf '{\"result\":\"ok\"}'; (sleep 3) & exit 0"),
        READ_LIMIT,
    );
    assert_eq!(
        end,
        CliEnd::Exited {
            code: Some(0),
            stdout: br#"{"result":"ok"}"#.to_vec()
        }
    );
    assert!(started.elapsed() < Duration::from_millis(2500));
    let relative = HiddenLogin {
        program: "sh".into(),
        ..shell("true")
    };
    assert_eq!(
        ProcessCliRunner.run(&relative, READ_LIMIT),
        CliEnd::NotStarted
    );
    let missing = HiddenLogin {
        program: "/nonexistent/claude".into(),
        ..shell("true")
    };
    assert_eq!(
        ProcessCliRunner.run(&missing, READ_LIMIT),
        CliEnd::NotStarted
    );
}

#[cfg(unix)]
#[test]
fn the_apps_exit_ends_a_running_read_and_starts_none() {
    let plan = HiddenLogin {
        program: "/bin/sh".into(),
        args: vec!["-c".into(), "sleep 5".into()],
        cwd: "/".into(),
    };
    let exiting = AtomicBool::new(false);
    let started = Instant::now();
    let end = std::thread::scope(|scope| {
        let run = scope.spawn(|| run_process(&plan, &exiting, READ_LIMIT));
        std::thread::sleep(Duration::from_millis(200));
        exiting.store(true, Ordering::SeqCst);
        run.join().unwrap()
    });
    assert_eq!(end, CliEnd::TimedOut);
    assert!(started.elapsed() < Duration::from_secs(4));
    // Once the app exits nothing starts.
    assert_eq!(run_process(&plan, &exiting, READ_LIMIT), CliEnd::NotStarted);
}

#[test]
fn an_english_read_gives_english_reasons_and_keeps_a_lasting_state_quiet() {
    crate::i18n::testing::english(|| {
        let quota = answer(AgentId::Claude, &CliEnd::TimedOut, &now());
        assert_eq!(
            quota.detail.as_deref(),
            Some("The Claude Code CLI did not answer in time.")
        );
        let quota = answer(AgentId::Antigravity, &CliEnd::NotStarted, &now());
        assert_eq!(
            quota.detail.as_deref(),
            Some("The Antigravity CLI could not be started.")
        );
        let api_key = exited(0, printed("Estimated cost: $0.0000"));
        let quota = answer(AgentId::Claude, &api_key, &now());
        let took = Duration::from_millis(1500);
        let (debug, info) = lines(AgentId::Claude, "default", &api_key, &quota, took);
        assert!(debug.ends_with(
            "reason=The Claude Code CLI reports no subscription quota for this sign-in."
        ));
        assert_eq!(info, None);
    });
}

#[test]
fn a_lasting_state_stays_quiet_when_the_language_changed_since_the_read() {
    let api_key = exited(0, printed("Estimated cost: $0.0000"));
    let quota = crate::i18n::testing::with_lang(crate::i18n::Lang::En, || {
        answer(AgentId::Claude, &api_key, &now())
    });
    // Rendered in English, judged while German is current: still no failure line.
    let took = Duration::from_millis(1500);
    let (debug, info) = lines(AgentId::Claude, "default", &api_key, &quota, took);
    assert!(debug
        .ends_with("reason=The Claude Code CLI reports no subscription quota for this sign-in."));
    assert_eq!(info, None);
}

/// A read whose shell leaves an orphan behind: its parent exits at once, and the process keeps
/// `held.txt` open for a minute, and stdout unless `orphan.cmd` sends that elsewhere.
#[cfg(windows)]
mod orphans {
    use super::*;
    use crate::testing::TempDir;

    /// `cmd.exe` running `shell`; `orphan.cmd` in the same folder starts the orphan, whose own
    /// output goes to `output`.
    fn read_of(dir: &TempDir, shell: &str, output: &str) -> HiddenLogin {
        let file = |name: &str, line: &str| {
            std::fs::write(dir.0.join(name), format!("@{line}\r\n")).unwrap();
        };
        file("shell.cmd", shell);
        file(
            "orphan.cmd",
            &format!("start /b cmd /d /c hold.cmd{output}"),
        );
        file("hold.cmd", "ping -n 60 127.0.0.1 >held.txt");
        let root = std::env::var("SystemRoot").unwrap();
        HiddenLogin {
            program: format!(r"{root}\System32\cmd.exe"),
            args: ["/d", "/c", "shell.cmd"].map(String::from).to_vec(),
            cwd: dir.0.to_str().unwrap().into(),
        }
    }

    /// Windows refuses to delete a file the orphan still writes to.
    fn assert_no_orphan(dir: &TempDir) {
        let held = dir.0.join("held.txt");
        let deadline = Instant::now() + Duration::from_secs(5);
        while let Err(error) = std::fs::remove_file(&held) {
            assert_ne!(error.kind(), std::io::ErrorKind::NotFound, "never started");
            assert!(Instant::now() < deadline, "the orphan still runs: {error}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The shell gives the orphan a second to open its file and exits with 9 when it can delete
    /// that file: then nothing holds it, and its later removal would prove nothing.
    const EXITS_BEFORE_IT: &str = "call orphan.cmd\r\n@ping -n 2 127.0.0.1 >nul\r\n\
        @del held.txt 2>nul\r\n@if not exist held.txt exit 9\r\n@exit 0";

    #[test]
    fn one_that_outlives_the_shell_ends_with_the_read() {
        for (name, output) in [("holds-stdout", ""), ("silent", " >nul 2>nul")] {
            let dir = TempDir::new(&format!("quota-orphan-{name}"));
            let plan = read_of(&dir, EXITS_BEFORE_IT, output);
            let end = run_process(&plan, &AtomicBool::new(false), READ_LIMIT);
            let exited = matches!(end, CliEnd::Exited { code: Some(0), .. });
            assert!(exited, "{name}: {end:?}");
            assert_no_orphan(&dir);
        }
    }

    #[test]
    fn one_whose_parent_is_gone_ends_with_a_late_read() {
        let dir = TempDir::new("quota-orphan-late");
        let plan = read_of(
            &dir,
            "cmd /d /c orphan.cmd\r\n@ping -n 60 127.0.0.1 >nul",
            "",
        );
        let end = run_process(&plan, &AtomicBool::new(false), Duration::from_secs(5));
        assert_eq!(end, CliEnd::TimedOut);
        assert_no_orphan(&dir);
    }
}
