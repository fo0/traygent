//! How a Claude start prepares and uses the host configuration (#234).
use super::*;

/// The statements of a Claude start's `try` before `docker run`, and the call itself.
fn claude_start(found: &crate::launch::Resolved, settings: &AppSettings) -> (String, String) {
    claude_start_with(found, settings, "--verbose")
}

fn claude_start_with(
    found: &crate::launch::Resolved,
    settings: &AppSettings,
    extra: &str,
) -> (String, String) {
    let mut req = request(AgentId::Claude, EnvId::Docker, r"C:\Code\RepoWatch");
    req.options.extra_args = extra.into();
    if found.profile_dir.is_some() {
        req.profile = Some("team".into());
    }
    let text = script(&plan(&req, settings, found).unwrap());
    let (_, rest) = text.split_once("; try { ").unwrap();
    let (call, _) = rest.split_once("; $tgCode=$LASTEXITCODE").unwrap();
    let (before, call) = call.split_once(&format!("& '{DOCKER}' ")).unwrap();
    (before.into(), call.into())
}

/// A named profile of a user whose name holds an apostrophe.
fn named() -> (crate::launch::Resolved, AppSettings) {
    let mut found = resolved(None);
    let home = found.docker_home.as_mut().unwrap();
    home.directory = r"C:\Users\Max O'Neil\.claude-team".into();
    home.claude_state = None;
    home.shared_from = Some(r"C:\Users\Max O'Neil\.claude".into());
    found.profile_dir = Some(home.directory.clone());
    let mut settings = console();
    settings.profiles.claude = vec![crate::models::AgentProfile {
        id: "team".into(),
        label: "Team".into(),
        icon: None,
    }];
    (found, settings)
}

const EXE: &str = r"(& 'C:\Program Files\Traygent\traygent.exe' '--docker-claude-config' ";
const FOLDERS: &str = r"'C:\Code\RepoWatch' '/workspace/repowatch-7a494d81' $tgHookLease.Name $tgMcpLease.Name '1' | Out-String)";

#[test]
fn the_configuration_is_prepared_from_the_selected_home_and_its_state_file() {
    let (before, _) = claude_start(&resolved(None), &console());
    let homes = r"'C:\Agent Home' 'C:\Agent Home' 'C:\Users\Max\.claude.json' ";
    assert!(
        before.contains(&format!("{EXE}{homes}{FOLDERS}")),
        "{before}"
    );
    let (found, settings) = named();
    let (before, _) = claude_start(&found, &settings);
    let homes = r"'C:\Users\Max O''Neil\.claude-team' 'C:\Users\Max O''Neil\.claude' 'C:\Users\Max O''Neil\.claude-team\.claude.json' ";
    assert!(
        before.contains(&format!("{EXE}{homes}{FOLDERS}")),
        "{before}"
    );
    assert!(before.contains(r"$tgHookMount+='-v',('C:\Users\Max O''Neil\.claude\'+$v+':/home/node/.claude-standard/'+$v+':rw')"));
    assert!(!before.contains('"'));
}

#[test]
fn the_output_becomes_mounts_and_arguments_before_those_of_the_user() {
    let (before, call) = claude_start(&resolved(None), &console());
    let at = |needle: &str| {
        before
            .find(needle)
            .unwrap_or_else(|| panic!("{needle}: {before}"))
    };
    let order = [
        "$tgHookLease=& $tgLease; $tgMcpLease=& $tgLease; ",
        "if ($LASTEXITCODE -eq 2) { Write-Warning ",
        "elseif ($LASTEXITCODE -ne 0) { throw ",
        "$tgHookMount=@(); $tgClaudeArgs=@(); foreach ($l in ($tgConfig -split '\\r?\\n')) { $k,$v=$l -split ' ',2; switch ($k) { ",
        "'nodes' { $env:TRAYGENT_HOOK_NODES=$v } ",
        "'plugin' { $tgClaudeArgs+='--plugin-dir',$v } } }; ",
        "if ($tgHookLease.Length) { $tgHookMount+='-v',($tgHookLease.Name+':/home/node/.claude/settings.json:ro') }; ",
        "if ($tgMcpLease.Length) { $tgHookMount+='-v',($tgMcpLease.Name+':/etc/traygent/mcp.json:ro'); $tgClaudeArgs+='--mcp-config=/etc/traygent/mcp.json' }",
    ]
    .map(at);
    assert!(order.is_sorted(), "{order:?}");
    assert_eq!(before.matches("[IO.FileOptions]::DeleteOnClose").count(), 1);
    assert!(call.starts_with("'run' @tgHookMount '--rm' "), "{call}");
    let (docker, agent) = call.split_once(" 'traygent' @tgClaudeArgs '").unwrap();
    assert!(!docker.contains("--verbose"), "{call}");
    assert!(agent.ends_with(" '--verbose'"), "{call}");
}

#[test]
fn the_users_arguments_keep_servers_and_plugins_out() {
    for (extra, flags) in [
        ("--verbose", ""),
        ("--setting-sources user,project", ""),
        ("--strict-mcp-config --mcp-config own.json", " '--no-mcp'"),
        ("--setting-sources=project", " '--no-mcp' '--no-plugins'"),
        ("--setting-sources project", " '--no-mcp' '--no-plugins'"),
        ("--restricted", " '--no-plugins'"),
        ("--plugin-dir own", " '--no-plugins'"),
        ("--bare", " '--no-mcp' '--no-plugins'"),
    ] {
        let (before, _) = claude_start_with(&resolved(None), &console(), extra);
        let end = format!("$tgMcpLease.Name '1'{flags} | Out-String)");
        assert!(before.contains(&end), "{extra}: {before}");
    }
}

fn with_chrome() -> crate::launch::Resolved {
    crate::launch::Resolved {
        chrome: Some(crate::chrome_bridge::Access {
            port: 65535,
            token: "0123456789abcdef0123456789abcdef".into(),
        }),
        ..resolved(None)
    }
}

#[test]
fn only_claude_prepares_a_configuration() {
    for agent in [AgentId::Opencode, AgentId::Codex, AgentId::Antigravity] {
        let req = request(agent, EnvId::Docker, r"C:\Code\RepoWatch");
        let text = script(&plan(&req, &console(), &with_chrome()).unwrap());
        assert!(
            !text.contains("tgLease") && !text.contains("tgClaudeArgs"),
            "{agent:?}"
        );
        assert!(!text.contains("--chrome"), "{agent:?}");
    }
}

/// The ticket goes to Traygent's own CLI, never to `docker run`, whose arguments every
/// process with the Docker socket can read.
#[test]
fn chrome_is_one_short_argument_of_the_configuration() {
    let argument = " '--chrome=65535:0123456789abcdef0123456789abcdef'";
    for (extra, flags) in [("--verbose", ""), ("--strict-mcp-config", " '--no-mcp'")] {
        let (without, call) = claude_start_with(&resolved(None), &console(), extra);
        let (with, same_call) = claude_start_with(&with_chrome(), &console(), extra);
        let end = format!("$tgMcpLease.Name '1'{flags}{argument} | Out-String)");
        assert!(with.contains(&end), "{with}");
        assert_eq!(with.replace(argument, ""), without);
        assert_eq!(call, same_call);
    }
    // The largest start is close to the limit of an encoded command.
    assert!(argument.len() <= 60, "{}", argument.len());
}
