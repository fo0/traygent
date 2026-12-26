//! Windows paths of the host and where a Docker Claude session sees them.
use crate::i18n::Text;
use crate::launch::wsl_distro;
use crate::models::AgentId;
use crate::profiles::files::{load, MAX_FILE_BYTES};
use crate::profiles::node::{Entries, Node};
use crate::profiles::{recipe, share::check_name};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Where the selected profile's config directory is mounted.
pub(super) const CLAUDE_HOME: &str = "/home/node/.claude";
/// Where single folders of the Standard home are mounted for a named profile. Not below
/// [`CLAUDE_HOME`]: Docker would create the mount point as an empty folder in the profile's
/// directory on Windows.
pub(in crate::launch::docker) const STANDARD_FOLDERS: &str = "/home/node/.claude-standard";
/// The extensions of a script Node.js starts.
const SCRIPTS: [&str; 6] = ["js", "mjs", "cjs", "ts", "mts", "cts"];
const INVALID_LINUX_WORKSPACE: Text = Text::new(
    "Invalid Linux working folder.",
    "Ungültiger Linux-Arbeitsordner.",
);

/// A Windows path with a drive letter (`C:\…` or `C:/…`) or into a WSL distribution
/// (`\\wsl.localhost\<distro>\…`, `\\wsl$\<distro>\…`), as its root and components.
/// `.` and `..` components make it no path to map: only a plain path is genuine.
#[derive(Clone, Debug)]
pub(super) struct WindowsPath {
    root: Root,
    pub(super) parts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Root {
    Drive(u8),
    /// The distribution's name in lower case.
    Wsl(String),
}

impl WindowsPath {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (root, rest) = Root::split(text)?;
        let mut parts = Vec::new();
        for part in rest.split(['\\', '/']) {
            match part {
                "" => {}
                "." | ".." => return None,
                _ if part.contains('\0') => return None,
                _ => parts.push(part.to_string()),
            }
        }
        Some(Self { root, parts })
    }

    /// The components below `root`, compared case-insensitively on a drive as Windows does,
    /// exactly in WSL.
    fn below(&self, root: &WindowsPath) -> Option<&[String]> {
        let drive = matches!(self.root, Root::Drive(_));
        let same = |a: &String, b: &String| a == b || drive && a.to_lowercase() == b.to_lowercase();
        let inside = self.root == root.root
            && self.parts.len() >= root.parts.len()
            && root.parts.iter().zip(&self.parts).all(|(a, b)| same(a, b));
        inside.then(|| &self.parts[root.parts.len()..])
    }

    fn same(&self, other: &WindowsPath) -> bool {
        self.below(other).is_some_and(|rest| rest.is_empty())
    }
}

impl Root {
    /// The root of an absolute path and what follows it.
    fn split(text: &str) -> Option<(Self, &str)> {
        let bytes = text.as_bytes();
        let drive = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/');
        if drive {
            return Some((Self::Drive(bytes[0].to_ascii_lowercase()), &text[3..]));
        }
        let folder = text.replace('/', "\\");
        let distro = wsl_distro(&folder)?;
        // `\\<host>\<distro>`: replacing the separators kept every length.
        let end = 2 + folder[2..].find('\\')? + 1 + distro.len();
        Some((Self::Wsl(distro.to_lowercase()), &text[end..]))
    }
}

/// The host directories a Docker Claude session mounts, and where.
#[derive(Clone, Debug)]
pub(super) struct Roots {
    selected: WindowsPath,
    /// The Standard home behind a named profile; `None` for the Standard profile itself.
    pub(super) standard: Option<WindowsPath>,
    /// The Standard home on disk and its folders a named profile's session can mount
    /// ([`mountable`]).
    standard_dir: PathBuf,
    pub(super) folders: Vec<String>,
    workspace: WindowsPath,
    linux_workspace: String,
}

impl Roots {
    pub(super) fn new(
        selected: &str,
        standard: &str,
        workspace: &str,
        linux_workspace: &str,
    ) -> Result<Self, String> {
        let windows = |text: &str, invalid: Text| WindowsPath::parse(text).ok_or(invalid);
        let selected = windows(
            selected,
            Text::new(
                "Invalid Claude profile folder.",
                "Ungültiger Claude-Profilordner.",
            ),
        )?;
        let standard = windows(
            standard,
            Text::new(
                "Invalid Claude default folder.",
                "Ungültiger Claude-Standardordner.",
            ),
        )?;
        let workspace = windows(
            workspace,
            Text::new(
                "Invalid Windows working folder.",
                "Ungültiger Windows-Arbeitsordner.",
            ),
        )?;
        let linux = linux_workspace.trim_end_matches('/');
        let valid = linux.starts_with('/')
            && !linux.contains(['\0', '\\'])
            && linux[1..]
                .split('/')
                .all(|part| !matches!(part, "" | "." | ".."));
        if !valid {
            return Err(INVALID_LINUX_WORKSPACE.into());
        }
        Ok(Self {
            standard: (!standard.same(&selected)).then_some(standard),
            standard_dir: PathBuf::new(),
            folders: Vec::new(),
            selected,
            workspace,
            linux_workspace: linux.to_string(),
        })
    }

    /// Reads which folders of the Standard home in `dir` a named profile's session can
    /// mount; the Standard profile's own home is mounted as a whole.
    pub(super) fn with_folders_of(mut self, dir: &Path) -> Self {
        if self.standard.is_some() {
            self.standard_dir = dir.into();
            self.folders = mountable(dir);
        }
        self
    }

    /// The container path of a genuine Windows path under a mounted directory. A path in
    /// the Standard home of a named profile maps into its folder when that one is `mounted`,
    /// else into the profile's own home, so a hook never reaches another account's sign-in.
    pub(super) fn map(&self, arg: &str, mounted: &BTreeSet<String>) -> Option<String> {
        let path = WindowsPath::parse(arg)?;
        let join = |base: &str, rest: &[String]| match rest {
            [] => base.to_string(),
            _ => format!("{base}/{}", rest.join("/")),
        };
        if let Some(rest) = path.below(&self.selected) {
            return Some(join(CLAUDE_HOME, rest));
        }
        if let Some(rest) = self.standard.as_ref().and_then(|root| path.below(root)) {
            return Some(match self.folder(rest) {
                Some((folder, rest)) if mounted.contains(folder) => {
                    join(&format!("{STANDARD_FOLDERS}/{folder}"), rest)
                }
                _ => join(CLAUDE_HOME, rest),
            });
        }
        let rest = path.below(&self.workspace)?;
        Some(join(&self.linux_workspace, rest))
    }

    /// The mountable folder the components below the Standard home start with, in its real
    /// spelling, and the rest.
    fn folder<'a>(&self, below: &'a [String]) -> Option<(&String, &'a [String])> {
        let (first, rest) = below.split_first()?;
        let mut folders = self.folders.iter();
        let folder = folders.find(|folder| folder.eq_ignore_ascii_case(first))?;
        Some((folder, rest))
    }

    /// The Standard folder `arg` brings: the one that holds the Node.js script it names, a
    /// regular file.
    pub(super) fn script_folder(&self, arg: &str) -> Option<String> {
        let path = WindowsPath::parse(arg)?;
        if path.below(&self.selected).is_some() {
            return None;
        }
        let (folder, rest) = self.folder(path.below(self.standard.as_ref()?)?)?;
        let extension = Path::new(rest.last()?).extension()?.to_str()?;
        let mut scripts = SCRIPTS.iter();
        scripts.find(|known| extension.eq_ignore_ascii_case(known))?;
        let home = self.standard_dir.join(folder);
        let file = rest.iter().fold(home.clone(), |dir, part| dir.join(part));
        let regular = std::fs::symlink_metadata(&file).is_ok_and(|meta| meta.is_file());
        // A link on the way would leave the folder, and the container cannot follow it.
        let inside = file.canonicalize().ok()?;
        let inside = inside.starts_with(home.canonicalize().ok()?);
        (regular && inside).then(|| folder.clone())
    }

    /// Whether `path` is the workspace, as Windows or as the container notes it.
    pub(super) fn is_workspace(&self, path: &str) -> bool {
        path == self.linux_workspace
            || WindowsPath::parse(path).is_some_and(|path| path.same(&self.workspace))
    }

    /// The workspace as the container sees it.
    pub(super) fn linux_workspace(&self) -> &str {
        &self.linux_workspace
    }
}

/// The direct children of the Standard home a named profile's session may mount: plain
/// directories, no links, whose name the profiles neither share already nor must never
/// share ([`check_name`]) — so never a sign-in, state or policy file.
pub(super) fn mountable(standard: &Path) -> Vec<String> {
    let (Some(recipe), Ok(entries)) = (recipe(AgentId::Claude), std::fs::read_dir(standard)) else {
        return Vec::new();
    };
    let plain = |entry: &std::fs::DirEntry| entry.metadata().is_ok_and(|meta| is_plain_dir(&meta));
    let names = entries
        .flatten()
        .filter(plain)
        .filter_map(|entry| entry.file_name().into_string().ok());
    names
        .filter(|name| check_name(recipe, name).is_ok())
        .collect()
}

/// `meta` comes from the entry itself, not from what a link points to.
fn is_plain_dir(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return false;
        }
    }
    meta.is_dir()
}

/// A JSON file of the project, `name` below `workspace`; empty when it is missing or
/// unreadable. A link on the way counts as missing: this runs on Windows before the container
/// starts, and a repository could point it at a network share. Other reparse points stay: a
/// synced cloud folder marks its plain files as such.
pub(super) fn project_file(workspace: &Path, name: &str) -> Entries {
    let mut path = workspace.to_path_buf();
    for part in name.split('/') {
        path.push(part);
        if !std::fs::symlink_metadata(&path).is_ok_and(|meta| !meta.is_symlink()) {
            return Entries::new();
        }
    }
    let loaded = load(&path, MAX_FILE_BYTES).ok().flatten();
    let config = loaded.and_then(|loaded| Node::parse_object(&loaded.bytes));
    config.unwrap_or_default()
}
