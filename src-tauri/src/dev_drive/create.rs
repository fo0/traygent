//! A new Dev Drive in a virtual disk file (docs/adr/0023). Only an administrator may attach a
//! virtual disk, so Traygent starts itself once more through the Windows prompt with
//! [`CLI_ARG`]; that process does nothing but this and reports through its exit code.
//!
//! The elevated side touches the one disk it created and no other, and takes everything back
//! when a step fails. The file is attached permanently and at every Windows start, so the
//! drive outlives the session, Traygent and a restart.
use super::{Volume, GB, MIN_SIZE_GB};
use crate::i18n::Text;
use crate::launch::{is_network_path, normalize_folder};
use serde::Deserialize;
use std::ffi::OsString;

/// `--create-dev-drive <letter> <GB> <file>`
pub const CLI_ARG: &str = "--create-dev-drive";

const PLACE: Text = Text::new(
    "Choose a folder on a built-in drive that is not a Dev Drive itself.",
    "Bitte einen Ordner auf einem eingebauten Laufwerk wählen, das kein Dev Drive ist.",
);
const DECLINED: Text = Text::new(
    "Windows did not get the administrator rights. Nothing was created.",
    "Windows hat keine Administratorrechte bekommen. Es wurde nichts angelegt.",
);
const TOO_SMALL: Text = Text::new(
    "A Dev Drive needs at least 50 GB.",
    "Ein Dev Drive braucht mindestens 50 GB.",
);
const LETTER_TAKEN: Text = Text::new(
    "This drive letter is taken. Nothing was created.",
    "Dieser Laufwerksbuchstabe ist belegt. Es wurde nichts angelegt.",
);

/// What the user chose for a new Dev Drive.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewDevDrive {
    pub letter: char,
    pub size_gb: u64,
    /// The folder its file goes to.
    pub location: String,
}

/// A checked request: what the elevated process gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub letter: char,
    pub size_gb: u64,
    pub file: String,
}

/// Why the elevated process stopped; its exit code. Whatever it had created is gone again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Failure {
    /// The command line is not one Traygent writes.
    Arguments = 10,
    FileExists = 11,
    LetterTaken = 12,
    Create = 20,
    Attach = 21,
    Partition = 22,
    Format = 23,
    Letter = 24,
}

impl Failure {
    const ALL: [Self; 8] = [
        Self::Arguments,
        Self::FileExists,
        Self::LetterTaken,
        Self::Create,
        Self::Attach,
        Self::Partition,
        Self::Format,
        Self::Letter,
    ];

    fn text(self) -> Text {
        match self {
            Self::FileExists => Text::new(
                "The file of the new Dev Drive already exists. Nothing was created.",
                "Die Datei des neuen Dev Drive gibt es schon. Es wurde nichts angelegt.",
            ),
            Self::LetterTaken => LETTER_TAKEN,
            Self::Create => Text::new(
                "The file of the new Dev Drive could not be created. Is there room for it in this folder?",
                "Die Datei des neuen Dev Drive konnte nicht angelegt werden. Ist in diesem Ordner Platz dafür?",
            ),
            Self::Attach => Text::new(
                "Windows could not attach the new Dev Drive. Its folder must not be compressed or encrypted.",
                "Windows konnte das neue Dev Drive nicht einbinden. Der Ordner darf nicht komprimiert oder verschlüsselt sein.",
            ),
            Self::Format => Text::new(
                "Windows could not format the Dev Drive. An outdated Windows 11 or a policy of your organization can be the reason.",
                "Windows konnte das Dev Drive nicht formatieren. Grund kann ein veraltetes Windows 11 oder eine Richtlinie deiner Organisation sein.",
            ),
            Self::Arguments | Self::Partition | Self::Letter => FAILED,
        }
    }
}

const FAILED: Text = Text::new(
    "The Dev Drive could not be created. Nothing was changed.",
    "Das Dev Drive konnte nicht angelegt werden. Es wurde nichts verändert.",
);

/// The message for an exit code of the elevated process other than 0.
fn message(code: i32) -> Text {
    Failure::ALL
        .into_iter()
        .find(|failure| *failure as i32 == code)
        .map_or(FAILED, Failure::text)
}

/// A folder for the file: normalized and on this PC.
pub(super) fn location(folder: &str) -> Result<String, String> {
    let folder = normalize_folder(folder)?;
    match is_network_path(&folder) {
        true => Err(PLACE.into()),
        false => Ok(folder),
    }
}

/// The volume a file in `location` would grow on: built-in and no Dev Drive itself.
pub(super) fn host_volume<'a>(volumes: &'a [Volume], location: &str) -> Option<&'a Volume> {
    let letter = super::letter_of(location)?;
    volumes
        .iter()
        .find(|volume| volume.letter == letter && !volume.dev_drive)
}

/// Checks the user's choice against this PC, before Windows asks for anything.
fn check(
    request: &NewDevDrive,
    volumes: &[Volume],
    used_letters: u32,
    exists: impl Fn(&str) -> bool,
) -> Result<Job, String> {
    if !matches!(request.letter, 'D'..='Z') || super::has(used_letters, request.letter) {
        return Err(LETTER_TAKEN.into());
    }
    if request.size_gb < MIN_SIZE_GB {
        return Err(TOO_SMALL.into());
    }
    let folder = location(&request.location)?;
    let host = host_volume(volumes, &folder).ok_or(PLACE)?;
    let (drive, free) = (host.letter, host.free / GB);
    if request.size_gb > free {
        return Err(crate::tr!(
            en: "{drive}: has only {free} GB free.",
            de: "Auf {drive}: sind nur {free} GB frei."
        ));
    }
    let folder = folder.trim_end_matches('\\');
    let name = |copy: u32| match copy {
        1 => format!(r"{folder}\DevDrive-{}.vhdx", request.letter),
        _ => format!(r"{folder}\DevDrive-{}-{copy}.vhdx", request.letter),
    };
    // The file of an earlier Dev Drive is never touched: the new one gets the next name.
    let file = (1..100)
        .map(name)
        .find(|file| !exists(file))
        .ok_or(Failure::FileExists.text())?;
    Ok(Job {
        letter: request.letter,
        size_gb: request.size_gb,
        file,
    })
}

/// The elevated process's command line. The path holds no `"` ([`normalize_folder`]) and
/// ends in `.vhdx`, so quotes around it are all it needs.
fn command_line(job: &Job) -> String {
    format!(r#"{CLI_ARG} {} {} "{}""#, job.letter, job.size_gb, job.file)
}

/// Reads [`command_line`] back; the elevated side trusts none of it.
fn parse(args: &[OsString]) -> Option<Job> {
    let [letter, size_gb, file] = args else {
        return None;
    };
    let mut letters = letter.to_str()?.chars();
    let letter = letters.next().filter(|c| matches!(c, 'D'..='Z'))?;
    let size_gb = size_gb.to_str()?.parse().ok()?;
    let file = file.to_str()?;
    let sound = letters.next().is_none()
        && (MIN_SIZE_GB..=64 * 1024).contains(&size_gb)
        && file.ends_with(".vhdx")
        && location(file).is_ok_and(|normalized| normalized == file);
    sound.then(|| Job {
        letter,
        size_gb,
        file: file.into(),
    })
}

/// Creates the Dev Drive the user asked for; returns once Windows shows it. `owner` is the
/// window the Windows prompt belongs to.
pub fn run(request: &NewDevDrive, owner: isize) -> Result<(), String> {
    let job = check(
        request,
        &super::volumes::fixed(),
        super::volumes::used_letters(),
        |file| std::path::Path::new(file).exists(),
    )?;
    match elevate::run_self(&command_line(&job), owner) {
        Ok(0) if super::kind(job.letter) == super::DriveKind::DevDrive => Ok(()),
        Ok(0) => Err(super::not_a_dev_drive(job.letter)),
        Ok(code) => Err(message(code).into()),
        Err(elevate::Error::Declined) => Err(DECLINED.into()),
        Err(elevate::Error::Failed) => Err(FAILED.into()),
    }
}

/// Runs [`CLI_ARG`]; `None` for any other command line.
pub fn handle(args: impl IntoIterator<Item = OsString>) -> Option<i32> {
    let mut args = args.into_iter();
    if args.next()? != CLI_ARG {
        return None;
    }
    let args: Vec<OsString> = args.collect();
    let Some(job) = parse(&args) else {
        return Some(Failure::Arguments as i32);
    };
    Some(match vhd::make(&job) {
        Ok(()) => 0,
        Err(failure) => failure as i32,
    })
}

/// Turns the new, empty disk into a Dev Drive with its letter. It stops unless the disk is as
/// empty and as large as the one just created. Its exit codes are [`Failure`]s.
#[cfg_attr(not(windows), allow(dead_code))]
fn partition_script(disk: u32, job: &Job) -> String {
    format!(
        "$ErrorActionPreference='Stop'; $step={partition}; try {{ \
         $disk=Get-Disk -Number {disk}; \
         if ($disk.PartitionStyle -ne 'RAW' -or $disk.Size -ne {size}) {{ throw 'disk' }}; \
         Initialize-Disk -Number {disk} -PartitionStyle GPT; \
         $part=New-Partition -DiskNumber {disk} -UseMaximumSize; $step={format}; \
         $part | Format-Volume -DevDrive -NewFileSystemLabel 'Dev Drive' -Confirm:$false | Out-Null; $step={letter}; \
         $part | Set-Partition -NewDriveLetter {to}; exit 0 }} catch {{ exit $step }}",
        partition = Failure::Partition as i32,
        format = Failure::Format as i32,
        letter = Failure::Letter as i32,
        size = job.size_gb * GB,
        to = job.letter,
    )
}

#[cfg(windows)]
mod elevate;
#[cfg(windows)]
mod vhd;

/// Windows only; the tests of the rules above run everywhere.
#[cfg(not(windows))]
mod elevate {
    #[allow(dead_code)]
    pub(super) enum Error {
        Declined,
        Failed,
    }

    pub(super) fn run_self(_: &str, _: isize) -> Result<i32, Error> {
        Err(Error::Failed)
    }
}

#[cfg(not(windows))]
mod vhd {
    pub(super) fn make(_: &super::Job) -> Result<(), super::Failure> {
        Err(super::Failure::Create)
    }
}

#[cfg(test)]
mod tests;
