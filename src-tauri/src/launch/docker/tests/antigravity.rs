//! The Antigravity CLI in Docker (#143): own volumes, copy/paste sign-in, vendor installer.
use super::*;

#[test]
fn antigravity_installs_into_its_tools_volume_and_ends_in_the_cli() {
    let init = init_script(AgentId::Antigravity, false);
    assert!(!init.contains('\r'));
    assert!(init.ends_with(
        "exec runuser -u node -- env PATH=\"$agent_path\" /home/node/.local/bin/agy \"$@\"\n"
    ));
    assert!(init.contains("mkdir -p /home/node/.local/bin /home/node/.gemini\n"));
    assert!(init.contains("chown -R node:node /home/node/.local /home/node/.gemini 2>/dev/null\n"));
    let (before, after) = init
        .split_once(
            "bash -c 'curl -fsSL https://antigravity.google/cli/install.sh | bash' || exit 1",
        )
        .unwrap();
    // Probed as the session user first; the install only runs when the CLI does not start.
    assert!(before.contains("as_agy() { runuser -u node -- /home/node/.local/bin/agy \"$@\"; }"));
    assert!(before.contains("if ! as_agy --version >/dev/null 2>&1; then"));
    assert!(before.contains(
        "echo '[traygent] Installiere die Antigravity CLI ins Volume traygent-antigravity-tools ...'"
    ));
    assert!(after.contains(
        "as_agy --version >/dev/null 2>&1 || { echo 'FEHLER: Antigravity CLI Installation fehlgeschlagen'; exit 1; }"
    ));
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
    let text = script(&plan(&req, &settings, &resolved(None)).unwrap());
    let init = env_value(&text, "TRAYGENT_INIT").unwrap();
    assert_eq!(init, init_script(AgentId::Antigravity, false));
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
