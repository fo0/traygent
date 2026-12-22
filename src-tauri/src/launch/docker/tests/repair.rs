//! The init scripts run for real, against a throwaway `/home/node`, a fake `runuser` and a
//! fake network: what an install that was cut off leaves behind, the next start repairs.
#![cfg(target_os = "linux")]
use super::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Each agent whose vendor installer writes straight to the final path.
const AGENTS: [(AgentId, &str); 2] = [
    (AgentId::Opencode, ".opencode/bin/opencode"),
    (AgentId::Antigravity, ".local/bin/agy"),
];
/// Logs the call, fails when `offline` exists, else prints the vendor installer.
const CURL: &str = r#"#!/bin/bash
echo "$*" >>"$BOX/curl.log"
[ ! -e "$BOX/offline" ] || exit 6
cat "$BOX/installer"
"#;
/// Like the vendor's: an existing file counts as installed (Antigravity), the copy takes time.
const INSTALLER: &str = r#"set -e
[ ! -f "$CLI" ] || { echo already installed; exit 0; }
mkdir -p "$(dirname "$CLI")"
printf '#!/bin/bash\n' >"$CLI"
chmod 755 "$CLI"
sleep 0.3
echo '[ "$1" = --version ] && { echo 1.2.3; exit; }; echo "started $*"' >>"$CLI"
"#;

struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("traygent-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::create_dir_all(root.join("home")).unwrap();
        let sandbox = Self(root);
        sandbox.program("bin/runuser", "#!/bin/bash\nshift 3\nexec \"$@\"\n");
        sandbox.program("bin/chown", "#!/bin/bash\n");
        sandbox.program("bin/curl", CURL);
        fs::write(sandbox.0.join("installer"), INSTALLER).unwrap();
        sandbox
    }

    fn program(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// `timeout` reports a killed program with `code`: 137 from GNU, 124 from the Rust
    /// coreutils (Ubuntu 26.04).
    fn killed_as(&self, code: u8) {
        let timeout = "/usr/bin/timeout \"$@\"\ns=$?\n[ $s != 124 ] && [ $s != 137 ]";
        let text = format!("#!/bin/bash\n{timeout} || s={code}\nexit $s\n");
        self.program("bin/timeout", &text);
    }

    fn offline(&self) {
        fs::write(self.0.join("offline"), "").unwrap();
    }

    fn downloads(&self) -> usize {
        fs::read_to_string(self.0.join("curl.log")).map_or(0, |log| log.lines().count())
    }

    fn spawn(&self, init: &str, cli: &Path) -> Child {
        let home = self.0.join("home");
        let script = init
            .replace(". /opt/traygent/install-gh.sh", "true")
            .replace("/home/node", home.to_str().unwrap())
            .replace(DOCKER_SOCK, "/nonexistent/docker.sock");
        let path = std::env::var("PATH").unwrap();
        Command::new("bash")
            .args(["-c", &script, "traygent", "a b"])
            .env("BOX", &self.0)
            .env("CLI", cli)
            .env("HOME", &home)
            .env("PATH", format!("{}:{path}", self.0.join("bin").display()))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    fn start(&self, init: &str, cli: &str) -> Output {
        let child = self.spawn(init, &self.0.join("home").join(cli));
        child.wait_with_output().unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn started(output: &Output) -> bool {
    let text = String::from_utf8_lossy(&output.stdout);
    output.status.success() && text.lines().last().is_some_and(|l| l.contains("started"))
}

#[test]
fn a_cli_left_broken_by_a_cut_off_install_is_installed_again() {
    for (agent, cli) in AGENTS {
        let init = init_script(agent, false);
        for broken in ["", "#!/bin/bash\nkill -SEGV $$\n"] {
            let sandbox = Sandbox::new(&format!("broken-{}", agent.id()));
            sandbox.program(&format!("home/{cli}"), broken);
            let first = sandbox.start(&init, cli);
            assert!(started(&first), "{agent:?} {broken:?}: {first:?}");
            assert_eq!(sandbox.downloads(), 1, "{agent:?}");
            sandbox.offline();
            assert!(started(&sandbox.start(&init, cli)), "{agent:?}");
            assert_eq!(sandbox.downloads(), 1, "{agent:?}: it runs, so no repair");
        }
    }
}

#[test]
fn a_failed_repair_ends_the_start() {
    for (agent, cli) in AGENTS {
        let sandbox = Sandbox::new(&format!("failed-{}", agent.id()));
        sandbox.program(&format!("home/{cli}"), "");
        sandbox.offline();
        let output = sandbox.start(&init_script(agent, false), cli);
        assert_eq!(output.status.code(), Some(1), "{agent:?}: {output:?}");
    }
}

#[test]
fn a_probe_without_an_answer_neither_hangs_nor_repairs() {
    for ((agent, cli), code) in AGENTS.into_iter().flat_map(|a| [(a, 124), (a, 137)]) {
        let sandbox = Sandbox::new(&format!("slow-{}", agent.id()));
        let slow = "#!/bin/bash\n[ \"$1\" != --version ] || exec sleep 60\necho started\n";
        sandbox.program(&format!("home/{cli}"), slow);
        sandbox.killed_as(code);
        let init = init_script(agent, false);
        let quick = init.replace(" -s 9 30 ", " -s 9 1 ");
        assert_ne!(quick, init, "{agent:?}");
        let output = sandbox.start(&quick, cli);
        assert!(started(&output), "{agent:?} {code}: {output:?}");
        assert_eq!(sandbox.downloads(), 0, "{agent:?} {code}");
    }
}

/// `agy` starts a detached updater that inherits what the CLI holds open.
#[test]
fn a_process_the_cli_leaves_behind_holds_up_neither_the_start_nor_the_lock() {
    for (agent, cli) in AGENTS {
        let sandbox = Sandbox::new(&format!("child-{}", agent.id()));
        let leaves_a_child = r#"mkdir -p "$(dirname "$CLI")"
cat >"$CLI" <<'X'
#!/bin/bash
[ "$1" = --version ] || { echo "started ${AGY_CLI_DISABLE_AUTO_UPDATE-as set by the user}"; exit; }
echo "$AGY_CLI_DISABLE_AUTO_UPDATE" >"$BOX/probe"
sleep 20 &
echo 1.2.3
X
chmod 755 "$CLI"
sleep 20 >/dev/null 2>&1 &
"#;
        fs::write(sandbox.0.join("installer"), leaves_a_child).unwrap();
        let init = init_script(agent, false);
        let begun = Instant::now();
        for start in ["installs", "runs"] {
            let output = sandbox.start(&init, cli);
            assert!(started(&output), "{agent:?} {start}: {output:?}");
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(text.contains("as set by the user"), "{agent:?}: {text}");
        }
        assert!(begun.elapsed() < Duration::from_secs(10), "{agent:?}");
        assert_eq!(sandbox.downloads(), 1, "{agent:?}");
        let probed = fs::read_to_string(sandbox.0.join("probe")).unwrap();
        assert_eq!(probed, "true\n", "{agent:?}");
        let home = sandbox.0.join("home");
        let volume = home.join(cli.split('/').next().unwrap());
        let mut lock = Command::new("flock");
        let free = lock.arg("-n").arg(volume).arg("true").status().unwrap();
        assert!(free.success(), "{agent:?}: the lock is still held");
    }
}

#[test]
fn parallel_first_starts_install_once() {
    for (agent, cli) in AGENTS {
        let sandbox = Sandbox::new(&format!("parallel-{}", agent.id()));
        let init = init_script(agent, false);
        let path = sandbox.0.join("home").join(cli);
        let children: Vec<Child> = (0..3).map(|_| sandbox.spawn(&init, &path)).collect();
        for child in children {
            let output = child.wait_with_output().unwrap();
            assert!(started(&output), "{agent:?}: {output:?}");
        }
        assert_eq!(sandbox.downloads(), 1, "{agent:?}");
    }
}

/// Serves the Docker CLI: `cut` ends the download half-way and notes what is in `bin` then.
const DOCKER_CURL: &str = r#"#!/bin/bash
echo "$*" >>"$BOX/curl.log"
[ ! -e "$BOX/offline" ] || exit 6
case "$*" in *docker-29.1.0.tgz) ;; *) echo '<a href="docker-29.1.0.tgz">'; exit ;; esac
[ -e "$BOX/cut" ] || exec cat "$BOX/docker.tgz"
head -c 1000000 "$BOX/docker.tgz"
sleep 0.3
ls -A "$BOX/home/.local/bin" >"$BOX/seen"
exit 18
"#;

/// A sandbox whose agent runs already, with the Docker CLI (2 MB, incompressible) to load.
fn docker_sandbox(name: &str, cli: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    sandbox.program("bin/curl", DOCKER_CURL);
    let runs = "#!/bin/bash\n[ \"$1\" = --version ] && echo 1.2.3 || echo started\n";
    sandbox.program(&format!("home/{cli}"), runs);
    let pack = "mkdir docker && { printf '#!/bin/bash\\necho Docker version 29.1.0\\nexit\\n'; \
        head -c 2000000 /dev/urandom; } >docker/docker && chmod 755 docker/docker && \
        tar czf docker.tgz docker";
    let mut bash = Command::new("bash");
    let packed = bash.args(["-c", pack]).current_dir(&sandbox.0).status();
    assert!(packed.unwrap().success());
    sandbox
}

fn docker_runs(sandbox: &Sandbox) -> bool {
    let docker = sandbox.0.join("home/.local/bin/docker");
    let output = Command::new(docker).arg("--version").output();
    output.is_ok_and(|output| output.stdout.starts_with(b"Docker version"))
}

#[test]
fn a_docker_cli_left_broken_is_loaded_again_and_a_working_one_kept() {
    for (agent, cli) in AGENTS {
        let init = init_script(agent, true);
        for broken in ["", "#!/bin/bash\nkill -SEGV $$\n"] {
            let sandbox = docker_sandbox(&format!("docker-{}", agent.id()), cli);
            sandbox.program("home/.local/bin/docker", broken);
            assert!(started(&sandbox.start(&init, cli)), "{agent:?}");
            assert!(docker_runs(&sandbox), "{agent:?} {broken:?}");
            assert_eq!(sandbox.downloads(), 2, "{agent:?}: listing and archive");
            sandbox.offline();
            assert!(started(&sandbox.start(&init, cli)), "{agent:?}");
            assert!(docker_runs(&sandbox), "{agent:?}");
            assert_eq!(sandbox.downloads(), 2, "{agent:?}: it runs, so no repair");
        }
    }
}

#[test]
fn a_cut_off_docker_download_only_warns_and_leaves_no_docker() {
    for (agent, cli) in AGENTS {
        let init = init_script(agent, true);
        let sandbox = docker_sandbox(&format!("cut-{}", agent.id()), cli);
        fs::write(sandbox.0.join("cut"), "").unwrap();
        assert!(started(&sandbox.start(&init, cli)), "{agent:?}");
        let seen = fs::read_to_string(sandbox.0.join("seen")).unwrap();
        assert!(!seen.lines().any(|name| name == "docker"), "{seen}");
        let bin = sandbox.0.join("home/.local/bin");
        assert!(!bin.join("docker").exists() && !bin.join(".docker").exists());
        fs::remove_file(sandbox.0.join("cut")).unwrap();
        assert!(started(&sandbox.start(&init, cli)), "{agent:?}");
        assert!(docker_runs(&sandbox), "{agent:?}");
    }
}

#[test]
fn a_slow_docker_cli_stays_when_the_network_is_down() {
    for ((agent, cli), code) in AGENTS.into_iter().flat_map(|a| [(a, 124), (a, 137)]) {
        let sandbox = docker_sandbox(&format!("slow-docker-{}", agent.id()), cli);
        let slow = "#!/bin/bash\nexec sleep 60\n";
        sandbox.program("home/.local/bin/docker", slow);
        sandbox.offline();
        sandbox.killed_as(code);
        let init = init_script(agent, true).replace(" -s 9 30 ", " -s 9 1 ");
        assert!(started(&sandbox.start(&init, cli)), "{agent:?}");
        let docker = sandbox.0.join("home/.local/bin/docker");
        assert_eq!(fs::read_to_string(docker).unwrap(), slow, "{agent:?}");
        assert_eq!(sandbox.downloads(), 0, "{agent:?} {code}");
    }
}
