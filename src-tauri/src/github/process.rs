//! Runs gh: absolute program only, a minimal environment without GitHub token variables,
//! closed stdin, stdout and stderr each capped at 64 KiB (more fails the run), a 20 s
//! timeout, no console window. Output is wiped on drop and never formatted into an error.
//!
//! `detect::SystemRunner` truncates output, inherits the environment and has a 5 s
//! timeout, so token reads get this stricter runner.
use crate::i18n::Text;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::secret::wipe;

pub const LIMIT: usize = 64 * 1024;
pub const TIMEOUT: Duration = Duration::from_secs(20);
pub const GH_FAILED: Text = Text::new(
    "gh could not be checked. Run “gh auth status” in the terminal.",
    "gh konnte nicht geprüft werden. Im Terminal „gh auth status“ prüfen.",
);
pub const GH_TIMEOUT: Text = Text::new(
    "gh does not answer (time limit reached).",
    "gh antwortet nicht (Zeitlimit erreicht).",
);

/// A finished run. Deliberately without `Debug`: stdout may hold a token.
pub struct Output {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Drop for Output {
    fn drop(&mut self) {
        wipe(&mut self.stdout);
        wipe(&mut self.stderr);
    }
}

pub trait Runner: Sync {
    /// `Err` is a message in the app language without process output.
    fn run(&self, program: &Path, args: &[&str]) -> Result<Output, String>;
}

pub struct ProcessRunner;

impl Runner for ProcessRunner {
    fn run(&self, program: &Path, args: &[&str]) -> Result<Output, String> {
        run_process(program, args, TIMEOUT)
    }
}

/// The variables a child keeps: the user's profile and config dirs, temp, proxy and CA
/// trust. No GH_TOKEN/GITHUB_TOKEN, GH_HOST, GH_DEBUG, GIT_* or askpass settings.
const KEPT: [&str; 16] = [
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "SystemRoot",
    "WINDIR",
    "TEMP",
    "TMP",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
];

/// The surroundings gh and the `origin` read of `repo/origin.rs` run in: an environment of
/// [`KEPT`] alone, no console window, and the system's own folder as `PATH` and working
/// directory — never Traygent's or a project's, even for child utilities. None on a Windows
/// that does not name its folder.
#[must_use = "a command that is not isolated must not run"]
pub(crate) fn isolate(command: &mut Command) -> Option<()> {
    command.env_clear();
    for name in KEPT {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
        let system = Path::new(&std::env::var_os("SystemRoot")?).join("System32");
        command.env("PATH", &system).current_dir(system);
    }
    #[cfg(not(windows))]
    command.env("PATH", "/usr/bin:/bin").current_dir("/");
    Some(())
}

fn kill(child: &mut std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

pub(crate) fn run_process(
    program: &Path,
    args: &[&str],
    timeout: Duration,
) -> Result<Output, String> {
    if !program.is_absolute() {
        return Err(GH_FAILED.into());
    }
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    isolate(&mut command).ok_or(GH_FAILED)?;
    // Honour the user's explicit gh store; never substitute a different one.
    if let Some(directory) = std::env::var_os("GH_CONFIG_DIR") {
        if !Path::new(&directory).is_absolute() {
            return Err(crate::tr!(
                en: "GH_CONFIG_DIR must be an absolute path.",
                de: "GH_CONFIG_DIR muss ein absoluter Pfad sein.",
            ));
        }
        command.env("GH_CONFIG_DIR", directory);
    }
    // gh looks there before %AppData%; a relative value is invalid (XDG spec), so drop it.
    if let Some(directory) = std::env::var_os("XDG_CONFIG_HOME") {
        if Path::new(&directory).is_absolute() {
            command.env("XDG_CONFIG_HOME", directory);
        }
    }
    command
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("GH_NO_EXTENSION_UPDATE_NOTIFIER", "1")
        .env("NO_COLOR", "1")
        .env("GCM_INTERACTIVE", "0");
    let mut child = command.spawn().map_err(|_| GH_FAILED.to_string())?;
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        kill(&mut child);
        return Err(GH_FAILED.into());
    };
    let (send, receive) = mpsc::sync_channel(2);
    capture(stdout, send.clone(), false);
    capture(stderr, send, true);
    let deadline = Instant::now() + timeout;
    // Collected into an `Output` from the start so every early return wipes what arrived.
    let mut output = Output {
        success: false,
        stdout: Vec::new(),
        stderr: Vec::new(),
    };
    let (mut out, mut err) = (false, false);
    loop {
        if Instant::now() >= deadline {
            kill(&mut child);
            return Err(GH_TIMEOUT.into());
        }
        match receive.try_recv() {
            Ok((false, Some(bytes))) => (output.stdout, out) = (bytes, true),
            Ok((true, Some(bytes))) => (output.stderr, err) = (bytes, true),
            // A stream over the limit or unreadable fails the run.
            Ok((_, None)) => {
                kill(&mut child);
                return Err(GH_FAILED.into());
            }
            Err(mpsc::TryRecvError::Disconnected) if !out || !err => {
                kill(&mut child);
                return Err(GH_FAILED.into());
            }
            _ => {}
        }
        match child.try_wait() {
            Ok(Some(status)) if out && err => {
                output.success = status.success();
                return Ok(output);
            }
            Err(_) => {
                kill(&mut child);
                return Err(GH_FAILED.into());
            }
            _ => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Reads one stream up to the limit; `None` when it is longer or unreadable.
fn capture(
    stream: impl Read + Send + 'static,
    send: mpsc::SyncSender<(bool, Option<Vec<u8>>)>,
    stderr: bool,
) {
    std::thread::spawn(move || {
        // Room for the whole capped stream: `read_to_end` never reallocates (and so never
        // leaves an unwiped copy of a token behind).
        let mut bytes = Vec::with_capacity(LIMIT + 1);
        let result = stream.take(LIMIT as u64 + 1).read_to_end(&mut bytes);
        let kept = if result.is_ok() && bytes.len() <= LIMIT {
            Some(bytes)
        } else {
            wipe(&mut bytes);
            None
        };
        // The run already ended (timeout, the other stream failed): wipe what nobody reads.
        if let Err(mpsc::SendError((_, Some(mut bytes)))) = send.send((stderr, kept)) {
            wipe(&mut bytes);
        }
    });
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn sh(script: &str, timeout: Duration) -> Result<Output, String> {
        run_process(Path::new("/bin/sh"), &["-c", script], timeout)
    }

    #[test]
    fn children_get_no_token_variables_and_stderr_stays_apart() {
        // Synthetic programs only; never the developer machine's gh.
        std::env::set_var("GH_TOKEN", "synthetic-inherited");
        std::env::set_var("GITHUB_TOKEN", "synthetic-inherited");
        let script =
            "test -z \"$GH_TOKEN$GITHUB_TOKEN$GH_HOST\" && test \"$GH_PROMPT_DISABLED\" = 1 \
                      && printf fixture-output && printf private-diagnostic >&2";
        let out = sh(script, Duration::from_secs(5)).unwrap();
        assert!(out.success);
        assert_eq!(out.stdout, b"fixture-output");
        assert_eq!(out.stderr, b"private-diagnostic");
        assert!(!sh("exit 3", Duration::from_secs(5)).unwrap().success);
    }

    #[test]
    fn an_absolute_xdg_config_home_reaches_gh_and_a_relative_one_does_not() {
        let five = Duration::from_secs(5);
        let script = "printf %s \"$XDG_CONFIG_HOME\"";
        std::env::set_var("XDG_CONFIG_HOME", "/synthetic/config");
        assert_eq!(sh(script, five).unwrap().stdout, b"/synthetic/config");
        std::env::set_var("XDG_CONFIG_HOME", "relative/config");
        assert!(sh(script, five).unwrap().stdout.is_empty());
        std::env::remove_var("XDG_CONFIG_HOME");
        assert!(sh(script, five).unwrap().stdout.is_empty());
    }

    #[test]
    fn output_limits_timeouts_and_relative_programs_fail_without_output() {
        let five = Duration::from_secs(5);
        assert!(sh("head -c 70000 /dev/zero", five).is_err());
        assert!(sh("head -c 70000 /dev/zero >&2", five).is_err());
        assert_eq!(
            sh("head -c 65536 /dev/zero", five).unwrap().stdout.len(),
            LIMIT
        );
        let start = Instant::now();
        let error = sh("sleep 10", Duration::from_millis(100)).err().unwrap();
        assert_eq!(error, GH_TIMEOUT);
        assert!(start.elapsed() < Duration::from_secs(3));
        assert_eq!(
            run_process(Path::new("gh.exe"), &[], TIMEOUT)
                .err()
                .unwrap(),
            GH_FAILED
        );
        assert_eq!(
            run_process(Path::new("/nonexistent/gh"), &[], TIMEOUT)
                .err()
                .unwrap(),
            GH_FAILED
        );
    }
}
