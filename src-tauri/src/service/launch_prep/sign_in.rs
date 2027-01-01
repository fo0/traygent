//! What runs the CLI for a profile without a session: signing one in, in a terminal or hidden,
//! and the hidden read of its quota.
use super::{profile_dir, user_home, with_fallback, PROFILE_MISSING};
use crate::detect::{Fs, Host};
use crate::launch::{self, HiddenLogin, LaunchPlan, Resolved};
use crate::models::{AgentId, EnvId, DEFAULT_PROFILE};
use crate::service::texts::{self, NO_APP_DIR, PROFILE_DIR_FAILED, PROFILE_SIGNED_OUT};
use crate::service::Service;

impl Service {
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
        let plans = with_fallback(&resolved, |resolved| {
            launch::login_plan(agent, &label, settings, resolved, &home)
        })?;
        create_profile_dir(&resolved, fs)?;
        Ok(plans)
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
}

/// The profile's directory, so the CLI finds its home; the default one is the CLI's own.
fn create_profile_dir(resolved: &Resolved, fs: &dyn Fs) -> Result<(), String> {
    let Some(dir) = &resolved.profile_dir else {
        return Ok(());
    };
    fs.create_dir_all(dir)
        .map_err(|_| PROFILE_DIR_FAILED.into())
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
