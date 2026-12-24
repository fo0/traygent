//! Host-backed settings and sign-in for Claude Code and Codex.
use crate::detect::{Fs, Host};
use crate::i18n::Text;
use crate::launch::quote::ps_literal;
use crate::launch::{is_network_path, normalize_folder};
use crate::models::{AgentId, AppSettings, ProfileShare, DEFAULT_PROFILE};
use crate::profiles::share::Sharing;
use crate::profiles::Homes;

const NO_USER_DIR: Text = Text::new(
    "User folder for Docker not found.",
    "Benutzerordner für Docker nicht gefunden.",
);
const INVALID_USER_DIR: Text = Text::new(
    "Invalid user folder for Claude Code.",
    "Ungültiger Benutzerordner für Claude Code.",
);
const INVALID_PROFILE: Text = Text::new("Invalid Claude profile.", "Ungültiges Claude-Profil.");
const PROFILE_IS_LINK: Text = Text::new(
    "The profile folder must not be a link.",
    "Der Profilordner darf keine Verknüpfung sein.",
);
const CONFIG_DIR_FAILED: Text = Text::new(
    "The configuration folder for Docker could not be opened or created.",
    "Der Konfigurationsordner für Docker konnte nicht geöffnet oder angelegt werden.",
);
const STATE_FILE_FAILED: Text = Text::new(
    "The file .claude.json for Docker could not be opened or created.",
    "Die Datei .claude.json für Docker konnte nicht geöffnet oder angelegt werden.",
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentHome {
    pub directory: String,
    /// Default Claude keeps this file beside its config directory. An explicit
    /// CLAUDE_CONFIG_DIR puts it inside the directory instead.
    pub claude_state: Option<String>,
    /// Standard home containing the targets of a named profile's shared junctions.
    pub shared_from: Option<String>,
    /// True when the host directory is only inspected for optional read-only overlays
    /// (Antigravity): `prepare` never creates it on the host.
    pub optional_ro: bool,
}

impl AgentHome {
    /// Claude's state file, beside or inside the config directory.
    pub(crate) fn state_file(&self) -> String {
        let inside = || format!(r"{}\.claude.json", self.directory);
        self.claude_state.clone().unwrap_or_else(inside)
    }

    pub fn resolve(
        agent: AgentId,
        host: &Host,
        settings: &AppSettings,
        profile: Option<&str>,
    ) -> Result<Option<Self>, String> {
        if agent == AgentId::Antigravity {
            return Ok(Self::antigravity_host(host));
        }
        let Some(mut home) = Self::from_host(agent, host, settings, profile)? else {
            return Ok(None);
        };
        let label = agent.label();
        home.directory = normalize_folder(&home.directory).map_err(|e| {
            crate::tr!(
                en: "{label} configuration folder: {e}",
                de: "{label}-Konfigurationsordner: {e}"
            )
        })?;
        if is_network_path(&home.directory) {
            return Err(crate::tr!(
                en: "The {label} configuration folder must be on a local drive.",
                de: "Der {label}-Konfigurationsordner muss auf einem lokalen Laufwerk liegen."
            ));
        }
        Ok(Some(home))
    }

    /// Host `%USERPROFILE%\.gemini` for selective read-only overlays in Antigravity Docker.
    /// Never fails: missing, invalid, or network paths omit the optional host mounts.
    fn antigravity_host(host: &Host) -> Option<Self> {
        let user_dir = host.user_profile.as_deref()?;
        let directory = normalize_folder(&host.join(user_dir, &[".gemini"])).ok()?;
        if is_network_path(&directory) {
            return None;
        }
        Some(Self {
            directory,
            claude_state: None,
            shared_from: None,
            optional_ro: true,
        })
    }

    /// The host configuration used by local sessions and mounted by Docker. Consumers
    /// validate the path for their own operation before accessing it.
    pub(crate) fn from_host(
        agent: AgentId,
        host: &Host,
        settings: &AppSettings,
        profile: Option<&str>,
    ) -> Result<Option<Self>, String> {
        let override_dir = match agent {
            AgentId::Opencode | AgentId::Antigravity => return Ok(None),
            AgentId::Codex => host.codex_home.as_deref(),
            // Local Standard ignores CLAUDE_CONFIG_DIR when Traygent manages profiles.
            AgentId::Claude if settings.profiles.claude.is_empty() => {
                host.claude_config_dir.as_deref()
            }
            AgentId::Claude => None,
        };
        let mut claude_state = None;
        let mut shared_from = None;
        let directory = if let Some(dir) = override_dir {
            dir.to_string()
        } else {
            let user_dir = host.user_profile.as_deref().ok_or(NO_USER_DIR)?;
            if agent == AgentId::Claude {
                let homes = Homes::of(host).ok_or(INVALID_USER_DIR)?;
                let id = profile.unwrap_or(DEFAULT_PROFILE);
                if id == DEFAULT_PROFILE {
                    claude_state = homes.state_file(agent, id);
                } else {
                    shared_from = homes.dir(agent, DEFAULT_PROFILE);
                }
                homes.dir(agent, id).ok_or(INVALID_PROFILE)?
            } else {
                host.join(user_dir, &[".codex"])
            }
        };
        Ok(Some(Self {
            directory,
            claude_state,
            shared_from,
            optional_ro: false,
        }))
    }

    /// Docker Desktop exposes NTFS junctions as Linux symlinks pointing outside the bind.
    /// Inspect them in Windows PowerShell after the pre-launch sync, which may have just
    /// created them. Bind only the configured, linked subdirectories, never the Standard home.
    pub(in crate::launch) fn profile_mounts(&self, share: &ProfileShare) -> Option<String> {
        let standard = ps_literal(self.shared_from.as_ref()?);
        let profile = ps_literal(&self.directory);
        let sharing = Sharing::of(crate::profiles::recipe(AgentId::Claude)?, share);
        let refused = ps_literal(PROFILE_IS_LINK.get());
        let names = sharing
            .dirs
            .iter()
            .map(|name| ps_literal(name))
            .collect::<Vec<_>>()
            .join(",");
        Some(format!(
            "$tgProfile=Get-Item -Force -LiteralPath {profile} -ErrorAction Stop; \
             if ($tgProfile.Attributes -band [IO.FileAttributes]::ReparsePoint) {{ throw {refused} }}; \
             $tgProfileMounts=@(foreach ($n in @({names})) {{ \
               $src=[IO.Path]::Combine({standard},$n); \
               $link=Get-Item -Force -LiteralPath ([IO.Path]::Combine({profile},$n)) -ErrorAction SilentlyContinue; \
               if ($link.Target -contains $src) {{ \
                 $target=Get-Item -Force -LiteralPath $src -ErrorAction Stop; \
                 if ($target.PSIsContainer -and -not ($target.Attributes -band [IO.FileAttributes]::ReparsePoint)) {{ '-v'; $src+':/home/node/.claude/'+$n+':rw' }} \
               }} \
             }})"
        ))
    }

    pub fn prepare(&self, fs: &dyn Fs, share: &ProfileShare) -> Result<(), String> {
        if self.optional_ro {
            return Ok(());
        }
        if let Some(standard) = &self.shared_from {
            if fs.is_link(&self.directory) {
                return Err(PROFILE_IS_LINK.into());
            }
            if fs.refuses_sign_in(AgentId::Claude, &self.directory, standard, share) {
                let label = AgentId::Claude.label();
                return Err(crate::tr!(
                    en: "The profile folder does not belong to {label}.",
                    de: "Der Profilordner gehört nicht zu {label}."
                ));
            }
        }
        fs.create_dir_all(&self.directory)
            .map_err(|_| CONFIG_DIR_FAILED)?;
        if let Some(path) = &self.claude_state {
            fs.ensure_json_file(path).map_err(|_| STATE_FILE_FAILED)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::RealFs;
    use crate::models::AgentProfile;
    use crate::testing::{windows_host, TempDir};

    #[test]
    fn docker_uses_each_local_home_and_preserves_claudes_standard_profile_rule() {
        let mut host = windows_host();
        let mut settings = AppSettings::default();
        let resolve = |agent, host: &Host, settings: &AppSettings| {
            AgentHome::resolve(agent, host, settings, None)
                .unwrap()
                .unwrap()
        };
        let standard = resolve(AgentId::Claude, &host, &settings);
        assert_eq!(standard.directory, r"C:\Users\max\.claude");
        assert_eq!(
            standard.claude_state.as_deref(),
            Some(r"C:\Users\max\.claude.json")
        );
        assert_eq!(
            resolve(AgentId::Codex, &host, &settings).directory,
            r"C:\Users\max\.codex"
        );
        host.claude_config_dir = Some(r"D:\Claude's Home".into());
        host.codex_home = Some(r"D:\Codex Home".into());
        assert_eq!(
            resolve(AgentId::Claude, &host, &settings),
            AgentHome {
                directory: r"D:\Claude's Home".into(),
                claude_state: None,
                shared_from: None,
                optional_ro: false,
            }
        );
        assert_eq!(
            resolve(AgentId::Codex, &host, &settings).directory,
            r"D:\Codex Home"
        );
        settings.profiles.claude.push(AgentProfile {
            id: "team".into(),
            label: "Team".into(),
            icon: None,
        });
        assert_eq!(resolve(AgentId::Claude, &host, &settings), standard);
        for dir in ["relative", r"\\server\share", r"C:\x:ro"] {
            host.codex_home = Some(dir.into());
            assert!(AgentHome::resolve(AgentId::Codex, &host, &settings, None).is_err());
        }
    }

    #[test]
    fn docker_prepares_real_mount_sources_without_overwriting_state() {
        let temp = TempDir::new("docker-home");
        let directory = temp.0.join(".claude");
        let state = temp.0.join(".claude.json");
        let home = AgentHome {
            directory: directory.to_str().unwrap().into(),
            claude_state: Some(state.to_str().unwrap().into()),
            shared_from: None,
            optional_ro: false,
        };
        home.prepare(&RealFs, &ProfileShare::default()).unwrap();
        assert!(directory.is_dir());
        assert_eq!(std::fs::read(&state).unwrap(), b"{}");
        std::fs::write(&state, b"existing state").unwrap();
        home.prepare(&RealFs, &ProfileShare::default()).unwrap();
        assert_eq!(std::fs::read(&state).unwrap(), b"existing state");
        std::fs::remove_file(&state).unwrap();
        std::fs::create_dir(&state).unwrap();
        assert!(home.prepare(&RealFs, &ProfileShare::default()).is_err());
    }

    #[test]
    fn antigravity_resolves_optional_host_gemini_safely_and_never_creates_it() {
        let mut host = windows_host();
        let settings = AppSettings::default();
        let resolved = AgentHome::resolve(AgentId::Antigravity, &host, &settings, None)
            .unwrap()
            .unwrap();
        assert_eq!(
            resolved,
            AgentHome {
                directory: r"C:\Users\max\.gemini".into(),
                claude_state: None,
                shared_from: None,
                optional_ro: true,
            }
        );
        host.user_profile = None;
        assert_eq!(
            AgentHome::resolve(AgentId::Antigravity, &host, &settings, None).unwrap(),
            None
        );
        for bad in ["relative", r"\\server\share", r"C:\x:ro"] {
            host.user_profile = Some(bad.into());
            assert_eq!(
                AgentHome::resolve(AgentId::Antigravity, &host, &settings, None).unwrap(),
                None,
                "{bad}"
            );
        }
        let temp = TempDir::new("agy-ro-home");
        let missing = temp.0.join(".gemini");
        let ro_home = AgentHome {
            directory: missing.to_str().unwrap().into(),
            claude_state: None,
            shared_from: None,
            optional_ro: true,
        };
        ro_home.prepare(&RealFs, &ProfileShare::default()).unwrap();
        assert!(!missing.exists());
    }
}
