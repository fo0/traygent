//! Hooks and the path mapping they share with the MCP servers.
use super::super::hooks::*;
use super::*;
use crate::profiles::files::MAX_FILE_BYTES;

fn hook(command: &str, args: &[&str]) -> Value {
    json!({ "type": "command", "command": command, "args": args })
}

fn settings(handlers: &[Value]) -> Vec<u8> {
    let value = json!({ "hooks": { "PreToolUse": [{ "matcher": "Bash", "hooks": handlers }] } });
    serde_json::to_vec(&value).unwrap()
}

/// The first group's handlers after projection; `None` when nothing was projected.
fn projected(bytes: &[u8], roots: &Roots, mise: bool) -> Option<Value> {
    let out = project(bytes, roots, mise, &mut Needs::default()).unwrap()?;
    let value: Value = serde_json::from_slice(&out).unwrap();
    Some(value["hooks"]["PreToolUse"][0]["hooks"].clone())
}

#[test]
fn a_pinned_nvm_hook_runs_its_exact_version_through_mise_and_keeps_everything_else() {
    let input = r#"{
  "model": "opus",
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "mcp__fake__tool",
        "hooks": [
          {
            "type": "command",
            "command": "C:/Users/max/AppData/Local/nvm/v24.21.0/node.exe",
            "args": ["C:/Users/max/.claude/hooks/guard.mjs", "pre", "--mode=strict"],
            "timeout": 10,
            "onFailure": "block"
          },
          { "type": "command", "command": "echo C:\\Users\\max\\.claude\\x && exit 0" }
        ]
      }
    ]
  },
  "permissions": { "allow": ["Bash(git status)"] },
  "cleanupPeriodDays": 30.50
}"#;
    let mut needs = Needs::default();
    let out = project(input.as_bytes(), &team(), true, &mut needs);
    assert_eq!(needs.pins.into_iter().collect::<Vec<_>>(), ["24.21.0"]);
    assert!(needs.mounts.is_empty());
    let text = String::from_utf8(out.unwrap().unwrap()).unwrap();
    let mut expected: Value = serde_json::from_str(input).unwrap();
    let handler = &mut expected["hooks"]["PreToolUse"][0]["hooks"][0];
    handler["command"] = json!(NODE_HOOK);
    handler["args"] = json!([
        "24.21.0",
        "/home/node/.claude/hooks/guard.mjs",
        "pre",
        "--mode=strict"
    ]);
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), expected);
    // File order and number tokens survive the rewrite.
    let at = |key: &str| text.find(key).unwrap();
    assert!(at("\"model\"") < at("\"hooks\"") && at("\"hooks\"") < at("\"permissions\""));
    assert!(at("\"command\"") < at("\"args\"") && at("\"args\"") < at("\"onFailure\""));
    assert!(text.contains("30.50") && text.ends_with("}\n"));
}

#[test]
fn unpinned_node_or_mise_off_runs_the_containers_own_node() {
    let script = r"C:\Users\max\.claude-team\hooks\a.mjs";
    for (command, mise) in [
        (r"C:\Users\max\AppData\Local\nvm\v24.21.0\node.exe", false),
        (r"c:\Program Files\nodejs\NODE.EXE", true),
        ("C:/Program Files/nodejs/node", true),
        ("node.exe", true),
        (r"C:\nvm\v24.21\node.exe", true),
        (r"C:\nvm\v024.1.0\node.exe", true),
        (r"C:\nvm\v24.21.0-rc.1\node.exe", true),
        (r"C:\nvm\v24.21.0\bin\node.exe", true),
    ] {
        let handlers = projected(&settings(&[hook(command, &[script])]), &team(), mise);
        let want = hook(NATIVE_NODE, &["/home/node/.claude/hooks/a.mjs"]);
        assert_eq!(handlers.unwrap()[0], want, "{command}");
    }
    let pinned = r"D:\nvm4w\V22.0.0\node.exe";
    let handlers = projected(&settings(&[hook(pinned, &["-v"])]), &team(), true);
    assert_eq!(handlers.unwrap()[0], hook(NODE_HOOK, &["22.0.0", "-v"]));
}

#[test]
fn only_genuine_paths_under_a_mount_map_and_never_into_another_profile() {
    let args = [
        "c:/USERS/max/.CLAUDE-team/Hooks/A.mjs",
        r"C:\Users\max\.claude\hooks\shared.mjs",
        r"D:\Repos\Shop\scripts\check.mjs",
        "d:/repos/shop",
        r"C:\Users\max\.claude-team",
        r"C:\\Users\\max\.claude-team\\x.mjs",
        r"C:\Users\max\.claude-other\hooks\a.mjs",
        r"C:\Users\max\.claude\..\.claude-other\a.mjs",
        r"C:\Users\max\.claude-team\.\a.mjs",
        r"C:\Users\max\.claude-teamx\a.mjs",
        r"D:\Repos\Shopping\a.mjs",
        r"\\server\share\a.mjs",
        r"C:relative\a.mjs",
        r"E:\tools\a.mjs",
        r"--require=C:\Users\max\.claude-team\x.mjs",
        "pre",
    ];
    let handlers = projected(&settings(&[hook("node", &args)]), &team(), true).unwrap();
    let mut want = vec![
        "/home/node/.claude/Hooks/A.mjs",
        "/home/node/.claude/hooks/shared.mjs",
        "/workspace/shop-1234abcd/scripts/check.mjs",
        "/workspace/shop-1234abcd",
        "/home/node/.claude",
        "/home/node/.claude/x.mjs",
    ];
    want.extend(&args[6..]);
    assert_eq!(handlers[0], hook(NATIVE_NODE, &want));
}

#[test]
fn the_standard_profile_maps_its_own_home_only() {
    let args = [
        r"C:\Users\max\.claude\hooks\a.mjs",
        r"C:\Users\max\.claude-team\hooks\a.mjs",
    ];
    let handlers = projected(&settings(&[hook("node", &args)]), &standard(), false).unwrap();
    let want = ["/home/node/.claude/hooks/a.mjs", args[1]];
    assert_eq!(handlers[0], hook(NATIVE_NODE, &want));
    // The same directory spelled differently is still the Standard profile.
    let roots = Roots::new(STANDARD, "c:/users/MAX/.claude/", WORKSPACE, LINUX).unwrap();
    assert!(roots.standard.is_none());
    assert!(team().standard.is_some());
}

#[test]
fn eval_code_stays_untouched_and_script_arguments_still_map() {
    let code = "require('C:/Users/max/.claude-team/x.js')";
    let data = "C:/Users/max/.claude-team/data.json";
    let cases: [(&[&str], &[&str]); 3] = [
        (
            &["-e", code, data],
            &["24.21.0", "-e", code, "/home/node/.claude/data.json"],
        ),
        (
            &["--eval", r"C:\Users\max\.claude-team\x.js"],
            &["24.21.0", "--eval", r"C:\Users\max\.claude-team\x.js"],
        ),
        (
            &["C:/Users/max/.claude-team/s.mjs", "-e", data],
            &[
                "24.21.0",
                "/home/node/.claude/s.mjs",
                "-e",
                "/home/node/.claude/data.json",
            ],
        ),
    ];
    for (args, want) in cases {
        let handlers = projected(&settings(&[hook(PINNED, args)]), &team(), true);
        assert_eq!(handlers.unwrap()[0], hook(NODE_HOOK, want), "{args:?}");
    }
}

/// A folder is mounted for a script that is there, never for what else an argument names.
#[test]
fn every_existing_script_mounts_its_standard_folder_and_nothing_else_does() {
    let temp = TempDir::new("claude-hooks-mounts");
    let files = [
        "tools/run.MJS",
        "tools/lib/deep.cts",
        "tools/data.json",
        "tools/plain",
        "chrome/state.json",
        "mcp/server.mjs",
    ];
    let roots = team_beside(&temp.0, &files);
    std::fs::create_dir(temp.0.join("tools/dir.mjs")).unwrap();
    #[cfg(unix)]
    {
        let link =
            |to: &str, at: &str| std::os::unix::fs::symlink(temp.0.join(to), temp.0.join(at));
        link("tools/run.MJS", "tools/link.mjs").unwrap();
        link("tools", "chrome/linked").unwrap();
    }
    let path = |name: &str| format!(r"{STANDARD}\{}", name.replace('/', r"\"));
    let start = |args: &[&str]| {
        let mut needs = Needs::default();
        let bytes = settings(&[hook("node", args)]);
        let out = project(&bytes, &roots, true, &mut needs).unwrap().unwrap();
        let mounts: Vec<String> = needs.mounts.into_iter().collect();
        (String::from_utf8(out).unwrap(), mounts)
    };
    let (run, data) = (path("tools/run.MJS"), path("chrome/state.json"));
    for args in [
        &[run.as_str()][..],
        &["--no-warnings", &run, &data],
        &[&path("tools/lib/deep.cts")],
        // An option's value before it, the script of a script, one after code.
        &["--import", "tsx", &run],
        &["--env-file", &data, &run],
        &["-C", "development", &run],
        &["plain.mjs", &run],
        &["-e", "0", &run],
    ] {
        assert_eq!(start(args).1, ["tools"], "{args:?}");
    }
    let (out, mounts) = start(&["--require", &run, &path("mcp/server.mjs")]);
    assert_eq!(mounts, ["mcp", "tools"]);
    assert!(out.contains("/home/node/.claude-standard/mcp/server.mjs"));
    // Data goes with a folder that some entry brings, else into the profile's home.
    let (out, _) = start(&[&run, &path("tools/data.json"), &data]);
    assert!(out.contains("/home/node/.claude-standard/tools/data.json"));
    assert!(out.contains("/home/node/.claude/chrome/state.json"));
    let beside = settings(&[
        hook("node", &[&run]),
        hook("node", &["plain.mjs", &path("tools/data.json")]),
    ]);
    let handlers = projected(&beside, &roots, true).unwrap();
    let data_beside = "/home/node/.claude-standard/tools/data.json";
    assert_eq!(handlers[1]["args"][1], data_beside);
    for script in [
        "tools/missing.mjs",
        "tools/data.json",
        "tools/plain",
        "tools/dir.mjs",
        "tools/link.mjs",
        "chrome/linked/run.MJS",
        "tools",
        "tools/C:/run.mjs",
    ] {
        assert_eq!(start(&[&path(script)]).1, Vec::<String>::new(), "{script}");
    }
    // Code is no path, even when it looks like one.
    let handlers = projected(
        &settings(&[hook("node", &["-e", &run, &data])]),
        &roots,
        true,
    );
    let home = "/home/node/.claude/chrome/state.json";
    assert_eq!(handlers.unwrap()[0]["args"], json!(["-e", run, home]));
    assert!(start(&["-e", &run, &data]).1.is_empty());
}

#[test]
fn hooks_that_need_no_projection_stay_byte_for_byte_and_alone_give_nothing() {
    let untouched = [
        json!({ "type": "command", "command": PINNED }),
        json!({ "type": "command", "command": "C:/Users/max/.claude/hooks/x.cmd" }),
        hook(
            r"C:\Python\python.exe",
            &[r"C:\Users\max\.claude-team\x.py"],
        ),
        hook("bash", &[r"C:\Users\max\.claude-team\x.sh"]),
        json!({ "type": "prompt", "command": PINNED, "args": [STANDARD] }),
        json!({ "type": "command", "command": PINNED, "args": [TEAM, 1] }),
        json!({ "type": "command", "command": PINNED, "args": TEAM }),
        hook("node", &["-e", "process.exit(0)", "--", "plain"]),
        json!("not a handler"),
    ];
    assert_eq!(projected(&settings(&untouched), &team(), false), None);
    let odd_shapes = [
        json!({}),
        json!({ "model": "opus" }),
        json!({ "hooks": [hook(PINNED, &[])] }),
        json!({ "hooks": { "PreToolUse": { "hooks": [hook(PINNED, &[])] } } }),
        json!({ "hooks": { "PreToolUse": [{ "hooks": hook(PINNED, &[]) }] } }),
        json!({ "nested": { "hooks": { "PreToolUse": [{ "hooks": [hook(PINNED, &[])] }] } } }),
    ];
    for shape in odd_shapes {
        let bytes = serde_json::to_vec(&shape).unwrap();
        assert_eq!(projected(&bytes, &team(), true), None, "{shape}");
    }
    let mut mixed = untouched.to_vec();
    mixed.push(hook(PINNED, &[]));
    let handlers = projected(&settings(&mixed), &team(), false).unwrap();
    assert_eq!(handlers.as_array().unwrap()[..untouched.len()], untouched);
    assert_eq!(handlers[untouched.len()], hook(NATIVE_NODE, &[]));
}

#[test]
fn a_document_that_is_no_json_object_is_refused_and_a_bom_is_read() {
    for bad in [&b"not json"[..], b"[1]", b"{\"a\":1", b""] {
        let refused = project(bad, &team(), true, &mut Needs::default());
        assert_eq!(refused, Err(NOT_AN_OBJECT.into()));
    }
    let mut bom = b"\xEF\xBB\xBF".to_vec();
    bom.extend(settings(&[hook(PINNED, &[])]));
    let handlers = projected(&bom, &team(), true).unwrap();
    assert_eq!(handlers[0], hook(NODE_HOOK, &["24.21.0"]));
}

#[test]
fn roots_accept_drive_paths_and_a_clean_linux_workspace_only() {
    let roots = |s: &str, d: &str, w: &str, l: &str| Roots::new(s, d, w, l).map(|_| ());
    assert!(roots(TEAM, STANDARD, r"C:\", "/workspace/x/").is_ok());
    assert!(roots(TEAM, STANDARD, r"\\wsl$\Ubuntu\home\max\shop", LINUX).is_ok());
    let cases = [
        (
            ("relative", STANDARD, WORKSPACE, LINUX),
            "Ungültiger Claude-Profilordner.",
        ),
        (
            (TEAM, r"\\server\x", WORKSPACE, LINUX),
            "Ungültiger Claude-Standardordner.",
        ),
        (
            (TEAM, STANDARD, "C:", LINUX),
            "Ungültiger Windows-Arbeitsordner.",
        ),
        (
            (TEAM, STANDARD, r"\\server\share\shop", LINUX),
            "Ungültiger Windows-Arbeitsordner.",
        ),
        (
            (TEAM, STANDARD, WORKSPACE, "workspace"),
            "Ungültiger Linux-Arbeitsordner.",
        ),
        (
            (TEAM, STANDARD, WORKSPACE, "/"),
            "Ungültiger Linux-Arbeitsordner.",
        ),
        (
            (TEAM, STANDARD, WORKSPACE, "/a/../b"),
            "Ungültiger Linux-Arbeitsordner.",
        ),
        (
            (TEAM, STANDARD, WORKSPACE, "/a//b"),
            "Ungültiger Linux-Arbeitsordner.",
        ),
        (
            (TEAM, STANDARD, WORKSPACE, r"/a\b"),
            "Ungültiger Linux-Arbeitsordner.",
        ),
    ];
    for ((s, d, w, l), message) in cases {
        assert_eq!(roots(s, d, w, l), Err(message.into()), "{s} {d} {w} {l}");
    }
}

#[test]
fn unreadable_settings_are_refused_without_quoting_them() {
    let temp = TempDir::new("claude-hooks-read");
    let path = temp.0.join("settings.json");
    assert_eq!(read(&path), Ok(None));
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(MAX_FILE_BYTES + 1).unwrap();
    drop(file);
    assert_eq!(read(&path), Err(TOO_LARGE.into()));
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert_eq!(read(&path), Err(READ_FAILED.into()));
}
