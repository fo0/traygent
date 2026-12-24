//! The hidden sign-in of a profile (#41, log level „Info“): the plan of
//! [`crate::launch::hidden_login_plan`] runs without a window, stdin closed, for at most
//! [`LOGIN_LIMIT`]. One sign-in per profile at a time; a cancel, the limit or the app's exit
//! ends the whole process tree.
//!
//! stdout and stderr go to the null device: the CLI's output can hold the sign-in URL or a
//! code, so it never reaches Traygent's memory, a log or the panel.
use super::status::Key;
use crate::i18n::Text;
use crate::launch::HiddenLogin;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a hidden sign-in may take before it is ended.
pub const LOGIN_LIMIT: Duration = Duration::from_secs(5 * 60);
/// How long the app's exit waits for running sign-ins to end their process trees.
pub const EXIT_WAIT: Duration = Duration::from_secs(3);
pub const LOGIN_FAILED: Text = Text::new("Sign-in failed.", "Anmeldung fehlgeschlagen.");
pub const LOGIN_TIMEOUT: Text = Text::new("Sign-in timed out.", "Anmeldung abgelaufen.");
pub const LOGIN_CANCELLED: Text = Text::new("Sign-in cancelled.", "Anmeldung abgebrochen.");
pub const LOGIN_RUNNING: Text = Text::new(
    "The sign-in is already running.",
    "Die Anmeldung läuft bereits.",
);
const POLL: Duration = Duration::from_millis(50);

/// How a hidden sign-in ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginEnd {
    /// The process exited; `None` without a code (ended by a signal).
    Exited(Option<i32>),
    TimedOut,
    Cancelled,
    /// The process could not be started.
    NotStarted,
}

/// Only exit code 0 is a sign-in; everything else is the matching message in the app language.
pub fn verdict(end: &LoginEnd) -> Result<(), &'static str> {
    match end {
        LoginEnd::Exited(Some(0)) => Ok(()),
        LoginEnd::Exited(_) | LoginEnd::NotStarted => Err(LOGIN_FAILED.get()),
        LoginEnd::TimedOut => Err(LOGIN_TIMEOUT.get()),
        LoginEnd::Cancelled => Err(LOGIN_CANCELLED.get()),
    }
}

/// Runs a hidden sign-in; injected so the decision logic is tested without a CLI.
pub trait LoginRunner: Sync {
    fn run(&self, plan: &HiddenLogin, cancel: &AtomicBool, limit: Duration) -> LoginEnd;
}

/// The real process: [`run_hidden`].
pub struct ProcessLoginRunner;

impl LoginRunner for ProcessLoginRunner {
    fn run(&self, plan: &HiddenLogin, cancel: &AtomicBool, limit: Duration) -> LoginEnd {
        run_hidden(
            Path::new(&plan.program),
            &plan.args,
            &plan.cwd,
            cancel,
            limit,
        )
    }
}

/// One process without a window: absolute program only, stdin closed, stdout and stderr to
/// the null device. Polls for its end first, then `cancel` and `limit`; the last two end the
/// process tree. A process that ended in the same tick as a cancel counts as ended.
pub fn run_hidden(
    program: &Path,
    args: &[String],
    cwd: &str,
    cancel: &AtomicBool,
    limit: Duration,
) -> LoginEnd {
    let Some(mut command) = hidden_command(program, args, cwd) else {
        return LoginEnd::NotStarted;
    };
    let Ok(mut child) = command.stdout(Stdio::null()).spawn() else {
        return LoginEnd::NotStarted;
    };
    watch_child(&mut child, cancel, limit)
}

/// The command of a hidden process, shared with the quota read of the Claude Code CLI
/// (`quota/claude_cli.rs`) and the Playwright server (`chrome_bridge/server.rs`): absolute
/// program only (`None` otherwise), no window, stdin closed, stderr to the null device. The
/// caller chooses stdout, and stdin if it writes.
pub(crate) fn hidden_command(program: &Path, args: &[String], cwd: &str) -> Option<Command> {
    if !program.is_absolute() {
        return None;
    }
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    Some(command)
}

/// Waits for a started hidden process: its end, `cancel` or `limit`; the last two end the
/// process tree ([`end_tree`]).
pub(crate) fn watch_child(child: &mut Child, cancel: &AtomicBool, limit: Duration) -> LoginEnd {
    let deadline = Instant::now() + limit;
    let poll = |child: &mut Child| child.try_wait().map(|status| status.map(|s| s.code()));
    watch(child, poll, end_tree, cancel, deadline)
}

/// The wait loop of [`run_hidden`]: `poll` first — a process that ended in the same tick as
/// a cancel or the limit counts as ended —, then `cancel`, then `deadline`, which `stop` the
/// process.
fn watch<P>(
    process: &mut P,
    mut poll: impl FnMut(&mut P) -> std::io::Result<Option<Option<i32>>>,
    mut stop: impl FnMut(&mut P),
    cancel: &AtomicBool,
    deadline: Instant,
) -> LoginEnd {
    loop {
        match poll(process) {
            Ok(Some(code)) => return LoginEnd::Exited(code),
            Ok(None) if cancel.load(Ordering::SeqCst) => {
                stop(process);
                return LoginEnd::Cancelled;
            }
            Ok(None) if Instant::now() >= deadline => {
                stop(process);
                return LoginEnd::TimedOut;
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(_) => {
                stop(process);
                return LoginEnd::Exited(None);
            }
        }
    }
}

/// Ends the process and everything it started (the CLI under PowerShell): the tree through
/// [`crate::detect::runner::kill_tree`] on Windows (absolute `taskkill`, bounded wait), then
/// the process itself. The Playwright server of a Docker session ends the same way
/// (`chrome_bridge/server.rs`).
pub(crate) fn end_tree(child: &mut Child) {
    #[cfg(windows)]
    crate::detect::runner::kill_tree(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

static RUNNING: Mutex<Vec<(Key, Arc<AtomicBool>)>> = Mutex::new(Vec::new());

/// The registration of a running sign-in; dropping it (also while unwinding) frees the
/// profile.
pub struct Ticket {
    cancel: Arc<AtomicBool>,
}

/// Registers a sign-in of `key`; refused while one runs for it.
pub fn begin(key: Key) -> Result<Ticket, &'static str> {
    let mut running = lock(&RUNNING);
    if running.iter().any(|(listed, _)| *listed == key) {
        return Err(LOGIN_RUNNING.get());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    running.push((key, Arc::clone(&cancel)));
    Ok(Ticket { cancel })
}

impl Drop for Ticket {
    fn drop(&mut self) {
        lock(&RUNNING).retain(|(_, flag)| !Arc::ptr_eq(flag, &self.cancel));
    }
}

/// Asks the running sign-in of `key` to end; false when none is registered.
pub fn cancel(key: &Key) -> bool {
    let running = lock(&RUNNING);
    let found = running.iter().find(|(listed, _)| listed == key);
    if let Some((_, flag)) = found {
        flag.store(true, Ordering::SeqCst);
    }
    found.is_some()
}

/// Whether a sign-in of `key` is registered.
pub fn running(key: &Key) -> bool {
    lock(&RUNNING).iter().any(|(listed, _)| listed == key)
}

/// Whether any sign-in is registered; an automatic app update waits for it (ADR-0020).
pub fn any_running() -> bool {
    !lock(&RUNNING).is_empty()
}

/// The app exits: asks every running sign-in to end and waits at most `wait` for their
/// process trees (best effort). True when none is left.
pub fn end_all(wait: Duration) -> bool {
    for (_, flag) in lock(&RUNNING).iter() {
        flag.store(true, Ordering::SeqCst);
    }
    let deadline = Instant::now() + wait;
    loop {
        if lock(&RUNNING).is_empty() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Runs the ticket's sign-in to its end: `Ok` only after exit code 0.
pub fn sign_in(
    runner: &dyn LoginRunner,
    plan: &HiddenLogin,
    ticket: &Ticket,
) -> Result<(), String> {
    // Cancelled while it was being prepared: nothing starts.
    if ticket.cancel.load(Ordering::SeqCst) {
        return Err(LOGIN_CANCELLED.into());
    }
    let end = runner.run(plan, &ticket.cancel, LOGIN_LIMIT);
    verdict(&end).map_err(String::from)
}

#[cfg(test)]
mod tests;
