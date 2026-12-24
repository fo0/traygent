//! The hooks part of the Docker Claude configuration (#55): command hooks of the user
//! `settings.json` in exec form (`command` + `args`) that start Windows Node.js get a Linux
//! command, and their absolute path arguments under a mounted directory get the container
//! path. Everything else stays as it is. [`super::mcp`] follows the same Node.js rule.
use super::paths::{Roots, WindowsPath};
use super::Needs;
use crate::i18n::Text;
use crate::profiles::files::MAX_FILE_BYTES;
use crate::profiles::node::{get, set, to_file, Entries, Node};
use serde_json::Value;
use std::io::Read;
use std::path::Path;

/// The container's own Node.js, found on PATH.
pub(super) const NATIVE_NODE: &str = "node";
/// Starts the exact Node.js version given as its first argument (mise).
pub(super) const NODE_HOOK: &str = "/opt/traygent/node-hook";
/// Node options whose next argument is code, never a path.
const CODE_FLAGS: [&str; 5] = ["-e", "--eval", "-p", "--print", "-pe"];

pub(super) const READ_FAILED: Text = Text::new(
    "The Claude settings (settings.json) could not be read.",
    "Die Claude-Einstellungen (settings.json) konnten nicht gelesen werden.",
);
pub(super) const TOO_LARGE: Text = Text::new(
    "The Claude settings (settings.json) are too large.",
    "Die Claude-Einstellungen (settings.json) sind zu groß.",
);
pub(super) const NOT_AN_OBJECT: Text = Text::new(
    "The Claude settings (settings.json) are not a valid JSON object.",
    "Die Claude-Einstellungen (settings.json) sind kein gültiges JSON-Objekt.",
);

/// How a command starts Node.js: `Some(version)` for an exact `vX.Y.Z` install directory.
fn node_command(command: &str) -> Option<Option<String>> {
    let bare =
        |name: &str| name.eq_ignore_ascii_case("node") || name.eq_ignore_ascii_case("node.exe");
    if bare(command) {
        return Some(None);
    }
    let path = WindowsPath::parse(command)?;
    let (file, dirs) = path.parts.split_last()?;
    bare(file).then(|| dirs.last().and_then(|dir| exact_version(dir)))
}

/// `24.21.0` from `v24.21.0`: three plain numbers, no leading zeros.
fn exact_version(dir: &str) -> Option<String> {
    let version = dir.strip_prefix(['v', 'V'])?;
    let number = |part: &str| {
        (1..=9).contains(&part.len())
            && part.bytes().all(|byte| byte.is_ascii_digit())
            && (part == "0" || !part.starts_with('0'))
    };
    let parts: Vec<&str> = version.split('.').collect();
    (parts.len() == 3 && parts.iter().all(|part| number(part))).then(|| version.to_string())
}

/// The arguments with every genuine path mapped; code after `-e` and its kin stays as is.
/// The script Node.js starts, the first argument that is no option, joins `needs` with the
/// Standard folder it lies in.
fn map_args(args: &[String], roots: &Roots, needs: &mut Needs) -> Vec<String> {
    let mut script = false;
    let mut code = false;
    let mut eval = false;
    let mut mapped = Vec::with_capacity(args.len());
    for arg in args {
        if code {
            code = false;
            mapped.push(arg.clone());
        } else if !script && CODE_FLAGS.contains(&arg.as_str()) {
            (code, eval) = (true, true);
            mapped.push(arg.clone());
        } else {
            let starts = !script && !eval && !arg.starts_with('-');
            script |= !arg.starts_with('-');
            mapped.push(match roots.map(arg) {
                Some(path) => {
                    if starts {
                        needs.mounts.extend(roots.folder_of_script(&path));
                    }
                    path.linux
                }
                None => arg.clone(),
            });
        }
    }
    mapped
}

fn text(value: &str) -> Node {
    Node::Leaf(Value::String(value.to_string()))
}

/// `command` and `args` of `entries` rewritten in place when they start Node.js on Windows;
/// what that needs in the container joins `needs`. `false` when nothing changes.
pub(super) fn project_start(
    entries: &mut Entries,
    args: Vec<String>,
    roots: &Roots,
    mise: bool,
    needs: &mut Needs,
) -> bool {
    let Some(command) = get(entries, "command").and_then(Node::as_str) else {
        return false;
    };
    let Some(version) = node_command(command) else {
        return false;
    };
    let mut new_args = map_args(&args, roots, needs);
    let new_command = match version.filter(|_| mise) {
        Some(version) => {
            needs.pins.insert(version.clone());
            new_args.insert(0, version);
            NODE_HOOK
        }
        None => NATIVE_NODE,
    };
    if new_command == command && new_args == args {
        return false;
    }
    set(entries, "command", text(new_command));
    set(
        entries,
        "args",
        Node::Array(new_args.iter().map(|arg| text(arg)).collect()),
    );
    true
}

/// `args` when it is an array of nothing but strings.
pub(super) fn strings(args: &Node) -> Option<Vec<String>> {
    let args = args.as_strings()?;
    Some(args.into_iter().map(str::to_string).collect())
}

/// One hook handler: rewritten in place when it is a Node.js command hook in exec form.
fn project_handler(handler: &mut Entries, roots: &Roots, mise: bool, needs: &mut Needs) -> bool {
    if get(handler, "type").and_then(Node::as_str) != Some("command") {
        return false;
    }
    let Some(args) = get(handler, "args").and_then(strings) else {
        return false;
    };
    project_start(handler, args, roots, mise, needs)
}

/// The objects of an array value; anything else has none.
fn objects(node: &mut Node) -> impl Iterator<Item = &mut Entries> {
    let items = match node {
        Node::Array(items) => items.as_mut_slice(),
        _ => &mut [],
    };
    items.iter_mut().filter_map(|item| match item {
        Node::Object(entries) => Some(entries),
        _ => None,
    })
}

/// The projected settings; `None` when no hook needs any.
pub(super) fn project(
    settings: &[u8],
    roots: &Roots,
    mise: bool,
    needs: &mut Needs,
) -> Result<Option<Vec<u8>>, String> {
    let mut entries = Node::parse_object(settings).ok_or(NOT_AN_OBJECT)?;
    let mut changed = false;
    for (key, events) in entries.iter_mut() {
        let Node::Object(events) = events else {
            continue;
        };
        if key != "hooks" {
            continue;
        }
        for (_, groups) in events.iter_mut() {
            for group in objects(groups) {
                for (name, handlers) in group.iter_mut() {
                    if name != "hooks" {
                        continue;
                    }
                    for handler in objects(handlers) {
                        changed |= project_handler(handler, roots, mise, needs);
                    }
                }
            }
        }
    }
    Ok(changed.then(|| to_file(&entries)))
}

/// The content of `settings`; `None` when the file is missing.
pub(super) fn read(settings: &Path) -> Result<Option<Vec<u8>>, String> {
    if std::fs::symlink_metadata(settings).is_ok_and(|m| !m.is_file()) {
        return Err(READ_FAILED.into());
    }
    let file = match std::fs::File::open(settings) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(READ_FAILED.into()),
        Ok(file) => file,
    };
    let mut bytes = Vec::new();
    let read = file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes);
    read.map_err(|_| READ_FAILED)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(TOO_LARGE.into());
    }
    Ok(Some(bytes))
}
