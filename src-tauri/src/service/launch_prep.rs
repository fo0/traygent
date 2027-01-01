//! Launch preparation: the request checked against the file system, the host's executables
//! resolved and the terminal plan built. A repository start reuses the folder it brings (a
//! recent's restart) while that exists, else derives its folder from the current clone root and
//! clones first when that folder does not exist (docs/SPEC.md → Repositories).
use super::dev_drive::{dev_drive_target, missing, not_on};
use super::texts::{self, CLONE_ROOT_FAILED, NO_CLONE_ROOT, NO_PROFILE_HOME};
use super::Service;
use crate::detect::{host, Detection, Fs, Host};
use crate::dev_drive::{drive_missing, letter_of, DriveKind};
use crate::i18n::Text;
use crate::launch::{self, LaunchPlan, Resolved};
use crate::models::{
    AgentId, AgentStatus, EnvId, LaunchRequest, ProbeState, RepoRef, TerminalId, DEFAULT_PROFILE,
};
use crate::profiles::Homes;
use crate::{repo, settings};

mod sign_in;

pub const PROFILE_MISSING: Text = Text::new("Profile not found.", "Profil nicht gefunden.");

/// A launch ready to spawn; `fallback` is the console plan when wt.exe fails to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    /// Normalized: the folder (derived for a repository start), options, ports, repo,
    /// profile (none for the default account) and Docker
    /// socket (false outside Docker).
    pub request: LaunchRequest,
    pub plan: LaunchPlan,
    pub fallback: Option<LaunchPlan>,
    /// What the session has to do without, in the app language; it starts all the same.
    pub warning: Option<String>,
}

/// Where a start runs: the folder, and the clone root when the folder must be cloned first.
pub(super) struct Target {
    pub(super) folder: String,
    pub(super) clone_root: Option<String>,
}

impl Service {
    /// Validates the request against the file system and builds the terminal plan. A
    /// repository start whose folder is missing creates the clone root (only once the plan is
    /// built) and clones in the session's own script.
    pub fn prepare_launch(
        &self,
        request: &LaunchRequest,
        host: &Host,
        fs: &dyn Fs,
        nonce: &str,
    ) -> Result<Prepared, String> {
        // The update replaces the CLI (local or Docker tools volume); a session started now
        // could find it half written.
        if self.agent_updating_in(request.agent, request.env) {
            return Err(texts::updating(request.agent));
        }
        let repo = request.repo.as_ref().map(repo::validate).transpose()?;
        let drive = request.dev_drive.filter(|_| request.env == EnvId::Local);
        let target = match (&repo, drive) {
            (Some(repo), Some(drive)) => dev_drive_target(repo, drive, fs)?,
            (Some(repo), None) => self.repo_target(repo, &request.folder, request.env, host, fs)?,
            (None, _) => {
                let folder = launch::normalize_folder(&request.folder)?;
                launch::check_place(request.env, &folder)?;
                self.check_confirmed(&folder)?;
                if !fs.is_dir(&folder) {
                    return Err(missing(&folder, fs));
                }
                // The panel moves a folder first, after its question; never this start.
                if let Some(drive) = drive.filter(|drive| letter_of(&folder) != Some(*drive)) {
                    return Err(not_on(drive));
                }
                Target {
                    folder,
                    clone_root: None,
                }
            }
        };
        self.refuse_moving(&target.folder)?;
        let profile =
            self.launch_profile(request.agent, request.env, request.profile.as_deref())?;
        let request = LaunchRequest {
            folder: target.folder,
            repo,
            options: settings::normalize_options(request.options.clone()),
            ports: launch::request_ports(request)?,
            docker_socket: request.docker_socket && request.env == EnvId::Docker,
            cloud: launch::cloud::request_inputs(request),
            profile,
            dev_drive: drive,
            ..request.clone()
        };
        let clone = target.clone_root.is_some();
        let mut resolved = self.resolve(request.agent, request.env, clone, host, fs, nonce);
        resolved.profile_dir = profile_dir(request.agent, request.profile.as_deref(), host)?;
        let settings = &self.state.settings;
        if request.env == EnvId::Docker {
            resolved.docker_home = launch::docker::AgentHome::resolve(
                request.agent,
                host,
                settings,
                request.profile.as_deref(),
            )?;
        }
        let home = resolved.docker_home.as_ref();
        let (chrome, warning) = self.chrome_access(&request, home, host, fs);
        resolved.chrome = chrome;
        let build = |resolved: &Resolved| match &target.clone_root {
            Some(root) => launch::clone_plan(&request, settings, resolved, root),
            None => launch::plan(&request, settings, resolved),
        };
        let (plan, fallback) = with_fallback(&resolved, build)?;
        if let Some(home) = &resolved.docker_home {
            home.prepare(fs, &settings.profile_share.claude)?;
        }
        if let Some(root) = &target.clone_root {
            fs.create_dir_all(root).map_err(|_| CLONE_ROOT_FAILED)?;
        }
        Ok(Prepared {
            request,
            plan,
            fallback,
            warning: warning.map(String::from),
        })
    }

    /// The given folder while it exists, so a recent's clone stays in use after the clone
    /// root changed (#40); else `<clone root>\<owner>\<name>`, reused when it is a folder,
    /// else cloned into. A cloud start checks the folder's `origin` against `repo` whenever
    /// this folder exists ([`Service::cloud_origin_read`]). A folder whose drive is not
    /// connected is refused: a second clone elsewhere is not what the row stands for (ADR-0023).
    /// So is one `env` cannot use ([`launch::check_place`]) or the user has not agreed to
    /// (`network.rs`), before it is looked at.
    pub(super) fn repo_target(
        &self,
        repo: &RepoRef,
        folder: &str,
        env: EnvId,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<Target, String> {
        if !folder.trim().is_empty() {
            let folder = launch::normalize_folder(folder)?;
            launch::check_place(env, &folder)?;
            self.check_confirmed(&folder)?;
            if fs.is_dir(&folder) {
                return Ok(Target {
                    folder,
                    clone_root: None,
                });
            }
            if let Some(gone) = letter_of(&folder).filter(|of| fs.drive(*of) == DriveKind::Missing)
            {
                return Err(drive_missing(gone));
            }
        }
        let configured = &self.state.settings.github.clone_root;
        let root = if configured.is_empty() {
            repo::default_clone_root(host)
        } else {
            launch::normalize_folder(configured)?
        };
        if root.is_empty() {
            return Err(NO_CLONE_ROOT.into());
        }
        let folder = repo::clone_folder(&root, repo)?;
        launch::check_place(env, &folder)?;
        if !configured.is_empty() {
            self.check_confirmed(&folder)?;
        }
        let clone_root = (!fs.is_dir(&folder)).then_some(root);
        Ok(Target { folder, clone_root })
    }

    /// The profile a start uses: none for the default account. Any other must be one of the agent's
    /// profiles — a recent whose profile was removed does not start. „Bearbeiten …“ of a recent
    /// stores its profile by the same rule.
    pub(super) fn launch_profile(
        &self,
        agent: AgentId,
        env: EnvId,
        profile: Option<&str>,
    ) -> Result<Option<String>, String> {
        let wanted = profile
            .map(str::trim)
            .filter(|id| !id.is_empty() && *id != DEFAULT_PROFILE);
        let Some(id) =
            // Under Cloud only Claude Code takes a profile (ADR-0018): any other is dropped.
            wanted.filter(|_| env == EnvId::Local || crate::profiles::supported(agent, env))
        else {
            return Ok(None);
        };
        let listed = self.state.settings.profiles.get(agent);
        if !listed.iter().any(|profile| profile.id == id) {
            return Err(PROFILE_MISSING.into());
        }
        Ok(Some(id.to_string()))
    }

    /// The last look before a prepared start spawns: the profile sync ran without the
    /// service lock, and meanwhile an update of the agent may have begun or the profile may
    /// have been removed.
    pub fn confirm_launch(&self, request: &LaunchRequest) -> Result<(), String> {
        if self.agent_updating_in(request.agent, request.env) {
            return Err(texts::updating(request.agent));
        }
        self.refuse_moving(&request.folder)?;
        self.launch_profile(request.agent, request.env, request.profile.as_deref())
            .map(drop)
    }

    /// The install terminal for `agent`, with its console fallback.
    pub fn prepare_install(
        &self,
        agent: AgentId,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<(LaunchPlan, Option<LaunchPlan>), String> {
        let resolved = self.resolve(agent, EnvId::Local, false, host, fs, "");
        let home = user_home(host, fs);
        let settings = &self.state.settings;
        with_fallback(&resolved, |resolved| {
            launch::install_plan(agent, settings, resolved, &home)
        })
    }

    fn resolve(
        &self,
        agent: AgentId,
        env: EnvId,
        clone: bool,
        host: &Host,
        fs: &dyn Fs,
        nonce: &str,
    ) -> Resolved {
        let settings = &self.state.settings;
        let detection = self.detection.as_ref();
        let exists = |path: &String| fs.is_file(path);
        let cli = env.uses_host_cli().then(|| {
            // A detection's choice (e.g. the V2 OpenCode among several) wins while it exists.
            let detected = detection.and_then(|found| found.clis.get(agent).clone());
            let rejected = detection
                .and_then(|found| local_status(found, agent))
                .filter(|status| status.state != ProbeState::Ready)
                .and_then(|status| status.path.clone());
            detected.filter(|cli| exists(&cli.path)).or_else(|| {
                host::agent_candidates(agent, host)
                    .into_iter()
                    .find(|cli| exists(&cli.path) && Some(&cli.path) != rejected.as_ref())
            })
        });
        let docker = (env == EnvId::Docker).then(|| {
            let detected = detection.and_then(|found| found.docker.clone());
            detected
                .filter(exists)
                .or_else(|| host::first(fs, host::docker_candidates(host)))
        });
        let gitconfig = (env == EnvId::Docker)
            .then(|| host.gitconfig().filter(exists))
            .flatten();
        let git = clone.then(|| host::first(fs, host::git_candidates(host)));
        let wt = (settings.terminal == TerminalId::WindowsTerminal)
            .then(|| host::first(fs, host::wt_candidates(host)));
        Resolved {
            cli: cli.flatten(),
            docker: docker.flatten(),
            traygent_exe: host.traygent_exe.clone(),
            github_account_id: self.github_account().map(|account| account.id),
            gitconfig,
            docker_home: None,
            chrome: None,
            git: git.flatten(),
            powershell: host.powershell(),
            wt: wt.flatten(),
            nonce: nonce.into(),
            profile_dir: None,
        }
    }
}

/// Where a sign-in and an install terminal start: the user profile, else `C:\`.
fn user_home(host: &Host, fs: &dyn Fs) -> String {
    host.user_profile
        .clone()
        .filter(|dir| fs.is_dir(dir))
        .unwrap_or_else(|| "C:\\".into())
}

/// The directory of an extra profile (`None`: the default one, the CLI's own home).
fn profile_dir(agent: AgentId, id: Option<&str>, host: &Host) -> Result<Option<String>, String> {
    let Some(id) = id else {
        return Ok(None);
    };
    let dir = Homes::of(host).and_then(|homes| homes.dir(agent, id));
    dir.map(Some).ok_or_else(|| NO_PROFILE_HOME.into())
}

/// The plan `build` makes, and for a start in Windows Terminal the console one that takes over
/// when wt.exe fails.
fn with_fallback(
    resolved: &Resolved,
    build: impl Fn(&Resolved) -> Result<LaunchPlan, String>,
) -> Result<(LaunchPlan, Option<LaunchPlan>), String> {
    let plan = build(resolved)?;
    let console = || Resolved {
        wt: None,
        ..resolved.clone()
    };
    let fallback = (plan.terminal == TerminalId::WindowsTerminal)
        .then(|| build(&console()).ok())
        .flatten();
    Ok((plan, fallback))
}

fn local_status(detection: &Detection, agent: AgentId) -> Option<&AgentStatus> {
    detection
        .agents
        .iter()
        .find(|status| status.agent == agent && status.env == EnvId::Local)
}
