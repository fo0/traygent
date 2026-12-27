//! Folder paths a session may start in: absolute Windows paths, normalized, without the
//! device, stream and reserved-name forms Windows resolves to something else.
use super::cloud::NEEDS_LOCAL_FOLDER;
use super::texts::DOCKER_NETWORK_PATH;
use crate::detect::Fs;
use crate::i18n::Text;
use crate::models::EnvId;

const MAX_FOLDER_CHARS: usize = 1024;
const CONTROL_CHARS: Text = Text::new(
    "The folder path contains control characters.",
    "Der Ordnerpfad enthält Steuerzeichen.",
);
const NOT_ABSOLUTE: Text = Text::new(
    "Choose an absolute folder path.",
    "Bitte einen absoluten Ordnerpfad wählen.",
);
const DEVICE_PATH: Text = Text::new(
    r"Device paths such as \\?\ or \\.\ are not supported.",
    r"Geräte-Pfade wie \\?\ oder \\.\ werden nicht unterstützt.",
);
const INVALID_CHARS: Text = Text::new(
    "The folder path contains invalid characters.",
    "Der Ordnerpfad enthält unzulässige Zeichen.",
);
const RESERVED_NAME: Text = Text::new(
    "The folder path contains a reserved device name (e.g. CON, NUL).",
    "Der Ordnerpfad enthält einen reservierten Gerätenamen (z. B. CON, NUL).",
);
const DOT_SEGMENT: Text = Text::new(
    "The folder path must not contain “.” or “..” segments.",
    "Der Ordnerpfad darf keine Abschnitte „.“ oder „..“ enthalten.",
);
const TRAILING_DOT_OR_SPACE: Text = Text::new(
    "Folder names in the path must not end in a dot or a space.",
    "Ordnernamen im Pfad dürfen nicht auf einen Punkt oder ein Leerzeichen enden.",
);

/// `C:\…` / `C:/…` or a UNC path; what the CLI, docker.exe and gh.exe must resolve to.
pub(crate) fn is_windows_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let unc = path.len() > 2 && (path.starts_with(r"\\") || path.starts_with("//"));
    drive || unc
}

/// An absolute Windows folder without control chars, `\` separators, one `\` between
/// segments and no trailing `\` (a drive root keeps its `C:\`). Device (`\\?\`, `\\.\`)
/// and alternate-stream forms, the characters Windows forbids in names, reserved device
/// names, `.`/`..` segments and segments ending in `.` or a space are refused: Windows
/// rewrites the last two silently, so `is_dir`, `Set-Location`, docker `-v` and the recent
/// id would see different strings. A plain UNC path is allowed (Docker refuses it on its
/// own, except for a folder in WSL). Existence is checked by the caller.
pub fn normalize_folder(folder: &str) -> Result<String, String> {
    let folder = folder.trim();
    if folder.chars().any(char::is_control) {
        return Err(CONTROL_CHARS.into());
    }
    if folder.chars().count() > MAX_FOLDER_CHARS || !is_windows_absolute(folder) {
        return Err(NOT_ABSOLUTE.into());
    }
    let folder = folder.replace('/', "\\");
    if folder.starts_with(r"\\?\") || folder.starts_with(r"\\.\") {
        return Err(DEVICE_PATH.into());
    }
    // The drive colon is the only `:`; any other one names an alternate data stream.
    let after_drive = if folder.as_bytes()[1] == b':' {
        &folder[2..]
    } else {
        folder.as_str()
    };
    if after_drive.contains(':') || folder.contains(['<', '>', '"', '|', '?', '*']) {
        return Err(INVALID_CHARS.into());
    }
    // Empty segments drop out: repeated `\` collapse, a trailing `\` (which breaks CRT
    // parsing of a quoted native arg, `"C:\a b\"`) goes.
    let (prefix, rest) = folder.split_at(if folder.starts_with(r"\\") { 2 } else { 3 });
    let segments: Vec<&str> = rest.split('\\').filter(|s| !s.is_empty()).collect();
    if prefix == r"\\" && (segments.is_empty() || rest.starts_with('\\')) {
        return Err(NOT_ABSOLUTE.into());
    }
    if segments.iter().any(|segment| is_reserved_name(segment)) {
        return Err(RESERVED_NAME.into());
    }
    if segments
        .iter()
        .any(|segment| matches!(*segment, "." | ".."))
    {
        return Err(DOT_SEGMENT.into());
    }
    // Any white space, as `trim` above takes: a normalized folder normalizes to itself.
    if segments
        .iter()
        .any(|segment| segment.ends_with(|end: char| end == '.' || end.is_whitespace()))
    {
        return Err(TRAILING_DOT_OR_SPACE.into());
    }
    Ok(format!("{prefix}{}", segments.join("\\")))
}

/// `CON`, `PRN`, `AUX`, `NUL`, `CONIN$`, `CONOUT$`, `COM0`–`COM9`, `LPT0`–`LPT9` (and the
/// superscript `¹²³` forms), case-insensitive, with any extension and trailing spaces.
fn is_reserved_name(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or(segment);
    let stem = stem.trim_end_matches(' ').to_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()) {
        return true;
    }
    let Some(number) = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
    else {
        return false;
    };
    let mut chars = number.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some('0'..='9' | '¹' | '²' | '³'), None)
    )
}

pub fn is_network_path(folder: &str) -> bool {
    folder.starts_with(r"\\")
}

/// The distribution of a normalized folder inside WSL: `\\wsl.localhost\<distro>\…` or the
/// older `\\wsl$\<distro>\…`. Docker mounts such a folder, unlike any other network path.
pub fn wsl_distro(folder: &str) -> Option<&str> {
    let mut segments = folder.strip_prefix(r"\\")?.split('\\');
    let host = segments.next()?;
    let wsl = ["wsl.localhost", "wsl$"];
    wsl.iter().find(|name| host.eq_ignore_ascii_case(name))?;
    segments.next().filter(|distro| !distro.is_empty())
}

/// A folder on another machine: any network path but one in WSL. Even looking at one contacts
/// that machine, so nothing does before the user starts a session there or opens the folder.
pub fn is_remote_folder(folder: &str) -> bool {
    is_network_path(folder) && wsl_distro(folder).is_none()
}

/// Refuses a normalized folder no session in `env` can use, by its path alone: asked before
/// the file system is.
pub fn check_place(env: EnvId, folder: &str) -> Result<(), String> {
    match env {
        EnvId::Docker | EnvId::Wsl if is_remote_folder(folder) => Err(DOCKER_NETWORK_PATH.into()),
        EnvId::Cloud if is_network_path(folder) => Err(NEEDS_LOCAL_FOLDER.into()),
        _ => Ok(()),
    }
}

/// Where the folder dialog opens: the folder already entered while it exists, else Windows
/// decides. One on another machine is left alone.
pub fn dialog_folder(entered: &str, fs: &dyn Fs) -> Option<String> {
    normalize_folder(entered)
        .ok()
        .filter(|folder| !is_remote_folder(folder) && fs.is_dir(folder))
}

#[cfg(test)]
mod tests;
