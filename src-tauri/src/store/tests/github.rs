//! The GitHub part of `state.json` (ADR-0005): the clone root, recent repositories and the
//! connected account load leniently.
use super::*;

#[test]
fn the_clone_root_and_recent_repos_load_leniently() {
    let recent = |repo: Value| {
        json!({
            "id": "x", "agent": "claude", "env": "local", "folder": "C:\\a",
            "repo": repo, "options": {}, "ports": [],
            "lastStartedAt": "2026-11-03T09:00:00Z", "starts": 1
        })
    };
    for (clone_root, expected) in [
        (json!(r"D:\src\"), r"D:\src"),
        (json!("relative"), ""),
        (json!(5), ""),
        (json!(null), ""),
    ] {
        let dir = TempDir::new("github-lenient");
        let text = json!({
            "version": 1,
            "settings": { "terminal": "console", "github": { "cloneRoot": clone_root } },
            "recents": [recent(json!({ "owner": "-bad", "name": "x" }))]
        });
        dir.write(&text.to_string());
        let loaded = load(&dir.0).state;
        assert_eq!(loaded.settings.github.clone_root, expected, "{clone_root}");
        assert_eq!(loaded.settings.terminal, TerminalId::Console);
        // An invalid repository is dropped; the entry still starts by its folder.
        assert_eq!(loaded.recents.len(), 1);
        assert_eq!(loaded.recents[0].repo, None);
    }
    let dir = TempDir::new("github-missing");
    let text = json!({
        "version": 1,
        "settings": {},
        "recents": [recent(json!({ "owner": "fo0", "name": "x.git" }))]
    });
    dir.write(&text.to_string());
    let loaded = load(&dir.0).state;
    assert_eq!(loaded.settings.github.clone_root, "");
    let repo = loaded.recents[0].repo.as_ref().unwrap();
    assert_eq!((repo.owner.as_str(), repo.name.as_str()), ("fo0", "x"));
}

#[test]
fn the_github_account_loads_leniently_and_is_left_out_without_one() {
    let account = |login: &str, id: u64| GithubAccount {
        login: login.into(),
        id,
        source: GithubSource::Token,
    };
    for (github, expected) in [
        (
            json!({ "login": "octo-cat", "id": 42, "source": "token", "token": "x" }),
            Some(account("octo-cat", 42)),
        ),
        (
            json!({ "login": "octo-cat", "id": 42, "source": "oauth" }),
            None,
        ),
        (
            json!({ "login": "-bad", "id": 42, "source": "token" }),
            None,
        ),
        (
            json!({ "login": "octo-cat", "id": 0, "source": "token" }),
            None,
        ),
        (json!({ "login": "octo-cat", "source": "token" }), None),
        (json!("octo-cat"), None),
    ] {
        let dir = TempDir::new("github-account");
        let text = json!({ "version": 1, "settings": { "terminal": "console" }, "github": github });
        dir.write(&text.to_string());
        let loaded = load(&dir.0).state;
        assert_eq!(loaded.github, expected, "{github}");
        assert_eq!(loaded.settings.terminal, TerminalId::Console);
    }
    let dir = TempDir::new("github-none");
    save(&dir.0, &Persisted::default()).unwrap();
    let text = std::fs::read_to_string(path(&dir.0)).unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    assert!(value.get("github").is_none());
}
