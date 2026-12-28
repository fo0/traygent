//! Git worktrees of a project that moved. The two sides of a worktree — its `.git` file and
//! `worktrees/<name>/gitdir` in the repository — name each other by path, so a move of either
//! one breaks the pair; this writes the new paths, as `git worktree repair` does. It looks at
//! every such file of the project: a repository may be bare, or lie in a subfolder beside its
//! worktrees. Best effort: a worktree left out can still be repaired by hand, as one tied to
//! a server is: any project may name one, and only looking there signs the user in to it.
use super::links::{plain, resolve, rest, stays_inside};
use crate::launch::is_remote_folder;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub(super) const GITDIR: &str = "gitdir: ";

/// A project's move: its new place and its old ones, the resolved one last.
pub(super) struct Moved<'a> {
    pub root: &'a Path,
    pub from: &'a [PathBuf],
}

/// `files` are the project's files, relative to it.
pub(super) fn repair<'a>(moved: &Moved, files: impl Iterator<Item = &'a Path>) {
    for file in files {
        let Some(prefix) = prefix(file) else {
            continue;
        };
        let old = moved.from.last().map(|from| from.join(file));
        let Some(old) = old.as_deref().and_then(Path::parent) else {
            continue;
        };
        // A side inside the project gets its own turn; one outside did not move.
        match moved.follow(&moved.root.join(file), old, prefix) {
            Some(other) if other.starts_with(moved.root) => {}
            Some(entry) if prefix == GITDIR => {
                moved.follow(&entry.join("gitdir"), &entry, "");
            }
            Some(tree) => {
                if let Some(folder) = tree.parent() {
                    moved.follow(&tree, folder, GITDIR);
                }
            }
            None => {}
        }
    }
}

/// Whether a submodule ties `root` to a folder outside it: one of a repository around it, or
/// one in a worktree on the other side. Git keeps the way back in its settings, relative.
pub(super) fn submodule<'a>(root: &Path, mut files: impl Iterator<Item = &'a Path>) -> bool {
    files.any(|file| {
        if let Some(entry) = with_submodules(file) {
            let tree = read(&root.join(entry).join("gitdir"), "");
            let tree = tree.map(|named| resolve(&root.join(entry), &named));
            return tree.is_some_and(|tree| rest(&tree, root).is_none());
        }
        prefix(file) == Some(GITDIR) && {
            let place = root.join(file);
            let named = place
                .parent()
                .zip(read(&place, GITDIR))
                .filter(|(_, named)| !named.has_root())
                .map(|(folder, named)| resolve(folder, &named));
            named.is_some_and(|git| {
                rest(&git, root).is_none()
                    && !git.parent().is_some_and(|of| of.ends_with("worktrees"))
            })
        }
    })
}

/// `worktrees/<name>` of a file in its `modules`, where the submodules of that worktree are;
/// one of them may be called `modules/…` itself.
fn with_submodules(file: &Path) -> Option<&Path> {
    if file.file_name()? != "HEAD" {
        return None;
    }
    let modules = file.ancestors().filter(|path| path.ends_with("modules"));
    modules
        .filter_map(Path::parent)
        .find(|entry| entry.parent().is_some_and(|of| of.ends_with("worktrees")))
}

/// What stands before the path in a file that names the other side of a worktree; none for any
/// other file.
pub(super) fn prefix(file: &Path) -> Option<&'static str> {
    let mut names = file.components().rev().map(|part| part.as_os_str());
    match names.next()?.to_str()? {
        ".git" => Some(GITDIR),
        "gitdir" => (names.nth(1)? == "worktrees").then_some(""),
        _ => None,
    }
}

pub(super) fn read(file: &Path, prefix: &str) -> Option<PathBuf> {
    let text = fs::read_to_string(file).ok()?;
    Some(text.trim_end().strip_prefix(prefix)?.into())
}

impl Moved<'_> {
    /// Where the other side that `file` names is now; the file is written anew when it no
    /// longer says so. `old` is the folder it was in before the move.
    fn follow(&self, file: &Path, old: &Path, prefix: &str) -> Option<PathBuf> {
        let named = read(file, prefix)?;
        // `/mnt/c/…` on Windows is a path of WSL.
        if named.has_root() && !named.is_absolute() {
            return None;
        }
        let place = plain(Path::new(&named.to_str()?.replace('/', "\\")));
        if is_remote_folder(place.to_str()?) {
            crate::app_log::info("move: worktree not repaired: it is tied to a server");
            return None;
        }
        let was = resolve(old, &named);
        let inside = self.from.iter().find_map(|from| rest(&was, from));
        let is = inside.as_ref().map_or(was, |rest| self.root.join(rest));
        // A relative path holds only within the project, or outside it.
        let holds = match (named.is_relative(), file.strip_prefix(self.root)) {
            (true, Ok(at)) => stays_inside(at, &named),
            _ => inside.is_none(),
        };
        if !holds {
            if let Err(error) = write(file, prefix, &is) {
                crate::app_log::info(&format!("move: worktree not repaired: {error}"));
            }
        }
        Some(is)
    }
}

/// Into the file that is there: Windows refuses to create one anew over a hidden one.
fn write(file: &Path, prefix: &str, path: &Path) -> io::Result<()> {
    let path = path.to_str().ok_or(io::ErrorKind::InvalidData)?;
    let line = format!("{prefix}{}\n", path.replace('\\', "/"));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(file)?;
    file.write_all(line.as_bytes())?;
    file.sync_all()
}
