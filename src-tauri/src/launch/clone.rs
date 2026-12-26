//! The clone step of a repository start's script (docs/SPEC.md → Repositories, ADR-0005). The
//! final folder counts as a finished clone, so git clones into a folder beside it that takes
//! the final name only once git succeeded.
use super::quote::{invoke, ps_literal};
use super::texts::{self, CLONE_FAILED, GIT_MISSING, NO_REPO};
use super::{is_windows_absolute, Resolved};
use crate::models::LaunchRequest;

/// How often a rename that fails (a virus scanner, an open handle) is tried, 500 ms apart.
const RENAME_TRIES: u8 = 10;

/// Drops this start's own copy as far as it can: git's object files are read-only, and .NET
/// deletes a link in a checkout, never what it points to (Windows PowerShell's own
/// `Remove-Item -Recurse` is not trusted with that).
const DROP: &str = "$tgDrop={ try { \
     Get-ChildItem -LiteralPath ($tgClone+'\\.git') -Recurse -Force -File -ErrorAction SilentlyContinue \
     | ForEach-Object { $_.IsReadOnly=$false }; \
     (Get-Item -LiteralPath $tgClone -ErrorAction Stop).Delete($true) } catch {} }";

/// `git clone -- <url> <unfinished>` by absolute path, then a stop on a non-zero exit (also
/// when git could not run: `$LASTEXITCODE` is then unset), then the rename to `folder`. A
/// failed clone whose `HEAD` resolves is complete, only its checkout failed (a failing
/// filter, a file name Windows cannot store): it is kept and its path named, as the next
/// start would load it all again and fail the same way (#224). Unlike
/// `Move-Item`, `Rename-Item` never lands inside an existing folder; when another start
/// finished `folder` first, that one is used. A rename that keeps failing stops the script and
/// keeps the clone. The path stands in the script once, which has a size limit. Git uses the
/// user's own credentials; no token is involved.
pub(super) fn steps(
    request: &LaunchRequest,
    folder: &str,
    resolved: &Resolved,
) -> Result<[String; 5], String> {
    let repo = request.repo.as_ref().ok_or(NO_REPO)?;
    let repo = crate::repo::validate(repo)?;
    let git = resolved.git.as_deref().ok_or(GIT_MISSING)?;
    if !is_windows_absolute(git) {
        return Err(texts::not_absolute("Git"));
    }
    let (parent, name) = folder.rsplit_once('\\').ok_or(NO_REPO)?;
    let mut args = vec!["clone"];
    if super::wsl_distro(folder).is_some() {
        // Files in a Linux file system end their lines with LF, whatever Windows Git is set to.
        args.extend(["-c", "core.autocrlf=input"]);
    }
    let url = crate::repo::clone_url(&repo);
    args.extend(["--", &url]);
    let args: Vec<String> = args.into_iter().map(String::from).collect();
    Ok([
        format!(
            "$tgOwner={}; $tgClone=$tgOwner+{}",
            ps_literal(parent),
            ps_literal(&format!(r"\{}", unfinished(name, &resolved.nonce)))
        ),
        DROP.into(),
        format!("{} $tgClone", invoke(git, &args)),
        format!(
            "if ($LASTEXITCODE -ne 0) {{ \
             if ((Test-Path -LiteralPath ($tgClone+'\\.git')) \
             -and (& {} ('--git-dir='+$tgClone+'\\.git') rev-parse -q --verify HEAD)) \
             {{ throw ({} + $tgClone) }}; & $tgDrop; throw {} }}",
            ps_literal(git),
            ps_literal(&texts::clone_not_checked_out(name)),
            ps_literal(CLONE_FAILED.get())
        ),
        format!(
            "$tgTry=0; while ($true) {{ \
             if (Test-Path -LiteralPath ($tgOwner+{}) -PathType Container) {{ & $tgDrop; break }}; \
             if ($tgTry -ge {RENAME_TRIES}) {{ throw ({} + $tgClone) }}; \
             try {{ Rename-Item -LiteralPath $tgClone -NewName {} -ErrorAction Stop; break }} \
             catch {{ $tgTry++; Start-Sleep -Milliseconds 500 }} }}",
            ps_literal(&format!(r"\{name}")),
            ps_literal(&texts::clone_not_renamed(name)),
            ps_literal(name),
        ),
    ])
}

/// The clone's name until it is complete: the repository's with its end replaced by
/// `+<nonce>`. No repository name holds a `+`, and the same length keeps a file path that git
/// could check out valid after the rename (Windows' 260 characters).
fn unfinished(name: &str, nonce: &str) -> String {
    let kept = name.len().saturating_sub(nonce.len() + 1);
    let kept = name.get(..kept).unwrap_or_default();
    format!("{kept}+{nonce}")
}
