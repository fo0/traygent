//! The init scripts run for real, against a throwaway `/home/node`, a fake `runuser` and a
//! fake network: what an install that was cut off leaves behind, the next start repairs.
#![cfg(target_os = "linux")]
use super::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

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
            .replace("/home/node", home.to_str().unwrap());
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
    for (agent, cli) in AGENTS {
        let sandbox = Sandbox::new(&format!("slow-{}", agent.id()));
        let slow = "#!/bin/bash\n[ \"$1\" != --version ] || exec sleep 60\necho started\n";
        sandbox.program(&format!("home/{cli}"), slow);
        let init = init_script(agent, false);
        let quick = init.replace(" -s 9 30 ", " -s 9 1 ");
        assert_ne!(quick, init, "{agent:?}");
        assert!(started(&sandbox.start(&quick, cli)), "{agent:?}");
        assert_eq!(sandbox.downloads(), 0, "{agent:?}");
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
