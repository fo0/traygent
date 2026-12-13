//! Cloud through the service (docs/adr/0018): the `origin` read a cloud start in an existing
//! folder needs before it is prepared, and what „Bearbeiten …“ may change on a cloud row.
use super::Service;
use crate::detect::{host, Fs, Host, Runner};
use crate::i18n::Text;
use crate::launch;
use crate::models::{AgentId, CloudStart, EnvId, LaunchRequest, RecentSession, RepoRef};
use crate::{catalog, repo};

const TO_CLOUD: Text = Text::new(
    "A workspace cannot be switched to Cloud afterwards.",
    "Ein Workspace kann nicht nachträglich auf Cloud umgestellt werden.",
);
pub(super) const FROM_CLOUD: Text = Text::new(
    "A cloud workspace cannot change its environment.",
    "Ein Cloud-Workspace kann die Umgebung nicht wechseln.",
);

/// The one Git call a cloud start in an existing folder makes before it is prepared; the
/// caller runs it off the UI thread and without the service lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginRead {
    /// git.exe by absolute path, as a clone resolves it.
    pub git: String,
    /// The normalized folder, an existing local one.
    pub folder: String,
    /// The repository the request names (a ▶ of a stored row, the repository form): the
    /// folder's `origin` must be this one.
    pub expected: Option<RepoRef>,
}

impl OriginRead {
    /// The repository the folder is a clone of ([`repo::origin::read`]); production passes
    /// [`repo::origin::GitRunner`]. With an `expected` repository the read must name it —
    /// owner and name compared ASCII case-insensitively, as GitHub does — and `expected` is
    /// returned; another repository is refused naming `expected` (validated, never the
    /// folder's own origin); a failed read keeps the read's own refusal.
    pub fn run(&self, runner: &dyn Runner) -> Result<RepoRef, String> {
        let read = repo::origin::read(runner, &self.git, &self.folder)?;
        match &self.expected {
            None => Ok(read),
            Some(expected) if same_repo(expected, &read) => Ok(expected.clone()),
            Some(expected) => Err(super::texts::foreign_origin(
                &expected.owner,
                &expected.name,
            )),
        }
    }
}

fn same_repo(a: &RepoRef, b: &RepoRef) -> bool {
    a.owner.eq_ignore_ascii_case(&b.owner) && a.name.eq_ignore_ascii_case(&b.name)
}

impl Service {
    /// What a cloud start must read first: `None` for any other start — another environment
    /// or a pair the launch refuses anyway — and for a repository start whose folder does not
    /// exist yet (the session's clone creates it); else the Git call whose result becomes the
    /// request's `repo` or must equal it. Everything that needs no Git is refused here, before
    /// Git runs: a network path, a missing folder, broken cloud inputs, no Git.
    pub fn cloud_origin_read(
        &self,
        request: &LaunchRequest,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<Option<OriginRead>, String> {
        let supported = catalog::entry(request.agent)
            .environments
            .contains(&EnvId::Cloud);
        if request.env != EnvId::Cloud || !supported {
            return Ok(None);
        }
        let expected = request.repo.as_ref().map(repo::validate).transpose()?;
        let folder = match &expected {
            Some(expected) => {
                if !request.folder.trim().is_empty() {
                    let given = launch::normalize_folder(&request.folder)?;
                    if launch::is_network_path(&given) {
                        return Err(launch::cloud::NEEDS_LOCAL_FOLDER.into());
                    }
                }
                // The folder the start would use; one still to be cloned is not read.
                let target = self.repo_target(expected, &request.folder, host, fs)?;
                if target.clone_root.is_some() {
                    return Ok(None);
                }
                if launch::is_network_path(&target.folder) {
                    return Err(launch::cloud::NEEDS_LOCAL_FOLDER.into());
                }
                target.folder
            }
            None => {
                let folder = launch::normalize_folder(&request.folder)?;
                if launch::is_network_path(&folder) {
                    return Err(launch::cloud::NEEDS_LOCAL_FOLDER.into());
                }
                if !fs.is_dir(&folder) {
                    return Err(super::texts::FOLDER_MISSING.into());
                }
                folder
            }
        };
        let inputs = launch::cloud::normalized(request.agent, request.cloud.as_ref());
        launch::cloud::validate(request.agent, &inputs)?;
        let git = host::first(fs, host::git_candidates(host)).ok_or(launch::GIT_MISSING)?;
        Ok(Some(OriginRead {
            git,
            folder,
            expected,
        }))
    }
}

/// The cloud inputs an edited row keeps. A row never changes sides: one that is no cloud
/// row cannot become one (its folder's repository was never checked) and a cloud row has no
/// other environment. A cloud row takes the edit's inputs, else keeps its own, reduced to
/// what the (new) agent takes and validated like a start — so Claude Code is only possible
/// with a prompt, Antigravity drops prompt and environment, any agent but Codex the
/// environment.
pub(super) fn edited(
    row: &RecentSession,
    agent: AgentId,
    env: EnvId,
    cloud: Option<CloudStart>,
) -> Result<Option<CloudStart>, String> {
    match (row.env == EnvId::Cloud, env == EnvId::Cloud) {
        (false, false) => Ok(None),
        (false, true) => Err(TO_CLOUD.into()),
        (true, false) => Err(FROM_CLOUD.into()),
        (true, true) => {
            let inputs = launch::cloud::normalized(agent, cloud.as_ref().or(row.cloud.as_ref()));
            launch::cloud::validate(agent, &inputs)?;
            Ok(Some(inputs))
        }
    }
}
