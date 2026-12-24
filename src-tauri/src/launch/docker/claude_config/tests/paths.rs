//! Which Standard folders a named profile's session can mount, and what maps into them.
use super::super::paths::mountable;
use super::*;

#[test]
fn only_plain_folders_without_a_reserved_name_can_be_mounted() {
    let temp = TempDir::new("claude-mountable");
    let folders = [
        "mcp",
        "Tools",
        "my.scripts",
        "skills",
        "Hooks",
        "plugins",
        "sessions",
        "statsig",
        "IDE",
        "cache2",
        ".credentials.json",
        ".claude.json.d",
        ".traygent-backup",
        "remote-settings.json",
        "with space",
        "ümlaut",
    ];
    for name in folders {
        std::fs::create_dir(temp.0.join(name)).unwrap();
    }
    std::fs::write(temp.0.join("file"), "x").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(temp.0.join("mcp"), temp.0.join("linked")).unwrap();
    let mut found = mountable(&temp.0);
    found.sort();
    assert_eq!(found, ["Tools", "mcp", "my.scripts"]);
    assert!(mountable(&temp.0.join("missing")).is_empty());
    // Only a named profile mounts folders on their own.
    assert_eq!(team().with_folders_of(&temp.0).folders.len(), 3);
    assert!(standard().with_folders_of(&temp.0).folders.is_empty());
}

#[test]
fn a_standard_folder_maps_to_its_own_mount_in_its_real_spelling() {
    let roots = team_with("Mcp");
    let mapped = |path: &str| {
        let path = roots.map(path).unwrap();
        (path.linux, path.folder)
    };
    let mount = |linux: &str| (linux.to_string(), Some("Mcp".to_string()));
    let home = |linux: &str| (linux.to_string(), None);
    assert_eq!(
        mapped(r"c:\users\MAX\.claude\MCP\Notes\server.mjs"),
        mount("/home/node/.claude-standard/Mcp/Notes/server.mjs")
    );
    assert_eq!(
        mapped(r"C:\Users\max\.claude\mcp"),
        mount("/home/node/.claude-standard/Mcp")
    );
    // The profile's own folder of that name, a shared one, a longer name, the home itself.
    assert_eq!(
        mapped(r"C:\Users\max\.claude-team\mcp\a.mjs"),
        home("/home/node/.claude/mcp/a.mjs")
    );
    assert_eq!(
        mapped(r"C:\Users\max\.claude\hooks\a.mjs"),
        home("/home/node/.claude/hooks/a.mjs")
    );
    assert_eq!(
        mapped(r"C:\Users\max\.claude\mcp2\a.mjs"),
        home("/home/node/.claude/mcp2/a.mjs")
    );
    assert_eq!(mapped(STANDARD), home("/home/node/.claude"));
}
