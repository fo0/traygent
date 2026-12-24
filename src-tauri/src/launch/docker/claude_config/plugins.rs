//! The plugins part of the Docker Claude configuration (#234): an enabled plugin from a
//! marketplace that is a Windows folder is loaded from its installed copy (`--plugin-dir`).
//! Claude Code never gets the marketplace's container path: it would write that into the
//! registry the Windows CLI uses, too. Only read here.
use super::paths::{WindowsPath, CLAUDE_HOME};
use crate::i18n::Text;
use crate::profiles::files::{load, MAX_FILE_BYTES};
use crate::profiles::node::{get, set, Entries, Node};
use serde_json::Value;
use std::path::Path;

/// The project's settings in the workspace, the later one wins.
const PROJECT_SETTINGS: [&str; 2] = ["settings.json", "settings.local.json"];
const ENABLED: &str = "enabledPlugins";
/// The registry's folder in the config directory.
pub(super) const PLUGINS_DIR: &str = "plugins";
/// The installed copies inside it.
const CACHE_DIR: &str = "cache";
pub(super) const UNREADABLE: Text = Text::new(
    "The Claude plugin registry could not be read. Plugins from a local folder are missing in Docker.",
    "Das Claude-Plugin-Verzeichnis konnte nicht gelesen werden. Plugins aus einem lokalen Ordner fehlen in Docker.",
);

/// A registry file; empty when it is missing.
fn registry(path: &Path) -> Result<Entries, String> {
    match load(path, MAX_FILE_BYTES).map_err(|_| UNREADABLE)? {
        Some(loaded) => Ok(Node::parse_object(&loaded.bytes).ok_or(UNREADABLE)?),
        None => Ok(Entries::new()),
    }
}

fn object<'a>(entries: &'a [(String, Node)], key: &str) -> Option<&'a Entries> {
    get(entries, key).and_then(Node::as_object)
}

/// Whether a marketplace entry's source is a folder or file on Windows.
fn is_local(marketplace: &Entries) -> bool {
    let Some(source) = object(marketplace, "source") else {
        return false;
    };
    let text = |key: &str| get(source, key).and_then(Node::as_str);
    matches!(text("source"), Some("directory" | "file"))
        && text("path").is_some_and(|path| WindowsPath::parse(path).is_some())
}

/// The container path of an installed copy
/// (`<home>\plugins\cache\<marketplace>\<plugin>\<version>`) that exists in the registry
/// folder `plugins`. The home does not count: the profiles share that folder, and every start
/// of the CLI notes its own there, a container's (`/home/node/.claude/…`) included.
/// PowerShell reads the path from this process's output in the console's code page, so it has
/// to be plain ASCII; no argument of a start holds `"` (ADR-0003).
fn container_dir(install_path: &str, plugins: &Path) -> Option<String> {
    let parts: Vec<&str> = install_path.split(['\\', '/']).collect();
    let [.., registry, cache, marketplace, plugin, version] = parts[..] else {
        return None;
    };
    let copy = [marketplace, plugin, version];
    let plain = |part: &&str| {
        let mut bytes = part.bytes();
        !matches!(*part, "" | "." | "..")
            && bytes.all(|byte| matches!(byte, b' '..=b'~') && !matches!(byte, b'"' | b':'))
    };
    let known = registry.eq_ignore_ascii_case(PLUGINS_DIR) && cache.eq_ignore_ascii_case(CACHE_DIR);
    if !known || !copy.iter().all(plain) {
        return None;
    }
    let host = copy
        .iter()
        .fold(plugins.join(CACHE_DIR), |dir, part| dir.join(part));
    let linux = format!("{CLAUDE_HOME}/{PLUGINS_DIR}/{CACHE_DIR}/{}", copy.join("/"));
    host.is_dir().then_some(linux)
}

/// `enabledPlugins` as the CLI merges it, id by id: the user's settings, then the project's
/// files, of which a missing or unreadable one has no say.
fn effective(settings: &Entries, workspace: &Path) -> Entries {
    let mut enabled = object(settings, ENABLED).cloned().unwrap_or_default();
    for name in PROJECT_SETTINGS {
        let loaded = load(&workspace.join(".claude").join(name), MAX_FILE_BYTES);
        let project = loaded.ok().flatten();
        let project = project.and_then(|loaded| Node::parse_object(&loaded.bytes));
        let own = project
            .as_ref()
            .and_then(|project| object(project, ENABLED));
        for (id, value) in own.into_iter().flatten() {
            set(&mut enabled, id, value.clone());
        }
    }
    enabled
}

/// The directories of the plugins from local marketplaces that are on in `workspace`.
pub(super) fn dirs(
    settings: &[u8],
    workspace: &Path,
    plugins: &Path,
) -> Result<Vec<String>, String> {
    // Unreadable settings are reported with the hooks.
    let settings = Node::parse_object(settings).unwrap_or_default();
    let on = |entry: &&(String, Node)| matches!(entry.1, Node::Leaf(Value::Bool(true)));
    let enabled = effective(&settings, workspace);
    let enabled = enabled.iter().filter(on).map(|(id, _)| id.as_str());
    let enabled: Vec<&str> = enabled.collect();
    if enabled.is_empty() {
        return Ok(Vec::new());
    }
    let known = registry(&plugins.join("known_marketplaces.json"))?;
    let local = |id: &&str| {
        let marketplace = id.rsplit_once('@').and_then(|(_, name)| {
            let extra = || object(object(&settings, "extraKnownMarketplaces")?, name);
            object(&known, name).or_else(extra)
        });
        marketplace.is_some_and(is_local)
    };
    let local: Vec<&str> = enabled.into_iter().filter(local).collect();
    if local.is_empty() {
        return Ok(Vec::new());
    }
    let installed = registry(&plugins.join("installed_plugins.json"))?;
    let installed = object(&installed, "plugins");
    let dir = |id: &str| {
        let Node::Array(copies) = get(installed?, id)? else {
            return None;
        };
        let text = |copy: &Entries, key: &str| {
            let value = get(copy, key).and_then(Node::as_str);
            value.map(str::to_string)
        };
        let mut copies = copies.iter().filter_map(Node::as_object);
        let user = copies.find(|copy| text(copy, "scope").as_deref() == Some("user"))?;
        container_dir(&text(user, "installPath")?, plugins)
    };
    Ok(local.into_iter().filter_map(dir).collect())
}
