//! The published ports of a Docker start (docs/SPEC.md → Ports). The start script asks this
//! executable ([`CLI_ARG`]) right before `docker run`, after a clone or a token read, which
//! host ports are free; [`crate::ports::free`] moves the taken ones.
//!
//! The output is one item per line: notices for the terminal, which start with `[`, then
//! arguments for `docker run`. The session gets the result as [`PORTS_VAR`], or an agent
//! would take the port it listens on for the one on the host.
use crate::detect::{Host, Runner, SystemRunner};
use crate::i18n::{self, Lang};
use crate::launch::quote::{literal_args, ps_literal};
use crate::ports::free::{self, HostPort};
use std::ffi::{OsStr, OsString};
use std::io::Write;

/// `--docker-ports <en|de> <docker.exe> (-p <spec>)…`
pub const CLI_ARG: &str = "--docker-ports";
/// The published ports in the container: canonical specs, separated by commas.
pub const PORTS_VAR: &str = "TRAYGENT_PORTS";
/// A busy PC has thousands of connections, about 70 bytes each in `netstat`.
const MAX_LISTING: usize = 1024 * 1024;
/// Where the `docker run` call takes them.
pub const SPLAT: &str = " @tgPorts";

/// Sets `$tgPorts`. When this executable fails or cannot start, the ports stay as they were asked for. The
/// pipeline makes PowerShell 5.1 wait for a GUI-subsystem executable.
pub fn steps(exe: &str, docker: &str, ports: &[String]) -> String {
    let flags: Vec<String> = ports
        .iter()
        .map(|port| format!("'-p',{}", ps_literal(port)))
        .collect();
    format!(
        "$tgPorts={}; try {{ $tgOut=@(& {}{} @tgPorts | ? {{ $_ }}); \
         if ($LASTEXITCODE -eq 0) {{ $tgOut -match '^\\[' | % {{ Write-Host $_ -F Yellow }}; $tgPorts=$tgOut -notmatch '^\\[' }} }} catch {{ }}",
        flags.join(","),
        ps_literal(exe),
        literal_args(&[CLI_ARG.into(), i18n::current().id().into(), docker.into()]),
    )
}

/// ASCII in both languages: PowerShell 5.1 reads the output in the console's code page.
fn notice(moved: &free::Moved) -> String {
    let free::Moved {
        from,
        to,
        container,
    } = moved;
    crate::tr!(
        en: "[traygent] Port {from} is in use, this session uses {to} instead (container port {container}).",
        de: "[traygent] Port {from} ist belegt, diese Session nutzt stattdessen {to} (Container-Port {container})."
    )
}

fn lines(specs: &[String], is_free: impl Fn(&HostPort) -> bool) -> Result<Vec<String>, String> {
    let (ports, moved) = free::settle(specs, is_free)?;
    let mut lines: Vec<String> = moved.iter().map(notice).collect();
    for port in &ports {
        lines.extend(["-p".into(), port.clone()]);
    }
    lines.extend(["-e".into(), format!("{PORTS_VAR}={}", ports.join(","))]);
    Ok(lines)
}

/// Runs [`CLI_ARG`]; `None` for any other command line.
pub fn handle(args: impl IntoIterator<Item = OsString>, stdout: &mut dyn Write) -> Option<i32> {
    let host = Host {
        windows: cfg!(windows),
        system_root: std::env::var("SystemRoot").ok(),
        ..Host::default()
    };
    let runner = SystemRunner {
        max_output: MAX_LISTING,
        ..SystemRunner::default()
    };
    handle_with(args, stdout, &runner, &host.netstat(), free::bindable)
}

fn handle_with(
    args: impl IntoIterator<Item = OsString>,
    stdout: &mut dyn Write,
    runner: &dyn Runner,
    netstat: &str,
    bindable: impl Fn(bool, u16) -> bool,
) -> Option<i32> {
    let mut args = args.into_iter();
    if args.next().as_deref() != Some(OsStr::new(CLI_ARG)) {
        return None;
    }
    let args: Option<Vec<String>> = args.map(|arg| arg.into_string().ok()).collect();
    let args = args.unwrap_or_default();
    let [lang, docker, flags @ ..] = args.as_slice() else {
        return Some(1);
    };
    i18n::set_current(match lang.as_str() {
        "de" => Lang::De,
        _ => Lang::En,
    });
    let specs: Vec<String> = flags.iter().filter(|flag| *flag != "-p").cloned().collect();
    let taken = free::taken(runner, docker, netstat);
    let is_free = |wanted: &HostPort| !taken.blocks(wanted) && bindable(wanted.udp, wanted.port);
    let written = lines(&specs, is_free)
        .ok()
        .and_then(|lines| writeln!(stdout, "{}", lines.join("\n")).ok());
    Some(if written.is_some() { 0 } else { 1 })
}

#[cfg(test)]
mod tests;
