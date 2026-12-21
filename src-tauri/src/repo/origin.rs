//! The GitHub repository a plain folder is a clone of (docs/adr/0018 → Composer → Folder,
//! Security → Folder check): one read of the folder's `origin` URL and its classification.
//!
//! The folder's `.git/config` is untrusted, so the read is exactly
//! `git -C <folder> config --local --no-includes --get remote.origin.url` — no command that
//! reads the index or the work tree, no include followed, no `url.*.insteadOf` applied — in a
//! cleared environment ([`GitRunner`]). Only the validated `{ owner, name }` leaves this
//! module: the raw `origin` string is never stored, logged or put into an error.
use crate::detect::{RunError, RunOutput, Runner};
use crate::github::process::KEPT;
use crate::launch::cloud::{NEEDS_GITHUB_REPO, NEEDS_LOCAL_FOLDER};
use crate::launch::{is_network_path, is_windows_absolute, GIT_MISSING};
use crate::models::RepoRef;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// What follows `-C <folder>`.
pub const CONFIG_ARGS: [&str; 5] = [
    "config",
    "--local",
    "--no-includes",
    "--get",
    "remote.origin.url",
];
pub const TIMEOUT: Duration = Duration::from_secs(5);
/// A longer answer is no repository URL; the run fails.
pub const MAX_OUTPUT: usize = 4 * 1024;
const HOST: &str = "github.com";

/// The repository `folder` (normalized) is a clone of. A network path is refused before
/// Git runs; a missing Git is named; anything else — no repository, no `origin`, another
/// host, a Git refusal (dubious ownership), a timeout — is „no GitHub repository“.
pub fn read(runner: &dyn Runner, git: &str, folder: &str) -> Result<RepoRef, String> {
    if is_network_path(folder) {
        return Err(NEEDS_LOCAL_FOLDER.into());
    }
    if !is_windows_absolute(git) {
        return Err(crate::launch::texts::not_absolute("Git"));
    }
    let mut args = vec!["-C", folder];
    args.extend(CONFIG_ARGS);
    match runner.run(git, &args) {
        Ok(output) if output.success => {
            classify(&output.stdout).ok_or_else(|| NEEDS_GITHUB_REPO.into())
        }
        Err(RunError::Missing) => Err(GIT_MISSING.into()),
        _ => Err(NEEDS_GITHUB_REPO.into()),
    }
}

/// An `origin` value as Git prints it (one line). Only the URL forms count —
/// `https://github.com/<owner>/<name>[.git]`, `git@github.com:<owner>/<name>[.git]` and
/// `ssh://git@github.com/<owner>/<name>[.git]` — never the `owner/name` slug or search form
/// of the folder field, so a relative-path remote is not taken for a GitHub repository. An
/// HTTPS userinfo part (`user[:secret]@`) is dropped before the host is compared; the SSH
/// forms take exactly the user `git`. A line with whitespace, a control character, `#`,
/// `?` or `\` is refused outright, so no fragment, query or backslash can hide a host.
pub fn classify(origin: &str) -> Option<RepoRef> {
    let line = origin
        .strip_suffix('\n')
        .map_or(origin, |line| line.strip_suffix('\r').unwrap_or(line));
    let refused = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '#' | '?' | '\\');
    if line.is_empty() || line.contains(refused) {
        return None;
    }
    let path = if let Some(rest) = super::strip_prefix_ci(line, "https://") {
        let (authority, path) = rest.split_once('/')?;
        let host = authority.rsplit('@').next()?;
        host.eq_ignore_ascii_case(HOST).then_some(path)?
    } else {
        let (authority, path) = match super::strip_prefix_ci(line, "ssh://") {
            Some(rest) => rest.split_once('/')?,
            // The scp-like form `git@host:path`.
            None if !line.contains("://") => line.split_once(':')?,
            None => return None,
        };
        let host = authority.strip_prefix("git@")?;
        host.eq_ignore_ascii_case(HOST).then_some(path)?
    };
    let (owner, name) = path.split_once('/')?;
    super::repo(owner, name)
}

/// Where Git's repository search stops: the parent of the folder that follows a leading
/// `-C`, none for a folder without a parent (a drive root).
fn ceiling<'a>(args: &[&'a str]) -> Option<&'a str> {
    let ["-C", folder, ..] = args else {
        return None;
    };
    let trimmed = folder.trim_end_matches(['\\', '/']);
    let index = trimmed.rfind(['\\', '/'])?;
    let parent = &trimmed[..index];
    // `C:\Code` and `/srv` have the root as parent, which keeps its separator.
    if parent.is_empty() || parent.ends_with(':') {
        Some(&trimmed[..=index])
    } else {
        Some(parent)
    }
}

/// Git splits `GIT_CEILING_DIRECTORIES` at the platform's path-list separator, with no
/// escape.
const LIST_SEPARATOR: char = if cfg!(windows) { ';' } else { ':' };

/// Whether `parent` reaches Git as one ceiling entry: a parent holding the list separator
/// (`C:\Code;old` on Windows) would be split into entries that stop nothing.
fn is_single_entry(parent: &str, separator: char) -> bool {
    !parent.contains(separator)
}

/// Runs the config read: Git by absolute path, the environment cleared to [`KEPT`] (shared
/// with `github/process.rs`: no `GIT_*`, no token, no askpass variable) plus
/// `GIT_TERMINAL_PROMPT=0` and `GIT_CEILING_DIRECTORIES=<parent of the folder>`, stdin
/// closed, stderr dropped, no console window, never started in the folder it reads, ended
/// after `timeout`, and failed when stdout exceeds [`MAX_OUTPUT`]. A folder whose parent
/// cannot be one ceiling entry is refused before Git runs (fail closed, BACKLOG #117).
pub struct GitRunner {
    pub timeout: Duration,
}

impl Default for GitRunner {
    fn default() -> Self {
        Self { timeout: TIMEOUT }
    }
}

impl Runner for GitRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, RunError> {
        if !Path::new(program).is_absolute() {
            return Err(RunError::Failed);
        }
        let ceiling = ceiling(args);
        if ceiling.is_some_and(|parent| !is_single_entry(parent, LIST_SEPARATOR)) {
            return Err(RunError::Failed);
        }
        let mut command = Command::new(program);
        command
            .args(args)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for name in KEPT {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command.env("GIT_TERMINAL_PROMPT", "0");
        if let Some(parent) = ceiling {
            command.env("GIT_CEILING_DIRECTORIES", parent);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
            let root = std::env::var_os("SystemRoot").ok_or(RunError::Failed)?;
            let system = std::path::PathBuf::from(root).join("System32");
            command.env("PATH", &system).current_dir(system);
        }
        #[cfg(not(windows))]
        command.env("PATH", "/usr/bin:/bin").current_dir("/");
        let mut child = command.spawn().map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => RunError::Missing,
            _ => RunError::Failed,
        })?;
        let stdout = child.stdout.take();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let read = stdout.map(|stdout| {
                stdout
                    .take(MAX_OUTPUT as u64 + 1)
                    .read_to_end(&mut bytes)
                    .is_ok()
            });
            let _ = sender.send((read == Some(true)).then_some(bytes));
        });
        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                result => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(match result {
                        Ok(_) => RunError::Timeout,
                        Err(_) => RunError::Failed,
                    });
                }
            }
        };
        let bytes = receiver
            .recv_timeout(Duration::from_millis(500))
            .ok()
            .flatten()
            .filter(|bytes| bytes.len() <= MAX_OUTPUT)
            .ok_or(RunError::Failed)?;
        Ok(RunOutput {
            success: status.success(),
            stdout: String::from_utf8(bytes).map_err(|_| RunError::Failed)?,
        })
    }
}

#[cfg(test)]
mod tests;
