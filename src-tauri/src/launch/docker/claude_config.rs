//! What a Docker Claude session needs of the selected profile's Windows configuration (#55,
//! #234): hooks ([`hooks`]) and MCP servers ([`mcp`]) with Linux commands and paths, the
//! Standard folders those name ([`paths`]), plugins of local marketplaces ([`plugins`]) and
//! the workspace's trust ([`crate::profiles::trust`]). The launch script runs this as a
//! private CLI ([`CLI_ARG`]) right before `docker run`, mounts the two files it writes and
//! reads the rest from its output, one item per line:
//!
//! - `nodes <versions>`: the exact Node.js versions to prepare, always one line
//! - `mount <name>`: a folder of the Standard home, mounted below [`paths::STANDARD_FOLDERS`]
//! - `plugin <path>`: a plugin's directory in the container
//!
//! Of the configuration itself only the trust entry is ever written.
use crate::chrome_bridge::Access;
use crate::i18n::{self, Lang, Text};
use paths::Roots;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

mod hooks;
mod mcp;
mod paths;
mod plugins;
pub(super) use paths::STANDARD_FOLDERS;

/// `--docker-claude-config <selected config dir> <standard config dir or selected>
/// <state file> <Windows workspace> <Linux workspace> <settings output> <MCP output> <1|0>`,
/// then what the start leaves out ([`left_out`]) and its way to Chrome on this PC ([`Access`]).
pub const CLI_ARG: &str = "--docker-claude-config";
const NO_MCP: &str = "--no-mcp";
const NO_PLUGINS: &str = "--no-plugins";
const SETTINGS_FILE: &str = "settings.json";

/// The launch script sets it for this CLI to the app language (`en`, `de`): the process
/// starts without the service, so it has no other way to learn it.
pub const LANG_VAR: &str = super::init::LANG_VAR;

const USAGE: Text = Text::new(
    "Usage: --docker-claude-config <profile folder> <default folder> <state file> <Windows working folder> <Linux working folder> <settings output> <MCP output> <1|0> [--no-mcp] [--no-plugins] [--chrome=<port>:<token>]",
    "Aufruf: --docker-claude-config <Profilordner> <Standardordner> <Zustandsdatei> <Windows-Arbeitsordner> <Linux-Arbeitsordner> <Einstellungs-Ausgabe> <MCP-Ausgabe> <1|0> [--no-mcp] [--no-plugins] [--chrome=<Port>:<Token>]",
);
const WRITE_FAILED: Text = Text::new(
    "The Claude configuration for Docker could not be written.",
    "Die Claude-Konfiguration für Docker konnte nicht geschrieben werden.",
);
const SAME_FILE: Text = Text::new(
    "An output file must not be a file of the Claude configuration.",
    "Eine Ausgabedatei darf keine Datei der Claude-Konfiguration sein.",
);

/// What a start with `agent_args` must not add, as arguments of this CLI: the user's extra
/// arguments may turn the user scope off or accept only MCP servers they name, and what
/// Traygent passes would bring it back. `--restricted` turns only plugins off, and of two
/// plugins of one name Traygent's `--plugin-dir`, the first, would win over the user's own.
/// Behind `--` nothing is an option.
pub(super) fn left_out(agent_args: &[String]) -> Vec<String> {
    const SOURCES: &str = "--setting-sources";
    let end = agent_args.iter().position(|arg| arg == "--");
    let options = &agent_args[..end.unwrap_or(agent_args.len())];
    let has = |flag: &str| {
        let mut rests = options.iter().filter_map(|arg| arg.strip_prefix(flag));
        rests.any(|rest| rest.is_empty() || rest.starts_with('='))
    };
    let sources = options.iter().enumerate().rev().find_map(|(at, arg)| {
        let list = arg.strip_prefix(SOURCES)?;
        match list {
            "" => Some(options.get(at + 1).map_or("", String::as_str)),
            _ => list.strip_prefix('='),
        }
    });
    let without_user = |list: &str| !list.split(',').any(|source| source.trim() == "user");
    let both = has("--bare") || sources.is_some_and(without_user);
    let no_mcp = both || has("--strict-mcp-config");
    let own_plugins = has("--plugin-dir") || has("--plugin-url");
    let no_plugins = both || own_plugins || has("--restricted");
    let left = [(no_mcp, NO_MCP), (no_plugins, NO_PLUGINS)];
    let left = left.iter().filter(|(out, _)| *out);
    left.map(|(_, flag)| flag.to_string()).collect()
}

/// What the projected hooks and MCP servers need in the container.
#[derive(Debug, Default, PartialEq, Eq)]
struct Needs {
    /// Exact Node.js versions to prepare before Claude starts its hook timers.
    pins: BTreeSet<String>,
    /// Folders of the Standard home that hold a script to start.
    mounts: BTreeSet<String>,
}

/// One run: the files it reads, the two it writes and how paths map.
struct Job {
    settings: PathBuf,
    plugins: PathBuf,
    state: PathBuf,
    workspace: PathBuf,
    settings_out: PathBuf,
    mcp_out: PathBuf,
    roots: Roots,
    mise: bool,
    with_mcp: bool,
    with_plugins: bool,
    chrome: Option<Access>,
}

fn same_file(first: &Path, second: &Path) -> bool {
    matches!((first.canonicalize(), second.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

impl Job {
    fn parse(args: Vec<OsString>) -> Result<Self, String> {
        let args: Vec<String> = args
            .into_iter()
            .map(OsString::into_string)
            .collect::<Result<_, _>>()
            .map_err(|_| USAGE)?;
        let [selected, standard, state, workspace, linux, settings_out, mcp_out, mise, left_out @ ..] =
            args.as_slice()
        else {
            return Err(USAGE.into());
        };
        let mise = match mise.as_str() {
            "1" => true,
            "0" => false,
            _ => return Err(USAGE.into()),
        };
        let chrome = left_out.iter().find_map(|arg| Access::parse(arg));
        if left_out
            .iter()
            .any(|arg| arg != NO_MCP && arg != NO_PLUGINS && Access::parse(arg).is_none())
        {
            return Err(USAGE.into());
        }
        let with = |flag: &str| !left_out.iter().any(|arg| arg == flag);
        let roots = Roots::new(selected, standard, workspace, linux)?;
        let selected = Path::new(selected);
        Ok(Self {
            settings: selected.join(SETTINGS_FILE),
            plugins: selected.join(plugins::PLUGINS_DIR),
            state: state.into(),
            workspace: workspace.into(),
            settings_out: settings_out.into(),
            mcp_out: mcp_out.into(),
            roots: roots.with_folders_of(Path::new(standard)),
            mise,
            with_mcp: with(NO_MCP),
            with_plugins: with(NO_PLUGINS),
            chrome,
        })
    }

    /// Every part on its own: one that has to leave something as it is adds a line to the
    /// result and the others go on. An error means the output itself failed.
    fn run(&self, stdout: &mut dyn Write) -> Result<Vec<String>, String> {
        for output in [&self.settings_out, &self.mcp_out] {
            if same_file(output, &self.settings) || same_file(output, &self.state) {
                return Err(SAME_FILE.into());
            }
        }
        let write = |path: &Path, bytes: Vec<u8>| {
            std::fs::write(path, bytes).map_err(|_| String::from(WRITE_FAILED))
        };
        let (roots, mise) = (&self.roots, self.mise);
        let settings = hooks::read(&self.settings);
        let settings = settings.map(|bytes| bytes.unwrap_or_else(|| b"{}".to_vec()));
        let mut needs = Needs::default();
        let mut project = || {
            let hooks = settings.as_ref().map_err(String::clone);
            let hooks = hooks.and_then(|bytes| hooks::project(bytes, roots, mise, &mut needs));
            let chrome = self.chrome.as_ref();
            let (state, workspace) = (&self.state, &self.workspace);
            let servers = self
                .with_mcp
                .then(|| mcp::project(state, workspace, roots, mise, chrome, &mut needs));
            (hooks, servers)
        };
        // A path of one entry may lie in the folder another one brings: the first round finds
        // every folder, the second maps with all of them.
        let _ = project();
        let (hooks, servers) = project();
        let mut left = Vec::new();
        let mut plugins = Vec::new();
        match hooks {
            Ok(projected) => write(&self.settings_out, projected.unwrap_or_default())?,
            Err(message) => left.push(message),
        }
        if let (true, Ok(settings)) = (self.with_plugins, &settings) {
            match plugins::dirs(settings, &self.workspace, &self.plugins, roots) {
                Ok(dirs) => plugins = dirs,
                Err(message) => left.push(message),
            }
        }
        match servers {
            Some(Ok(servers)) => write(&self.mcp_out, servers)?,
            Some(Err(message)) => left.push(message),
            None => {}
        }
        let pins: Vec<String> = needs.pins.into_iter().collect();
        let mut lines = vec![format!("nodes {}", pins.join(" "))];
        lines.extend(needs.mounts.iter().map(|name| format!("mount {name}")));
        lines.extend(plugins.iter().map(|dir| format!("plugin {dir}")));
        writeln!(stdout, "{}", lines.join("\n")).map_err(|_| WRITE_FAILED)?;
        if let Err(reason) = crate::profiles::trust::trust(&self.state, roots.linux_workspace()) {
            left.push(crate::tr!(
                en: "Claude Code will ask whether you trust this folder. {reason}",
                de: "Claude Code wird fragen, ob du diesem Ordner vertraust. {reason}"
            ));
        }
        Ok(left)
    }
}

/// The private CLI: `None` unless `args` (without the program name) start with
/// [`CLI_ARG`]. Exit 2: something of the configuration was left as it is, the start goes
/// on. No message ever quotes the settings or the state file's values.
pub fn handle(
    args: impl IntoIterator<Item = OsString>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Option<i32> {
    let mut args = args.into_iter();
    if args.next().as_deref() != Some(std::ffi::OsStr::new(CLI_ARG)) {
        return None;
    }
    if let Some(lang) = std::env::var_os(LANG_VAR) {
        i18n::set_current(match lang.to_str() {
            Some("de") => Lang::De,
            _ => Lang::En,
        });
    }
    let (code, lines) = match Job::parse(args.collect()).and_then(|job| job.run(stdout)) {
        Ok(left) if left.is_empty() => (0, left),
        Ok(left) => (2, left),
        Err(message) => (1, vec![message]),
    };
    for line in lines {
        let _ = writeln!(stderr, "{line}");
    }
    Some(code)
}

#[cfg(test)]
mod tests;
