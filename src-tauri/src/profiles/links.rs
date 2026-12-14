//! The shared directories of a profile: each is a directory link to the default home's
//! directory of the same name — a junction on Windows (no admin rights or developer mode
//! needed), a symbolic link elsewhere.
use super::files::{problem, Backup, ACCESS_FAILED};
use crate::detect::{Host, Runner, SystemRunner};
use crate::i18n::Text;
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const ELSEWHERE: Text = Text::new(
    "link points to another target",
    "Verknüpfung zeigt auf ein anderes Ziel",
);
const NOT_A_DIR: Text = Text::new("is not a folder", "ist kein Ordner");
const DEFAULT_NOT_A_DIR: Text = Text::new(
    "is not a folder in the default profile",
    "ist im Standard-Profil kein Ordner",
);
const LINK_FAILED: Text = Text::new(
    "link could not be created",
    "Verknüpfung konnte nicht angelegt werden",
);
const ADOPT_FAILED: Text = Text::new(
    "content could not be taken over",
    "Inhalt konnte nicht übernommen werden",
);
/// Windows PowerShell start plus a few `New-Item` calls.
pub const LINK_TIMEOUT: Duration = Duration::from_secs(20);
/// The env var the link list travels in; never part of the command line (docs/adr/0003).
pub const LINKS_ENV: &str = "TRAYGENT_LINKS";
/// Windows caps one environment variable at 32767 characters.
const MAX_PAYLOAD_CHARS: usize = 24_000;

/// A directory link to create: `link` does not exist, `target` is a directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub link: PathBuf,
    pub target: PathBuf,
}

/// Creates directory links, best effort: the caller checks every link afterwards.
pub trait Linker: Sync {
    fn link(&self, links: &[Link]);
}

/// Symbolic links, where they need no privilege.
#[cfg(unix)]
pub struct SymlinkLinker;

#[cfg(unix)]
impl Linker for SymlinkLinker {
    fn link(&self, links: &[Link]) {
        for pair in links {
            let _ = std::os::unix::fs::symlink(&pair.target, &pair.link);
        }
    }
}

/// Creates every junction of the list: pairs of lines, link then target, Base64 in
/// [`LINKS_ENV`]. One failing pair does not stop the others.
/// Windows PowerShell 5.1; no double quote anywhere (docs/adr/0003).
const LINK_SCRIPT: &str = r"$ErrorActionPreference = 'Stop'
$lines = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($env:TRAYGENT_LINKS)).Split([char]10)
for ($i = 0; $i + 1 -lt $lines.Length; $i += 2) {
  try { New-Item -ItemType Junction -Path $lines[$i] -Target $lines[$i + 1] | Out-Null } catch { }
}";

/// Directory junctions through one hidden Windows PowerShell call per list (std has no
/// junction API). The paths travel in an env var, never in the command text.
pub struct JunctionLinker {
    pub powershell: String,
}

/// The PowerShell argv; the script travels as `-EncodedCommand`.
pub fn junction_args() -> Vec<String> {
    let script = crate::launch::quote::encode_command(LINK_SCRIPT);
    let flags = ["-NoProfile", "-NonInteractive", "-EncodedCommand"];
    flags
        .into_iter()
        .map(String::from)
        .chain([script])
        .collect()
}

/// The [`LINKS_ENV`] values for `links`, usually one. A path that is not Unicode or holds a
/// control character is left out (its link then simply stays missing).
pub fn junction_payloads(links: &[Link]) -> Vec<String> {
    let text = |path: &Path| {
        let text = path.to_str()?;
        (!text.chars().any(char::is_control)).then(|| text.to_string())
    };
    let mut payloads = Vec::new();
    let mut lines = String::new();
    for pair in links {
        let (Some(link), Some(target)) = (text(&pair.link), text(&pair.target)) else {
            continue;
        };
        let entry = format!("{link}\n{target}\n");
        // Base64 grows the text by a third.
        if !lines.is_empty() && (lines.len() + entry.len()) * 4 / 3 > MAX_PAYLOAD_CHARS {
            payloads.push(crate::launch::quote::base64(lines.as_bytes()));
            lines.clear();
        }
        lines.push_str(&entry);
    }
    if !lines.is_empty() {
        payloads.push(crate::launch::quote::base64(lines.as_bytes()));
    }
    payloads
}

impl JunctionLinker {
    /// Only an absolute `powershell.exe` is ever run: a bare name would resolve against the
    /// working directory and PATH. Without one nothing is linked and every link reports
    /// that it could not be created.
    pub fn runnable(&self) -> bool {
        crate::launch::is_windows_absolute(&self.powershell)
    }
}

impl Linker for JunctionLinker {
    fn link(&self, links: &[Link]) {
        if !self.runnable() {
            return;
        }
        let args = junction_args();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        for payload in junction_payloads(links) {
            let runner = SystemRunner {
                timeout: LINK_TIMEOUT,
                env: vec![(LINKS_ENV.into(), payload)],
                ..SystemRunner::default()
            };
            let _ = runner.run(&self.powershell, &args);
        }
    }
}

/// The host's linker: junctions on Windows, symbolic links elsewhere.
pub fn system_linker(host: &Host) -> Box<dyn Linker> {
    #[cfg(unix)]
    {
        let _ = host;
        Box::new(SymlinkLinker)
    }
    #[cfg(not(unix))]
    {
        Box::new(JunctionLinker {
            powershell: host.powershell(),
        })
    }
}

/// What sits where a shared directory's link belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Missing,
    /// A link (junction or symbolic) that resolves to the target.
    Linked,
    /// A link that resolves elsewhere, or nowhere.
    Elsewhere,
    /// A directory of the profile's own.
    Directory,
    /// A file or anything else.
    Other,
}

/// Whether two existing paths resolve to the same place. An error is no answer: a caller
/// that guards a move with this must refuse, not go on.
pub(crate) fn same_place(first: &Path, second: &Path) -> io::Result<bool> {
    Ok(std::fs::canonicalize(first)? == std::fs::canonicalize(second)?)
}

pub fn inspect(link: &Path, target: &Path) -> io::Result<Found> {
    let meta = match std::fs::symlink_metadata(link) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Found::Missing),
        Err(error) => return Err(error),
    };
    // `is_symlink` is true for a junction too (a name-surrogate reparse point).
    Ok(if meta.file_type().is_symlink() {
        // A link that resolves nowhere is one that points elsewhere: it is never touched.
        if same_place(link, target).unwrap_or(false) {
            Found::Linked
        } else {
            Found::Elsewhere
        }
    } else if meta.is_dir() {
        Found::Directory
    } else {
        Found::Other
    })
}

/// What one adoption created in the default home, so that an attempt whose link fails can
/// take exactly that out again ([`Copied::take_back`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copied {
    /// Per copied file: its source in the profile, the copy, the SHA-256 of the bytes written.
    files: Vec<(PathBuf, PathBuf, [u8; 32])>,
    /// The directories created, a parent before its children.
    dirs: Vec<PathBuf>,
}

impl Copied {
    /// Removes this attempt's copies from the default home: a copy goes only while it still
    /// holds the very bytes the attempt wrote and its source is a file in the profile, so
    /// the content never has fewer homes than before the attempt. A file that was there
    /// before is not in the list; one somebody changed since stays, as does one that cannot
    /// be read or removed. Then the directories the attempt created, the empty ones only
    /// (`remove_dir` removes nothing else). Left in place, a copy would win over the
    /// profile's newer file once the link works: an existing file is never overwritten.
    fn take_back(&self) {
        let is_file =
            |path: &Path| std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file());
        for (source, copy, written) in self.files.iter().rev() {
            let untouched = || digest(copy).is_ok_and(|now| now == *written);
            if is_file(source) && is_file(copy) && untouched() {
                remove_copy(copy);
            }
        }
        for dir in self.dirs.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
    }
}

/// Removes a file this run copied. A read-only copy (git pack files) that Windows refuses
/// to delete is made writable for the second try and gets its flag back should that fail.
fn remove_copy(copy: &Path) {
    let removed = std::fs::remove_file(copy);
    #[cfg(windows)]
    if let (Err(_), Ok(meta)) = (&removed, std::fs::metadata(copy)) {
        if meta.permissions().readonly() {
            let mut writable = meta.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            writable.set_readonly(false);
            let _ = std::fs::set_permissions(copy, writable);
            if std::fs::remove_file(copy).is_err() {
                let _ = std::fs::set_permissions(copy, meta.permissions());
            }
        }
    }
    #[cfg(not(windows))]
    let _ = removed;
}

/// Reads `from` to its end into `into` (when given); the SHA-256 of what was read.
fn pour(from: &mut std::fs::File, mut into: Option<&mut std::fs::File>) -> io::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let count = match from.read(&mut buffer) {
            Ok(0) => return Ok(hash.finalize().into()),
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if let Some(into) = into.as_mut() {
            into.write_all(&buffer[..count])?;
        }
        hash.update(&buffer[..count]);
    }
}

fn digest(path: &Path) -> io::Result<[u8; 32]> {
    pour(&mut std::fs::File::open(path)?, None)
}

/// Copies every entry of `from` that `into` lacks, recursively, and notes in `copied` what
/// it created. An existing file is never overwritten, a link is never followed (it stays in
/// the backup with the rest).
pub(crate) fn copy_missing(from: &Path, into: &Path, copied: &mut Copied) -> io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let (source, dest) = (entry.path(), into.join(entry.file_name()));
        let existing = match std::fs::symlink_metadata(&dest) {
            Ok(meta) => Some(meta),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            match existing {
                None => {
                    std::fs::create_dir(&dest)?;
                    copied.dirs.push(dest.clone());
                    copy_missing(&source, &dest, copied)?;
                }
                Some(meta) if meta.is_dir() => copy_missing(&source, &dest, copied)?,
                Some(_) => {}
            }
        } else if kind.is_file() && existing.is_none() {
            let written = copy_new(&source, &dest)?;
            copied.files.push((source, dest, written));
        }
    }
    Ok(())
}

/// Copies to a temp name beside `dest`, keeps the file time (session lists sort by it) and
/// the read-only flag (git pack files in `plugins`), then renames into place. The temp file
/// is written through one handle and stays writable until it has its name, so neither the
/// time step nor a cleanup trips over a read-only copy. Returns the SHA-256 of the bytes
/// written.
pub(crate) fn copy_new(source: &Path, dest: &Path) -> io::Result<[u8; 32]> {
    let mut temp_name = std::ffi::OsString::from(".traygent-tmp-");
    temp_name.push(std::process::id().to_string());
    temp_name.push("-");
    temp_name.push(dest.file_name().unwrap_or_default());
    let temp = dest.with_file_name(temp_name);
    let meta = std::fs::metadata(source)?;
    let copied = (|| {
        let mut from = std::fs::File::open(source)?;
        let mut into = std::fs::File::create(&temp)?;
        let written = pour(&mut from, Some(&mut into))?;
        // Best effort: a file system without settable times still gets the content.
        if let Ok(modified) = meta.modified() {
            let _ = into.set_modified(modified);
        }
        into.sync_all()?;
        drop(into);
        std::fs::rename(&temp, dest)?;
        Ok(written)
    })();
    match copied {
        Ok(written) => {
            if meta.permissions().readonly() {
                let _ = std::fs::set_permissions(dest, meta.permissions());
            }
            Ok(written)
        }
        Err(error) => {
            let _ = std::fs::remove_file(&temp);
            Err(error)
        }
    }
}

/// A link to create and how to undo the room made for it should the link fail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub link: Link,
    /// The profile's own directory, moved to this backup slot.
    moved: Option<PathBuf>,
    /// An empty directory was removed.
    removed: bool,
    /// What the moved directory handed over to the default home.
    copied: Copied,
}

impl Pending {
    /// The link could not be created: the profile gets its own directory back, so the CLI
    /// finds its data and the next sync starts from the same state instead of adopting (and
    /// backing up) a directory the CLI made anew. Once the directory is back, the copies
    /// this attempt put into the default home go too ([`Copied::take_back`]): the session
    /// writes on in the profile, and a later link must hand over those files, not find the
    /// early copies in their place. A directory that could not be handed back keeps them:
    /// they are then what the profile's link will show.
    pub fn undo(&self, backup: &mut Backup) {
        if std::fs::symlink_metadata(&self.link.link).is_ok() {
            return;
        }
        if let Some(slot) = &self.moved {
            if backup.give_back(slot, &self.link.link).is_ok() {
                self.copied.take_back();
            }
        } else if self.removed {
            let _ = std::fs::create_dir(&self.link.link);
        }
    }

    /// After the attempt `failed` took its copies back: a profile prepared after it in the
    /// same run, into the same directory and now linked, did not hand over the files those
    /// copies stood in for. It does so now, from its backup, as if the failed attempt had
    /// never been there (again: nothing is overwritten).
    pub fn adopt_again(&self, name: &str, failed: &Pending) -> Result<(), String> {
        let Some(slot) = self
            .moved
            .as_ref()
            .filter(|_| !failed.copied.files.is_empty())
        else {
            return Ok(());
        };
        if self.link.target != failed.link.target || verify(name, &self.link).is_err() {
            return Ok(());
        }
        copy_missing(slot, &self.link.target, &mut Copied::default())
            .map_err(|_| problem(name, ADOPT_FAILED.get()))
    }
}

/// Makes room for the link of the shared directory `name` and says whether one is to be
/// created: the default home's directory is created when missing; an empty directory in the
/// profile is removed; a non-empty one first hands every entry the default home lacks over,
/// then moves into the backup (the [`Pending`] knows what was handed over, should the link
/// fail). A link is never touched — one that points elsewhere is an error.
pub fn prepare(
    name: &str,
    target: &Path,
    link: &Path,
    backup: &mut Backup,
) -> Result<Option<Pending>, String> {
    let fail = |what: &str| problem(name, what);
    match std::fs::metadata(target) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(fail(DEFAULT_NOT_A_DIR.get())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // A dangling link in the default home is the user's; never replace it.
            if std::fs::symlink_metadata(target).is_ok() {
                return Err(fail(DEFAULT_NOT_A_DIR.get()));
            }
            std::fs::create_dir(target).map_err(|_| fail(ACCESS_FAILED.get()))?;
        }
        Err(_) => return Err(fail(ACCESS_FAILED.get())),
    }
    let wanted = |moved: Option<PathBuf>, removed: bool, copied: Copied| Pending {
        link: Link {
            link: link.to_path_buf(),
            target: target.to_path_buf(),
        },
        moved,
        removed,
        copied,
    };
    match inspect(link, target).map_err(|_| fail(ACCESS_FAILED.get()))? {
        Found::Linked => Ok(None),
        Found::Missing => Ok(Some(wanted(None, false, Copied::default()))),
        Found::Elsewhere => Err(fail(ELSEWHERE.get())),
        Found::Other => Err(fail(NOT_A_DIR.get())),
        Found::Directory => {
            // The profile's directory *is* the default home's: nothing to adopt, and moving
            // it away would empty the default home. No answer is a refusal too.
            if same_place(link, target).map_err(|_| fail(ACCESS_FAILED.get()))? {
                return Err(fail(ELSEWHERE.get()));
            }
            let empty = std::fs::read_dir(link)
                .map(|mut entries| entries.next().is_none())
                .map_err(|_| fail(ACCESS_FAILED.get()))?;
            if empty {
                // `remove_dir` only ever removes an empty directory.
                std::fs::remove_dir(link).map_err(|_| fail(ACCESS_FAILED.get()))?;
                return Ok(Some(wanted(None, true, Copied::default())));
            }
            // An adoption that stops here leaves the directory in the profile, so what it
            // copied so far goes again: the next attempt starts from the same state.
            let mut copied = Copied::default();
            let moved = copy_missing(link, target, &mut copied)
                .and_then(|()| backup.slot(name))
                .and_then(|slot| std::fs::rename(link, &slot).map(|()| slot));
            match moved {
                Ok(slot) => Ok(Some(wanted(Some(slot), false, copied))),
                Err(_) => {
                    copied.take_back();
                    Err(fail(ADOPT_FAILED.get()))
                }
            }
        }
    }
}

/// After the linker ran: the link exists and resolves to its target, or the error to report.
pub fn verify(name: &str, pair: &Link) -> Result<(), String> {
    match inspect(&pair.link, &pair.target) {
        Ok(Found::Linked) => Ok(()),
        _ => Err(problem(name, LINK_FAILED.get())),
    }
}
