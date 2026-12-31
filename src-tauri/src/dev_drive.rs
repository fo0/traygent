//! Windows Dev Drives as the place of local projects (docs/SPEC.md → Dev Drive, ADR-0023):
//! which drives of this PC are one, a new one in a virtual disk file ([`create`]) and where an
//! existing project goes that [`crate::relocate`] moves onto one. Nothing here runs unasked:
//! the panel calls each step after the user chose it.
use crate::launch::normalize_folder;
use crate::models::RepoRef;
use crate::repo;
use crate::wsl::Distro;
use serde::{Deserialize, Serialize};

pub mod create;
mod volumes;

pub(crate) use volumes::kind;

/// Windows refuses a Dev Drive below 50 GB in its settings; its API does not.
pub const MIN_SIZE_GB: u64 = 50;
const GB: u64 = 1024 * 1024 * 1024;
/// First Windows 11 build with Dev Drives (22H2, by its October 2023 update).
const FIRST_BUILD: u32 = 22_621;

/// What a drive letter stands for right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DriveKind {
    /// No such drive, or it does not answer.
    Missing,
    #[default]
    Other,
    /// A share with a letter.
    Network,
    DevDrive,
}

/// One Dev Drive of this PC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevDrive {
    pub letter: char,
    /// The volume's name; may be empty.
    pub label: String,
    /// Bytes that still fit: for a virtual disk never more than its file can grow by.
    pub free: u64,
    pub size: u64,
}

/// What the panel offers: the Dev Drives there are and what a new one could look like.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevDrives {
    /// This Windows knows Dev Drives; without it the panel shows nothing of this.
    pub supported: bool,
    pub drives: Vec<DevDrive>,
    /// Free drive letters for a new one.
    pub letters: Vec<char>,
    /// The folder a new one's file would go to.
    pub location: String,
    /// The largest size its volume has room for, in GB; below [`MIN_SIZE_GB`] none fits.
    pub max_size_gb: u64,
    /// The other place a project can move to: the WSL distributions, by name (ADR-0024).
    pub distros: Vec<String>,
}

/// One fixed volume as [`volumes`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Volume {
    pub letter: char,
    pub dev_drive: bool,
    pub label: String,
    pub free: u64,
    pub size: u64,
}

/// What this PC offers; `location` is the folder chosen for a new Dev Drive's file, else the
/// default in the user profile.
pub fn overview(location: Option<&str>, user_profile: Option<&str>) -> Result<DevDrives, String> {
    let location = match location {
        Some(location) => create::location(location)?,
        None => default_location(user_profile),
    };
    Ok(describe(
        &volumes::fixed(),
        volumes::used_letters(),
        volumes::windows_build(),
        location,
        crate::wsl::distros(),
    ))
}

/// Bytes that still fit on the drive; none when it is gone.
pub fn free(letter: char) -> u64 {
    let volumes = volumes::fixed();
    let volume = volumes.iter().find(|volume| volume.letter == letter);
    volume.map_or(0, |volume| volume.free)
}

/// `%USERPROFILE%\DevDrives`; empty without a usable profile.
fn default_location(user_profile: Option<&str>) -> String {
    user_profile
        .and_then(|profile| normalize_folder(&format!(r"{profile}\DevDrives")).ok())
        .unwrap_or_default()
}

fn describe(
    volumes: &[Volume],
    used: u32,
    build: u32,
    location: String,
    distros: Vec<Distro>,
) -> DevDrives {
    let drives: Vec<DevDrive> = volumes
        .iter()
        .filter(|volume| volume.dev_drive)
        .map(|volume| DevDrive {
            letter: volume.letter,
            label: volume.label.clone(),
            free: volume.free,
            size: volume.size,
        })
        .collect();
    let host = create::host_volume(volumes, &location);
    DevDrives {
        supported: build >= FIRST_BUILD || !drives.is_empty(),
        drives,
        letters: ('D'..='Z').filter(|letter| !has(used, *letter)).collect(),
        max_size_gb: host.map_or(0, |volume| volume.free / GB),
        location,
        distros: distros.into_iter().map(|distro| distro.name).collect(),
    }
}

/// A NUL-terminated UTF-16 string for a Windows call.
#[cfg(windows)]
fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    text.as_ref().encode_wide().chain([0]).collect()
}

/// Whether the bit mask of used drives (bit 0 = A) holds `letter`.
fn has(used: u32, letter: char) -> bool {
    used & (1 << (letter as u32 - 'A' as u32)) != 0
}

/// The upper-case drive letter of `C:\…`; none for a network path.
pub fn letter_of(folder: &str) -> Option<char> {
    let mut chars = folder.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    (chars.next() == Some(':')).then(|| letter.to_ascii_uppercase())
}

/// `<letter>:\Traygent`, where clones and moved projects live.
pub fn root(letter: char) -> String {
    format!(r"{letter}:\{}", repo::ROOT)
}

/// The [`root`] on every Dev Drive of this PC.
pub fn roots() -> Vec<String> {
    let volumes = volumes::fixed().into_iter();
    let drives = volumes.filter(|volume| volume.dev_drive);
    drives.map(|volume| root(volume.letter)).collect()
}

/// Whether `folder` is on a drive of this PC that is there now: a look at it waits for no
/// server and starts no distribution of WSL.
pub fn is_near(folder: &str) -> bool {
    // In this order: whether a share is there, only its server knows.
    let near = |letter| !volumes::is_network(letter) && kind(letter) != DriveKind::Missing;
    letter_of(folder).is_some_and(near)
}

/// Where the project lives on the Dev Drive.
pub fn destination(letter: char, folder: &str, repo: Option<&RepoRef>) -> Result<String, String> {
    repo::folder_in(&root(letter), folder, repo)
}

pub fn not_a_dev_drive(letter: char) -> String {
    crate::tr!(
        en: "{letter}: is not a Dev Drive or is not connected.",
        de: "{letter}: ist kein Dev Drive oder nicht verbunden."
    )
}

pub fn drive_missing(letter: char) -> String {
    crate::tr!(
        en: "Drive {letter}: is not connected.",
        de: "Laufwerk {letter}: ist nicht verbunden."
    )
}

#[cfg(test)]
mod tests;
