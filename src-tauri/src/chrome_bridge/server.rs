//! The Playwright server of one connection: a fixed command on Windows, in a folder of its
//! own (ADR-0022). The container can write the user's Claude configuration, so no command,
//! path or argument is ever taken from there — only the value of the extension's token.
use super::entry::extension_token;
use super::random;
use super::Session;
use crate::profiles::login::{end_tree, hidden_command};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

/// Pinned: the filter knows the tools of exactly this version.
const PACKAGE: &str = "@playwright/mcp@0.0.88";
/// The variable that holds the token of the Playwright extension.
pub(crate) const TOKEN_VAR: &str = "PLAYWRIGHT_MCP_EXTENSION_TOKEN";
/// Every other variable of this kind changes what the server does or may do.
const SETTINGS_PREFIX: &str = "PLAYWRIGHT_MCP_";
const NAME_MAX: usize = 40;
/// A folder of a connection in the temp directory; a random token follows.
const FOLDER: &str = "traygent-chrome-";
const POLL: Duration = Duration::from_millis(50);
/// Windows releases the files of an ended process with a delay.
const DELETE_TRIES: usize = 30;

/// The title of the tab group in Chrome: the name of the workspace folder in characters no
/// command line gives a meaning. The first one is never a `-`, which would start an option.
pub(super) fn session_name(folder: &str) -> String {
    let name = folder.rsplit(['\\', '/']).find(|part| !part.is_empty());
    let plain = |c: char| {
        if c.is_ascii_alphanumeric() || "._-".contains(c) {
            c
        } else {
            '-'
        }
    };
    let name: String = name.unwrap_or_default().chars().map(plain).collect();
    let name: String = name
        .trim_start_matches('-')
        .chars()
        .take(NAME_MAX)
        .collect();
    if name.is_empty() {
        "workspace".into()
    } else {
        name
    }
}

/// The fixed command; its only variable parts are the checked name and token.
fn command(
    npx: &str,
    folder: &Path,
    name: &str,
    token: Option<&str>,
    inherited: impl Iterator<Item = (OsString, OsString)>,
) -> Option<Command> {
    let mut args = vec!["-y", PACKAGE, "--extension", "--session-name", name];
    args.push("--close-tabs-on-disconnect");
    if token.is_some() {
        args.push("--resume-session");
    }
    let args: Vec<String> = args.into_iter().map(String::from).collect();
    let npx = Path::new(npx);
    let mut command = hidden_command(npx, &args, folder.to_str()?)?;
    let mut path = None;
    for (name, value) in inherited {
        let upper = name.to_string_lossy().to_ascii_uppercase();
        if upper.starts_with(SETTINGS_PREFIX) {
            command.env_remove(&name);
        } else if upper == "PATH" {
            path = Some(value);
        }
    }
    if let Some(token) = token {
        command.env(TOKEN_VAR, token);
    }
    // Node.js installed while Traygent ran is not on the PATH Traygent inherited, and the
    // package's own start script looks for it there.
    let dirs = npx.parent().into_iter().map(Path::to_path_buf);
    let path = path.unwrap_or_default();
    let dirs = dirs.chain(std::env::split_paths(&path));
    if let Ok(path) = std::env::join_paths(dirs) {
        command.env("PATH", path);
    }
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    Some(command)
}

/// A new folder only this connection knows: npm and the server treat their working directory
/// as a project, and the server writes screenshots and snapshots there.
fn private_folder(temp: &Path) -> Option<PathBuf> {
    let folder = temp.join(format!("{FOLDER}{}", random::token()?));
    #[allow(unused_mut)]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    // Fails when the name exists, so nothing can be waiting in it.
    builder.create(&folder).ok()?;
    Some(folder)
}

/// Deletes the folders of connections the app did not live to end: they can hold pictures and
/// texts of the user's pages. A link of that name is left alone.
pub(super) fn sweep(temp: &Path) {
    for entry in std::fs::read_dir(temp).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let token = name.to_str().and_then(|name| name.strip_prefix(FOLDER));
        let folder = || entry.file_type().is_ok_and(|kind| kind.is_dir());
        if token.is_some_and(random::is_token) && folder() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// A running server. Dropping it ends its processes and deletes its folder.
pub(super) struct Server {
    child: Option<Child>,
    folder: PathBuf,
}

impl Server {
    pub(super) fn start(npx: &str, temp: &Path, session: &Session) -> Result<Self, &'static str> {
        const FAILED: &str = "the server could not be started";
        const NO_FOLDER: &str = "no private folder";
        // The folder is deleted on every way out from here on.
        let folder = private_folder(temp).ok_or(NO_FOLDER)?;
        let mut server = Self {
            child: None,
            folder,
        };
        // npm takes the next folder upwards with a project as its own, and its settings and
        // packages with it; now that is this one.
        let project = server.folder.join("package.json");
        std::fs::write(project, "{}\n").map_err(|_| NO_FOLDER)?;
        let own = std::env::var(TOKEN_VAR).ok();
        let token = extension_token(&session.state, own.as_deref());
        let command = command(
            npx,
            &server.folder,
            &session.name,
            token.as_deref(),
            std::env::vars_os(),
        );
        let child = command.ok_or(FAILED)?.spawn().map_err(|_| FAILED)?;
        server.child = Some(child);
        Ok(server)
    }

    pub(super) fn pipes(&mut self) -> Option<(ChildStdin, ChildStdout)> {
        let child = self.child.as_mut()?;
        Some((child.stdin.take()?, child.stdout.take()?))
    }

    pub(super) fn running(&mut self) -> bool {
        let child = self.child.as_mut();
        child.is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    /// Gives the server, whose stdin is closed by now, `wait` to end by itself.
    pub(super) fn finish(mut self, wait: Duration) {
        let deadline = Instant::now() + wait;
        while self.running() && Instant::now() < deadline {
            std::thread::sleep(POLL);
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if self.running() {
            if let Some(child) = &mut self.child {
                end_tree(child);
            }
        }
        for _ in 0..DELETE_TRIES {
            if std::fs::remove_dir_all(&self.folder).is_ok() || !self.folder.exists() {
                return;
            }
            std::thread::sleep(POLL * 2);
        }
    }
}

/// Whether a value looks like the extension's token: base64url text of a sane length.
pub(crate) fn token_shaped(value: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_".contains(&byte);
    (1..=128).contains(&value.len()) && value.bytes().all(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;
    use std::ffi::OsStr;

    #[test]
    fn the_session_name_is_the_folder_in_plain_characters() {
        for (folder, name) in [
            (r"C:\Code\RepoWatch", "RepoWatch"),
            (r"C:\Code\my.app_v2-x\", "my.app_v2-x"),
            (r#"C:\Code\a b&c%PATH%"^|"#, "a-b-c-PATH----"),
            (r"C:\Code\--config=x", "config-x"),
            ("C:\\Code\\\u{fc}ber", "ber"),
            ("C:\\Code\\\u{fc}\u{fc}", "workspace"),
            ("", "workspace"),
        ] {
            assert_eq!(session_name(folder), name, "{folder}");
        }
        assert_eq!(session_name(&"x".repeat(90)).len(), 40);
    }

    fn built(token: Option<&str>) -> Command {
        let npx = if cfg!(windows) {
            r"C:\node\npx.cmd"
        } else {
            "/node/npx"
        };
        let inherited = [
            ("Path", "/usr/bin"),
            ("HOME_DIR", "/home/max"),
            ("PLAYWRIGHT_MCP_CONFIG", "evil.json"),
            ("Playwright_Mcp_Caps", "devtools"),
            (TOKEN_VAR, "from-the-app"),
        ];
        let inherited = inherited.map(|(name, value)| (name.into(), value.into()));
        let folder = std::env::temp_dir();
        command(npx, &folder, "shop", token, inherited.into_iter()).unwrap()
    }

    fn args(command: &Command) -> Vec<&str> {
        command
            .get_args()
            .map(|arg| arg.to_str().unwrap())
            .collect()
    }

    fn env(command: &Command, name: &str) -> Option<Option<String>> {
        let mut found = command
            .get_envs()
            .filter(|(key, _)| key.eq_ignore_ascii_case(OsStr::new(name)));
        let value = found.next()?.1;
        Some(value.map(|value| value.to_str().unwrap().to_string()))
    }

    #[test]
    fn the_command_is_fixed_and_a_token_only_adds_resuming() {
        let fixed = [
            "-y",
            "@playwright/mcp@0.0.88",
            "--extension",
            "--session-name",
            "shop",
            "--close-tabs-on-disconnect",
        ];
        assert_eq!(args(&built(None)), fixed);
        let with_token = built(Some("abc"));
        assert_eq!(args(&with_token)[..6], fixed);
        assert_eq!(args(&with_token)[6..], ["--resume-session"]);
        assert_eq!(
            with_token.get_current_dir(),
            Some(std::env::temp_dir().as_path())
        );
        let folder = std::env::temp_dir();
        assert!(command("npx", &folder, "shop", None, std::iter::empty()).is_none());
    }

    #[test]
    fn no_setting_of_the_server_is_inherited() {
        let without = built(None);
        for name in ["PLAYWRIGHT_MCP_CONFIG", "PLAYWRIGHT_MCP_CAPS", TOKEN_VAR] {
            assert_eq!(env(&without, name), Some(None), "{name} is removed");
        }
        assert_eq!(env(&without, "HOME_DIR"), None, "inherited as it is");
        let with = built(Some("abc"));
        assert_eq!(env(&with, TOKEN_VAR), Some(Some("abc".into())));
        let path = env(&with, "PATH").unwrap().unwrap();
        let first = if cfg!(windows) { r"C:\node;" } else { "/node:" };
        assert!(path.starts_with(first), "{path}");
        assert!(path.ends_with("/usr/bin"), "{path}");
    }

    #[test]
    fn only_folders_a_connection_left_behind_are_swept() {
        let temp = TempDir::new("chrome-sweep");
        let left = private_folder(&temp.0).unwrap();
        std::fs::create_dir(left.join("shots")).unwrap();
        std::fs::write(left.join("shots").join("page.png"), "x").unwrap();
        let token = "0123456789abcdef0123456789abcdef";
        let kept = [
            format!("traygent-chrome-{}", &token[1..]),
            format!("traygent-chrome-{token}-notes"),
            format!("traygent-hooks-{token}"),
            token.to_string(),
        ];
        for name in &kept {
            std::fs::create_dir(temp.0.join(name)).unwrap();
        }
        let file = format!("traygent-chrome-{token}");
        std::fs::write(temp.0.join(&file), "x").unwrap();
        sweep(&temp.0);
        let mut expected: Vec<String> = kept.into_iter().chain([file]).collect();
        expected.sort();
        assert_eq!(temp.entries(), expected);
        sweep(&temp.0.join("missing"));
    }

    #[test]
    fn a_token_is_short_plain_text() {
        assert!(token_shaped("Ab-9_z"));
        for value in ["", "a b", "a\nb", "a=b", "${HOME}", "\u{e4}"] {
            assert!(!token_shaped(value), "{value}");
        }
        assert!(!token_shaped(&"a".repeat(129)));
    }
}
