//! Which Standard folders a named profile's session can mount, and what maps into them.
use super::super::paths::{mountable, project_file};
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
    let mounted = ["Mcp".to_string()].into();
    let mapped = |path: &str| roots.map(path, &mounted).unwrap();
    assert_eq!(
        mapped(r"c:\users\MAX\.claude\MCP\Notes\server.mjs"),
        "/home/node/.claude-standard/Mcp/Notes/server.mjs"
    );
    assert_eq!(
        mapped(r"C:\Users\max\.claude\mcp"),
        "/home/node/.claude-standard/Mcp"
    );
    // The profile's own folder of that name, a shared one, a longer name, the home itself.
    assert_eq!(
        mapped(r"C:\Users\max\.claude-team\mcp\a.mjs"),
        "/home/node/.claude/mcp/a.mjs"
    );
    assert_eq!(
        mapped(r"C:\Users\max\.claude\hooks\a.mjs"),
        "/home/node/.claude/hooks/a.mjs"
    );
    assert_eq!(
        mapped(r"C:\Users\max\.claude\mcp2\a.mjs"),
        "/home/node/.claude/mcp2/a.mjs"
    );
    assert_eq!(mapped(STANDARD), "/home/node/.claude");
    // One the entry does not mount leads into the profile's own home.
    assert_eq!(
        roots.map(r"C:\Users\max\.claude\mcp\a.json", &Default::default()),
        Some("/home/node/.claude/mcp/a.json".into())
    );
}

#[test]
fn the_workspace_is_known_by_its_windows_and_its_container_path() {
    let roots = team();
    for path in [WORKSPACE, "d:/repos/SHOP/", LINUX] {
        assert!(roots.is_workspace(path), "{path}");
    }
    for path in [
        r"D:\Repos",
        r"D:\Repos\Shop\web",
        "/workspace/other",
        "Shop",
        "",
    ] {
        assert!(!roots.is_workspace(path), "{path}");
    }
}

/// Windows compares names on a drive case-insensitively, a Linux file system does not.
#[test]
fn a_workspace_in_wsl_is_known_by_both_host_names_and_exact_folders() {
    let folder = r"\\wsl.localhost\Ubuntu\home\max\Shop";
    let roots = Roots::new(TEAM, STANDARD, folder, LINUX).unwrap();
    let map = |path: &str| roots.map(path, &Default::default());
    for path in [
        folder,
        r"\\WSL$\ubuntu\home\max\Shop\",
        "//wsl.localhost/Ubuntu/home/max/Shop",
    ] {
        assert!(roots.is_workspace(path), "{path}");
    }
    assert_eq!(
        map(r"\\wsl$\Ubuntu\home\max\Shop\tools\Hook.js"),
        Some(format!("{LINUX}/tools/Hook.js"))
    );
    for path in [
        r"\\wsl.localhost\Ubuntu\home\max\shop\a.js",
        r"\\wsl.localhost\Debian\home\max\Shop\a.js",
        r"\\server\Ubuntu\home\max\Shop\a.js",
        r"\\wsl.localhost\Ubuntu\home\max\Shop\..\a.js",
        r"\\wsl.localhost",
    ] {
        assert_eq!(map(path), None, "{path}");
    }
}

/// A repository could point its files at a network share.
#[test]
fn a_project_file_behind_a_link_counts_as_missing() {
    let temp = TempDir::new("claude-project-file");
    let (real, linked) = (temp.0.join("real"), temp.0.join("linked"));
    for dir in [&real.join(".claude"), &linked] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let read = |workspace: &Path, name: &str| !project_file(workspace, name).is_empty();
    let settings = ".claude/settings.json";
    for name in [".mcp.json", settings] {
        std::fs::write(real.join(name), r#"{"a":1}"#).unwrap();
        assert!(read(&real, name), "{name}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(real.join(".mcp.json"), linked.join(".mcp.json")).unwrap();
        symlink(real.join(".claude"), linked.join(".claude")).unwrap();
        symlink(
            real.join(settings),
            real.join(".claude/settings.local.json"),
        )
        .unwrap();
    }
    // A junction needs no rights, unlike a symbolic link.
    #[cfg(windows)]
    {
        let mut link = std::process::Command::new("cmd");
        link.args(["/c", "mklink", "/J"]);
        link.arg(linked.join(".claude")).arg(real.join(".claude"));
        assert!(link.output().unwrap().status.success());
    }
    assert!(linked.join(settings).is_file());
    assert!(!read(&linked, settings));
    assert!(!read(&linked, ".mcp.json"));
    assert!(!read(&real, ".claude/settings.local.json"));
}
