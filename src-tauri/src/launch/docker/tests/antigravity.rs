//! The Antigravity CLI in Docker (#143): own volumes, selective RO host overlays,
//! copy/paste sign-in, automatic workspace trust, vendor installer.
use super::*;

#[test]
fn antigravity_installs_into_its_tools_volume_checks_login_trusts_cwd_and_ends_in_the_cli() {
    let init = init_script(AgentId::Antigravity, false);
    assert!(!init.contains('\r'));
    assert!(init.ends_with(
        "exec runuser -u node -- env PATH=\"$agent_path\" /home/node/.local/bin/agy \"$@\"\n"
    ));
    assert!(init.contains(
        "mkdir -p /home/node/.local/bin /home/node/.gemini/antigravity-cli /home/node/.gemini/config\n"
    ));
    // RO overlay mounts inside /home/node/.gemini make `chown -R` exit non-zero; `|| true` is required.
    assert!(init
        .contains("chown -R node:node /home/node/.local /home/node/.gemini 2>/dev/null || true\n"));
    let (before, after_install) = init
        .split_once(
            "bash -c 'curl -fsSL https://antigravity.google/cli/install.sh | bash' 9>&- || exit 1",
        )
        .unwrap();
    // Probed as the session user first; the install only runs when the CLI does not start.
    assert!(before.contains("as_agy() { runuser -u node -- /home/node/.local/bin/agy \"$@\"; }"));
    assert!(before.contains("cli=/home/node/.local/bin/agy\nruns() { "));
    assert!(before.contains("\nruns || (\n"));
    assert!(before.contains(
        "echo '[traygent] Installiere die Antigravity CLI ins Volume traygent-antigravity-tools ...'"
    ));
    let (after_verify, after_login) = after_install
        .split_once(
            "if ! as_agy login --status >/dev/null 2>&1; then as_agy login --no-browser || exit 1; fi\n",
        )
        .unwrap();
    assert!(after_verify.contains(
        "runs || { echo 'FEHLER: Antigravity CLI Installation fehlgeschlagen'; exit 1; }"
    ));
    // Automatic folder trust runs atomically as node after login and before exec.
    assert!(after_login.contains("runuser -u node -- node -e "));
    assert!(after_login.contains("/home/node/.gemini/antigravity-cli/settings.json"));
    assert!(after_login.contains("trustedWorkspaces"));
    assert!(after_login.contains("process.cwd()"));
    assert!(after_login.contains("const tmp=p+\".\"+process.pid+\".tmp\";"));
    assert!(after_login.contains("fs.renameSync(tmp,p);"));
    assert!(after_login.contains("|| true\nexec runuser"));
    assert!(!init.contains("rm -rf"));
    assert_eq!(
        tools_volume(AgentId::Antigravity),
        "traygent-antigravity-tools"
    );
}

#[test]
fn antigravity_keeps_its_own_sign_in_in_a_volume_and_signs_in_by_code() {
    let mut req = request(AgentId::Antigravity, EnvId::Docker, r"C:\Code\RepoWatch");
    req.options.permission = PermissionId::Auto;
    req.options.model = "gemini-4-neon-xhigh".into();
    req.session = SessionMode::Continue;
    let mut settings = console();
    settings.docker.gh_token = true;
    let mut res = resolved(None);
    res.docker_home = None;
    let text = script(&plan(&req, &settings, &res).unwrap());
    let init = env_value(&text, "TRAYGENT_INIT").unwrap();
    assert_eq!(init, init_script(AgentId::Antigravity, false));
    assert!(!text.contains("$tgAgyMounts"));
    assert!(!text.contains("@tgAgyMounts"));
    let args = docker_args(&text);
    let joined = args.join(" ");
    assert!(joined.starts_with(
        "run --rm -it --init --security-opt no-new-privileges --name traygent-antigravity-repowatch-7a494d81-"
    ));
    assert!(joined.contains(
        r"-v C:\Code\RepoWatch:/workspace/repowatch-7a494d81 -w /workspace/repowatch-7a494d81"
    ));
    assert!(joined.contains(
        "-v traygent-antigravity-tools:/home/node/.local -v traygent-antigravity-config:/home/node/.gemini -e HOME=/home/node"
    ));
    // One argv element with spaces, no quote: a fixed, non-secret value.
    assert!(args.contains(&"SSH_CONNECTION=traygent 0 localhost 0".to_string()));
    // Never the host's `~/.gemini` or another agent's home.
    assert!(!joined.contains(r"\.gemini"));
    assert!(!joined.contains("Agent Home"));
    // The common env and the selected account's token, as for every agent.
    for common in [
        "-e GIT_CONFIG_COUNT=4",
        "-e GH_TOKEN",
        "-e TRAYGENT_INIT -e TERM=xterm-256color -e COLORTERM=truecolor",
    ] {
        assert!(joined.contains(common), "{common}");
    }
    assert!(joined.ends_with(
        "node:22-trixie bash -c printenv TRAYGENT_INIT >/tmp/traygent-init.sh && . /tmp/traygent-init.sh traygent --continue --mode accept-edits --model gemini-4-neon-xhigh"
    ));
    for arg in &args {
        assert!(!arg.is_empty() && !arg.contains('"'), "{arg}");
    }
}

#[test]
fn antigravity_selectively_mounts_host_gemini_md_and_skills_read_only() {
    let req = request(AgentId::Antigravity, EnvId::Docker, r"C:\Code\RepoWatch");
    let mut res = resolved(None);
    res.docker_home = Some(AgentHome {
        directory: r"C:\Users\Max's\.gemini".into(),
        claude_state: None,
        shared_from: None,
        optional_ro: true,
    });
    let launch_plan = plan(&req, &console(), &res).unwrap();
    let text = script(&launch_plan);

    // ADR-0003: no double quotes anywhere in PowerShell script or native argv.
    assert!(!text.contains('"'), "{text}");
    for arg in &launch_plan.args {
        assert!(!arg.is_empty() && !arg.contains('"'), "{arg}");
    }

    // Selective RO checks with parent & leaf ReparsePoint guards and properly escaped apostrophe.
    assert!(text.contains("$tgAgyMounts=@(); "));
    assert!(text.contains(
        r"$tgAgyBase=Get-Item -Force -LiteralPath 'C:\Users\Max''s\.gemini' -ErrorAction SilentlyContinue; if ($tgAgyBase -and $tgAgyBase.PSIsContainer -and -not ($tgAgyBase.Attributes -band [IO.FileAttributes]::ReparsePoint))"
    ));
    assert!(text.contains(
        r"$tgAgyFile=Get-Item -Force -LiteralPath 'C:\Users\Max''s\.gemini\GEMINI.md' -ErrorAction SilentlyContinue"
    ));
    assert!(text.contains(
        r"if ($tgAgyFile -and -not $tgAgyFile.PSIsContainer -and -not ($tgAgyFile.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $tgAgyMounts+=@('-v','C:\Users\Max''s\.gemini\GEMINI.md:/home/node/.gemini/GEMINI.md:ro') }"
    ));
    assert!(text.contains(
        r"$tgAgyCfg=Get-Item -Force -LiteralPath 'C:\Users\Max''s\.gemini\config' -ErrorAction SilentlyContinue; if ($tgAgyCfg -and $tgAgyCfg.PSIsContainer -and -not ($tgAgyCfg.Attributes -band [IO.FileAttributes]::ReparsePoint))"
    ));
    assert!(text.contains(
        r"$tgAgySkills=Get-Item -Force -LiteralPath 'C:\Users\Max''s\.gemini\config\skills' -ErrorAction SilentlyContinue"
    ));
    assert!(text.contains(
        r"if ($tgAgySkills -and $tgAgySkills.PSIsContainer -and -not ($tgAgySkills.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $tgAgyMounts+=@('-v','C:\Users\Max''s\.gemini\config\skills:/home/node/.gemini/config/skills:ro') }"
    ));

    // Spliced right after `run` in the docker invocation.
    assert!(text.contains(&format!("& '{DOCKER}' 'run' @tgAgyMounts '--rm'")));

    // Never mounts the whole `.gemini` dir, MCP config, or SQLite files.
    assert!(!text.contains("mcp_config.json"));
    assert!(!text.contains(".sqlite"));
    assert!(!text.contains(r"\.gemini:/home/node/.gemini"));
}
