//! What is on disk about a move from before its first rename until nothing of it is left
//! (ADR-0025): a file of its own in the app data dir, named by the move's nonce. The process
//! that moves keeps it locked. Windows drops the lock with the process, so a move under way,
//! also in another Traygent, is told from one that was killed.
use super::{aside, gone, Moved};
use crate::app_log;
use crate::i18n::Text;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const NOT_NOTED: Text = Text::new(
    "The move could not be noted in Traygent’s app data folder. Nothing was moved.",
    "Das Verschieben ließ sich nicht im App-Datenordner von Traygent festhalten. Es wurde nichts verschoben.",
);
const FOLDER: &str = "moves";
/// Written behind the first line before anything of the old folder is deleted. Without it the
/// old folder is the whole project.
const MOVED: &[u8] = b"moved\n";

/// The first line of the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Way {
    pub from: String,
    pub to: String,
}

/// Unlocks the file before it closes it: on its own the system may take its time for that, and
/// the next look would take the move for one under way.
#[derive(Debug)]
struct Locked(File);

impl Drop for Locked {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// A move's file, open and locked.
#[derive(Debug)]
pub struct Record {
    file: Locked,
    path: PathBuf,
    pub(super) nonce: String,
    pub(super) way: Way,
    /// The project is at its new place, and its old folder may be half deleted.
    pub(super) moved: bool,
}

impl Record {
    /// Notes a move from `from` to `to` before its first rename. `data` is the app data dir;
    /// a move that cannot be noted does not begin.
    pub fn begin(data: &Path, nonce: &str, from: &str, to: &str) -> Result<Self, String> {
        let way = Way {
            from: from.into(),
            to: to.into(),
        };
        Self::create(data, nonce, way).map_err(|error| {
            app_log::info(&format!("move: not noted: {error}"));
            NOT_NOTED.into()
        })
    }

    fn create(data: &Path, nonce: &str, way: Way) -> io::Result<Self> {
        // Without an app data dir this would be a folder wherever Traygent runs.
        if !data.is_absolute() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let folder = data.join(FOLDER);
        fs::create_dir_all(&folder)?;
        let path = folder.join(format!("{nonce}.json"));
        let mut options = OpenOptions::new();
        let file = options
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)?;
        let mut record = Self {
            file: Locked(file),
            path,
            nonce: nonce.into(),
            way,
            moved: false,
        };
        match record.write_first_line() {
            Ok(()) => Ok(record),
            Err(error) => {
                record.forget();
                Err(error)
            }
        }
    }

    fn write_first_line(&mut self) -> io::Result<()> {
        // Another Traygent may just be looking at the new file, for a moment.
        self.file.0.lock()?;
        let mut line = serde_json::to_vec(&self.way)?;
        line.push(b'\n');
        self.file.0.write_all(&line)?;
        self.file.0.sync_all()
    }

    /// The project under its temporary name.
    pub(super) fn old(&self) -> PathBuf {
        aside(Path::new(&self.way.from), &self.nonce)
    }

    /// Deletes the old folder of a project that moved; its path when something of it stays.
    /// Only once that is on the disk: a folder half deleted must never pass for the project.
    pub fn clean_up(mut self, moved: Moved) -> Result<(), PathBuf> {
        let noted = self.file.0.write_all(MOVED);
        if let Err(error) = noted.and_then(|()| self.file.0.sync_all()) {
            app_log::info(&format!("move: old folder kept, not noted: {error}"));
            return Err(moved.old);
        }
        moved.clean_up()?;
        self.forget();
        Ok(())
    }

    /// The move ended with an error. The record stays while the project has its temporary name
    /// or `copy_left` says that the copy is still there.
    pub fn close(self, copy_left: bool) {
        if !copy_left && gone(&self.old()) {
            self.forget();
        }
    }

    pub(super) fn forget(self) {
        if let Err(error) = fs::remove_file(&self.path) {
            app_log::info(&format!("move: record not deleted: {error}"));
        }
    }
}

/// Every record by its nonce; none in place of one that is locked, whose move is under way.
/// A file that is no record is left out and stays: a newer Traygent may know it.
pub(super) fn all(data: &Path) -> Vec<(String, Option<Record>)> {
    if !data.is_absolute() {
        return Vec::new();
    }
    let files = fs::read_dir(data.join(FOLDER));
    let paths = files.into_iter().flatten().flatten();
    paths.filter_map(|entry| read(entry.path())).collect()
}

fn read(path: PathBuf) -> Option<(String, Option<Record>)> {
    let nonce = path.file_name()?.to_str()?.strip_suffix(".json")?;
    let nonce = is_nonce(nonce).then(|| nonce.to_string())?;
    let file = File::open(&path).ok()?;
    if file.try_lock().is_err() {
        return Some((nonce, None));
    }
    let mut file = Locked(file);
    let mut text = String::new();
    file.0.read_to_string(&mut text).ok()?;
    let (line, rest) = text.split_once('\n')?;
    let record = Record {
        way: serde_json::from_str(line).ok()?,
        // Also when the word was cut short.
        moved: !rest.is_empty(),
        nonce: nonce.clone(),
        file,
        path,
    };
    Some((nonce, Some(record)))
}

/// As [`crate::service::nonce`] makes them.
pub(super) fn is_nonce(text: &str) -> bool {
    text.len() == 6 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}
