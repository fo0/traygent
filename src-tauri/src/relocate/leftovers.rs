//! What a move that was killed left behind (ADR-0025). Nothing here deletes a folder or puts
//! one in the place of another. The one thing that changes a folder is [`Search::restore`]: it
//! gives a project its name back that provably is the whole original, after the user asked.
use super::record::{self, Record};
use super::{aside, gone, patiently, IN_USE_PATIENCE, MARK};
use crate::i18n::Text;
use crate::launch::wsl_distro;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

const CHANGED: Text = Text::new(
    "The folders have changed meanwhile.",
    "Die Ordner haben sich inzwischen verändert.",
);

/// What a folder that is left is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// The whole project under its temporary name; its own name is free.
    Original,
    /// The same, but something has its name.
    Taken,
    /// What was not deleted of the old folder. The project is at its new place.
    Rest,
    /// A copy nobody finished or compared.
    Copy,
    /// There may be a copy: in WSL, where a look would start the distribution, or under the
    /// project's name at the new place.
    Maybe,
    /// Without a record, so the project or an unfinished copy of it.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leftover {
    pub state: State,
    /// The project's folder before the move.
    pub from: String,
    /// Where it was to go, by its record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The folder that is left; no other leftover has it.
    pub folder: String,
}

/// Where to look for what is left.
pub struct Search<'a> {
    /// The app data dir, which holds the records.
    pub data: &'a Path,
    /// Folders a move without a record may have left something in. Only their direct content
    /// is read.
    pub places: &'a [PathBuf],
    /// Whether a look at the path stays on this PC, finds its drive and wakes nothing.
    pub near: &'a dyn Fn(&Path) -> bool,
}

/// What a record says once the folders were looked at.
enum Found {
    Left(State, PathBuf),
    /// Nothing is left: the record can go.
    Nothing,
    /// Its drive is not there now.
    OutOfReach,
}

impl Search<'_> {
    /// Every folder left behind, without those of a move that is under way. Records with
    /// nothing left go.
    pub fn leftovers(&self) -> Vec<Leftover> {
        let mut known = HashSet::new();
        let mut found = Vec::new();
        for (nonce, record) in record::all(self.data) {
            known.insert(nonce);
            let Some(record) = record else {
                continue;
            };
            match self.look(&record) {
                Found::Left(state, folder) => found.push(Leftover {
                    state,
                    folder: folder.to_string_lossy().into(),
                    from: record.way.from,
                    to: Some(record.way.to),
                }),
                Found::Nothing => record.forget(),
                Found::OutOfReach => {}
            }
        }
        found.extend(self.unrecorded(&known));
        found
    }

    /// Gives the project in `folder` its name back, if it still is [`State::Original`].
    pub fn restore(&self, folder: &str) -> Result<(), String> {
        let (record, old) = self.record_of(State::Original, folder).ok_or(CHANGED)?;
        let from = Path::new(&record.way.from);
        let back = || match gone(from) {
            // Windows would put the folder in the place of a file.
            false => Err(io::ErrorKind::AlreadyExists.into()),
            true => fs::rename(&old, from),
        };
        let back = patiently(IN_USE_PATIENCE, &AtomicBool::new(false), back);
        back.map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => CHANGED.into(),
            _ => crate::tr!(
                en: "“{folder}” could not be renamed. End the programs that work in it.",
                de: "„{folder}“ ließ sich nicht umbenennen. Beende Programme, die darin arbeiten."
            ),
        })
    }

    /// Has `open` show the folder that holds the leftover. One that only may be there is told
    /// once: nothing depends on its record.
    pub fn show(
        &self,
        folder: &str,
        open: impl Fn(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        let place = Path::new(folder).parent().unwrap_or(Path::new(folder));
        let is_left = |left: &Leftover| left.folder == folder;
        // Only what the panel was told of, whatever it asks for.
        if !self.leftovers().iter().any(is_left) {
            return Err(CHANGED.into());
        }
        let opened = open(place);
        if opened.is_ok() || gone(place) {
            if let Some((record, _)) = self.record_of(State::Maybe, folder) {
                record.forget();
            }
        }
        opened
    }

    /// The record, locked, that says `state` of `folder` now.
    fn record_of(&self, state: State, folder: &str) -> Option<(Record, PathBuf)> {
        let records = record::all(self.data).into_iter();
        records
            .filter_map(|(_, record)| record)
            .find_map(|record| match self.look(&record) {
                Found::Left(now, left) if now == state && left.to_string_lossy() == folder => {
                    Some((record, left))
                }
                _ => None,
            })
    }

    fn look(&self, record: &Record) -> Found {
        let (from, to) = (Path::new(&record.way.from), Path::new(&record.way.to));
        if !(self.near)(from) {
            return Found::OutOfReach;
        }
        let old = record.old();
        if !gone(&old) {
            let state = match record.moved {
                true => State::Rest,
                false if gone(from) => State::Original,
                false => State::Taken,
            };
            return Found::Left(state, old);
        }
        if record.moved {
            return Found::Nothing;
        }
        let copy = aside(to, &record.nonce);
        if wsl_distro(&record.way.to).is_some() {
            return Found::Left(State::Maybe, copy);
        }
        match (self.near)(to) {
            false => Found::OutOfReach,
            true if !gone(&copy) => Found::Left(State::Copy, copy),
            // Killed after the switch, and the original has its name again.
            true if !gone(to) && !gone(from) => Found::Left(State::Maybe, to.into()),
            true => Found::Nothing,
        }
    }

    /// Folders with the name of a move no record knows: from a Traygent that kept none.
    fn unrecorded(&self, known: &HashSet<String>) -> Vec<Leftover> {
        let near = self.places.iter().filter(|place| (self.near)(place));
        let entries = near.flat_map(|place| fs::read_dir(place).into_iter().flatten().flatten());
        let left = |entry: fs::DirEntry| {
            let name = entry.file_name();
            let (project, nonce) = name.to_str()?.rsplit_once(&format!(".{MARK}-"))?;
            let unknown = !project.is_empty() && record::is_nonce(nonce) && !known.contains(nonce);
            (unknown && entry.file_type().ok()?.is_dir()).then(|| Leftover {
                state: State::Unknown,
                from: entry
                    .path()
                    .with_file_name(project)
                    .to_string_lossy()
                    .into(),
                to: None,
                folder: entry.path().to_string_lossy().into(),
            })
        };
        entries.filter_map(left).collect()
    }
}

#[cfg(test)]
mod tests;
