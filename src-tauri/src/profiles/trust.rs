//! Trusts a folder in the CLI's state file (#234), as answering its trust dialog does: a
//! Docker start opens a container path no Windows session has ever trusted. Every other key
//! keeps its bytes; a file a session writes meanwhile is left alone.
use super::files::{bytes, load, problem, without_bom, ACCESS_FAILED};
use super::json::{object, Entries, Layout};
use super::replace::Replacement;
use super::state::{not_an_object, MAX_STATE_BYTES, UNREADABLE};
use crate::i18n::Text;
use serde_json::value::RawValue;
use std::path::Path;

const STATE_FILE: &str = ".claude.json";
const PROJECTS: &str = "projects";
const TRUSTED: &str = "hasTrustDialogAccepted";
const JUST_CHANGED: Text = Text::new("was just changed", "wurde gerade geändert");

/// The object under `key`, empty when there is none yet; the error names a `key` that
/// holds something else.
fn child(parent: &Entries, key: &str) -> Result<Entries, String> {
    match parent.get(key) {
        Some(raw) => object(raw).ok_or_else(|| not_an_object(key)),
        None => Ok(Entries::default()),
    }
}

/// Sets `projects[folder].hasTrustDialogAccepted` in the state file `path`; one that is
/// trusted already is not written. The error says why the file was left as it is.
pub fn trust(path: &Path, folder: &str) -> Result<(), String> {
    set_trust(path, folder).map_err(|what| problem(STATE_FILE, &what))
}

fn set_trust(path: &Path, folder: &str) -> Result<(), String> {
    let seen = load(path, MAX_STATE_BYTES)?;
    let mut doc = match bytes(&seen) {
        Some(bytes) => serde_json::from_slice(without_bom(bytes)).map_err(|_| UNREADABLE)?,
        None => Entries::default(),
    };
    let mut projects = child(&doc, PROJECTS)?;
    let mut project = child(&projects, folder)?;
    if project.get(TRUSTED).is_some_and(|raw| raw.get() == "true") {
        return Ok(());
    }
    let layout = Layout::of(bytes(&seen));
    let raw = |text: String| RawValue::from_string(text).map_err(|_| ACCESS_FAILED);
    project.set(TRUSTED, raw("true".into())?);
    projects.set(folder, raw(layout.object(&project, 2))?);
    doc.set(PROJECTS, raw(layout.object(&projects, 1))?);
    let new = Replacement::prepare(path, seen.as_ref(), &layout.file(&doc), None)?;
    match new.finish_if_current()? {
        true => Ok(()),
        false => Err(JUST_CHANGED.into()),
    }
}
