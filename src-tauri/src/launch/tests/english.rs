//! The launch builder, the detection and the catalog in English (ADR-0019) — the production
//! default; every other test pins German.
use super::*;
use crate::i18n::testing::with_lang;
use crate::i18n::Lang;
use crate::models::{CloudStart, RepoRef};

const GIT: &str = r"C:\Program Files\Git\cmd\git.exe";

fn en<T>(test: impl FnOnce() -> T) -> T {
    with_lang(Lang::En, test)
}

/// Every text a PowerShell script prints after `[traygent]`, one per single-quoted literal:
/// the text up to the closing quote, which must not be doubled — a doubled quote is an
/// apostrophe `ps_literal` escaped (ADR-0003).
fn ps_texts(script: &str) -> Vec<String> {
    let mut texts = Vec::new();
    let mut rest = script;
    while let Some(at) = rest.find("'[traygent]") {
        let body = &rest[at + 1..];
        let end = body.find('\'').expect("closed literal");
        assert_ne!(body[end + 1..].chars().next(), Some('\''), "{body}");
        texts.push(body[..end].to_string());
        rest = &body[end + 1..];
    }
    texts
}

/// Every `echo '…'` text of a bash script: its literal ends where the line's statement goes
/// on, never inside a word (an apostrophe would close it early).
fn echo_texts(script: &str) -> Vec<String> {
    let mut texts = Vec::new();
    for line in script.lines() {
        let mut rest = line;
        while let Some(at) = rest.find("echo '") {
            let body = &rest[at + 6..];
            let end = body.find('\'').expect("closed literal");
            let after = body[end + 1..].chars().next();
            assert!(matches!(after, None | Some(';' | ' ')), "{line}");
            texts.push(body[..end].to_string());
            rest = &body[end + 1..];
        }
    }
    texts
}

fn assert_plain(text: &str) {
    assert!(!text.contains(['"', '\'', '\u{2019}']), "{text}");
    assert!(text.is_ascii(), "English, without umlauts: {text}");
}

#[test]
fn the_catalog_reads_english() {
    let catalog = en(crate::catalog::catalog);
    let claude = &catalog[0];
    assert_eq!(claude.models[0].label, "Default");
    assert_eq!(
        claude.models[0].hint.as_deref(),
        Some("Without --model: the account default")
    );
    let labels: Vec<_> = claude
        .permissions
        .iter()
        .map(|p| p.label.as_str())
        .collect();
    assert_eq!(labels, ["Ask", "Auto", "Bypass"]);
    assert_eq!(claude.permissions[2].hint, "Skips every prompt");
    let efforts: Vec<_> = claude.efforts.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(
        efforts,
        ["Default", "Low", "Medium", "High", "Very high", "Maximum"]
    );
    assert_eq!(
        claude.install.requires.as_deref(),
        Some("Git for Windows recommended")
    );
    for entry in &catalog {
        for text in entry
            .models
            .iter()
            .chain(&entry.efforts)
            .flat_map(|choice| [Some(&choice.label), choice.hint.as_ref()])
            .flatten()
            .chain(entry.permissions.iter().flat_map(|p| [&p.label, &p.hint]))
            .chain(&entry.install.requires)
        {
            assert!(text.is_ascii(), "{:?}: {text}", entry.id);
        }
    }
    // The tests' own language stays German.
    assert_eq!(
        crate::catalog::entry(AgentId::Claude).models[0].label,
        "Standard"
    );
}

#[test]
fn launch_refusals_read_english() {
    en(|| {
        let settings = console();
        let local = request(AgentId::Claude, EnvId::Local, r"C:\Code\demo");
        assert_eq!(
            plan(&local, &settings, &resolved(None)),
            Err("Claude Code is not installed.".into())
        );
        let cli = Some((r"claude.exe", false));
        assert_eq!(
            plan(&local, &settings, &resolved(cli)),
            Err("The path to Claude Code is not an absolute Windows path.".into())
        );
        let mut wrong = request(AgentId::Opencode, EnvId::Cloud, r"C:\Code\demo");
        assert_eq!(
            plan(&wrong, &settings, &resolved(None)),
            Err("OpenCode cannot start in this environment.".into())
        );
        wrong.env = EnvId::Local;
        wrong.session = SessionMode::Resume;
        assert_eq!(
            plan(&wrong, &settings, &resolved(None)),
            Err("OpenCode does not support this session mode.".into())
        );
        wrong.env = EnvId::Wsl;
        assert_eq!(
            plan(&wrong, &settings, &resolved(None)),
            Err("WSL is not available yet.".into())
        );
        assert_eq!(
            normalize_folder("demo"),
            Err("Choose an absolute folder path.".into())
        );
        assert_eq!(
            normalize_folder(r"C:\a\..\b"),
            Err("The folder path must not contain “.” or “..” segments.".into())
        );
        assert_eq!(
            crate::ports::normalize_port("-p"),
            Err("Port “-p” is invalid.".into())
        );
        assert_eq!(
            crate::ports::normalize_ports(&["3000".into(), "3000".into()]),
            Err("Host port 3000 is used twice.".into())
        );
        assert_eq!(
            crate::launch::cloud::validate_prompt("-x"),
            Err("The prompt must not start with “-”.".into())
        );
        assert_eq!(
            crate::repo::validate(&RepoRef {
                owner: "-x".into(),
                name: "y".into()
            }),
            Err("Invalid GitHub owner in the repository.".into())
        );
    });
}

#[test]
fn english_start_scripts_print_their_lines_without_quotes() {
    en(|| {
        let settings = console();
        let cli = Some((CLAUDE, false));
        let local = request(AgentId::Claude, EnvId::Local, r"C:\Code\demo");
        let mut repo = local.clone();
        repo.repo = Some(RepoRef {
            owner: "fo0".into(),
            name: "traygent".into(),
        });
        let with_git = Resolved {
            git: Some(GIT.into()),
            ..resolved(cli)
        };
        let mut cloud = repo.clone();
        cloud.env = EnvId::Cloud;
        cloud.cloud = Some(CloudStart {
            prompt: "Fix the tests".into(),
            environment: None,
        });
        let mut docker = request(AgentId::Claude, EnvId::Docker, r"C:\Code\demo");
        docker.docker_socket = true;
        let mut gh = settings.clone();
        gh.docker.gh_token = true;
        let scripts = [
            script(&plan(&local, &settings, &resolved(cli)).unwrap()),
            script(&clone_plan(&repo, &settings, &with_git, r"C:\Code").unwrap()),
            script(&plan(&cloud, &settings, &resolved(cli)).unwrap()),
            script(&plan(&docker, &gh, &resolved(None)).unwrap()),
            script(
                &install_plan(AgentId::Codex, &settings, &resolved(None), r"C:\Users\max").unwrap(),
            ),
        ];
        let all = scripts.join("\n");
        let texts = ps_texts(&all);
        for expected in [
            "[traygent] Claude Code exited with code ",
            "[traygent] The repository could not be cloned. Check the messages above.",
            "[traygent] The clone is complete, but its folder could not be renamed to demo. Rename it or start again: ",
            "[traygent] Cloud session opened in the browser.",
            "[traygent] Done. Then refresh the detection in Traygent.",
            "[traygent] Installation failed. Check the messages above.",
        ] {
            assert!(
                texts.iter().any(|text| text == expected),
                "{expected}: {texts:?}"
            );
        }
        for text in &texts {
            assert_plain(text);
        }
        for line in [
            "+ $tgCode + '.')",
            "throw 'The Docker files of the Traygent installation are missing. Reinstall Traygent.'",
            "Write-Warning 'Part of the Claude configuration could not be prepared for Docker.'",
            "throw 'The Claude configuration could not be prepared for Docker.'",
            "$env:TRAYGENT_LANG='en'",
        ] {
            assert!(all.contains(line), "{line}");
        }
        assert_plain(crate::github::docker::UNAVAILABLE.get());
        assert!(all.contains(&format!("throw '{}'", crate::github::docker::UNAVAILABLE)));
        // The container init, every agent with the socket block: English, no quote inside.
        for agent in AgentId::ALL {
            let init = docker::init_script(agent, true);
            assert!(init.contains("export TRAYGENT_LANG=en\n"), "{agent:?}");
            let texts = echo_texts(&init);
            assert!(texts.len() >= 5, "{agent:?}: {texts:?}");
            for text in texts {
                assert_plain(&text);
            }
            assert!(!init.contains("Installiere") && !init.contains("WARNUNG"));
        }
        let antigravity = docker::init_script(AgentId::Antigravity, false);
        assert!(antigravity.contains(
            "WARNING: settings.json has an unexpected format - trustedWorkspaces skipped"
        ));
    });
    // German stays as it was.
    assert!(docker::init_script(AgentId::Claude, false).starts_with("export TRAYGENT_LANG=de\n"));
}

#[cfg(unix)]
#[test]
fn english_init_scripts_are_valid_bash() {
    if std::process::Command::new("bash")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    for agent in AgentId::ALL {
        let script = en(|| docker::init_script(agent, true));
        let status = std::process::Command::new("bash")
            .args(["-n", "-c", &script])
            .status()
            .unwrap();
        assert!(status.success(), "{script}");
    }
}

/// The bundled scripts print English unless the init exported German.
#[cfg(unix)]
#[test]
fn the_bundled_scripts_follow_the_exported_language() {
    if std::process::Command::new("bash")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let hook = include_str!("../../../resources/docker/node-hook");
    let run = |lang: Option<&str>| {
        let mut command = std::process::Command::new("bash");
        command.args(["-c", hook, "node-hook", "99.99.99"]);
        command.env_remove("TRAYGENT_LANG");
        if let Some(lang) = lang {
            command.env("TRAYGENT_LANG", lang);
        }
        let output = command.output().unwrap();
        assert!(!output.status.success());
        String::from_utf8(output.stderr).unwrap()
    };
    let english = run(None);
    assert!(
        english.starts_with("[traygent] Linux Node 99.99.99 for this hook is missing."),
        "{english}"
    );
    assert!(!english.contains(['"', '\'']));
    assert_eq!(run(Some("en")), english);
    assert!(run(Some("de")).starts_with("[traygent] Linux-Node 99.99.99 für diesen Hook fehlt."));
}
