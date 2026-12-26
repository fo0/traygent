//! Programs in a distribution, started through `wsl.exe` without a window. A script and
//! everything it is about travels on standard input: nothing of it goes through the command
//! line, whose quoting `wsl.exe` does in its own way.
use crate::detect::Host;
use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, ScopedJoinHandle};
use std::time::{Duration, Instant};

/// How long a program may take to end by itself once it is cancelled and gets no more input.
const GRACE: Duration = Duration::from_secs(5);
/// How much of a complaint is passed on, in characters.
const SAID: usize = 300;

/// How Linux says that a disk is full.
pub(crate) const NO_SPACE: &str = "No space left";

/// Runs programs in one distribution as one user.
pub(crate) struct Shell {
    /// What stands before the program.
    prefix: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Trouble {
    Cancelled,
    /// `wsl.exe` did not start, or nothing came back in time.
    Silent,
    /// The exit code, and why as the program put it.
    Failed(Option<i32>, String),
}

impl Trouble {
    pub(crate) fn said(&self) -> &str {
        match self {
            Self::Failed(_, said) => said,
            _ => "",
        }
    }
}

impl Shell {
    pub(crate) fn new(host: &Host, distro: &str, user: &str) -> Self {
        let wsl = host.wsl();
        // From `/`: the folder this app runs in may be none Linux can enter.
        let args = [&wsl, "-d", distro, "-u", user, "--cd", "/", "--exec"];
        Self {
            prefix: args.map(String::from).into(),
        }
    }

    /// This system instead of a distribution: what is asked of Linux is the same.
    #[cfg(all(test, unix))]
    pub(crate) fn here() -> Self {
        Self { prefix: Vec::new() }
    }

    /// The same with the programs of `folder` before those of the system.
    #[cfg(all(test, unix))]
    pub(crate) fn with_programs(folder: &std::path::Path) -> Self {
        let path = std::env::var("PATH").unwrap();
        let path = format!("PATH={}:{path}", folder.display());
        Self {
            prefix: vec!["env".into(), path],
        }
    }

    /// What the `sh` script prints, once it ended well within `patience`.
    pub(crate) fn run(
        &self,
        script: &str,
        patience: Duration,
        stop: &AtomicBool,
    ) -> Result<Vec<u8>, Trouble> {
        let write = |mut input: ChildStdin| input.write_all(script.as_bytes());
        // A script that ends early leaves the rest unread: its exit code tells.
        let (_, printed) = self.feed(&["sh", "-s"], patience, stop, write)?;
        Ok(printed)
    }

    /// Runs `program` on what `write` gives it; `patience` begins after that.
    pub(crate) fn feed<T: Send>(
        &self,
        program: &[&str],
        patience: Duration,
        stop: &AtomicBool,
        write: impl FnOnce(ChildStdin) -> T + Send,
    ) -> Result<(T, Vec<u8>), Trouble> {
        let mut child = self.spawn(program).map_err(|_| Trouble::Silent)?;
        let (input, output, errors) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let input = input.ok_or(Trouble::Silent)?;
        thread::scope(|scope| {
            let output = scope.spawn(|| all(output));
            let errors = scope.spawn(|| all(errors));
            let writer = scope.spawn(|| write(input));
            let status = ended(&mut child, &writer, patience, stop);
            let (Ok(written), Ok(output), Ok(errors)) =
                (writer.join(), output.join(), errors.join())
            else {
                return Err(Trouble::Silent);
            };
            let status = status?;
            match status.success() {
                true => Ok((written, output)),
                false => Err(Trouble::Failed(status.code(), said(&errors, &output))),
            }
        })
    }

    fn spawn(&self, program: &[&str]) -> io::Result<Child> {
        let mut words = self
            .prefix
            .iter()
            .map(String::as_str)
            .chain(program.iter().copied());
        let mut command = Command::new(words.next().unwrap_or_default());
        command
            .args(words)
            // Its own messages; else they come in UTF-16.
            .env("WSL_UTF8", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command.spawn()
    }
}

/// Waits for the program. One that is cancelled or takes too long is ended, which also ends
/// a writer that waits for it to read on.
fn ended<T>(
    child: &mut Child,
    writer: &ScopedJoinHandle<T>,
    patience: Duration,
    stop: &AtomicBool,
) -> Result<ExitStatus, Trouble> {
    let mut written: Option<Instant> = None;
    let mut stopped: Option<Instant> = None;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            // Without the rest of its input it fails, and that is no news.
            return match stop.load(Ordering::Relaxed) && !status.success() {
                true => Err(Trouble::Cancelled),
                false => Ok(status),
            };
        }
        if stop.load(Ordering::Relaxed) {
            stopped.get_or_insert_with(Instant::now);
        }
        if writer.is_finished() {
            written.get_or_insert_with(Instant::now);
        }
        let over = |since: Option<Instant>, limit| since.is_some_and(|at| at.elapsed() > limit);
        if over(stopped, GRACE) || over(written, patience) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(match stopped {
                Some(_) => Trouble::Cancelled,
                None => Trouble::Silent,
            });
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn all(stream: Option<impl Read>) -> Vec<u8> {
    let mut read = Vec::new();
    if let Some(mut stream) = stream {
        let _ = stream.read_to_end(&mut read);
    }
    read
}

/// The first line is the reason: `tar` ends with a general one. A full disk is told wherever
/// it stands. `wsl.exe` itself uses the other stream.
fn said(errors: &[u8], output: &[u8]) -> String {
    let texts = [errors, output].map(String::from_utf8_lossy);
    let lines = || texts.iter().flat_map(|text| text.lines()).map(str::trim);
    let full = lines().find(|line| line.contains(NO_SPACE));
    let line = full.or_else(|| lines().find(|line| !line.is_empty()));
    let line = line.unwrap_or_default();
    line.chars().take(SAID).collect()
}

/// `text` as one word of an `sh` script, whatever it holds.
pub(crate) fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(all(test, unix))]
mod tests;
