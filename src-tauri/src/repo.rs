//! GitHub repositories as a start target (docs/SPEC.md → Repositories, docs/adr/0005): what
//! the folder field's text means, the rules for `owner/name` and where a clone lives.
use crate::detect::Host;
use crate::i18n::Text;
use crate::launch::normalize_folder;
use crate::models::RepoRef;

pub mod origin;

const MAX_OWNER_CHARS: usize = 39;
const MAX_NAME_CHARS: usize = 100;
pub const INVALID_OWNER: Text = Text::new(
    "Invalid GitHub owner in the repository.",
    "Ungültiger GitHub-Besitzer im Repository.",
);
pub const INVALID_NAME: Text = Text::new("Invalid repository name.", "Ungültiger Repository-Name.");

pub(crate) const NO_NAME: Text = Text::new(
    "This folder cannot be moved: it has no name of its own.",
    "Dieser Ordner kann nicht verschoben werden: Er hat keinen eigenen Namen.",
);

/// What the folder field's trimmed text names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Empty,
    /// An absolute Windows path, as typed (trimmed); validated by the launch.
    Folder(String),
    Repo(RepoRef),
    /// Search text for the account's repositories (trimmed).
    Search(String),
}

/// 1–39 of `A-Za-z0-9-_`, no leading or trailing `-` or `_`, at most one `_` (the
/// `<name>_<shortcode>` login of an Enterprise Managed User).
pub fn is_valid_owner(owner: &str) -> bool {
    !owner.is_empty()
        && owner.len() <= MAX_OWNER_CHARS
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && !owner.starts_with(['-', '_'])
        && !owner.ends_with(['-', '_'])
        && owner.matches('_').count() <= 1
}

/// 1–100 of `A-Za-z0-9._-`, not `.` or `..` (after the `.git` suffix is dropped).
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_CHARS
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && name != "."
        && name != ".."
}

/// The repository with one `.git` suffix dropped from its name, or an error in the app language.
pub fn validate(repo: &RepoRef) -> Result<RepoRef, String> {
    let name = repo.name.strip_suffix(".git").unwrap_or(&repo.name);
    if !is_valid_owner(&repo.owner) {
        return Err(INVALID_OWNER.into());
    }
    if !is_valid_name(name) {
        return Err(INVALID_NAME.into());
    }
    Ok(RepoRef {
        owner: repo.owner.clone(),
        name: name.into(),
    })
}

fn repo(owner: &str, name: &str) -> Option<RepoRef> {
    validate(&RepoRef {
        owner: owner.into(),
        name: name.into(),
    })
    .ok()
}

/// Strips an ASCII prefix, ignoring case.
fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

/// `[http[s]://][www.]github.com/<owner>/<name>[.git][/…][?…][#…]`, without whitespace.
fn from_url(text: &str) -> Option<RepoRef> {
    if text.contains(char::is_whitespace) {
        return None;
    }
    let rest = strip_prefix_ci(text, "https://")
        .or_else(|| strip_prefix_ci(text, "http://"))
        .unwrap_or(text);
    let rest = strip_prefix_ci(rest, "www.").unwrap_or(rest);
    let path = strip_prefix_ci(rest, "github.com/")?;
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let mut segments = path.split('/');
    repo(segments.next()?, segments.next()?)
}

/// `git@github.com:<owner>/<name>[.git]`.
fn from_ssh(text: &str) -> Option<RepoRef> {
    let path = strip_prefix_ci(text, "git@github.com:")?;
    let (owner, name) = path.split_once('/')?;
    repo(owner, name)
}

/// `<owner>/<name>[.git]`, exactly one `/`.
fn from_slug(text: &str) -> Option<RepoRef> {
    let (owner, name) = text.split_once('/')?;
    repo(owner, name)
}

/// Classifies the folder field's text exactly as the panel does (`fixtures/targets.json`).
pub fn classify(input: &str) -> Target {
    let text = input.trim();
    if text.is_empty() {
        return Target::Empty;
    }
    if crate::launch::is_windows_absolute(text) {
        return Target::Folder(text.into());
    }
    from_url(text)
        .or_else(|| from_ssh(text))
        .or_else(|| from_slug(text))
        .map_or_else(|| Target::Search(text.into()), Target::Repo)
}

/// What `git clone` fetches; the user's own Git credentials apply, never Traygent's token.
pub fn clone_url(repo: &RepoRef) -> String {
    format!("https://github.com/{}/{}.git", repo.owner, repo.name)
}

/// The folder that holds the projects: in the user profile, on a Dev Drive, in WSL.
pub(crate) const ROOT: &str = "Traygent";

/// `%USERPROFILE%\Traygent`, normalized; `''` when the profile is unset or no valid
/// absolute Windows folder.
pub fn default_clone_root(host: &Host) -> String {
    host.user_profile
        .as_deref()
        .and_then(|profile| normalize_folder(&format!(r"{profile}\{ROOT}")).ok())
        .unwrap_or_default()
}

/// `<root>\<owner>\<name>` for an already validated repository, validated like any folder.
pub fn clone_folder(root: &str, repo: &RepoRef) -> Result<String, String> {
    normalize_folder(&format!(r"{root}\{}\{}", repo.owner, repo.name))
}

/// Where a project that moves below `root` goes: a repository to its [`clone_folder`], any
/// other folder under its own name.
pub(crate) fn folder_in(
    root: &str,
    folder: &str,
    repo: Option<&RepoRef>,
) -> Result<String, String> {
    if let Some(repo) = repo {
        return clone_folder(root, repo);
    }
    let name = folder
        .rsplit('\\')
        .next()
        .filter(|name| !name.is_empty() && !name.contains(':'))
        .ok_or(NO_NAME)?;
    normalize_folder(&format!(r"{root}\{name}"))
}

#[cfg(test)]
mod tests;
