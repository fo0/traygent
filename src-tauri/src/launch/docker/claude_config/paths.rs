//! Windows paths of the host and where a Docker Claude session sees them.
use crate::i18n::Text;
use crate::models::AgentId;
use crate::profiles::{recipe, share::check_name};
use std::ffi::OsStr;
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

/// A Windows path with a drive letter (`C:\…` or `C:/…`), as its drive and components.
/// `.` and `..` components make it no path to map: only a plain path is genuine.
#[derive(Clone, Debug)]
pub(super) struct WindowsPath {
    drive: u8,
    pub(super) parts: Vec<String>,
}

impl WindowsPath {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let absolute = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/');
        if !absolute {
            return None;
        }
        let mut parts = Vec::new();
        for part in text[3..].split(['\\', '/']) {
            match part {
                "" => {}
                "." | ".." => return None,
                _ if part.contains('\0') => return None,
                _ => parts.push(part.to_string()),
            }
        }
        Some(Self {
            drive: bytes[0].to_ascii_lowercase(),
            parts,
        })
    }

    /// The components below `root`, compared case-insensitively as Windows does.
    fn below(&self, root: &WindowsPath) -> Option<&[String]> {
        let same = |a: &String, b: &String| a == b || a.to_lowercase() == b.to_lowercase();
        let inside = self.drive == root.drive
            && self.parts.len() >= root.parts.len()
            && root.parts.iter().zip(&self.parts).all(|(a, b)| same(a, b));
        inside.then(|| &self.parts[root.parts.len()..])
    }

    fn same(&self, other: &WindowsPath) -> bool {
        self.below(other).is_some_and(|rest| rest.is_empty())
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
    /// the Standard home of a named profile maps into the folder mounted for it, else into
    /// the profile's own home, so a hook never reaches another account's sign-in.
    pub(super) fn map(&self, arg: &str) -> Option<Mapped> {
        let path = WindowsPath::parse(arg)?;
        let join = |base: &str, rest: &[String]| Mapped {
            linux: match rest {
                [] => base.to_string(),
                _ => format!("{base}/{}", rest.join("/")),
            },
            folder: None,
        };
        if let Some(rest) = path.below(&self.selected) {
            return Some(join(CLAUDE_HOME, rest));
        }
        if let Some(rest) = self.standard.as_ref().and_then(|root| path.below(root)) {
            let named = |first: &String| {
                let mut folders = self.folders.iter();
                folders.find(|folder| folder.eq_ignore_ascii_case(first))
            };
            return Some(match rest.first().and_then(named) {
                Some(folder) => Mapped {
                    folder: Some(folder.clone()),
                    ..join(&format!("{STANDARD_FOLDERS}/{folder}"), &rest[1..])
                },
                None => join(CLAUDE_HOME, rest),
            });
        }
        let rest = path.below(&self.workspace)?;
        Some(join(&self.linux_workspace, rest))
    }

    /// The Standard folder to mount for `script`, the script an entry starts: only one that
    /// really holds it as a regular file, not one an argument merely names.
    pub(super) fn folder_of_script(&self, script: &Mapped) -> Option<String> {
        let folder = script.folder.as_ref()?;
        let below = script.linux.strip_prefix(STANDARD_FOLDERS)?;
        let parts = below.split('/').filter(|part| !part.is_empty());
        let file = parts.fold(self.standard_dir.clone(), |dir, part| dir.join(part));
        let extension = file.extension().and_then(OsStr::to_str)?;
        let is_script = SCRIPTS
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known));
        let regular = std::fs::symlink_metadata(&file).is_ok_and(|meta| meta.is_file());
        // A link on the way would leave the folder, and the container cannot follow it.
        let home = self.standard_dir.join(folder).canonicalize().ok()?;
        let inside = file.canonicalize().is_ok_and(|file| file.starts_with(home));
        (is_script && regular && inside).then(|| folder.clone())
    }

    /// The workspace as the container sees it.
    pub(super) fn linux_workspace(&self) -> &str {
        &self.linux_workspace
    }
}

/// Where a Windows path lies in the container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mapped {
    pub(super) linux: String,
    /// The Standard folder it lies in, mounted only for a script
    /// ([`Roots::folder_of_script`]).
    pub(super) folder: Option<String>,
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
