//! What a Docker session needs when its folder lies in a WSL distribution (#249). Docker
//! mounts it from the Linux file system itself, so owners and modes are real there, while
//! every file of a folder on a Windows drive shows as 0777.
use crate::i18n::Text;

const NOT_WRITABLE: Text = Text::new(
    "[traygent] WARNING: This WSL folder belongs to another Linux user. The agent cannot write to it.",
    "[traygent] WARNUNG: Dieser WSL-Ordner gehört einem anderen Linux-Benutzer. Der Agent kann dort nicht schreiben.",
);

/// Runs first, as root, in the workspace. Windows Git, which also makes Traygent's clones,
/// cannot store the executable bit in WSL and notes that as `core.filemode=false`: only then
/// the files the index holds as executable get the bit back (`./gradlew`), as the session
/// user. The repository's configuration stays as it is.
pub(super) fn init() -> String {
    format!(
        "runuser -u node -- test -w . || echo '{NOT_WRITABLE}'\n\
         runuser -u node -- bash -c '[ \"$(git config core.filemode)\" != false ] || \
         git -c core.fsmonitor=false ls-files -sz | sed -zn \"s/^100755 [^\\t]*\\t//p\" | xargs -0r chmod +x --' 2>/dev/null\n"
    )
}

/// The codes of a `docker run` that may have refused the mount: 125 when it failed itself, and
/// 127, which the CLI makes of a daemon error with „no such file or directory“. That is Docker
/// Desktop's answer for a distribution it does not reach (seen on Windows, #249).
pub(in crate::launch) const MOUNT_FAILED: &str = "125,127";

/// A line after such a code.
pub(in crate::launch) fn mount_hint(distro: &str) -> String {
    crate::tr!(
        en: "[traygent] If Docker could not mount the folder: turn on the WSL integration for “{distro}” in the Docker settings.",
        de: "[traygent] Falls Docker den Ordner nicht einbinden konnte: In den Docker-Einstellungen die WSL-Integration für „{distro}“ einschalten."
    )
}
