//! `docker run` recipes per agent (docs/AGENT_RECIPES.md §1–§4, "… in Docker").
//!
//! Claude and Codex use the host CLI's config, including its sign-in. Linux tools and
//! OpenCode's and Antigravity's state live in named volumes. The init script travels as `TRAYGENT_INIT` (Base64 in the PS
//! script, LF only) and is sourced by a fixed loader, which keeps `"$@"` intact.
use super::quote::{ps_literal, set_env_base64};
use super::Resolved;
use crate::i18n::Text;
use crate::models::{AgentId, AppSettings};
use crate::recents::hex_prefix;
use crate::settings;
use sha2::{Digest, Sha256};

mod antigravity;
pub mod claude_hooks;
mod home;
mod init;
pub use home::AgentHome;
pub use init::{init_script, DOCKER_CLI_FALLBACK, DOCKER_SOCK, LANG_VAR};

pub const CLAUDE_TOOLS: &str = "claude-code-tools";
pub const OPENCODE_BIN: &str = "traygent-opencode-bin";
pub const OPENCODE_DATA: &str = "traygent-opencode-data";
pub const OPENCODE_CONFIG: &str = "traygent-opencode-config";
pub const CODEX_TOOLS: &str = "traygent-codex-tools";
pub use antigravity::{CONFIG as ANTIGRAVITY_CONFIG, TOOLS as ANTIGRAVITY_TOOLS};
const CONTAINER_PATH: &str = "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
/// Loader verified to keep `"$@"` intact (`opus[1m]`, `a b` arrive as single args).
pub const LOADER: &str = "printenv TRAYGENT_INIT >/tmp/traygent-init.sh && . /tmp/traygent-init.sh";
/// Git uses the same token as gh for github.com over HTTPS. The empty helper value
/// before this one clears helpers inherited from the mounted Windows gitconfig.
pub const GIT_HELPER: &str = "!gh auth git-credential";
const EXE_MISSING: Text = Text::new(
    "The Traygent program for the Docker environment was not found.",
    "Das Traygent-Programm für die Docker-Umgebung wurde nicht gefunden.",
);
const FILES_MISSING: Text = Text::new(
    "The Docker files of the Traygent installation are missing. Reinstall Traygent.",
    "Die Docker-Dateien der Traygent-Installation fehlen. Bitte Traygent erneut installieren.",
);
const CLAUDE_HOME_MISSING: Text = Text::new(
    "Claude configuration folder missing.",
    "Claude-Konfigurationsordner fehlt.",
);
const CODEX_HOME_MISSING: Text = Text::new(
    "Codex configuration folder missing.",
    "Codex-Konfigurationsordner fehlt.",
);
const HOOKS_UNCHANGED: Text = Text::new(
    "Claude uses the existing settings without path adjustment.",
    "Claude verwendet die vorhandenen Einstellungen ohne Pfadanpassung.",
);
const HOOKS_FAILED: Text = Text::new(
    "The Claude hooks for Docker could not be prepared.",
    "Die Claude-Hooks für Docker konnten nicht vorbereitet werden.",
);

/// The volume that holds the agent's CLI; missing means the first start installs it.
pub fn tools_volume(agent: AgentId) -> &'static str {
    match agent {
        AgentId::Claude => CLAUDE_TOOLS,
        AgentId::Opencode => OPENCODE_BIN,
        AgentId::Codex => CODEX_TOOLS,
        AgentId::Antigravity => ANTIGRAVITY_TOOLS,
    }
}

/// `CLAUDE_CODE_PROJECT_DIR_NAME`, byte for byte the starter's `PROJECT_DIR_INIT`: the path
/// ASCII-lowercased, whitespace runs collapsed (its unquoted `echo -n $X`), one trailing
/// separator dropped; `<leaf with every byte outside [a-z0-9_-] as '-', max 40>-<sha256:8>`.
pub fn project_dir_name(folder: &str) -> String {
    let lowered = folder.to_ascii_lowercase();
    let collapsed = lowered
        .split([' ', '\t', '\n'])
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let path = collapsed
        .strip_suffix(['\\', '/'])
        .unwrap_or(collapsed.as_str());
    let hash = hex_prefix(&Sha256::digest(path.as_bytes()), 8);
    let leaf = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let allowed =
        |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-".contains(&byte);
    let name: String = leaf
        .bytes()
        .map(|byte| if allowed(byte) { char::from(byte) } else { '-' })
        .take(40)
        .collect();
    format!("{name}-{hash}")
}

/// A Docker launch: PS statements that set env vars from Base64, statements right before the
/// call (the vault token read), the `docker` arguments and the cleanup that runs
/// in a `finally` however the container ends (drop the fetched token from the session).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DockerRun {
    pub env: Vec<String>,
    pub fetch: Vec<String>,
    pub args: Vec<String>,
    pub cleanup: Vec<String>,
}

/// What a Docker session opens to the host besides its folder: published ports (canonical
/// specs, [`crate::ports::normalize_ports`]) and the host Docker socket (#46).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostAccess<'a> {
    pub ports: &'a [String],
    pub socket: bool,
}

fn push(args: &mut Vec<String>, parts: &[&str]) {
    args.extend(parts.iter().map(|part| part.to_string()));
}

/// The whole `docker run …` argv for `agent` in `folder` (already normalized, no UNC). The
/// image is checked again here: it lands in the argv right before the command, where a value
/// like `--privileged` would turn into a flag. Each of `access.ports` becomes `-p <spec>`
/// right before the image; `access.socket` mounts the host socket and prepends its init.
pub fn run(
    agent: AgentId,
    folder: &str,
    agent_args: Vec<String>,
    opencode_config: Option<&str>,
    access: HostAccess,
    settings: &AppSettings,
    resolved: &Resolved,
) -> Result<DockerRun, String> {
    let image = settings.docker.images.get(agent);
    settings::validate_image(agent, image)?;
    let pdn = project_dir_name(folder);
    // Trust decisions, project MCP servers and session lists can all be keyed by cwd.
    let workspace = format!("/workspace/{pdn}");
    let managed_claude = agent == AgentId::Claude && !settings.profiles.claude.is_empty();
    let mut init = init_script(agent, access.socket);
    if managed_claude {
        // A custom image can supply credentials even when the host forwards none.
        init.insert_str(
            0,
            "unset ANTHROPIC_API_KEY ANTHROPIC_AUTH_TOKEN CLAUDE_CODE_OAUTH_TOKEN\n",
        );
    }
    let mut env = vec![set_env_base64("TRAYGENT_INIT", &init)];
    let mut fetch = Vec::new();
    let mut cleanup = Vec::new();
    let exe = resolved
        .traygent_exe
        .as_deref()
        .filter(|path| super::is_windows_absolute(path))
        .ok_or(EXE_MISSING)?;
    let (install_dir, _) = exe.rsplit_once(['\\', '/']).expect("absolute executable");
    let resources = format!(r"{install_dir}\docker");
    env.push(format!(
        "if (-not (Test-Path -LiteralPath {} -PathType Leaf)) {{ throw {} }}",
        ps_literal(&format!(r"{resources}\install-gh.sh")),
        ps_literal(FILES_MISSING.get())
    ));
    let mut args = Vec::new();
    push(&mut args, &["run", "--rm", "-it", "--init"]);
    // Root prepares and `runuser` drops to node, neither needs setuid. UNVERIFIED for Claude
    // on a real engine (its installer and auto-update run as node).
    push(&mut args, &["--security-opt", "no-new-privileges"]);
    let name = format!("traygent-{}-{pdn}-{}", agent.id(), resolved.nonce);
    push(&mut args, &["--name", &name]);
    push(&mut args, &["-v", &format!("{folder}:{workspace}")]);
    if access.socket {
        // Read-write: the agent drives the host's daemon (the starter's DOCKER_SOCK_MOUNT).
        push(&mut args, &["-v", &format!("{DOCKER_SOCK}:{DOCKER_SOCK}")]);
    }
    push(&mut args, &["-w", &workspace]);
    push(&mut args, &["-v", &format!("{resources}:/opt/traygent:ro")]);
    let manage_node = if settings.docker.manage_node {
        "1"
    } else {
        "0"
    };
    push(
        &mut args,
        &["-e", &format!("TRAYGENT_MANAGE_NODE={manage_node}")],
    );
    match agent {
        AgentId::Claude => {
            let home = resolved.docker_home.as_ref().ok_or(CLAUDE_HOME_MISSING)?;
            let source = ps_literal(&home.directory);
            let standard = ps_literal(home.shared_from.as_ref().unwrap_or(&home.directory));
            // DeleteOnClose releases even when the terminal is killed during docker run.
            fetch.push("$tgHookMount=@(); $tgHookFile=[IO.Path]::Combine([IO.Path]::GetTempPath(),('traygent-hooks-'+[guid]::NewGuid().ToString('N')+'.json')); \
                $tgHookLease=[IO.FileStream]::new($tgHookFile,[IO.FileMode]::CreateNew,[IO.FileAccess]::ReadWrite,([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete),4096,[IO.FileOptions]::DeleteOnClose)".into());
            fetch.push(format!(
                "$env:{LANG_VAR}='{}'; $env:TRAYGENT_HOOK_NODES=(& {} '--docker-claude-hooks' {source} {standard} {} {} $tgHookFile '{manage_node}' | Out-String).Trim(); \
                 if ($LASTEXITCODE -eq 2) {{ Write-Warning {} }} \
                 elseif ($LASTEXITCODE -ne 0) {{ throw {} }}; \
                 if ($tgHookLease.Length) {{ $tgHookMount=@('-v',($tgHookFile+':/home/node/.claude/settings.json:ro')) }}",
                crate::i18n::current().id(),
                ps_literal(exe), ps_literal(folder), ps_literal(&workspace),
                ps_literal(HOOKS_UNCHANGED.get()), ps_literal(HOOKS_FAILED.get())
            ));
            cleanup.push("if ($tgHookLease) { $tgHookLease.Dispose() }".into());
            push(&mut args, &["-e", "TRAYGENT_HOOK_NODES"]);
            push(
                &mut args,
                &["-v", &format!("{}:/home/node/.claude:rw", home.directory)],
            );
            if let Some(state) = &home.claude_state {
                push(
                    &mut args,
                    &["-v", &format!("{state}:/home/node/.claude/.claude.json:rw")],
                );
            }
            push(
                &mut args,
                &["-v", &format!("{CLAUDE_TOOLS}:/home/node/.local")],
            );
            push(&mut args, &["-e", "HOME=/home/node"]);
            push(&mut args, &["-e", "CLAUDE_CONFIG_DIR=/home/node/.claude"]);
            if !managed_claude {
                push(
                    &mut args,
                    &["-e", "ANTHROPIC_API_KEY", "-e", "CLAUDE_CODE_OAUTH_TOKEN"],
                );
            }
            push(&mut args, &["-e", CONTAINER_PATH]);
            // Keep the per-folder transcript directory stable across launches.
            // No CLAUDE_CODE_TRUST_WORKSPACE (the starter sets it): the trust prompt comes once
            // per folder, and skipping it would let a repo's hooks run unasked.
            push(
                &mut args,
                &["-e", &format!("CLAUDE_CODE_PROJECT_DIR_NAME={pdn}")],
            );
            // Claude Code would replace the tab title with its own (escape sequences pass
            // through `-it`).
            push(&mut args, &["-e", "CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1"]);
        }
        AgentId::Opencode => {
            push(
                &mut args,
                &["-v", &format!("{OPENCODE_BIN}:/home/node/.opencode")],
            );
            push(
                &mut args,
                &["-v", &format!("{OPENCODE_DATA}:/home/node/.local")],
            );
            push(
                &mut args,
                &[
                    "-v",
                    &format!("{OPENCODE_CONFIG}:/home/node/.config/opencode"),
                ],
            );
            push(&mut args, &["-e", "HOME=/home/node"]);
            if let Some(config) = opencode_config {
                env.push(set_env_base64("OPENCODE_CONFIG_CONTENT", config));
                push(&mut args, &["-e", "OPENCODE_CONFIG_CONTENT"]);
            }
        }
        AgentId::Codex => {
            let home = resolved.docker_home.as_ref().ok_or(CODEX_HOME_MISSING)?;
            push(
                &mut args,
                &["-v", &format!("{CODEX_TOOLS}:/home/node/.local")],
            );
            push(
                &mut args,
                &["-v", &format!("{}:/home/node/.codex:rw", home.directory)],
            );
            push(&mut args, &["-e", "CODEX_HOME=/home/node/.codex"]);
            // Arg0 helpers are executable and require private Unix permissions.
            // A Windows bind cannot supply those or safely share helper cleanup.
            push(
                &mut args,
                &[
                    "--tmpfs",
                    "/home/node/.codex/tmp:rw,exec,nosuid,nodev,mode=0700",
                ],
            );
            // SQLite WAL locks cannot coordinate across the Windows and Linux kernels.
            push(
                &mut args,
                &[
                    "-e",
                    "CODEX_SQLITE_HOME=/home/node/.local/share/traygent-codex/sqlite",
                ],
            );
            push(&mut args, &["-e", "HOME=/home/node", "-e", CONTAINER_PATH]);
            // Name-only: forwarded only when the user's own environment sets it.
            push(&mut args, &["-e", "OPENAI_API_KEY"]);
        }
        AgentId::Antigravity => {
            if let Some(home) = &resolved.docker_home {
                fetch.push(antigravity::host_mounts(&home.directory));
            }
            args.extend(antigravity::args(CONTAINER_PATH));
        }
    }
    // Without these `git commit` has no identity and git refuses the bind mount ("dubious
    // ownership", uid mismatch).
    let count = if settings.docker.gh_token { "4" } else { "2" };
    push(&mut args, &["-e", &format!("GIT_CONFIG_COUNT={count}")]);
    push(
        &mut args,
        &[
            "-e",
            "GIT_CONFIG_KEY_0=safe.directory",
            "-e",
            "GIT_CONFIG_VALUE_0=*",
        ],
    );
    push(
        &mut args,
        &[
            "-e",
            "GIT_CONFIG_KEY_1=core.autocrlf",
            "-e",
            "GIT_CONFIG_VALUE_1=input",
        ],
    );
    if settings.docker.gh_token {
        use crate::github::docker::{HELPER_ARG, NO_ACCOUNT, UNAVAILABLE};
        let id = resolved
            .github_account_id
            .filter(|id| *id != 0)
            .ok_or(NO_ACCOUNT)?;
        // The explicit pipeline makes PowerShell 5.1 redirect stdout and wait for a
        // GUI-subsystem executable. A plain assignment would detach it without a pipe.
        fetch.push(format!(
            "$env:GH_TOKEN=(& {} {} '{}' 2>$null | Out-String).Trim()",
            ps_literal(exe),
            ps_literal(HELPER_ARG),
            id
        ));
        fetch.push(format!("if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($env:GH_TOKEN)) {{ throw {} }}", ps_literal(UNAVAILABLE.get())));
        push(
            &mut args,
            &[
                "-e",
                "GIT_CONFIG_KEY_2=credential.https://github.com.helper",
                "-e",
                "GIT_CONFIG_VALUE_2=",
                "-e",
                "GIT_CONFIG_KEY_3=credential.https://github.com.helper",
                "-e",
                &format!("GIT_CONFIG_VALUE_3={GIT_HELPER}"),
                "-e",
                "GH_TOKEN",
            ],
        );
        cleanup.insert(
            0,
            "[Environment]::SetEnvironmentVariable('GH_TOKEN', $null)".to_string(),
        );
    }
    // A missing source would make Docker create a directory there (EISDIR class).
    if let Some(gitconfig) = &resolved.gitconfig {
        push(
            &mut args,
            &["-v", &format!("{gitconfig}:/home/node/.gitconfig:ro")],
        );
    }
    push(
        &mut args,
        &[
            "-e",
            "TRAYGENT_INIT",
            "-e",
            "TERM=xterm-256color",
            "-e",
            "COLORTERM=truecolor",
        ],
    );
    for port in access.ports {
        push(&mut args, &["-p", port]);
    }
    push(&mut args, &[image.as_str()]);
    push(&mut args, &["bash", "-c", LOADER, "traygent"]);
    args.extend(agent_args);
    Ok(DockerRun {
        env,
        fetch,
        args,
        cleanup,
    })
}

#[cfg(test)]
mod tests;
