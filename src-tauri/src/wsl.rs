//! WSL distributions as the place of projects Docker works in (docs/SPEC.md → WSL, ADR-0024):
//! which ones this PC has and whose home a project goes to. Listing them starts nothing;
//! everything else runs only after the user chose it.
use crate::detect::Host;
use crate::launch::{normalize_folder, wsl_distro};
use crate::models::RepoRef;
use shell::{Shell, Trouble};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub(crate) mod shell;

/// The user a Docker session works as, and by custom the first one of a distribution.
const SESSION_USER: u32 = 1000;
/// Distributions of container programs: no place for projects.
const INTERNAL: [&str; 3] = ["docker-desktop", "rancher-desktop", "podman-machine"];
/// A distribution that is not running starts first, with everything its systemd starts.
const START_PATIENCE: Duration = Duration::from_secs(90);

/// One distribution of WSL 2, the only version Docker mounts folders of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Distro {
    pub name: String,
    /// The Windows drive its disk file lies on; that one has to have the room, too.
    pub drive: Option<char>,
}

/// Where projects go in a distribution, and what Docker sees of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    pub user: String,
    /// `/home/max`.
    pub folder: String,
    /// Docker has its socket there: its integration is on.
    pub docker: bool,
}

/// Those a project can go to, the default one first. Reads the registry only.
pub fn distros() -> Vec<Distro> {
    listed(registry::read())
}

/// The one of this name, as it is now.
pub fn find(name: &str) -> Result<Distro, String> {
    let found = distros().into_iter().find(|distro| distro.name == name);
    found.ok_or_else(|| {
        crate::tr!(
            en: "“{name}” is not a WSL 2 distribution of this PC.",
            de: "„{name}“ ist keine WSL-2-Distribution dieses PCs."
        )
    })
}

/// One as the registry holds it.
#[derive(Clone, Debug, Default)]
#[cfg_attr(not(all(windows, feature = "desktop")), allow(dead_code))]
struct Entry {
    default: bool,
    name: String,
    version: u32,
    /// 1 once it is installed.
    state: u32,
    base: String,
}

fn listed(mut entries: Vec<Entry>) -> Vec<Distro> {
    let internal = |name: &str| INTERNAL.iter().any(|of| name.starts_with(of));
    entries.retain(|entry| entry.version == 2 && entry.state == 1 && !internal(&entry.name));
    entries.sort_by_key(|entry| (!entry.default, entry.name.to_lowercase()));
    let of = |entry: Entry| Distro {
        drive: crate::dev_drive::letter_of(entry.base.trim_start_matches(r"\\?\")),
        name: entry.name,
    };
    entries.into_iter().map(of).collect()
}

/// Asks the distribution, which starts it when it is not running.
pub fn home(distro: &str, host: &Host) -> Result<Home, String> {
    let shell = Shell::new(host, distro, "root");
    let stop = AtomicBool::new(false);
    let answer = shell.run(&question(SESSION_USER), START_PATIENCE, &stop);
    let answer = answer.map_err(|trouble| unreachable(distro, &trouble))?;
    user(&String::from_utf8_lossy(&answer)).ok_or_else(|| {
        crate::tr!(
            en: "“{distro}” has no user of its own yet. Open it once and create one.",
            de: "„{distro}“ hat noch keinen eigenen Benutzer. Bitte einmal öffnen und einen anlegen."
        )
    })
}

/// Prints the user's name and home, each on a line, and `docker` when its socket is there.
fn question(uid: u32) -> String {
    format!(
        "while IFS=: read -r name _ uid _ _ home _; do\n\
         if [ \"$uid\" = {uid} ]; then printf '%s\\n%s\\n' \"$name\" \"$home\"; break; fi\n\
         done </etc/passwd\n\
         if [ -S /var/run/docker.sock ]; then echo docker; fi\n\
         exit 0\n"
    )
}

fn user(answer: &str) -> Option<Home> {
    let mut lines = answer.lines();
    let (user, folder) = (lines.next()?, lines.next()?);
    folder.starts_with('/').then(|| Home {
        user: user.into(),
        folder: folder.trim_end_matches('/').into(),
        docker: lines.next() == Some("docker"),
    })
}

fn unreachable(distro: &str, trouble: &Trouble) -> String {
    let said = trouble.said();
    crate::tr!(
        en: "“{distro}” does not answer. {said}",
        de: "„{distro}“ antwortet nicht. {said}"
    )
    .trim_end()
    .into()
}

/// Where the project lives in the distribution: below `clone_root` when that lies there, else
/// in the user's home. A repository as `<owner>\<name>`, any other folder under its own name.
pub fn destination(
    distro: &str,
    home: &Home,
    clone_root: &str,
    folder: &str,
    repo: Option<&RepoRef>,
) -> Result<String, String> {
    let there = wsl_distro(clone_root).is_some_and(|name| name.eq_ignore_ascii_case(distro));
    let root = match there {
        true => normalize_folder(clone_root)?,
        false => windows_path(distro, &format!("{}/{}", home.folder, crate::repo::ROOT)),
    };
    crate::repo::folder_in(&root, folder, repo)
}

/// `\\wsl.localhost\Ubuntu\home\max`.
fn windows_path(distro: &str, path: &str) -> String {
    format!(r"\\wsl.localhost\{distro}{}", path.replace('/', "\\"))
}

/// `/home/max/shop` of a normalized folder in a distribution.
pub fn linux_path(folder: &str) -> Option<String> {
    wsl_distro(folder)?;
    let path: Vec<&str> = folder
        .trim_start_matches('\\')
        .split('\\')
        .skip(2)
        .collect();
    Some(format!("/{}", path.join("/")))
}

#[cfg(all(windows, feature = "desktop"))]
mod registry {
    use super::Entry;
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    pub(super) fn read() -> Vec<Entry> {
        const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
        let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(KEY) else {
            return Vec::new();
        };
        let default: String = root.get_value("DefaultDistribution").unwrap_or_default();
        let entry = |id: String| {
            let key = root.open_subkey(&id).ok()?;
            Some(Entry {
                default: id.eq_ignore_ascii_case(&default),
                name: key.get_value("DistributionName").ok()?,
                version: key.get_value("Version").ok()?,
                state: key.get_value("State").ok()?,
                base: key.get_value("BasePath").unwrap_or_default(),
            })
        };
        root.enum_keys().flatten().filter_map(entry).collect()
    }
}

#[cfg(not(all(windows, feature = "desktop")))]
mod registry {
    pub(super) fn read() -> Vec<super::Entry> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests;
