//! Cloud through the service (docs/adr/0018): the `origin` read a cloud start in a plain
//! folder needs before it is prepared, and what „Bearbeiten …“ may change on a cloud row.
use super::Service;
use crate::detect::{host, Fs, Host, Runner};
use crate::launch;
use crate::models::{AgentId, CloudStart, EnvId, LaunchRequest, RecentSession, RepoRef};
use crate::{catalog, repo};

pub const TO_CLOUD: &str = "Ein Workspace kann nicht nachträglich auf Cloud umgestellt werden.";
pub const FROM_CLOUD: &str = "Ein Cloud-Workspace kann die Umgebung nicht wechseln.";

/// The one Git call a cloud start in a plain folder makes before it is prepared; the caller
/// runs it off the UI thread and without the service lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginRead {
    /// git.exe by absolute path, as a clone resolves it.
    pub git: String,
    /// The normalized folder, an existing local one.
    pub folder: String,
}

impl OriginRead {
    /// The repository the folder is a clone of ([`repo::origin::read`]); production passes
    /// [`repo::origin::GitRunner`].
    pub fn run(&self, runner: &dyn Runner) -> Result<RepoRef, String> {
        repo::origin::read(runner, &self.git, &self.folder)
    }
}

impl Service {
    /// What a cloud start must read first: `None` for any other start — another environment,
    /// the repository form, or a pair the launch refuses anyway — else the Git call whose
    /// result becomes the request's `repo`. Everything that needs no Git is refused here,
    /// before Git runs: a network path, a missing folder, broken cloud inputs, no Git.
    pub fn cloud_origin_read(
        &self,
        request: &LaunchRequest,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<Option<OriginRead>, String> {
        let supported = catalog::entry(request.agent)
            .environments
            .contains(&EnvId::Cloud);
        if request.env != EnvId::Cloud || request.repo.is_some() || !supported {
            return Ok(None);
        }
        let folder = launch::normalize_folder(&request.folder)?;
        if launch::is_network_path(&folder) {
            return Err(launch::cloud::NEEDS_LOCAL_FOLDER.into());
        }
        if !fs.is_dir(&folder) {
            return Err(super::launch_prep::FOLDER_MISSING.into());
        }
        let inputs = launch::cloud::normalized(request.agent, request.cloud.as_ref());
        launch::cloud::validate(request.agent, &inputs)?;
        let git = host::first(fs, host::git_candidates(host)).ok_or(launch::GIT_MISSING)?;
        Ok(Some(OriginRead { git, folder }))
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
