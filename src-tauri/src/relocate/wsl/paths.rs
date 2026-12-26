//! What a Windows folder says in Linux' terms: names, links and the two sides of a Git
//! worktree. A container sees the project under `/workspace/<name>` and the distribution under
//! its own path, so whatever stays in the project becomes relative and holds in both.
use crate::relocate::links::{self, resolve, rest, stays_inside, Link};
use crate::relocate::worktrees::{self, GITDIR};
use crate::relocate::Entry;
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

/// The project as it is named from both sides.
pub(super) struct Names<'a> {
    /// [`crate::relocate::Project::origins`].
    pub origins: &'a [PathBuf],
    /// The folder a container saw it under, and the one it will.
    pub was: &'a str,
    pub will_be: &'a str,
    pub written: Written<'a>,
}

/// The paths of the project as its entries are written. Windows takes a name in any case,
/// Linux does not.
pub(super) struct Written<'a> {
    entries: &'a [Entry],
    /// As they are, and by their name in lower case: a folder can hold two that differ in
    /// nothing else.
    known: OnceLock<(HashSet<&'a Path>, HashMap<String, &'a Path>)>,
}

impl<'a> Written<'a> {
    pub(super) fn new(entries: &'a [Entry]) -> Self {
        Self {
            entries,
            known: OnceLock::new(),
        }
    }

    /// `path`, as far as it leads to an entry.
    fn find(&self, path: &Path) -> PathBuf {
        let lower = |path: &Path| path.to_string_lossy().to_lowercase();
        let (exact, by_name) = self.known.get_or_init(|| {
            let paths = || self.entries.iter().map(|entry| entry.path.as_path());
            let by_name = paths().map(|path| (lower(path), path)).collect();
            (paths().collect(), by_name)
        });
        let found = path.ancestors().find_map(|part| {
            let entry = exact.get(part).or_else(|| by_name.get(&lower(part)))?;
            Some(entry.join(path.strip_prefix(part).ok()?))
        });
        found.unwrap_or_else(|| path.into())
    }
}

/// What a path in the project leads to.
enum Target {
    /// Something in it, by its path there.
    Inside(PathBuf),
    /// By its full path on Windows.
    Outside(PathBuf),
    /// A path only Linux knows.
    Linux,
}

/// The path of an entry; none when Linux could not hold its name.
pub(super) fn name(path: &Path) -> Option<String> {
    let part = |part: &std::ffi::OsStr| {
        let part = part.to_str()?;
        let plain = unmapped(part);
        // A name that only now would lead somewhere else.
        (plain == part || plain != "." && plain != "..").then_some(plain)
    };
    let parts: Option<Vec<String>> = path.iter().map(part).collect();
    Some(parts?.join("/"))
}

/// Linux writes the characters Windows forbids in a name as private ones, 0xF000 higher.
fn unmapped(name: &str) -> String {
    let back = |of: char| {
        let plain = u32::from(of).checked_sub(0xF000).and_then(char::from_u32)?;
        let forbidden = matches!(plain, '\u{1}'..='\u{1f}') || "\"*:<>?|\\ .".contains(plain);
        forbidden.then_some(plain)
    };
    name.chars().map(|of| back(of).unwrap_or(of)).collect()
}

impl Names<'_> {
    /// The target of the link `at` this path of the project; none when Linux could not hold it.
    pub(super) fn link(&self, at: &Path, link: &Link) -> Option<String> {
        let as_it_is = || match link.kind {
            links::Kind::Linux => link.target.to_str().map(String::from),
            _ => name(&link.target),
        };
        let linux = link.kind == links::Kind::Linux;
        if link.target.is_relative() && stays_inside(at, &link.target) {
            let to = resolve(at.parent()?, &link.target);
            let written = self.written.find(&to);
            return match written == to {
                true => as_it_is(),
                false => relative(at, &written),
            };
        }
        match self.follow(at, &link.target, linux) {
            Target::Inside(to) => relative(at, &self.written.find(&to)),
            Target::Outside(path) => mounted(&path),
            Target::Linux => as_it_is(),
        }
    }

    /// The new content of a file that names the other side of a worktree; none when it stays,
    /// as for every other file. The way back has to be a full path for Git before 2.48.
    pub(super) fn worktree(&self, root: &Path, file: &Path) -> Option<String> {
        let prefix = worktrees::prefix(file)?;
        let named = worktrees::read(&root.join(file), prefix)?;
        if named.is_relative() && stays_inside(file, &named) {
            return None;
        }
        let Target::Inside(to) = self.follow(file, &named, true) else {
            return None;
        };
        let to = self.written.find(&to);
        let path = match prefix {
            GITDIR => relative(file, &to)?,
            _ => format!("{}/{}", self.will_be, name(&to)?),
        };
        Some(format!("{prefix}{path}\n"))
    }

    /// Whether `file` ties the project to a worktree or repository outside it. One in the
    /// network counts without a look: a project may name any server there.
    pub(super) fn is_tied(&self, root: &Path, file: &Path) -> bool {
        let named = worktrees::prefix(file).and_then(|of| worktrees::read(&root.join(file), of));
        match named.map(|named| self.follow(file, &named, true)) {
            Some(Target::Outside(path)) => {
                let network = |text: &str| crate::launch::is_network_path(&text.replace('/', "\\"));
                path.to_str().is_some_and(network) || path.exists()
            }
            _ => false,
        }
    }

    /// `linux` when a program in a container or in WSL may have written the path.
    fn follow(&self, at: &Path, named: &Path, linux: bool) -> Target {
        let origin = self.origins.last().map(PathBuf::as_path).unwrap_or(at);
        let mut path = named.to_path_buf();
        if let Some(text) = named.to_str().filter(|text| linux && text.starts_with('/')) {
            let below = |base: &str| {
                let rest = text.strip_prefix(base)?;
                (rest.is_empty() || rest.starts_with('/')).then(|| rest.trim_start_matches('/'))
            };
            if let Some(rest) = below(self.was) {
                path = origin.join(rest);
            } else if cfg!(windows) && !text.starts_with("//") {
                match on_drive(text) {
                    Some(of_windows) => path = of_windows,
                    None => return Target::Linux,
                }
            }
        }
        let old = origin.join(at);
        let path = resolve(old.parent().unwrap_or(origin), &path);
        let inside = self.origins.iter().find_map(|from| rest(&path, from));
        inside.map_or(Target::Outside(path), Target::Inside)
    }
}

/// `C:\dev` of `/mnt/c/dev`.
fn on_drive(path: &str) -> Option<PathBuf> {
    let (letter, rest) = path.strip_prefix("/mnt/")?.split_at_checked(1)?;
    let is_letter = letter.starts_with(|of: char| of.is_ascii_alphabetic());
    let below = rest.is_empty() || rest.starts_with('/');
    (is_letter && below).then(|| format!("{letter}:\\{}", rest.trim_start_matches('/')).into())
}

/// `/mnt/c/dev` of `C:\dev`, where WSL shows the drives of Windows.
fn mounted(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    Some(match crate::dev_drive::letter_of(text) {
        Some(letter) => {
            let rest = unmapped(&text[2..].replace('\\', "/"));
            format!("/mnt/{}{rest}", letter.to_ascii_lowercase())
        }
        None => text.replace('\\', "/"),
    })
}

/// The way from the folder of `at` to `to`, both paths in the project.
fn relative(at: &Path, to: &Path) -> Option<String> {
    let folder: Vec<Component> = at.parent()?.components().collect();
    let to: Vec<Component> = to.components().collect();
    let shared = folder.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut path: PathBuf = folder[shared..].iter().map(|_| "..").collect();
    path.extend(&to[shared..]);
    match path.as_os_str().is_empty() {
        true => Some(".".into()),
        false => name(&path),
    }
}

#[cfg(test)]
mod tests;
