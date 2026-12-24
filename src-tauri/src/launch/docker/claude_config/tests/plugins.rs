//! Plugins of marketplaces that are a folder on Windows.
use super::super::plugins::{dirs, UNREADABLE};
use super::*;

const FOLDER: &str = r"D:\Market";

fn marketplace(source: &str) -> Value {
    json!({ "source": { "source": source, "path": FOLDER } })
}

/// The registry folder with an installed copy of every plugin below `cache/local`.
fn registry(plugins: &[&str]) -> TempDir {
    let temp = TempDir::new("claude-plugins");
    let mut installed = serde_json::Map::new();
    for name in plugins {
        std::fs::create_dir_all(temp.0.join(format!("cache/local/{name}/1.0"))).unwrap();
        let copy = |home: &str| format!(r"{home}\plugins\cache\local\{name}\1.0");
        let copies = json!([
            { "scope": "project", "installPath": r"C:\elsewhere" },
            { "scope": "user", "installPath": copy(STANDARD) }
        ]);
        installed.insert(format!("{name}@local"), copies);
    }
    let installed = json!({ "version": 2, "plugins": installed });
    std::fs::write(temp.0.join("installed_plugins.json"), installed.to_string()).unwrap();
    temp
}

fn found(temp: &TempDir, settings: &Value) -> Result<Vec<String>, String> {
    dirs(settings.to_string().as_bytes(), &temp.0, &temp.0, &team())
}

#[test]
fn an_enabled_plugin_of_a_local_marketplace_loads_from_its_installed_copy() {
    let temp = registry(&["bar", "off", "gone", "bär", "bad"]);
    std::fs::remove_dir(temp.0.join("cache/local/gone/1.0")).unwrap();
    let enabled = json!({
        "bar@local": true, "off@local": false, "gone@local": true, "bär@local": true,
        "bad@local": ["1.0"], "unknown@local": true, "bar@other": true, "noid": true
    });
    let bar = "/home/node/.claude/plugins/cache/local/bar/1.0".to_string();
    for source in ["directory", "file"] {
        let settings = json!({ "enabledPlugins": enabled, "extraKnownMarketplaces": { "local": marketplace(source) } });
        assert_eq!(found(&temp, &settings), Ok(vec![bar.clone()]), "{source}");
    }
    // The registry of known marketplaces goes first.
    let settings = json!({ "enabledPlugins": enabled, "extraKnownMarketplaces": { "local": marketplace("github") } });
    let known = json!({ "local": marketplace("directory") });
    std::fs::write(temp.0.join("known_marketplaces.json"), known.to_string()).unwrap();
    assert_eq!(found(&temp, &settings), Ok(vec![bar]));
}

#[test]
fn a_copy_installed_for_a_project_counts_in_its_workspace_only() {
    let temp = registry(&["bar"]);
    let settings = json!({ "enabledPlugins": { "bar@local": true }, "extraKnownMarketplaces": { "local": marketplace("directory") } });
    let installed = |copy: Value| {
        let copies = json!({ "plugins": { "bar@local": [{ "scope": "user" }, copy] } });
        std::fs::write(temp.0.join("installed_plugins.json"), copies.to_string()).unwrap();
        found(&temp, &settings).unwrap().len()
    };
    let path = format!(r"{STANDARD}\plugins\cache\local\bar\1.0");
    for scope in ["project", "local"] {
        let copy =
            |project: Value| json!({ "scope": scope, "projectPath": project, "installPath": path });
        for here in [WORKSPACE, "d:/repos/shop", LINUX] {
            assert_eq!(installed(copy(json!(here))), 1, "{scope} {here}");
        }
        for elsewhere in [
            json!(r"D:\Repos\Other"),
            json!("/workspace/other"),
            json!(null),
        ] {
            assert_eq!(installed(copy(elsewhere)), 0, "{scope}");
        }
    }
    let managed = json!({ "scope": "managed", "projectPath": WORKSPACE, "installPath": path });
    assert_eq!(installed(managed), 0);
}

#[test]
fn the_projects_settings_switch_a_plugin_off_and_on_again() {
    let temp = registry(&["bar", "baz"]);
    std::fs::create_dir(temp.0.join(".claude")).unwrap();
    let settings = json!({ "enabledPlugins": { "bar@local": true, "baz@local": true }, "extraKnownMarketplaces": { "local": marketplace("directory") } });
    let write = |name: &str, text: &str| {
        std::fs::write(temp.0.join(".claude").join(name), text).unwrap();
    };
    let copy = |name: &str| format!("/home/node/.claude/plugins/cache/local/{name}/1.0");
    let both = || Ok(vec![copy("bar"), copy("baz")]);
    write("settings.json", r#"{"enabledPlugins":{"bar@local":false}}"#);
    assert_eq!(found(&temp, &settings), Ok(vec![copy("baz")]));
    write(
        "settings.local.json",
        r#"{"enabledPlugins":{"bar@local":true}}"#,
    );
    assert_eq!(found(&temp, &settings), both());
    // Only the project turns it on.
    let off = json!({ "enabledPlugins": { "bar@local": false }, "extraKnownMarketplaces": settings["extraKnownMarketplaces"] });
    assert_eq!(found(&temp, &off), Ok(vec![copy("bar")]));
    // A file nobody can read has no say.
    write("settings.local.json", "{");
    assert_eq!(found(&temp, &settings), Ok(vec![copy("baz")]));
    write("settings.json", r#"{"enabledPlugins":["bar@local"]}"#);
    assert_eq!(found(&temp, &settings), both());
}

/// The profiles share the registry, and each start of the CLI, in a container too, notes its
/// own home in it.
#[test]
fn the_copy_counts_whichever_session_noted_it() {
    let temp = registry(&["bar"]);
    let settings = json!({ "enabledPlugins": { "bar@local": true }, "extraKnownMarketplaces": { "local": marketplace("directory") } });
    let windows = |home: &str| format!(r"{home}\Plugins\cache\local\bar\1.0");
    for path in [
        windows(STANDARD),
        windows(TEAM),
        windows(r"c:\Users\max\.claude-other"),
        windows(r"D:\Käse\.claude"),
        "/home/node/.claude/plugins/cache/local/bar/1.0".into(),
    ] {
        let installed =
            json!({ "plugins": { "bar@local": [{ "scope": "user", "installPath": path }] } });
        std::fs::write(temp.0.join("installed_plugins.json"), installed.to_string()).unwrap();
        let bar = "/home/node/.claude/plugins/cache/local/bar/1.0".to_string();
        assert_eq!(found(&temp, &settings), Ok(vec![bar]), "{path}");
    }
}

#[test]
fn other_sources_and_copies_outside_the_registry_stay_untouched() {
    let temp = registry(&["bar"]);
    for source in [
        json!({ "source": "github", "repo": "example/market" }),
        json!({ "source": "git", "url": "https://example.test/market.git" }),
        json!({ "source": "directory", "path": "/srv/market" }),
        json!({ "source": "directory" }),
        json!("directory"),
    ] {
        let settings = json!({ "enabledPlugins": { "bar@local": true }, "extraKnownMarketplaces": { "local": { "source": source } } });
        assert_eq!(found(&temp, &settings), Ok(Vec::new()), "{source}");
    }
    let settings = json!({ "enabledPlugins": { "bar@local": true }, "extraKnownMarketplaces": { "local": marketplace("directory") } });
    for path in [
        FOLDER.to_string(),
        format!(r"{WORKSPACE}\bar"),
        format!(r"{STANDARD}\skills"),
        format!(r"{TEAM}\plugins"),
        format!(r"{TEAM}\plugins\cache\local\bar"),
        format!(r"{TEAM}\other\cache\local\bar\1.0"),
        format!(r"{TEAM}\plugins\cache\..\cache\local\bar\1.0"),
        format!(r"{TEAM}\plugins\cache\local\bar\.."),
        format!(r"{TEAM}\plugins\cache\local\bar\1.0\"),
        format!(r"{TEAM}\plugins\cache\C:\bar\1.0"),
        "bar/1.0".into(),
    ] {
        let installed =
            json!({ "plugins": { "bar@local": [{ "scope": "user", "installPath": path }] } });
        std::fs::write(temp.0.join("installed_plugins.json"), installed.to_string()).unwrap();
        assert_eq!(found(&temp, &settings), Ok(Vec::new()), "{path}");
    }
}

#[test]
fn a_broken_registry_is_refused_only_when_a_plugin_needs_it() {
    let temp = TempDir::new("claude-plugins-broken");
    let on = json!({ "enabledPlugins": { "bar@local": true }, "extraKnownMarketplaces": { "local": marketplace("directory") } });
    // No registry at all: nothing is installed.
    assert_eq!(found(&temp, &on), Ok(Vec::new()));
    std::fs::write(temp.0.join("installed_plugins.json"), "{").unwrap();
    assert_eq!(found(&temp, &on), Err(UNREADABLE.into()));
    std::fs::write(temp.0.join("known_marketplaces.json"), "[]").unwrap();
    assert_eq!(found(&temp, &on), Err(UNREADABLE.into()));
    assert_eq!(
        found(&temp, &json!({ "enabledPlugins": { "bar@local": false } })),
        Ok(Vec::new())
    );
}
