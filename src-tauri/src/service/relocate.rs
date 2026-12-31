//! Moving projects in the service (docs/SPEC.md → Dev Drive, WSL; ADR-0023, ADR-0024): where
//! one would go, what must never be moved, and the „Workspaces“ rows after a move.
use super::dev_drive::{missing, require};
use super::Service;
use crate::detect::{Fs, Host};
use crate::dev_drive::{self, DriveKind};
use crate::i18n::Text;
use crate::launch::{self, normalize_folder};
use crate::models::{EnvId, RepoRef, Snapshot};
use crate::{recents, repo, wsl};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
    "A network folder cannot be moved.",
    "Ein Netzwerkordner kann nicht verschoben werden.",
);

/// Folders of the user profile that hold more than one project; where they lie elsewhere,
/// Windows names them ([`Fs::personal_folders`]). `AppData` and every name with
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

/// A project the user wants to move: a folder, a repository (`folder` is empty, or the
/// row's), or both.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Movable {
    pub folder: String,
    #[serde(default)]
    pub repo: Option<RepoRef>,
}

/// Where to, as the panel names it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Destination {
    /// The Dev Drive of this letter.
    Drive(char),
    /// The WSL distribution of this name.
    Distro(String),
}

/// [`Destination`] with what the distribution says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    Drive(char),
    Wsl { distro: String, home: wsl::Home },
}

impl Destination {
    /// Asks the distribution, which can take a while: not under the service lock.
    pub fn goal(self, host: &Host) -> Result<Goal, String> {
        Ok(match self {
            Self::Drive(letter) => Goal::Drive(letter),
            Self::Distro(name) => Goal::Wsl {
                home: wsl::home(&wsl::find(&name)?.name, host)?,
                distro: name,
            },
        })
    }
}

impl Goal {
    /// Whether the folder is there already, wherever on it.
    fn holds(&self, folder: &str) -> bool {
        match self {
            Self::Drive(letter) => dev_drive::letter_of(folder) == Some(*letter),
            Self::Wsl { distro, .. } => {
                launch::wsl_distro(folder).is_some_and(|name| name.eq_ignore_ascii_case(distro))
            }
        }
    }
}

/// What has to happen for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovePlan {
    /// The folder that has to move first, after the user agreed; absent when none has to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Where the project is or will be.
    pub to: String,
    /// For WSL: whether Docker has its socket in the distribution, so its integration is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub docker_reaches: Option<bool>,
}

impl Service {
    /// Changes nothing. A project already there stays where it is; a repository that is nowhere
    /// yet is cloned there by its start.
    pub fn move_plan(
        &self,
        project: &Movable,
        goal: &Goal,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<MovePlan, String> {
        let docker_reaches = match goal {
            Goal::Drive(letter) => require(*letter, fs).map(|()| None)?,
            Goal::Wsl { home, .. } => Some(home.docker),
        };
        let plan = |from, to| {
            Ok(MovePlan {
                from,
                to,
                docker_reaches,
            })
        };
        let repo = project.repo.as_ref().map(repo::validate).transpose()?;
        let current = match (project.folder.trim().is_empty(), &repo) {
            (false, _) => {
                let folder = normalize_folder(&project.folder)?;
                // Never moved, so not looked at either; one in WSL may be there already.
                if launch::is_remote_folder(&folder) {
                    return Err(NETWORK.into());
                }
                if !fs.is_dir(&folder) {
                    return Err(missing(&folder, fs));
                }
                Some(folder)
            }
            (true, _) => None,
        };
        if let Some(folder) = &current {
            if goal.holds(folder) {
                return plan(None, folder.clone());
            }
        }
        let named = current.as_deref().unwrap_or_default();
        let to = match goal {
            Goal::Drive(letter) => dev_drive::destination(*letter, named, repo.as_ref()),
            Goal::Wsl { distro, home } => {
                let clone_root = &self.state.settings.github.clone_root;
                wsl::destination(distro, home, clone_root, named, repo.as_ref())
            }
        }?;
        let from = match (current, &repo) {
            (Some(folder), _) => folder,
            // A repository by its name: the one that is there, else the clone of an earlier
            // start, else none.
            (None, Some(_)) if fs.is_dir(&to) => return plan(None, to),
            // A clone root on another machine is not looked at: a clone there never moves.
            (None, Some(_)) if launch::is_remote_folder(&self.state.settings.github.clone_root) => {
                return plan(None, to)
            }
            (None, Some(repo)) => match self.repo_target(repo, "", EnvId::Local, host, fs)? {
                clone if clone.clone_root.is_none() => clone.folder,
                _ => return plan(None, to),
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
        plan(Some(from), to)
    }

    /// Begins the move of [`Service::move_plan`]: until [`Service::end_move`] no session starts
    /// in the folder or at its new place.
    pub fn begin_move(
        &mut self,
        project: &Movable,
        goal: &Goal,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<(String, String), String> {
        if self.moving.is_some() {
            return Err(MOVING.into());
        }
        let MovePlan { from, to, .. } = self.move_plan(project, goal, host, fs)?;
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

    /// Where the record of a move lies ([`crate::relocate::Record`]).
    pub fn data_dir(&self) -> &Path {
        &self.dir
    }

    /// Folders a move of a Traygent that kept no record can have left something in, each once:
    /// beside every project in „Workspaces“, the Klon-Ordner and `dev_drives`
    /// ([`dev_drive::roots`]), there also below the owner of a listed repository.
    pub fn move_places(&self, dev_drives: Vec<String>) -> Vec<PathBuf> {
        let recents = &self.state.recents;
        let beside = recents.iter().filter_map(|row| parent(&row.folder));
        let mut roots = dev_drives;
        roots.push(match self.state.settings.github.clone_root.as_str() {
            "" => self.github.default_clone_root.clone(),
            clone_root => clone_root.into(),
        });
        let owners = recents.iter().filter_map(|row| row.repo.as_ref());
        let of_owners = owners.flat_map(|repo| {
            let below = |root: &String| format!(r"{}\{}", root.trim_end_matches('\\'), repo.owner);
            roots.iter().map(below)
        });
        let places = beside.chain(of_owners).chain(roots.iter().cloned());
        let places: BTreeMap<_, _> = places.map(|place| (place.to_lowercase(), place)).collect();
        places.into_values().map(PathBuf::from).collect()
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
        // Compared as text, so a short name on either side would hide a match.
        let long = |path: &String| fs.long_path(path);
        let folder = &fs.long_path(folder);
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
        let holds = |kept: &String| !kept.is_empty() && contains(folder, &long(kept));
        let system = host.system_root.as_deref().and_then(dev_drive::letter_of);
        let of_system = |name: &str| system.map(|letter| format!(r"{letter}:\{name}"));
        let inside = [
            host.system_root.clone(),
            host.program_files.clone(),
            of_system("Program Files"),
            of_system("Program Files (x86)"),
            of_system("ProgramData"),
        ];
        let profile = host.user_profile.as_ref().map(long);
        if folder.ends_with('\\')
            || kept.iter().flatten().any(holds)
            || fs.personal_folders().iter().any(holds)
            || inside
                .iter()
                .flatten()
                .any(|of| contains(&long(of), folder))
            || profile.is_some_and(|profile| of_profile(&profile, folder))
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

/// `C:\work` of `C:\work\shop`, `C:\` of `C:\work`.
fn parent(folder: &str) -> Option<String> {
    let (parent, _) = folder.rsplit_once('\\')?;
    Some(match parent.ends_with(':') {
        true => format!(r"{parent}\"),
        false => parent.into(),
    })
}

fn names(path: &str) -> Vec<&str> {
    path.split('\\').filter(|name| !name.is_empty()).collect()
}

/// Whether `folder` is `inner` or one of its parents, in Windows' eyes.
fn contains(folder: &str, inner: &str) -> bool {
    recents::below(inner, folder).is_some()
}

#[cfg(test)]
mod tests;
