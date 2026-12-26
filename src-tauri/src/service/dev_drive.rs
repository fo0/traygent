//! Dev Drives in the service (docs/SPEC.md → Dev Drive, ADR-0023): whether a start on one
//! needs a move first, what must never be moved, and the „Workspaces“ rows after one.
use super::launch_prep::Target;
use super::Service;
use crate::detect::{Fs, Host};
use crate::dev_drive::{self, DriveKind};
use crate::i18n::Text;
use crate::launch::{self, normalize_folder};
use crate::models::{RepoRef, Snapshot};
use crate::{recents, repo};
use serde::{Deserialize, Serialize};

const MOVING: Text = Text::new(
    "This project is being moved right now.",
    "Dieses Projekt wird gerade verschoben.",
);
const NOT_MOVABLE: Text = Text::new(
    "This folder belongs to Windows, your user profile or Traygent and is not moved.",
    "Dieser Ordner gehört zu Windows, deinem Benutzerprofil oder Traygent und wird nicht verschoben.",
);
const IS_LINK: Text = Text::new(
    "This folder is a link to another one. Move that one instead.",
    "Dieser Ordner ist eine Verknüpfung auf einen anderen. Bitte diesen verschieben.",
);
const NETWORK: Text = Text::new(
    "A network folder cannot be moved to a Dev Drive.",
    "Ein Netzwerkordner kann nicht auf ein Dev Drive verschoben werden.",
);

/// Folders of the user profile that hold more than one project. `AppData` and every name with
/// a dot in front, the agents' own folders among them, count too.
/// OneDrive keeps some of them under their translated name.
const PROFILE_FOLDERS: [&str; 11] = [
    "AppData",
    "Bilder",
    "Contacts",
    "Desktop",
    "Documents",
    "Dokumente",
    "Downloads",
    "Favorites",
    "Music",
    "Pictures",
    "Videos",
];

/// A project the user wants on the Dev Drive `drive`: a folder, a repository (`folder` is
/// empty, or the row's), or both.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevDriveTarget {
    pub folder: String,
    #[serde(default)]
    pub repo: Option<RepoRef>,
    pub drive: char,
}

/// What has to happen for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevDrivePlan {
    /// The folder that has to move first, after the user agreed; absent when none has to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Where the project is or will be.
    pub to: String,
}

impl Service {
    /// Changes nothing. A project already on the drive stays where it is; a repository that is
    /// nowhere yet is cloned there by its start.
    pub fn dev_drive_plan(
        &self,
        target: &DevDriveTarget,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<DevDrivePlan, String> {
        require(target.drive, fs)?;
        let repo = target.repo.as_ref().map(repo::validate).transpose()?;
        let here = |to: String| Ok(DevDrivePlan { from: None, to });
        let current = match (target.folder.trim().is_empty(), &repo) {
            (false, _) => {
                let folder = normalize_folder(&target.folder)?;
                if !fs.is_dir(&folder) {
                    return Err(missing(&folder, fs));
                }
                Some(folder)
            }
            (true, _) => None,
        };
        if let Some(folder) = &current {
            if dev_drive::letter_of(folder) == Some(target.drive) {
                return here(folder.clone());
            }
        }
        let named = current.as_deref().unwrap_or_default();
        let to = dev_drive::destination(target.drive, named, repo.as_ref())?;
        let from = match (current, &repo) {
            (Some(folder), _) => folder,
            // A repository by its name: the one on the drive, else the clone of an earlier
            // start, else none.
            (None, Some(_)) if fs.is_dir(&to) => return here(to),
            (None, Some(repo)) => match self.repo_target(repo, "", host, fs)? {
                clone if clone.clone_root.is_none() => clone.folder,
                _ => return here(to),
            },
            (None, None) => return Err(super::texts::FOLDER_MISSING.into()),
        };
        self.movable(&from, host, fs)?;
        if fs.is_dir(&to) || fs.is_file(&to) {
            return Err(crate::tr!(
                en: "“{to}” already exists.",
                de: "„{to}“ gibt es schon."
            ));
        }
        Ok(DevDrivePlan {
            from: Some(from),
            to,
        })
    }

    /// Begins the move of [`Service::dev_drive_plan`]: until [`Service::end_move`] no session
    /// starts in the folder or at its new place.
    pub fn begin_move(
        &mut self,
        target: &DevDriveTarget,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<(String, String), String> {
        if self.moving.is_some() {
            return Err(MOVING.into());
        }
        let DevDrivePlan { from, to } = self.dev_drive_plan(target, host, fs)?;
        let from = from.ok_or(super::texts::FOLDER_MISSING)?;
        self.moving = Some([from.clone(), to.clone()]);
        Ok((from, to))
    }

    /// Ends it, whatever became of it.
    pub fn end_move(&mut self) {
        self.moving = None;
    }

    /// The folder is at its new place: every row that names it, or a folder in it, follows.
    pub fn finish_move(&mut self, from: &str, to: &str) -> Snapshot {
        self.end_move();
        let mut next = self.state.clone();
        next.recents = recents::moved(next.recents, from, to);
        self.persist_or_notice(&next);
        self.state = next;
        self.touch();
        self.snapshot()
    }

    /// Refuses a start in a folder that is on its way.
    pub(super) fn refuse_moving(&self, folder: &str) -> Result<(), String> {
        let touches = |moving: &String| contains(moving, folder) || contains(folder, moving);
        match self.moving.iter().flatten().any(touches) {
            true => Err(MOVING.into()),
            false => Ok(()),
        }
    }

    /// A project folder, not something Windows, the user's account or Traygent lives in.
    fn movable(&self, folder: &str, host: &Host, fs: &dyn Fs) -> Result<(), String> {
        let network = |letter| fs.drive(letter) == DriveKind::Network;
        if launch::is_network_path(folder) || dev_drive::letter_of(folder).is_some_and(network) {
            return Err(NETWORK.into());
        }
        let settings = &self.state.settings.github.clone_root;
        let clone_root = match settings.is_empty() {
            true => repo::default_clone_root(host),
            false => settings.clone(),
        };
        let own = self.dir.to_str().map(str::to_string);
        // The folder that holds any of these stays; `C:\` holds the first one.
        let kept = [
            host.system_root.clone(),
            host.program_files.clone(),
            host.user_profile.clone(),
            host.app_data.clone(),
            host.local_app_data.clone(),
            host.traygent_exe.clone(),
            own,
            Some(clone_root),
        ];
        let holds = |kept: &String| !kept.is_empty() && contains(folder, kept);
        let system = host.system_root.as_deref().and_then(dev_drive::letter_of);
        let of_system = |name: &str| system.map(|letter| format!(r"{letter}:\{name}"));
        let inside = [
            host.system_root.clone(),
            host.program_files.clone(),
            of_system("Program Files"),
            of_system("Program Files (x86)"),
            of_system("ProgramData"),
        ];
        let profile = host.user_profile.as_deref();
        if folder.ends_with('\\')
            || kept.iter().flatten().any(holds)
            || inside.iter().flatten().any(|of| contains(of, folder))
            || profile.is_some_and(|profile| of_profile(profile, folder))
        {
            return Err(NOT_MOVABLE.into());
        }
        match fs.is_link(folder) {
            true => Err(IS_LINK.into()),
            false => Ok(()),
        }
    }
}

/// Whether `folder` is one the user profile consists of, not a project the user put there.
fn of_profile(profile: &str, folder: &str) -> bool {
    let known = |name: &str| {
        PROFILE_FOLDERS
            .iter()
            .any(|of| of.eq_ignore_ascii_case(name))
    };
    // `OneDrive`, or `OneDrive - <company>`.
    let one_drive = |name: &str| {
        let brand = name.split(" - ").next().unwrap_or_default();
        brand.eq_ignore_ascii_case("OneDrive")
    };
    // It can lie anywhere, and then holds the others.
    if let [.., of, name] = names(folder)[..] {
        if one_drive(name) || one_drive(of) && known(name) {
            return true;
        }
    }
    let Some(below) = recents::below(folder, profile) else {
        return false;
    };
    match names(below)[..] {
        [] => true,
        [name] => name.starts_with('.') || known(name),
        [first, ..] => first.eq_ignore_ascii_case("AppData"),
    }
}

fn names(path: &str) -> Vec<&str> {
    path.split('\\').filter(|name| !name.is_empty()).collect()
}

/// Whether `folder` is `inner` or one of its parents, in Windows' eyes.
fn contains(folder: &str, inner: &str) -> bool {
    recents::below(inner, folder).is_some()
}

/// The drive must be a Dev Drive now, whatever it was when the panel listed it.
fn require(letter: char, fs: &dyn Fs) -> Result<(), String> {
    match letter.is_ascii_uppercase() && fs.drive(letter) == DriveKind::DevDrive {
        true => Ok(()),
        false => Err(dev_drive::not_a_dev_drive(letter)),
    }
}

/// The repository's folder on the Dev Drive the user chose; cloned into it when it is missing.
pub(super) fn dev_drive_target(repo: &RepoRef, drive: char, fs: &dyn Fs) -> Result<Target, String> {
    require(drive, fs)?;
    let root = crate::dev_drive::root(drive);
    let folder = repo::clone_folder(&root, repo)?;
    let clone_root = (!fs.is_dir(&folder)).then_some(root);
    Ok(Target { folder, clone_root })
}

pub(super) fn not_on(drive: char) -> String {
    crate::tr!(
        en: "The folder is not on {drive}: yet.",
        de: "Der Ordner liegt noch nicht auf {drive}:."
    )
}

/// Why a folder that is not there cannot be used: its whole drive may be gone.
pub(super) fn missing(folder: &str, fs: &dyn Fs) -> String {
    match dev_drive::letter_of(folder) {
        Some(letter) if fs.drive(letter) == DriveKind::Missing => dev_drive::drive_missing(letter),
        _ => super::texts::FOLDER_MISSING.into(),
    }
}

#[cfg(test)]
mod tests;
