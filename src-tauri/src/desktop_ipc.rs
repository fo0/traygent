//! The IPC log choke point (#193): every command's body runs through [`logged`] (or its
//! siblings), which writes `ipc <command> -> ok|failed <ms>ms` at `debug` and a failure with
//! its reason (app language) at `info`. The line itself is built by `app_log::lines::ipc`.
use std::future::Future;
use std::time::Instant;
use traygent_core::app_log::{self, lines, Level};

/// An async command.
pub(crate) async fn logged<T>(
    command: &'static str,
    call: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let started = Instant::now();
    finish(command, started, call.await, false)
}

/// An async command that writes its own failure line (a session start, a sign-in, an
/// update, a row edit): its failure is a `debug` line only, never a second reason.
pub(crate) async fn logged_own<T>(
    command: &'static str,
    call: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let started = Instant::now();
    finish(command, started, call.await, true)
}

/// A synchronous command.
pub(crate) fn logged_sync<T>(
    command: &'static str,
    call: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let started = Instant::now();
    finish(command, started, call(), false)
}

fn finish<T>(
    command: &'static str,
    started: Instant,
    result: Result<T, String>,
    own_line: bool,
) -> Result<T, String> {
    let outcome = result.as_ref().map(drop).map_err(String::as_str);
    let (level, line) = lines::ipc(command, outcome, started.elapsed(), own_line);
    match level {
        Level::Info => app_log::info(&line),
        Level::Debug => app_log::debug(|| line),
    }
    result
}
