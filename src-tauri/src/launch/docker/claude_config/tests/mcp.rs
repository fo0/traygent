//! User-scope MCP servers of the state file.
use super::super::mcp::{project, UNREADABLE};
use super::*;
use crate::chrome_bridge::Access;

/// The projected servers (`null`: an empty file) and what they need.
fn servers(state: &Value, roots: &Roots, mise: bool) -> (Value, Needs) {
    let temp = TempDir::new("claude-mcp");
    let path = temp.0.join(".claude.json");
    std::fs::write(&path, serde_json::to_vec(state).unwrap()).unwrap();
    let mut needs = Needs::default();
    let out = project(&path, &temp.0, roots, mise, None, &mut needs).unwrap();
    if out.is_empty() {
        return (Value::Null, needs);
    }
    let mut value: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(value.as_object().unwrap().len(), 1);
    (value["mcpServers"].take(), needs)
}

#[test]
fn a_node_server_gets_its_linux_start_and_keeps_every_other_field() {
    let script = r"C:\Users\max\.claude\mcp\notes\server.mjs";
    let server = |command: &str, args: Value| json!({ "type": "stdio", "command": command, "args": args, "env": { "HOME_DIR": STANDARD, "PORT": "1" }, "timeout": 5 });
    let state = json!({ "mcpServers": { "notes": server("node", json!([script, "--verbose"])) } });
    let linux = "/home/node/.claude-standard/mcp/notes/server.mjs";
    let home = TempDir::new("claude-mcp-standard");
    let team = team_beside(&home.0, &["mcp/notes/server.mjs"]);
    let (found, needs) = servers(&state, &team, true);
    assert_eq!(
        found,
        json!({ "notes": server("node", json!([linux, "--verbose"])) })
    );
    assert_eq!(
        (needs.pins.len(), needs.mounts),
        (0, ["mcp".to_string()].into())
    );

    // The Standard profile's home is mounted as a whole.
    let (found, needs) = servers(&state, &standard(), true);
    assert_eq!(
        found["notes"]["args"][0],
        "/home/node/.claude/mcp/notes/server.mjs"
    );
    assert_eq!(needs, Needs::default());

    // An exact version pin runs through mise, without it on the image's Node.
    let state = json!({ "mcpServers": { "notes": { "command": PINNED, "args": [script] }, "bare": { "command": PINNED } } });
    let (found, needs) = servers(&state, &team, true);
    let hook = "/opt/traygent/node-hook";
    assert_eq!(
        found["notes"],
        json!({ "command": hook, "args": ["24.21.0", linux] })
    );
    assert_eq!(
        found["bare"],
        json!({ "command": hook, "args": ["24.21.0"] })
    );
    assert_eq!(needs.pins, ["24.21.0".to_string()].into());
    let (found, needs) = servers(&state, &team, false);
    assert_eq!(
        found["notes"],
        json!({ "command": "node", "args": [linux] })
    );
    assert!(needs.pins.is_empty());
}

#[test]
fn a_server_that_needs_no_change_or_no_node_is_left_to_the_state_file() {
    let script = format!(r"{TEAM}\server.mjs");
    let state = json!({
        "mcpServers": {
            "http": { "type": "http", "url": "https://mcp.example.test", "command": "node", "args": [script] },
            "odd": { "type": 1, "command": "node", "args": [script] },
            "npx": { "command": "cmd", "args": ["/c", "npx", script] },
            "python": { "command": r"C:\Python\python.exe", "args": [script] },
            "linux": { "command": "node", "args": ["/srv/server.mjs"] },
            "numbers": { "command": "node", "args": [script, 1] },
            "none": { "args": [script] },
            "text": "node"
        },
        "projects": { "C:/Code": { "mcpServers": { "local": { "command": "node", "args": [script] } } } }
    });
    assert_eq!(
        servers(&state, &team_with_mcp(), true),
        (Value::Null, Needs::default())
    );
    for state in [
        json!({}),
        json!({ "mcpServers": [] }),
        json!({ "mcpServers": null }),
    ] {
        assert_eq!(servers(&state, &team(), true).0, Value::Null, "{state}");
    }
}

/// `--mcp-config` outranks every scope, so the folder's own server must not meet a rival.
#[test]
fn a_server_the_folder_or_its_project_defines_itself_wins() {
    let temp = TempDir::new("claude-mcp-own");
    let standard = temp.0.join("standard");
    let roots = team_beside(&standard, &["mcp/notes/server.mjs"]);
    let server =
        json!({ "command": PINNED, "args": [format!(r"{STANDARD}\mcp\notes\server.mjs")] });
    let state = temp.0.join(".claude.json");
    let write = |projects: Value| {
        let value = json!({ "mcpServers": { "notes": server }, "projects": projects });
        std::fs::write(&state, value.to_string()).unwrap();
    };
    let kept = || {
        let mut needs = Needs::default();
        let out = project(&state, &temp.0, &roots, true, None, &mut needs).unwrap();
        // A server left out needs neither its Node.js version nor its folder.
        assert_eq!(out.is_empty(), needs == Needs::default());
        !out.is_empty()
    };
    write(json!({ LINUX: { "mcpServers": { "notes": { "type": "http" } } } }));
    assert!(!kept());
    write(
        json!({ LINUX: { "mcpServers": { "other": {} } }, "/workspace/other": { "mcpServers": { "notes": {} } } }),
    );
    assert!(kept());
    let own = temp.0.join(".mcp.json");
    std::fs::write(&own, r#"{"mcpServers":{"notes":{"command":"x"}}}"#).unwrap();
    assert!(!kept());
    for none in [
        r#"{"mcpServers":{"other":{}}}"#,
        r#"{"mcpServers":["notes"]}"#,
        "{",
        "",
    ] {
        std::fs::write(&own, none).unwrap();
        assert!(kept(), "{none}");
    }
}

#[test]
fn a_missing_state_file_has_no_servers_and_a_broken_one_is_refused() {
    let temp = TempDir::new("claude-mcp-broken");
    let path = temp.0.join(".claude.json");
    let read = |chrome| project(&path, &temp.0, &team(), true, chrome, &mut Needs::default());
    assert_eq!(read(None), Ok(Vec::new()));
    let access = access();
    let alone = read(Some(&access)).unwrap();
    let alone: Value = serde_json::from_slice(&alone).unwrap();
    assert!(alone["mcpServers"]["playwright"].is_object());
    for bad in ["", "[]", "{\"mcpServers\":"] {
        std::fs::write(&path, bad).unwrap();
        // Whether the folder has a server of that name stays unknown, so Chrome is left out.
        for chrome in [None, Some(&access)] {
            assert_eq!(read(chrome), Err(UNREADABLE.into()), "{bad}");
        }
    }
}

fn access() -> Access {
    Access {
        port: 54321,
        token: "0123456789abcdef0123456789abcdef".into(),
    }
}

#[test]
fn chrome_takes_the_place_of_the_users_own_entry() {
    let temp = TempDir::new("claude-mcp-chrome");
    let roots = team_beside(&temp.0.join("standard"), &["mcp/server.mjs"]);
    let state = temp.0.join(".claude.json");
    let servers = |value: Value| {
        std::fs::write(&state, value.to_string()).unwrap();
        let mut needs = Needs::default();
        let out = project(&state, &temp.0, &roots, true, Some(&access()), &mut needs).unwrap();
        let out = if out.is_empty() {
            b"{}"
        } else {
            out.as_slice()
        };
        let mut out: Value = serde_json::from_slice(out).unwrap();
        (out["mcpServers"].take(), needs)
    };
    let own = |env: Value| json!({ "command": PINNED, "args": [format!(r"{STANDARD}\mcp\server.mjs")], "env": env });
    let token = json!({ "PLAYWRIGHT_MCP_EXTENSION_TOKEN": "SECRET-MARKER" });

    // It has the name of the entry with the extension's token, and nothing else of it.
    let named =
        json!({ "mcpServers": { "playwright": own(json!({})), "browser": own(token.clone()) } });
    let (found, needs) = servers(named);
    assert_eq!(
        found["browser"]["env"],
        json!({
            "TRAYGENT_CHROME_PORT": "54321",
            "TRAYGENT_CHROME_TOKEN": "0123456789abcdef0123456789abcdef"
        })
    );
    assert_eq!(found["browser"]["command"], "node");
    assert_eq!(found["browser"]["args"][0], "-e");
    assert!(!found.to_string().contains("SECRET-MARKER"));
    assert!(found["playwright"]["env"]
        .get("TRAYGENT_CHROME_PORT")
        .is_none());
    assert_eq!(needs.pins.len(), 1, "of the other entry");

    // Without such an entry it is „playwright“, and what that one needed is not prepared.
    let (found, needs) = servers(json!({ "mcpServers": { "playwright": own(json!({})) } }));
    assert_eq!(found["playwright"]["command"], "node");
    assert_eq!(
        (found.as_object().unwrap().len(), needs),
        (1, Needs::default())
    );
    let (found, _) = servers(json!({}));
    assert_eq!(found.as_object().unwrap().len(), 1);

    // A server of the folder under that name stays the only one.
    let projects = |name: &str| json!({ LINUX: { "mcpServers": { name: { "type": "http" } } } });
    let named = json!({ "browser": own(token) });
    let (found, _) = servers(json!({ "mcpServers": named, "projects": projects("browser") }));
    assert_eq!(found, Value::Null);
    let (found, _) = servers(json!({ "mcpServers": named, "projects": projects("playwright") }));
    assert!(found["browser"]["env"]["TRAYGENT_CHROME_PORT"].is_string());
    std::fs::write(
        temp.0.join(".mcp.json"),
        r#"{"mcpServers":{"playwright":{}}}"#,
    )
    .unwrap();
    assert_eq!(servers(json!({})).0, Value::Null);
}
