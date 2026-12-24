//! The MCP part of the Docker Claude configuration (#234): user-scope stdio servers that
//! start Windows Node.js, with the Linux command and paths a hook gets ([`super::hooks`]).
//! Claude Code reads them from a file of their own (`--mcp-config`); the state file keeps its
//! Windows paths. That file outranks every scope, so a server the folder or its project
//! defines under the same name is left out here and wins as it does on Windows. The way to
//! Chrome on this PC joins as one more server (ADR-0022).
use super::hooks::{project_start, strings};
use super::paths::{project_file, Roots};
use super::Needs;
use crate::chrome_bridge::{self, Access};
use crate::i18n::Text;
use crate::profiles::files::load;
use crate::profiles::node::{get, to_file, Entries, Node};
use crate::profiles::state::MAX_STATE_BYTES;
use std::path::Path;

const SERVERS: &str = "mcpServers";
/// The project's own servers, in the workspace.
const PROJECT_FILE: &str = ".mcp.json";
pub(super) const UNREADABLE: Text = Text::new(
    "The MCP servers in .claude.json could not be read and keep their Windows paths.",
    "Die MCP-Server in .claude.json konnten nicht gelesen werden und behalten ihre Windows-Pfade.",
);

/// One server: rewritten in place when it runs Node.js over stdio.
fn project_server(server: &mut Entries, roots: &Roots, mise: bool, needs: &mut Needs) -> bool {
    let transport = get(server, "type");
    if transport.is_some_and(|kind| kind.as_str() != Some("stdio")) {
        return false;
    }
    let args = match get(server, "args") {
        Some(args) => strings(args),
        None => Some(Vec::new()),
    };
    args.is_some_and(|args| project_start(server, args, roots, mise, needs))
}

/// The servers of a configuration object by name.
fn servers(config: &Entries) -> &[(String, Node)] {
    let servers = get(config, SERVERS).and_then(Node::as_object);
    servers.map_or(&[], Vec::as_slice)
}

/// The user-scope servers of the state file that change, as an MCP configuration file; empty
/// when none does. One whose name the folder defines itself, in the state file or in the
/// `.mcp.json` of `workspace`, is left out. The server of `chrome` takes the place of the
/// user's own of that name, by the same rule.
pub(super) fn project(
    state: &Path,
    workspace: &Path,
    roots: &Roots,
    mise: bool,
    chrome: Option<&Access>,
    needs: &mut Needs,
) -> Result<Vec<u8>, String> {
    let entries = match load(state, MAX_STATE_BYTES).map_err(|_| UNREADABLE)? {
        Some(loaded) => Node::parse_object(&loaded.bytes).ok_or(UNREADABLE)?,
        None => Entries::new(),
    };
    let own = project_file(workspace, PROJECT_FILE);
    let local = get(&entries, "projects")
        .and_then(Node::as_object)
        .and_then(|projects| get(projects, roots.linux_workspace()))
        .and_then(Node::as_object);
    let defined = |name: &str| {
        get(servers(&own), name).is_some()
            || local.is_some_and(|local| get(servers(local), name).is_some())
    };
    let mut changed = Entries::new();
    let chrome = chrome.map(|access| (chrome_bridge::name(&entries), access));
    let chrome = chrome.filter(|(name, _)| !defined(name));
    if let Some((name, access)) = chrome {
        changed.push((name.to_string(), access.server()));
    }
    for (name, server) in servers(&entries) {
        if defined(name) || chrome.is_some_and(|(taken, _)| taken == name) {
            continue;
        }
        let Some(mut server) = server.as_object().cloned() else {
            continue;
        };
        if project_server(&mut server, roots, mise, needs) {
            changed.push((name.clone(), Node::Object(server)));
        }
    }
    if changed.is_empty() {
        return Ok(Vec::new());
    }
    Ok(to_file(&[(SERVERS.to_string(), Node::Object(changed))]))
}
