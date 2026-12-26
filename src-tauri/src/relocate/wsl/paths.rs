//! What a Windows folder says in Linux' terms: names, links and the two sides of a Git
//! worktree. A container sees the project under `/workspace/<name>` and the distribution under
//! its own path, so whatever stays in the project becomes relative and holds in both.
use crate::relocate::links::{self, resolve, rest, stays_inside, Link};
use crate::relocate::worktrees::{self, GITDIR};
use std::path::{Component, Path, PathBuf};

/// The project as it is named from both sides.
pub(super) struct Names<'a> {
    /// [`crate::relocate::Project::origins`].
    pub origins: &'a [PathBuf],
    /// The folder a container saw it under, and the one it will.
    pub was: &'a str,
    pub will_be: &'a str,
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
    let parts: Option<Vec<&str>> = path.iter().map(|part| part.to_str()).collect();
    Some(
        parts?
            .iter()
            .map(|part| unmapped(part))
            .collect::<Vec<_>>()
            .join("/"),
    )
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
            return as_it_is();
        }
        match self.follow(at, &link.target, linux) {
            Target::Inside(to) => relative(at, &to),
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
        let path = match prefix {
            GITDIR => relative(file, &to)?,
            _ => format!("{}/{}", self.will_be, name(&to)?),
        };
        Some(format!("{prefix}{path}\n"))
    }

    /// Whether `file` ties the project to a worktree or repository outside it.
    pub(super) fn is_tied(&self, root: &Path, file: &Path) -> bool {
        let named = worktrees::prefix(file).and_then(|of| worktrees::read(&root.join(file), of));
        match named.map(|named| self.follow(file, &named, true)) {
            Some(Target::Outside(path)) => path.exists(),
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
            } else if cfg!(windows) {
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
