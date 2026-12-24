//! A repository start whose folder is missing: the terminal opens in the clone root and the
//! script clones before it enters the folder (docs/SPEC.md → Repositories).
use super::*;
use crate::models::RepoRef;

const GIT: &str = r"C:\Program Files\Git\cmd\git.exe";
const ROOT: &str = r"C:\Users\max\Traygent";
const FOLDER: &str = r"C:\Users\max\Traygent\fo0\traygent";
const DOCKER: &str = "C:\\Program Files\\Docker\\Docker\\resources\\bin\\docker.exe";

fn repo_request(agent: AgentId, env: EnvId, folder: &str) -> LaunchRequest {
    LaunchRequest {
        repo: Some(RepoRef {
            owner: "fo0".into(),
            name: "traygent".into(),
        }),
        ..request(agent, env, folder)
    }
}

fn with_git() -> Resolved {
    Resolved {
        git: Some(GIT.into()),
        ..resolved(Some((CLAUDE, false)))
    }
}

fn statements(plan: &LaunchPlan) -> Vec<String> {
    script(plan).split("; ").map(str::to_string).collect()
}

#[test]
fn a_local_clone_runs_git_before_set_location_in_the_clone_root() {
    let req = repo_request(AgentId::Claude, EnvId::Local, FOLDER);
    let plan = clone_plan(&req, &AppSettings::default(), &with_git(), ROOT).unwrap();
    assert_eq!(plan.program, WT);
    assert_eq!(plan.cwd, ROOT);
    assert_eq!(plan.args[..3], ["new-tab", "-d", ROOT]);
    assert_eq!(plan.title, "\u{2733} traygent");
    let statements = statements(&plan);
    assert_eq!(
        statements[..3],
        [
            "$Host.UI.RawUI.WindowTitle='\u{2733} traygent'",
            r"$tgOwner='C:\Users\max\Traygent\fo0'",
            r"$tgClone=$tgOwner+'\t+a1b2c3'",
        ]
    );
    let script = script(&plan);
    let steps = [
        format!("; & '{GIT}' 'clone' '--' 'https://github.com/fo0/traygent.git' $tgClone; "),
        "; if ($LASTEXITCODE -ne 0) { if (".into(),
        format!("; & $tgDrop; throw '{CLONE_FAILED}' }}; "),
        r"if (Test-Path -LiteralPath ($tgOwner+'\traygent') -PathType Container) { & $tgDrop; break }"
            .into(),
        "Rename-Item -LiteralPath $tgClone -NewName 'traygent' -ErrorAction Stop; break".into(),
        format!("; Set-Location -LiteralPath '{FOLDER}' -ErrorAction Stop; "),
        "; $env:CLAUDE_CODE_DISABLE_TERMINAL_TITLE='1'; ".into(),
        format!("try {{ & '{CLAUDE}' "),
    ];
    let mut from = 0;
    for step in &steps {
        let at = script[from..].find(step.as_str());
        // Neighbours share their `; `.
        from += at.unwrap_or_else(|| panic!("{step}: {script}")) + step.len() - 2;
    }
    for arg in plan.args.iter().chain([&plan.program, &plan.cwd]) {
        assert!(!arg.is_empty() && !arg.contains('"'), "{arg}");
    }
}

#[test]
fn a_plain_plan_for_the_same_request_reuses_the_folder() {
    let req = repo_request(AgentId::Claude, EnvId::Local, FOLDER);
    let plan = plan(&req, &console(), &with_git()).unwrap();
    assert_eq!(plan.cwd, FOLDER);
    assert!(!script(&plan).contains("'clone'"));
    assert!(script(&plan).contains(&format!("Set-Location -LiteralPath '{FOLDER}'")));
}

#[test]
fn a_docker_clone_mounts_the_folder_after_cloning_on_the_host() {
    let req = repo_request(AgentId::Codex, EnvId::Docker, FOLDER);
    let plan = clone_plan(&req, &console(), &with_git(), ROOT).unwrap();
    assert_eq!((plan.program.as_str(), plan.cwd.as_str()), (PS, ROOT));
    let script = script(&plan);
    let clone = script.find("'clone'").unwrap();
    let enter = script.find("Set-Location").unwrap();
    let run = script.find(&format!("& '{DOCKER}' 'run'")).unwrap();
    assert!(clone < enter && enter < run, "{script}");
    assert!(script.contains(&format!("'-v' '{FOLDER}:/workspace/traygent-")));
}

#[test]
fn a_clone_needs_an_absolute_git_and_a_repository() {
    let req = repo_request(AgentId::Claude, EnvId::Local, FOLDER);
    let settings = AppSettings::default();
    let no_git = resolved(Some((CLAUDE, false)));
    assert_eq!(
        clone_plan(&req, &settings, &no_git, ROOT),
        Err("Git ist nicht installiert.".into())
    );
    let relative = Resolved {
        git: Some("git.exe".into()),
        ..no_git
    };
    assert_eq!(
        clone_plan(&req, &settings, &relative, ROOT),
        Err("Der Pfad zu Git ist kein absoluter Windows-Pfad.".into())
    );
    let plain = request(AgentId::Claude, EnvId::Local, FOLDER);
    assert_eq!(
        clone_plan(&plain, &settings, &with_git(), ROOT),
        Err("Kein Repository angegeben.".into())
    );
    let mut invalid = req.clone();
    invalid.repo.as_mut().unwrap().name = "a'b".into();
    assert_eq!(
        clone_plan(&invalid, &settings, &with_git(), ROOT),
        Err(crate::repo::INVALID_NAME.into())
    );
    assert_eq!(
        clone_plan(&req, &settings, &with_git(), "relative"),
        Err("Bitte einen absoluten Ordnerpfad wählen.".into())
    );
}

#[test]
fn quotes_and_separators_in_the_clone_root_stay_literal() {
    let root = r"C:\Max's Code; 100%";
    let folder = format!(r"{root}\fo0\traygent");
    let req = repo_request(AgentId::Claude, EnvId::Local, &folder);
    let plan = clone_plan(&req, &AppSettings::default(), &with_git(), root).unwrap();
    assert_eq!(plan.cwd, root);
    // wt splits at `;` and expands `%`: no `-d`, the process cwd applies.
    assert!(!plan.args.iter().any(|arg| arg == "-d"));
    let quoted = r"'C:\Max''s Code; 100%\fo0\traygent'";
    let script = script(&plan);
    assert!(script.contains(r"$tgOwner='C:\Max''s Code; 100%\fo0'; "));
    assert!(script.contains(&format!(
        "Set-Location -LiteralPath {quoted} -ErrorAction Stop"
    )));
}

/// Only a finished clone may bear the final name: git never writes there, and what a killed
/// one leaves has a name no repository can have, another one for every start.
#[test]
fn an_unfinished_clone_never_has_the_final_name() {
    let name = |folder: &str, nonce: &str| {
        let resolved = Resolved {
            nonce: nonce.into(),
            ..with_git()
        };
        let mut req = repo_request(AgentId::Claude, EnvId::Local, folder);
        let repo_name = folder.rsplit('\\').next().unwrap();
        req.repo.as_mut().unwrap().name = repo_name.into();
        let script = script(&clone_plan(&req, &console(), &resolved, ROOT).unwrap());
        assert_eq!(script.matches("'clone'").count(), 1);
        let rest = script.split(r"$tgClone=$tgOwner+'\").nth(1).unwrap();
        let name = rest.split('\'').next().unwrap();
        assert!(!crate::repo::is_valid_name(name), "{name}");
        name.to_string()
    };
    assert_eq!(name(FOLDER, "a1b2c3"), "t+a1b2c3");
    assert_eq!(name(FOLDER, "d4e5f6"), "t+d4e5f6");
    // As long as the final name, so a path that fits in the clone fits after the rename.
    assert_eq!(
        name(r"C:\src\fo0\my-long-project", "a1b2c3"),
        "my-long-+a1b2c3"
    );
    assert_eq!(name(r"C:\src\fo0\ab", "a1b2c3"), "+a1b2c3");
}

/// The rename gets its retries, then the script stops before the agent with the clone kept.
#[test]
fn a_failed_rename_keeps_the_clone_and_stops() {
    let req = repo_request(AgentId::Claude, EnvId::Local, FOLDER);
    let script = script(&clone_plan(&req, &console(), &with_git(), ROOT).unwrap());
    let stop = "if ($tgTry -ge 10) { throw ('[traygent] Der Klon ist fertig, sein Ordner ließ sich aber nicht in traygent umbenennen. Bitte umbenennen oder erneut starten: ' + $tgClone) }";
    let at = script.find(stop).expect(&script);
    assert!(at < script.find("Set-Location").unwrap());
    assert_eq!(script.matches("& $tgDrop").count(), 2);
    assert!(!script.contains("Move-Item"));
}

/// Git leaves a full clone behind when only the checkout failed (#224): it is kept, its path
/// named and the agent not started. The folder is looked at by its own `.git`, never by a
/// repository above it, and only when it is there, so an ordinary failure prints no more.
#[test]
fn a_clone_whose_checkout_failed_is_kept_and_stops() {
    let req = repo_request(AgentId::Claude, EnvId::Local, FOLDER);
    let script = script(&clone_plan(&req, &console(), &with_git(), ROOT).unwrap());
    let stop = format!(
        "if ($LASTEXITCODE -ne 0) {{ if ((Test-Path -LiteralPath ($tgClone+'\\.git')) -and (& '{GIT}' ('--git-dir='+$tgClone+'\\.git') rev-parse -q --verify HEAD)) {{ throw ('[traygent] Der Checkout ist unvollständig. Um den Klon trotzdem zu nutzen, seinen Ordner in traygent umbenennen: ' + $tgClone) }}; & $tgDrop; throw "
    );
    let at = script.find(&stop).expect(&script);
    assert!(at > script.find("'clone'").unwrap());
    assert!(at < script.find("Rename-Item").unwrap());
}
