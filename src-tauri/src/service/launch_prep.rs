//! Launch preparation: the request checked against the file system, the host's executables
//! resolved and the terminal plan built. A repository start reuses the folder it brings (a
//! recent's restart) while that exists, else derives its folder from the current clone root and
//! clones first when that folder does not exist (docs/SPEC.md → Repositories).
use super::dev_drive::{dev_drive_target, missing, not_on};
use super::texts::{
    self, CLONE_ROOT_FAILED, NO_APP_DIR, NO_CLONE_ROOT, NO_PROFILE_HOME, PROFILE_DIR_FAILED,
    PROFILE_SIGNED_OUT,
};
use super::Service;
use crate::detect::{host, Detection, Fs, Host};
use crate::dev_drive::{drive_missing, letter_of, DriveKind};
use crate::i18n::Text;
use crate::launch::{self, HiddenLogin, LaunchPlan, Resolved};
use crate::models::{
    AgentId, AgentStatus, EnvId, LaunchRequest, ProbeState, RepoRef, TerminalId, DEFAULT_PROFILE,
};
use crate::profiles::Homes;
use crate::{repo, settings};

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
        let plan = build(&resolved)?;
        if let Some(home) = &resolved.docker_home {
            home.prepare(fs, &settings.profile_share.claude)?;
        }
        let fallback = (plan.terminal == TerminalId::WindowsTerminal)
            .then(|| build(&console_only(resolved)).ok())
            .flatten();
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

    /// The terminal that signs the agent's profile in (`<cli> auth login`), with its console
    /// fallback (log level „Debug“, #41). The profile's directory is created, so the CLI finds its
    /// home.
    pub fn prepare_login(
        &self,
        agent: AgentId,
        profile: &str,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<(LaunchPlan, Option<LaunchPlan>), String> {
        let (label, resolved, home) = self.sign_in_target(agent, profile, host, fs)?;
        let settings = &self.state.settings;
        let plan = launch::login_plan(agent, &label, settings, &resolved, &home)?;
        let fallback = (plan.terminal == TerminalId::WindowsTerminal)
            .then(|| {
                launch::login_plan(
                    agent,
                    &label,
                    settings,
                    &console_only(resolved.clone()),
                    &home,
                )
                .ok()
            })
            .flatten();
        create_profile_dir(&resolved, fs)?;
        Ok((plan, fallback))
    }

    /// The same sign-in without a window (log level „Info“, #41); the directory is created too.
    pub fn prepare_hidden_login(
        &self,
        agent: AgentId,
        profile: &str,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<HiddenLogin, String> {
        let (_, resolved, home) = self.sign_in_target(agent, profile, host, fs)?;
        let plan = launch::hidden_login_plan(agent, &resolved, &home)?;
        create_profile_dir(&resolved, fs)?;
        Ok(plan)
    }

    /// The hidden `/usage` read of Claude Code's quota (#110) for the profile whose checked
    /// directory `quota_paths` chose (`None`: the default one). Always the host's CLI — also
    /// for a Docker session, whose container uses the same host profile. It runs in Traygent's
    /// app data dir, a folder that is no project, so no repository's settings, hooks or MCP
    /// servers load; without one (read-only state) it is refused — the user profile or `C:\`
    /// could be a project. The CLI writes its state file into the profile's directory, so a
    /// directory that is someone else's is refused as a sign-in refuses it, and one that does
    /// not exist yet is a profile never signed in. Refused while an update replaces the CLI.
    /// Creates nothing.
    pub fn prepare_quota_read(
        &self,
        agent: AgentId,
        profile_dir: Option<String>,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<HiddenLogin, String> {
        self.prepare_quota_read_in_env(agent, EnvId::Local, profile_dir, host, fs)
    }

    pub fn prepare_quota_read_in_env(
        &self,
        agent: AgentId,
        env: EnvId,
        profile_dir: Option<String>,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<HiddenLogin, String> {
        if !matches!(agent, AgentId::Claude | AgentId::Antigravity) {
            return Err(texts::no_cli_quota(agent));
        }
        if self.agent_updating(agent) {
            return Err(texts::updating(agent));
        }
        let mut resolved = self.resolve(agent, EnvId::Local, false, host, fs, "");
        if resolved.cli.is_none() {
            if agent == AgentId::Antigravity && env == EnvId::Docker {
                return Err(crate::quota_paths::DOCKER_ANTIGRAVITY.into());
            }
            return Err(texts::not_installed(agent));
        }
        let cwd = self
            .dir
            .to_str()
            .filter(|dir| !dir.is_empty() && fs.is_dir(dir))
            .ok_or(NO_APP_DIR)?;
        if agent == AgentId::Antigravity {
            return launch::hidden_antigravity_usage_plan(&resolved, cwd);
        }
        if let Some(dir) = &profile_dir {
            if !fs.is_dir(dir) {
                return Err(PROFILE_SIGNED_OUT.into());
            }
            self.refuse_foreign(agent, dir, host, fs)?;
        }
        resolved.profile_dir = profile_dir;
        let profiled = !self.state.settings.profiles.get(agent).is_empty();
        launch::hidden_usage_plan(&resolved, cwd, profiled)
    }

    /// A sign-in or a quota read writes into the profile's directory: never into one that is
    /// someone else's (it would look like the agent's own from then on and be adopted).
    fn refuse_foreign(
        &self,
        agent: AgentId,
        dir: &str,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<(), String> {
        let default_dir = profile_dir(agent, Some(DEFAULT_PROFILE), host)?.unwrap_or_default();
        let share = self.state.settings.profile_share.get(agent);
        if fs.refuses_sign_in(agent, dir, &default_dir, share) {
            return Err(texts::foreign_profile(agent));
        }
        Ok(())
    }

    /// What both sign-ins check and resolve: the profile's label, the CLI and the profile's
    /// directory, and the user profile the process starts in. Creates nothing.
    fn sign_in_target(
        &self,
        agent: AgentId,
        profile: &str,
        host: &Host,
        fs: &dyn Fs,
    ) -> Result<(String, Resolved, String), String> {
        if crate::profiles::recipe(agent).is_none() {
            return Err(texts::no_profiles(agent));
        }
        if self.agent_updating(agent) {
            return Err(texts::updating(agent));
        }
        let listed = self.state.settings.profiles.get(agent);
        let label = match listed.iter().find(|listed| listed.id == profile) {
            Some(listed) => listed.label.clone(),
            None if profile == DEFAULT_PROFILE => crate::models::DEFAULT_PROFILE_LABEL.into(),
            None => return Err(PROFILE_MISSING.into()),
        };
        let mut resolved = self.resolve(agent, EnvId::Local, false, host, fs, "");
        if resolved.cli.is_none() {
            return Err(texts::not_installed(agent));
        }
        let id = (profile != DEFAULT_PROFILE).then_some(profile);
        resolved.profile_dir = profile_dir(agent, id, host)?;
        if let Some(dir) = &resolved.profile_dir {
            self.refuse_foreign(agent, dir, host, fs)?;
        }
        Ok((label, resolved, user_home(host, fs)))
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
        let plan = launch::install_plan(agent, settings, &resolved, &home)?;
        let fallback = (plan.terminal == TerminalId::WindowsTerminal)
            .then(|| launch::install_plan(agent, settings, &console_only(resolved), &home).ok())
            .flatten();
        Ok((plan, fallback))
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

/// The profile's directory, so the CLI finds its home; the default one is the CLI's own.
fn create_profile_dir(resolved: &Resolved, fs: &dyn Fs) -> Result<(), String> {
    match &resolved.profile_dir {
        Some(dir) => fs
            .create_dir_all(dir)
            .map_err(|_| PROFILE_DIR_FAILED.into()),
        None => Ok(()),
    }
}

fn console_only(resolved: Resolved) -> Resolved {
    Resolved {
        wt: None,
        ..resolved
    }
}

fn local_status(detection: &Detection, agent: AgentId) -> Option<&AgentStatus> {
    detection
        .agents
        .iter()
        .find(|status| status.agent == agent && status.env == EnvId::Local)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{windows_host, FakeFs, TempDir};

    #[test]
    fn antigravity_docker_quota_read_explains_docker_volume_when_local_cli_missing() {
        let dir = TempDir::new("launch-prep-agy-docker-quota");
        let service = Service::open(&dir.0);
        let app_dir = dir.0.to_str().unwrap().to_string();
        let host = windows_host();
        let no_agy = FakeFs::default().dir(&app_dir);
        assert_eq!(
            service
                .prepare_quota_read_in_env(
                    AgentId::Antigravity,
                    EnvId::Docker,
                    None,
                    &host,
                    &no_agy
                )
                .unwrap_err(),
            crate::quota_paths::DOCKER_ANTIGRAVITY
        );
        assert_eq!(
            service
                .prepare_quota_read_in_env(AgentId::Antigravity, EnvId::Local, None, &host, &no_agy)
                .unwrap_err(),
            "Antigravity ist nicht installiert."
        );
        let agy_exe = r"C:\Users\max\AppData\Local\agy\bin\agy.exe";
        let with_agy = FakeFs::with(&[agy_exe]).dir(&app_dir);
        assert!(service
            .prepare_quota_read_in_env(AgentId::Antigravity, EnvId::Docker, None, &host, &with_agy)
            .is_ok());
    }
}
