use super::*;
use crate::detect::RunOutput;

const SHOP: &str = r"C:\dev\Shop";

struct Docker(Result<RunOutput, RunError>);

impl Runner for Docker {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, RunError> {
        assert_eq!((program, args[0]), ("docker", "ps"));
        self.0.clone()
    }
}

fn keeping(stdout: &str) -> Option<String> {
    let output = RunOutput {
        success: true,
        stdout: stdout.into(),
    };
    keeps(SHOP, "docker", &Docker(Ok(output)))
}

#[test]
fn a_container_in_the_folder_below_it_or_around_it_keeps_it() {
    for mounts in [
        r"C:\dev\Shop",
        "/run/desktop/mnt/host/c/dev/shop",
        "/run/desktop/mnt/host/c/dev/shop/api",
        "claude-code-tools,/host_mnt/c/dev",
        "/mnt/c/dev/Shop,other",
        "/run/desktop/mnt/host/c",
    ] {
        let reason = keeping(&format!("idle\t/data\nweb\t{mounts}\n"));
        assert_eq!(
            reason.expect(mounts),
            "Der Container „web“ nutzt den Ordner. Bitte zuerst beenden. Es wurde nichts verschoben."
        );
    }
    for mounts in [
        r"C:\dev\Shop2",
        "/run/desktop/mnt/host/d/dev/shop",
        "/workspace/dev/shop",
        "claude-code-tools",
        "",
    ] {
        assert_eq!(keeping(&format!("web\t{mounts}\n")), None, "{mounts}");
    }
}

#[test]
fn a_session_of_traygent_is_known_by_its_name() {
    let name = super::super::project_dir_name(SHOP);
    let listed = format!("traygent-claude-{name}-a1b2c3\tclaude-code-tools\n");
    assert!(keeping(&listed).unwrap().contains(&name));
}

#[test]
fn only_a_docker_that_does_not_answer_leaves_it_open() {
    let failed = RunOutput::default();
    for off in [Ok(failed), Err(RunError::Missing), Err(RunError::Failed)] {
        assert_eq!(keeps(SHOP, "docker", &Docker(off)), None);
    }
    let silent = keeps(SHOP, "docker", &Docker(Err(RunError::Timeout)));
    assert!(silent.unwrap().starts_with("Docker antwortet nicht"));
}
