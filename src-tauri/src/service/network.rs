//! Folders on another machine (#23): looking at one makes Windows sign in there with the user's
//! account, so a start asks once per folder before it does. A folder below an agreed one is
//! agreed to as well.
use super::texts::NETWORK_FOLDER;
use super::Service;
use crate::detect::Fs;
use crate::dev_drive::{letter_of, DriveKind};
use crate::launch::{is_remote_folder, normalize_folder};
use crate::models::{EnvId, LaunchRequest};

fn drive_is_missing(folder: &str, fs: &dyn Fs) -> bool {
    letter_of(folder).is_some_and(|letter| fs.drive(letter) == DriveKind::Missing)
}

impl Service {
    /// The folder on another machine this start would look at without the user's yes: the one
    /// to ask about, by [`Service::prepare_launch`]'s order. A clone goes below the Klon-Ordner,
    /// so that one is named for it. Docker and Cloud refuse such a folder by its path.
    pub fn network_folder(&self, request: &LaunchRequest, fs: &dyn Fs) -> Option<String> {
        if request.env != EnvId::Local {
            return None;
        }
        let given = normalize_folder(&request.folder).ok();
        let looked_at = match (&request.repo, given) {
            (None, given) => given,
            (Some(_), _) if request.dev_drive.is_some() => None,
            (Some(_), Some(given)) if !self.confirmed(&given) => Some(given),
            (Some(_), Some(given)) if fs.is_dir(&given) => None,
            // The start ends there: it clones nowhere else.
            (Some(_), Some(given)) if drive_is_missing(&given, fs) => None,
            (Some(_), _) => normalize_folder(&self.state.settings.github.clone_root).ok(),
        };
        looked_at.filter(|folder| !self.confirmed(folder))
    }

    /// The user agreed to `folder`. When that cannot be saved it holds until Traygent ends, and
    /// the snapshot's notice says so.
    pub fn confirm_network_folder(&mut self, folder: &str) -> Result<(), String> {
        let folder = normalize_folder(folder)?;
        if self.confirmed(&folder) {
            return Ok(());
        }
        let mut next = self.state.clone();
        next.network_folders.push(folder);
        self.persist_or_notice(&next);
        self.state = next;
        self.touch();
        Ok(())
    }

    pub(super) fn check_confirmed(&self, folder: &str) -> Result<(), String> {
        match self.confirmed(folder) {
            true => Ok(()),
            false => Err(NETWORK_FOLDER.into()),
        }
    }

    /// `folder` (normalized) is on this machine, or the user agreed to it or one above it.
    fn confirmed(&self, folder: &str) -> bool {
        let folder = folder.to_lowercase();
        !is_remote_folder(&folder)
            || self.state.network_folders.iter().any(|agreed| {
                folder
                    .strip_prefix(&agreed.to_lowercase())
                    .is_some_and(|below| below.is_empty() || below.starts_with('\\'))
            })
    }
}
