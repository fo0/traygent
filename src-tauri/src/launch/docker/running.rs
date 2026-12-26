//! Which running containers work in a folder of this PC. Windows lets a folder go that a
//! container has mounted: it has no idea of that.
use crate::detect::{RunError, Runner};
use crate::recents::below;

/// Why `folder` must stay where it is: a container that has it, a folder in it or one around
/// it. None without Docker.
pub fn keeps(folder: &str, docker: &str, runner: &dyn Runner) -> Option<String> {
    let args = ["ps", "--no-trunc", "--format", "{{.Names}}\t{{.Mounts}}"];
    let listed = match runner.run(docker, &args) {
        Ok(output) if output.success => output.stdout,
        Err(RunError::Timeout) => {
            return Some(crate::tr!(
                en: "Docker does not answer, so a container may be using the folder. Nothing was moved.",
                de: "Docker antwortet nicht, vielleicht nutzt ein Container den Ordner. Es wurde nichts verschoben."
            ))
        }
        // The engine is off, and with it every container.
        _ => return None,
    };
    let own = format!("-{}-", super::project_dir_name(folder));
    let container = listed.lines().find_map(|line| {
        let (name, mounts) = line.split_once('\t')?;
        let has = |mount: &str| {
            let mount = on_windows(mount);
            below(&mount, folder).is_some() || below(folder, &mount).is_some()
        };
        (name.contains(&own) || mounts.split(',').any(has)).then_some(name)
    })?;
    Some(crate::tr!(
        en: "The container “{container}” uses the folder. End it first. Nothing was moved.",
        de: "Der Container „{container}“ nutzt den Ordner. Bitte zuerst beenden. Es wurde nichts verschoben."
    ))
}

/// `C:\dev` of the paths under which Docker knows it: as given, `/run/desktop/mnt/host/c/dev`
/// and `/host_mnt/c/dev` of Docker Desktop, `/mnt/c/dev` of an engine in WSL.
fn on_windows(mount: &str) -> String {
    let roots = ["/run/desktop/mnt/host/", "/host_mnt/", "/mnt/"];
    let path = roots.iter().find_map(|root| mount.strip_prefix(root));
    let path = match path.map(|path| path.split_once('/').unwrap_or((path, ""))) {
        Some((letter, rest)) if letter.len() == 1 => format!("{letter}:/{rest}"),
        _ => mount.into(),
    };
    path.replace('/', "\\")
}

#[cfg(test)]
mod tests;
