//! A folder in a WSL distribution as the new place (ADR-0024). The project goes there as one
//! tar stream; what Windows and Linux tell apart — executable files, links, names, the paths
//! in Git worktrees — is put in Linux' terms on the way.
use super::meter::{each, Meter};
use super::{
    aside, read_again, stat, stop_if_cancelled, Entry, Kind, Move, Place, Project, Trouble,
    CANCELLED, CHANGED, EXISTS, NO_ROOM,
};
use crate::detect::Host;
use crate::i18n::Text;
use crate::launch::docker::workspace;
use crate::wsl::shell::{self, quote, Shell};
use crate::wsl::{Distro, Home};
use archive::{seconds, Archive};
use listing::Listed;
use paths::{Names, Written};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::process::ChildStdin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

mod archive;
mod listing;
mod paths;

const TIED: Text = Text::new(
    "Git worktrees tie this folder to one outside it. Nothing was moved.",
    "Git-Worktrees verbinden diesen Ordner mit einem außerhalb. Es wurde nichts verschoben.",
);
const NAME: Text = Text::new(
    "A file name in this folder is not valid in Linux. Nothing was moved.",
    "Ein Dateiname in diesem Ordner ist unter Linux ungültig. Es wurde nichts verschoben.",
);
const LACKING: Text = Text::new(
    "This distribution lacks GNU tar, find or sync. Nothing was moved.",
    "Dieser Distribution fehlt GNU tar, find oder sync. Es wurde nichts verschoben.",
);
/// What the move relies on; the small systems of a container distribution have less.
const TOOLS: &str = "tar --version | grep -q 'GNU tar' || exit 1\n\
    find / -maxdepth 0 -printf '' || exit 1\n\
    sync --help 2>&1 | grep -q -e --file-system\n";
/// A question or a rename.
const SHORT: Duration = Duration::from_secs(60);
/// Writing everything out, listing or deleting a large project.
const LONG: Duration = Duration::from_secs(15 * 60);
/// Files up to this size are read on several threads at once.
const SMALL: u64 = 1 << 20;
/// Less left on the Windows drive after the copy: the disk file of the distribution may not
/// have got the room for all of it, which Linux learns too late or never.
const HOST_SPARE: u64 = 64 * 1024 * 1024;
/// How a script says that the new place is taken.
const TAKEN: i32 = 3;

pub struct Wsl<'a> {
    distro: &'a str,
    shell: Shell,
    /// Linux paths.
    to: String,
    staging: String,
    /// Bytes free on the Windows drive that holds the distribution.
    host_free: Box<dyn Fn() -> u64 + Sync>,
    /// The folder a container sees it under, before and after.
    workspaces: [String; 2],
    /// What was copied, by the entry's index.
    copied: OnceLock<Vec<OnceLock<Copied>>>,
    /// The copy may have its name.
    named: AtomicBool,
    /// The distribution did not say that the copy is gone.
    left: AtomicBool,
}

/// A file at the moment it was read, and the size of what was written for it.
#[derive(Clone, Copy)]
struct Copied {
    size: u64,
    modified: SystemTime,
    written: u64,
}

impl<'a> Wsl<'a> {
    /// From the folder `from` to `to` in `distro`, as the user who lives there.
    pub fn new(
        host: &Host,
        distro: &'a Distro,
        home: &Home,
        [from, to]: [&str; 2],
        nonce: &str,
    ) -> Option<Self> {
        let shell = Shell::new(host, &distro.name, &home.user);
        let drive = distro.drive;
        let free = move || drive.map_or(u64::MAX, crate::dev_drive::free);
        Self::with(&distro.name, shell, [from, to], Box::new(free), nonce)
    }

    fn with(
        distro: &'a str,
        shell: Shell,
        [from, to]: [&str; 2],
        host_free: Box<dyn Fn() -> u64 + Sync>,
        nonce: &str,
    ) -> Option<Self> {
        let path = crate::wsl::linux_path(to)?;
        Some(Self {
            distro,
            shell,
            staging: aside(Path::new(&path), nonce).to_str()?.replace('\\', "/"),
            to: path,
            host_free,
            workspaces: [from, to].map(workspace),
            copied: OnceLock::new(),
            named: AtomicBool::new(false),
            left: AtomicBool::new(false),
        })
    }

    fn names<'b>(&'b self, project: &'b Project) -> Names<'b> {
        let [was, will_be] = &self.workspaces;
        Names {
            origins: &project.origins,
            was,
            will_be,
            written: Written::new(&project.entries),
        }
    }

    fn trouble(&self, trouble: &shell::Trouble) -> String {
        let (distro, said) = (self.distro, trouble.said());
        match trouble {
            shell::Trouble::Cancelled => CANCELLED.into(),
            shell::Trouble::Failed(Some(TAKEN), _) => EXISTS.into(),
            shell::Trouble::Failed(..) if said.contains(shell::NO_SPACE) => NO_ROOM.into(),
            shell::Trouble::Failed(..) if !said.is_empty() => crate::tr!(
                en: "“{distro}” reports: {said}. Nothing was moved.",
                de: "„{distro}“ meldet: {said}. Es wurde nichts verschoben."
            ),
            _ => crate::tr!(
                en: "“{distro}” does not answer. Nothing was moved.",
                de: "„{distro}“ antwortet nicht. Es wurde nichts verschoben."
            ),
        }
    }

    fn run(&self, script: &str, patience: Duration, stop: &AtomicBool) -> Result<Vec<u8>, String> {
        let printed = self.shell.run(script, patience, stop);
        printed.map_err(|trouble| self.trouble(&trouble))
    }

    /// Ends a script when something is at the new place.
    fn unless_taken(&self) -> String {
        let to = quote(&self.to);
        format!("if [ -e {to} ] || [ -L {to} ]; then exit {TAKEN}; fi\n")
    }
}

impl Place for Wsl<'_> {
    fn taken(&self) -> Result<bool, String> {
        let script = self.unless_taken() + "exit 0\n";
        match self.shell.run(&script, SHORT, &AtomicBool::new(false)) {
            Ok(_) => Ok(false),
            Err(shell::Trouble::Failed(Some(TAKEN), _)) => Ok(true),
            Err(trouble) => Err(self.trouble(&trouble)),
        }
    }

    fn accepts(&self, job: &Move, project: &Project) -> Result<(), String> {
        let names = self.names(project);
        if project.files().any(|file| names.is_tied(job.from, file)) {
            return Err(TIED.into());
        }
        match self.shell.run(TOOLS, SHORT, job.cancel) {
            Ok(_) => Ok(()),
            Err(shell::Trouble::Failed(Some(1), _)) => Err(LACKING.into()),
            Err(trouble) => Err(self.trouble(&trouble)),
        }
    }

    /// The distribution tells what its disk may hold, not what is there for it.
    fn free(&self) -> Result<u64, String> {
        let to = quote(&self.to);
        let script = format!(
            "at={to}\nwhile [ ! -e \"$at\" ]; do at=$(dirname -- \"$at\"); done\ndf -Pk -- \"$at\"\n"
        );
        let answer = self.run(&script, SHORT, &AtomicBool::new(false))?;
        let answer = String::from_utf8_lossy(&answer);
        let blocks = answer.lines().last().and_then(|line| {
            let fields = line.split_whitespace().rev();
            fields.skip(2).find_map(|field| field.parse::<u64>().ok())
        });
        let blocks = blocks.ok_or_else(|| self.trouble(&shell::Trouble::Silent))?;
        Ok(blocks.saturating_mul(1024).min((self.host_free)()))
    }

    fn copy(&self, job: &Move, project: &Project) -> Result<(), String> {
        let staging = quote(&self.staging);
        self.run(&format!("mkdir -p -- {staging}\n"), SHORT, job.cancel)?;
        let copied = self.copied.get_or_init(|| {
            let none = project.entries.iter().map(|_| OnceLock::new());
            none.collect()
        });
        let failed = OnceLock::new();
        let write = |input: ChildStdin| {
            let writer = Writer {
                job,
                project,
                names: self.names(project),
                // `tar` unpacks at `/`.
                root: self.staging.trim_start_matches('/'),
                copied,
                failed: &failed,
            };
            writer.write(BufWriter::with_capacity(SMALL as usize, input))
        };
        // Its clock may lag behind the one that wrote the files.
        let program = ["tar", "--warning=no-timestamp", "-x", "-f", "-", "-C", "/"];
        let fed = self.shell.feed(&program, LONG, job.cancel, write);
        if let Some(error) = failed.into_inner() {
            return Err(error);
        }
        // `tar` may take a stream that ends early for a whole one.
        stop_if_cancelled(job)?;
        match fed {
            Ok((Ok(()), _)) => {}
            // It ended well without reading everything: no `tar` does that.
            Ok((Err(_), _)) => return Err(self.trouble(&shell::Trouble::Silent)),
            Err(trouble) => return Err(self.trouble(&trouble)),
        }
        // Its answer counts: only now does the disk say what it could not hold. It calls a
        // full drive of Windows a broken disk.
        let written_out = self.run(&format!("sync -f -- {staging}\n"), LONG, job.cancel);
        match (self.host_free)() < HOST_SPARE {
            true => Err(NO_ROOM.into()),
            false => written_out.map(drop),
        }
    }

    /// The old folder against what was read of it, and the copy against what was written.
    fn same(&self, job: &Move, project: &Project, old: &Path) -> Result<(), String> {
        let copied = self.copied.get().map(Vec::as_slice).unwrap_or_default();
        let mut wanted: Vec<(&Entry, Option<&Copied>)> = project
            .entries
            .iter()
            .zip(copied.iter().map(OnceLock::get))
            .collect();
        wanted.sort_by(|(a, _), (b, _)| a.path.cmp(&b.path));
        let now = read_again(old, job.cancel)?;
        if now.len() != wanted.len() {
            return Err(CHANGED.into());
        }
        let mut copy = self.list(job)?;
        let names = self.names(project);
        for (now, (entry, copied)) in now.iter().zip(wanted) {
            stop_if_cancelled(job)?;
            // Asked by its own name: the listing of a folder lags behind for a file that was
            // written through a hard link elsewhere.
            let as_read = || match (stat(&old.join(&now.path)).ok().flatten(), copied) {
                (Some(Kind::File { size, modified }), Some(copied)) => {
                    (size, modified) == (copied.size, copied.modified)
                }
                _ => false,
            };
            let unchanged = now.path == entry.path
                && match (&now.kind, &entry.kind) {
                    (Kind::File { .. }, Kind::File { .. }) => as_read(),
                    (now, before) => now == before,
                };
            let meant = match &entry.kind {
                Kind::Folder => Some(Listed::Folder),
                Kind::Link(link) => names.link(&entry.path, link).map(Listed::Link),
                Kind::File { .. } => copied.map(|copied| Listed::File {
                    size: copied.written,
                    modified: seconds(copied.modified),
                }),
            };
            let found = paths::name(&entry.path).and_then(|name| copy.remove(&name));
            if !unchanged || found.is_none() || found != meant {
                return Err(CHANGED.into());
            }
        }
        match copy.is_empty() {
            true => Ok(()),
            false => Err(CHANGED.into()),
        }
    }

    fn switch(&self, job: &Move) -> Result<(), String> {
        let (staging, to) = (quote(&self.staging), quote(&self.to));
        let rename = format!("{}mv -T -- {staging} {to} || exit 1\n", self.unless_taken());
        stop_if_cancelled(job)?;
        let named = self.shell.run(&rename, SHORT, job.cancel);
        // Whatever took the place is not this copy.
        let taken = matches!(&named, Err(shell::Trouble::Failed(Some(TAKEN), _)));
        self.named.store(!taken, Ordering::Relaxed);
        named.map_err(|trouble| self.trouble(&trouble))?;
        // The old folder goes next: the new name has to be on the disk before.
        let write_out = format!("sync -f -- {to}\n");
        self.run(&write_out, LONG, job.cancel).map(drop)
    }

    /// The copy may have its name although the answer never came. It gets one that a rename
    /// still under way does not find either.
    fn take_back(&self, error: String) -> String {
        if !self.named.load(Ordering::Relaxed) {
            return error;
        }
        let names = [&self.staging, &self.to, &self.undone()];
        let [staging, to, undone] = names.map(|name| quote(name));
        let script = format!(
            "if [ -e {staging} ]; then mv -T -- {staging} {undone}; else mv -T -- {to} {undone}; fi\n"
        );
        let Err(trouble) = self.shell.run(&script, SHORT, &AtomicBool::new(false)) else {
            return error;
        };
        self.left.store(true, Ordering::Relaxed);
        crate::app_log::info(&format!("move: switch not taken back: {trouble:?}"));
        let distro = self.distro;
        let folder = self.to.rsplit_once('/').map_or("/", |(folder, _)| folder);
        crate::tr!(
            en: "{error} A copy may be left in “{distro}” in “{folder}”.",
            de: "{error} In „{distro}“ liegt vielleicht noch eine Kopie unter „{folder}“."
        )
    }

    fn settle(&self, _: &Project) {}

    fn discard(&self) {
        let copies = [&self.staging, &self.undone()].map(|name| quote(name));
        let script = format!("rm -rf -- {}\n", copies.join(" "));
        if let Err(trouble) = self.shell.run(&script, LONG, &AtomicBool::new(false)) {
            self.left.store(true, Ordering::Relaxed);
            crate::app_log::info(&format!("move: unfinished copy not deleted: {trouble:?}"));
        }
    }

    fn left(&self) -> bool {
        self.left.load(Ordering::Relaxed)
    }
}

impl Wsl<'_> {
    /// The name of a copy whose switch was taken back.
    fn undone(&self) -> String {
        format!("{}-undone", self.staging)
    }

    /// Everything in the copy by its path there.
    fn list(&self, job: &Move) -> Result<HashMap<String, Listed>, String> {
        let staging = quote(&self.staging);
        let script = format!("find {staging} -mindepth 1 -printf '{}'\n", listing::FORMAT);
        let printed = self.run(&script, LONG, job.cancel)?;
        listing::read(&printed).ok_or_else(|| CHANGED.into())
    }
}

/// Writes the project into the stream.
struct Writer<'a> {
    job: &'a Move<'a>,
    project: &'a Project,
    names: Names<'a>,
    root: &'a str,
    copied: &'a [OnceLock<Copied>],
    /// Why the project could not be read: the stream then ends early, and `tar` complains
    /// about that instead.
    failed: &'a OnceLock<String>,
}

impl Writer<'_> {
    fn write(&self, out: impl Write + Send) -> io::Result<()> {
        let mut archive = Archive::new(out);
        let mut files = Vec::new();
        for (at, entry) in self.project.entries.iter().enumerate() {
            let name = paths::name(&entry.path).ok_or_else(|| self.fail(NAME.into()))?;
            let name = format!("{}/{name}", self.root);
            match &entry.kind {
                Kind::Folder => archive.folder(&name)?,
                Kind::Link(link) => {
                    let target = self.names.link(&entry.path, link);
                    archive.link(&name, &target.ok_or_else(|| self.fail(NAME.into()))?)?;
                }
                Kind::File { .. } => files.push((at, entry, name)),
            }
        }
        let archive = Mutex::new(archive);
        let meter = Meter::new(self.job, self.project.total);
        let done = each(self.job, &files, |(at, entry, name)| {
            let copied = self.file(&archive, entry, name, &meter);
            let _ = self.copied[*at].set(copied.map_err(|error| error.to_string())?);
            Ok(())
        });
        done.map_err(io::Error::other)?;
        let archive = archive.into_inner();
        archive.unwrap_or_else(PoisonError::into_inner).finish()
    }

    fn fail(&self, error: String) -> io::Error {
        let _ = self.failed.set(error);
        io::ErrorKind::Other.into()
    }

    /// Small files are read before it is their turn in the stream, so reading them does not
    /// wait for each other.
    fn file(
        &self,
        archive: &Mutex<Archive<impl Write>>,
        entry: &Entry,
        name: &str,
        meter: &Meter,
    ) -> io::Result<Copied> {
        let path = self.job.from.join(&entry.path);
        let unread = |error| self.fail(Trouble::at(&path)(error).message());
        let open = || {
            let mut file = File::open(&path)?;
            let meta = file.metadata()?;
            let mut start = Vec::new();
            Read::by_ref(&mut file)
                .take(SMALL)
                .read_to_end(&mut start)?;
            Ok((file, start, meta))
        };
        let (file, mut start, meta) = open().map_err(unread)?;
        let modified = meta.modified().map_err(unread)?;
        let (size, mode) = (meta.len(), mode(&start, meta.permissions().readonly()));
        let mut written = size;
        if let Some(content) = self.names.worktree(self.job.from, &entry.path) {
            written = content.len() as u64;
            start = content.into();
        }
        let rest = Watched {
            file,
            writer: self,
            path: &path,
            meter,
        };
        let content = start.as_slice().chain(rest);
        let mut archive = archive.lock().unwrap_or_else(PoisonError::into_inner);
        archive
            .file(name, mode, modified, written, content)
            .map_err(|error| match error.kind() {
                // Shorter than it was a moment ago.
                io::ErrorKind::UnexpectedEof => self.fail(CHANGED.into()),
                _ => error,
            })?;
        meter.add(size.min(SMALL));
        Ok(Copied {
            size,
            modified,
            written,
        })
    }
}

/// What follows the beginning of a large file: it can be cancelled and shows how far it is.
struct Watched<'a, 'w> {
    file: File,
    writer: &'a Writer<'w>,
    path: &'a Path,
    meter: &'a Meter<'a>,
}

impl Read for Watched<'_, '_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let fail = |error| self.writer.fail(error);
        stop_if_cancelled(self.writer.job).map_err(fail)?;
        let read = self.file.read(buffer);
        let read = read.map_err(|error| fail(Trouble::at(self.path)(error).message()))?;
        self.meter.add(read as u64);
        Ok(read)
    }
}

/// Windows does not know the executable bit. A program or script gets it; what else the
/// repository marks as executable gets it at the start of a session (`launch/docker/wsl.rs`).
fn mode(start: &[u8], sealed: bool) -> u32 {
    let program = start.starts_with(b"#!") || start.starts_with(b"\x7fELF");
    let mode = if program { 0o755 } else { 0o644 };
    match sealed {
        true => mode & !0o222,
        false => mode,
    }
}

#[cfg(all(test, unix))]
mod tests;
