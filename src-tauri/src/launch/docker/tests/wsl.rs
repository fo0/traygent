//! Docker sessions in a folder of a WSL distribution (#249).
use super::*;
use crate::launch::clone_plan;
use crate::launch::docker::wsl;

const FOLDER: &str = r"\\wsl.localhost\Ubuntu\home\max\shop";
const AGENTS: [AgentId; 4] = [
    AgentId::Claude,
    AgentId::Opencode,
    AgentId::Codex,
    AgentId::Antigravity,
];

fn init_of(script: &str) -> String {
    env_value(script, "TRAYGENT_INIT").unwrap()
}

fn start(agent: AgentId, folder: &str) -> String {
    let plan = plan(
        &request(agent, EnvId::Docker, folder),
        &console(),
        &resolved(None),
    );
    script(&plan.unwrap())
}

#[test]
fn a_wsl_folder_is_mounted_as_it_is_for_every_agent() {
    for folder in [FOLDER, r"\\wsl$\Ubuntu\home\max\shop", r"\\WSL$\Ubuntu"] {
        for agent in AGENTS {
            let mount = format!("{folder}:/workspace/{}", project_dir_name(folder));
            assert!(docker_args(&start(agent, folder)).contains(&mount));
        }
    }
}

#[test]
fn only_a_wsl_folder_gets_its_init_block_and_the_hint() {
    let hint =
        "if ($LASTEXITCODE -in 125,127) { Write-Host '[traygent] Falls Docker den Ordner nicht \
                einbinden konnte: In den Docker-Einstellungen die WSL-Integration für „Ubuntu“ \
                einschalten.' }; $tgCode=$LASTEXITCODE";
    for agent in AGENTS {
        let wsl = start(agent, FOLDER);
        assert!(wsl.contains(hint), "{wsl}");
        assert!(init_of(&wsl).starts_with(&wsl::init()), "{agent:?}");
        let drive = start(agent, r"C:\Code\shop");
        assert!(!drive.contains("-in 125,127"), "{drive}");
        assert!(!init_of(&drive).contains("core.filemode"), "{agent:?}");
    }
}

#[test]
fn a_clone_into_wsl_checks_out_lf() {
    let mut found = resolved(None);
    found.git = Some(r"C:\Program Files\Git\cmd\git.exe".into());
    let clone = |root: &str| {
        let mut req = request(
            AgentId::Codex,
            EnvId::Docker,
            &format!(r"{root}\octo\hello"),
        );
        req.repo = Some(crate::models::RepoRef {
            owner: "octo".into(),
            name: "hello".into(),
        });
        script(&clone_plan(&req, &console(), &found, root).unwrap())
    };
    let url = "'--' 'https://github.com/octo/hello.git' $tgClone";
    let wsl = clone(r"\\wsl.localhost\Ubuntu\home\max\Traygent");
    assert!(
        wsl.contains(&format!("'clone' '-c' 'core.autocrlf=input' {url}")),
        "{wsl}"
    );
    let drive = clone(r"C:\Users\max\Traygent");
    assert!(drive.contains(&format!("'clone' {url}")), "{drive}");
}

/// The block runs for real on a repository as Windows Git leaves it: no executable bit.
#[cfg(target_os = "linux")]
#[test]
fn executables_get_their_bit_back_only_where_git_could_not_store_it() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;
    let temp = crate::testing::TempDir::new("docker-wsl");
    let (bin, repo) = (temp.0.join("bin"), temp.0.join("repo"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(repo.join("sub dir")).unwrap();
    std::fs::write(bin.join("runuser"), "#!/bin/bash\nshift 3\nexec \"$@\"\n").unwrap();
    let mode = |file: &std::path::Path, mode: u32| {
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(&bin.join("runuser"), 0o755);
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let run = |program: &str, args: &[&str]| {
        let output = Command::new(program)
            .args(args)
            .current_dir(&repo)
            .env("PATH", &path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{program} {args:?}: {output:?}");
        output
    };
    let files = ["gradlew", "sub dir/ü run.sh", "-x"];
    for file in files.iter().chain(&["notes.txt"]) {
        std::fs::write(repo.join(file), "x\n").unwrap();
    }
    run("git", &["init", "-q"]);
    run("git", &["add", "-A"]);
    for file in files {
        run("git", &["update-index", "--chmod=+x", "--", file]);
    }
    let executable = |file: &str| {
        let meta = std::fs::metadata(repo.join(file)).unwrap();
        meta.permissions().mode() & 0o111 != 0
    };
    for (stored, fixed) in [("true", false), ("false", true)] {
        run("git", &["config", "core.filemode", stored]);
        let output = run("bash", &["-c", &wsl::init()]);
        assert!(output.stdout.is_empty(), "{output:?}");
        for file in files {
            assert_eq!(executable(file), fixed, "{file} {stored}");
        }
        assert!(!executable("notes.txt"));
    }
}

#[test]
fn a_folder_the_session_user_cannot_write_to_is_named() {
    let init = wsl::init();
    let first = init.lines().next().unwrap();
    assert_eq!(
        first,
        "runuser -u node -- test -w . || echo '[traygent] WARNUNG: Dieser WSL-Ordner gehört \
         einem anderen Linux-Benutzer. Der Agent kann dort nicht schreiben.'"
    );
}
