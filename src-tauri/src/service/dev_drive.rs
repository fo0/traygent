//! Dev Drives in the service (docs/SPEC.md → Dev Drive, ADR-0023): what a start on one needs.
//! Moving a project onto one is [`super::relocate`].
use super::launch_prep::Target;
use crate::detect::Fs;
use crate::dev_drive::{self, DriveKind};
use crate::models::RepoRef;
use crate::repo;

/// The drive must be a Dev Drive now, whatever it was when the panel listed it.
pub(super) fn require(letter: char, fs: &dyn Fs) -> Result<(), String> {
    match letter.is_ascii_uppercase() && fs.drive(letter) == DriveKind::DevDrive {
        true => Ok(()),
        false => Err(dev_drive::not_a_dev_drive(letter)),
    }
}

/// The repository's folder on the Dev Drive the user chose; cloned into it when it is missing.
pub(super) fn dev_drive_target(repo: &RepoRef, drive: char, fs: &dyn Fs) -> Result<Target, String> {
    require(drive, fs)?;
    let root = dev_drive::root(drive);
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
