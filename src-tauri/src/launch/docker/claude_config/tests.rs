//! The private CLI as a whole; each part has its own file. Synthetic data only.
use super::*;
use crate::testing::TempDir;
use serde_json::{json, Value};

mod hooks;
mod mcp;
mod paths;
mod plugins;

const STANDARD: &str = r"C:\Users\max\.claude";
const TEAM: &str = r"C:\Users\max\.claude-team";
const WORKSPACE: &str = r"D:\Repos\Shop";
const LINUX: &str = "/workspace/shop-1234abcd";
const PINNED: &str = "C:/Users/max/AppData/Local/nvm/v24.21.0/node.exe";

fn team() -> Roots {
    Roots::new(TEAM, STANDARD, WORKSPACE, LINUX).unwrap()
}

fn standard() -> Roots {
    Roots::new(STANDARD, STANDARD, WORKSPACE, LINUX).unwrap()
}

/// `team` with one folder of the Standard home it can mount.
fn team_with(folder: &str) -> Roots {
    let mut roots = team();
    roots.folders = vec![folder.into()];
    roots
}

fn team_with_mcp() -> Roots {
    team_with("mcp")
}

/// `team` beside a Standard home on disk that holds `files`.
fn team_beside(standard: &Path, files: &[&str]) -> Roots {
    for file in files {
        let file = standard.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "").unwrap();
    }
    team().with_folders_of(standard)
}

/// A profile, a Standard home and a workspace on disk below a temp dir.
struct World(TempDir);

impl World {
    fn new(name: &str) -> Self {
        let world = Self(TempDir::new(name));
        std::fs::create_dir(world.path("plugins")).unwrap();
        std::fs::create_dir_all(world.path("workspace/.claude")).unwrap();
        world
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0 .0.join(name)
    }

    fn write(&self, name: &str, value: &Value) {
        std::fs::write(self.path(name), serde_json::to_vec(value).unwrap()).unwrap();
    }

    fn text(&self, name: &str) -> String {
        std::fs::read_to_string(self.path(name)).unwrap()
    }

    fn json(&self, name: &str) -> Value {
        serde_json::from_str(&self.text(name)).unwrap()
    }

    fn job(&self) -> Job {
        Job {
            settings: self.path("settings.json"),
            plugins: self.path("plugins"),
            state: self.path(".claude.json"),
            settings_out: self.path("settings.out"),
            mcp_out: self.path("mcp.out"),
            workspace: self.path("workspace"),
            roots: team_beside(
                &self.path("standard"),
                &["mcp/stop.mjs", "mcp/notes/server.mjs"],
            ),
            mise: true,
            with_mcp: true,
            with_plugins: true,
            chrome: None,
        }
    }

    /// The lines of stdout and what was left as it is.
    fn run(&self) -> (String, Vec<String>) {
        let mut stdout = Vec::new();
        let left = self.job().run(&mut stdout).unwrap();
        (String::from_utf8(stdout).unwrap(), left)
    }

    /// A hook, an MCP server and a local plugin that each need something in the container.
    fn filled(name: &str) -> Self {
        let world = Self::new(name);
        world.write("settings.json", &json!({
            "hooks": { "Stop": [{ "hooks": [{
                "type": "command", "command": "node", "args": [format!(r"{STANDARD}\mcp\stop.mjs")]
            }] }] },
            "enabledPlugins": { "bar@local": true },
            "extraKnownMarketplaces": { "local": { "source": { "source": "directory", "path": r"D:\Market" } } }
        }));
        world.write(
            ".claude.json",
            &json!({
                "numStartups": 3,
                "mcpServers": { "notes": {
                    "command": PINNED,
                    "args": [format!(r"{STANDARD}\mcp\notes\server.mjs")],
                    "env": { "TOKEN": "SECRET-MARKER" }
                } }
            }),
        );
        let copy = r"plugins/cache/local/bar/1.0.0";
        std::fs::create_dir_all(world.path(copy)).unwrap();
        let path = format!(r"{STANDARD}\{}", copy.replace('/', r"\"));
        world.write(
            "plugins/installed_plugins.json",
            &json!({
                "version": 2,
                "plugins": { "bar@local": [{ "scope": "user", "installPath": path }] }
            }),
        );
        world
    }
}

const PLUGIN_LINE: &str = "plugin /home/node/.claude/plugins/cache/local/bar/1.0.0\n";

#[test]
fn every_part_reaches_its_output_and_the_windows_files_keep_their_paths() {
    let world = World::filled("claude-config");
    let settings = world.text("settings.json");
    let registry = world.text("plugins/installed_plugins.json");
    let (stdout, left) = world.run();
    assert_eq!(left, Vec::<String>::new());
    assert_eq!(stdout, format!("nodes 24.21.0\nmount mcp\n{PLUGIN_LINE}"));
    let hook = &world.json("settings.out")["hooks"]["Stop"][0]["hooks"][0];
    assert_eq!(
        hook["args"],
        json!(["/home/node/.claude-standard/mcp/stop.mjs"])
    );
    assert_eq!(
        world.json("mcp.out"),
        json!({ "mcpServers": { "notes": {
            "command": "/opt/traygent/node-hook",
            "args": ["24.21.0", "/home/node/.claude-standard/mcp/notes/server.mjs"],
            "env": { "TOKEN": "SECRET-MARKER" }
        } } })
    );
    assert_eq!(world.text("settings.json"), settings);
    assert_eq!(world.text("plugins/installed_plugins.json"), registry);
    // Only the trust entry is new.
    let state = world.json(".claude.json");
    assert_eq!(state["mcpServers"]["notes"]["command"], PINNED);
    assert_eq!(
        state["projects"],
        json!({ LINUX: { "hasTrustDialogAccepted": true } })
    );
}

#[test]
fn the_folders_own_servers_and_plugin_switches_win() {
    let world = World::filled("claude-config-project");
    world.write(
        "workspace/.mcp.json",
        &json!({ "mcpServers": { "notes": {} } }),
    );
    world.write(
        "workspace/.claude/settings.json",
        &json!({ "enabledPlugins": { "bar@local": false } }),
    );
    std::fs::write(world.path("mcp.out"), "").unwrap();
    let (stdout, left) = world.run();
    assert_eq!(left, Vec::<String>::new());
    // Neither the server's pin nor the plugin; the mount is the hook's.
    assert_eq!(stdout, "nodes \nmount mcp\n");
    assert_eq!(world.text("mcp.out"), "");
}

#[test]
fn a_path_in_a_folder_that_another_entry_brings_leads_there() {
    let world = World::filled("claude-config-shared-folder");
    let args = [
        format!(r"{TEAM}\guard.mjs"),
        format!(r"{STANDARD}\mcp\notes\config.json"),
    ];
    let hook = json!({ "type": "command", "command": "node", "args": args });
    let settings = json!({ "hooks": { "Stop": [{ "hooks": [hook] }] } });
    world.write("settings.json", &settings);
    let config = |job: Job| {
        job.run(&mut Vec::new()).unwrap();
        let hook = &world.json("settings.out")["hooks"]["Stop"][0]["hooks"][0];
        hook["args"][1].clone()
    };
    // Only the server names a script there, and it comes after the hooks.
    let shared = "/home/node/.claude-standard/mcp/notes/config.json";
    assert_eq!(config(world.job()), shared);
    let without_server = Job {
        with_mcp: false,
        ..world.job()
    };
    let own = "/home/node/.claude/mcp/notes/config.json";
    assert_eq!(config(without_server), own);
}

#[test]
fn what_the_users_arguments_rule_out_is_left_out_with_all_it_needs() {
    let world = World::filled("claude-config-left-out");
    std::fs::write(world.path("mcp.out"), "").unwrap();
    let mut job = world.job();
    (job.with_mcp, job.with_plugins) = (false, false);
    let mut stdout = Vec::new();
    assert_eq!(job.run(&mut stdout), Ok(Vec::new()));
    assert_eq!(stdout, b"nodes \nmount mcp\n");
    assert_eq!(world.text("mcp.out"), "");

    let left_out = |args: &[&str]| {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        super::left_out(&args)
    };
    for args in [
        &["--verbose"][..],
        &["--mcp-config", "x.json"],
        &["--setting-sources", "project, user"],
        &["--setting-sources=user"],
        &["--setting-sources=project", "--setting-sources", "user"],
        &["--setting-sources-other=project"],
        &["--", "--bare", "--strict-mcp-config"],
    ] {
        assert!(left_out(args).is_empty(), "{args:?}");
    }
    assert_eq!(left_out(&["--strict-mcp-config"]), [NO_MCP]);
    for args in [
        &["--restricted"][..],
        &["--plugin-dir", "/workspace/own"],
        &["--plugin-dir=/workspace/own"],
        &["--plugin-url", "https://example.com/own.zip"],
    ] {
        assert_eq!(left_out(args), [NO_PLUGINS], "{args:?}");
    }
    assert!(left_out(&["--plugin-directory"]).is_empty());
    for args in [
        &["--bare"][..],
        &["--strict-mcp-config", "--bare"],
        &["--setting-sources", "project,local"],
        &["--setting-sources=project"],
        &["--setting-sources="],
        &["--setting-sources"],
        &["--setting-sources=user", "--setting-sources=local"],
    ] {
        assert_eq!(left_out(args), [NO_MCP, NO_PLUGINS], "{args:?}");
    }
}

#[test]
fn an_unreadable_file_stops_only_its_own_part() {
    let trusted = |world: &World| {
        world.json(".claude.json")["projects"][LINUX]["hasTrustDialogAccepted"] == json!(true)
    };
    let broken = "{\"k\":\"SECRET-MARKER\"";

    let world = World::filled("claude-config-settings");
    std::fs::write(world.path("settings.json"), broken).unwrap();
    std::fs::write(world.path("settings.out"), "").unwrap();
    let (stdout, left) = world.run();
    assert_eq!(left, [super::hooks::NOT_AN_OBJECT.get()]);
    assert_eq!(stdout, "nodes 24.21.0\nmount mcp\n");
    assert_eq!(world.text("settings.out"), "");
    assert!(world.text("mcp.out").contains("notes") && trusted(&world));

    let world = World::filled("claude-config-registry");
    std::fs::write(world.path("plugins/installed_plugins.json"), broken).unwrap();
    let (stdout, left) = world.run();
    assert_eq!(left, [super::plugins::UNREADABLE.get()]);
    assert_eq!(stdout, "nodes 24.21.0\nmount mcp\n");
    assert!(world.text("settings.out").contains("stop.mjs") && trusted(&world));

    let world = World::filled("claude-config-state");
    std::fs::write(world.path(".claude.json"), broken).unwrap();
    let (stdout, left) = world.run();
    assert_eq!(left[0], super::mcp::UNREADABLE.get());
    assert_eq!(
        left[1],
        "Claude Code wird fragen, ob du diesem Ordner vertraust. \
         .claude.json: ist kein lesbares JSON und bleibt unverändert"
    );
    assert_eq!(left.len(), 2);
    assert_eq!(stdout, format!("nodes \nmount mcp\n{PLUGIN_LINE}"));
    assert_eq!(world.text(".claude.json"), broken);
}

#[test]
fn a_failed_output_stops_the_start_and_trusts_nothing() {
    let world = World::filled("claude-config-output");
    let state = world.text(".claude.json");
    for output in [".claude.json", "settings.json"] {
        let mut job = world.job();
        job.mcp_out = world.path(output);
        assert_eq!(job.run(&mut Vec::new()), Err(SAME_FILE.into()));
    }
    let mut job = world.job();
    job.mcp_out = world.path("missing/mcp.out");
    assert_eq!(job.run(&mut Vec::new()), Err(WRITE_FAILED.into()));
    // A closed pipe.
    let mut full: &mut [u8] = &mut [];
    assert_eq!(world.job().run(&mut full), Err(WRITE_FAILED.into()));
    assert_eq!(world.text(".claude.json"), state);
}

fn cli(args: &[&str]) -> (Option<i32>, String, String) {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = handle(args.iter().map(OsString::from), &mut stdout, &mut stderr);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (code, text(stdout), text(stderr))
}

#[test]
fn the_cli_answers_only_its_own_flag_and_reports_errors_in_german() {
    let none = (None, String::new(), String::new());
    assert_eq!(cli(&[]), none);
    assert_eq!(cli(&["--other", "x"]), none);
    let failed = |line: &str| (Some(1), String::new(), format!("{line}\n"));
    let args = [
        CLI_ARG, TEAM, STANDARD, "state", WORKSPACE, LINUX, "out", "mcp", "1",
    ];
    assert_eq!(cli(&args[..1]), failed(USAGE.get()));
    assert_eq!(cli(&args[..8]), failed(USAGE.get()));
    assert_eq!(cli(&[&args[..], &["x"]].concat()), failed(USAGE.get()));
    assert_eq!(cli(&[&args[..8], &["2"]].concat()), failed(USAGE.get()));
    let mut bad_root = args;
    bad_root[1] = "x";
    assert_eq!(cli(&bad_root), failed("Ungültiger Claude-Profilordner."));
}

#[test]
fn the_cli_ends_with_2_when_something_was_left_as_it_is() {
    let world = World::new("claude-config-cli");
    let path = |name: &str| world.path(name).to_str().unwrap().to_string();
    let (state, out, mcp) = (path(".claude.json"), path("settings.out"), path("mcp.out"));
    std::fs::write(&out, "stale").unwrap();
    // No settings and no state file: nothing to project, and the state file is created.
    let selected = r"C:\traygent-test-missing-profile-6d1f\.claude-team";
    let args = [
        CLI_ARG, selected, STANDARD, &state, WORKSPACE, LINUX, &out, &mcp, "1",
    ];
    assert_eq!(cli(&args), (Some(0), "nodes \n".into(), String::new()));
    assert_eq!(
        (world.text("settings.out"), world.text("mcp.out")),
        Default::default()
    );
    assert_eq!(
        world.json(".claude.json")["projects"][LINUX]["hasTrustDialogAccepted"],
        true
    );

    std::fs::write(&state, r#"{"projects":null,"k":"SECRET-MARKER"}"#).unwrap();
    let (code, stdout, stderr) = cli(&args);
    assert_eq!((code, stdout.as_str()), (Some(2), "nodes \n"));
    assert_eq!(stderr.lines().count(), 1);
    assert!(stderr.contains("„projects“ ist kein Objekt") && !stderr.contains("SECRET"));
}

#[test]
fn the_cli_adds_chrome_only_with_mcp_servers() {
    let world = World::new("claude-config-chrome");
    let path = |name: &str| world.path(name).to_str().unwrap().to_string();
    let (state, out, mcp) = (path(".claude.json"), path("settings.out"), path("mcp.out"));
    let selected = r"C:\traygent-test-missing-profile-6d1f\.claude-team";
    let args = [
        CLI_ARG, selected, STANDARD, &state, WORKSPACE, LINUX, &out, &mcp, "1",
    ];
    let chrome = "--chrome=54321:0123456789abcdef0123456789abcdef";
    let run = |more: &[&str]| {
        std::fs::write(&mcp, "").unwrap();
        let answer = cli(&[&args[..], more].concat());
        assert_eq!(answer, (Some(0), "nodes \n".into(), String::new()));
        world.text("mcp.out")
    };
    assert!(run(&[chrome]).contains("TRAYGENT_CHROME_PORT"));
    assert!(run(&[NO_PLUGINS, chrome]).contains("TRAYGENT_CHROME_PORT"));
    assert_eq!(run(&[]), "");
    assert_eq!(run(&[NO_MCP, chrome]), "");
    // The ticket reaches the container only through that file.
    assert!(!world.text(".claude.json").contains("0123456789abcdef"));
    for bad in ["--chrome=1", "--chrome=0:0123456789abcdef0123456789abcdef"] {
        let (code, _, stderr) = cli(&[&args[..], &[bad]].concat());
        assert_eq!((code, stderr), (Some(1), format!("{}\n", USAGE.get())));
    }
}

/// The real Windows paths: a named profile with its own state file beside a Standard home.
#[cfg(windows)]
#[test]
fn the_cli_prepares_a_real_profile_on_windows() {
    let world = World::new("claude-config-windows");
    let path = |name: &str| world.path(name).to_str().unwrap().to_string();
    let (standard, team) = (path(".claude"), path(".claude-team"));
    std::fs::create_dir_all(world.path(".claude/Mcp")).unwrap();
    std::fs::write(world.path(".claude/Mcp/server.mjs"), "").unwrap();
    std::fs::create_dir_all(world.path(".claude-team/plugins/cache/local/bar/1.0.0")).unwrap();
    let hook =
        json!({ "type": "command", "command": PINNED, "args": [format!(r"{team}\hooks\a.mjs")] });
    world.write(".claude-team/settings.json", &json!({
        "hooks": { "Stop": [{ "hooks": [hook] }] },
        "enabledPlugins": { "bar@local": true },
        "extraKnownMarketplaces": { "local": { "source": { "source": "directory", "path": standard } } }
    }));
    world.write(
        ".claude-team/plugins/installed_plugins.json",
        &json!({ "plugins": { "bar@local": [
        { "scope": "user", "installPath": format!(r"{team}\plugins\cache\local\bar\1.0.0") }
    ] } }),
    );
    let server = json!({ "command": "node", "args": [format!(r"{standard}\mcp\server.mjs")] });
    world.write(
        ".claude-team/.claude.json",
        &json!({ "mcpServers": { "notes": server } }),
    );
    let (state, out, mcp) = (
        path(r".claude-team\.claude.json"),
        path("s.out"),
        path("m.out"),
    );
    let args = [
        CLI_ARG, &team, &standard, &state, WORKSPACE, LINUX, &out, &mcp, "1",
    ];
    let lines = format!("nodes 24.21.0\nmount Mcp\n{PLUGIN_LINE}");
    assert_eq!(cli(&args), (Some(0), lines, String::new()));
    assert!(world
        .text("s.out")
        .contains("/home/node/.claude/hooks/a.mjs"));
    assert!(world
        .text("m.out")
        .contains("/home/node/.claude-standard/Mcp/server.mjs"));
    std::fs::write(world.path(".claude-team/settings.json"), "{").unwrap();
    assert_eq!(cli(&args).0, Some(2));
}
