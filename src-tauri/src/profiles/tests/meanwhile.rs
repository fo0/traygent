//! A session writes a file while the sync is replacing it: whatever it wrote stays, nothing
//! half-done stays behind and the next sync finishes the work. Synthetic data only.
use super::*;
use crate::profiles::files::BACKUP_DIR;
use crate::profiles::replace::AT_LOOK;
use serde_json::{json, Value};
use std::cell::Cell;

const NEXT_TIME: &str = "wurde gerade geändert, nächster Versuch beim nächsten Abgleich";

/// Syncs `team` as [`sync_all_during`] and returns what it reports.
fn sync_during(
    world: &World,
    minute: u32,
    when: impl Fn(&Path) -> bool + 'static,
    session: impl Fn() + 'static,
) -> Vec<String> {
    let mut reports = sync_all_during(world, &["team"], minute, when, session);
    reports.remove(0).errors
}

/// Syncs the profiles while a session writes once: as soon as the sync is about to look at
/// a file it replaces and `when` holds for it.
fn sync_all_during(
    world: &World,
    ids: &[&str],
    minute: u32,
    when: impl Fn(&Path) -> bool + 'static,
    session: impl Fn() + 'static,
) -> Vec<ProfileReport> {
    let done = Cell::new(false);
    AT_LOOK.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move |path: &Path| {
            if !done.get() && when(path) {
                done.set(true);
                session();
            }
        }));
    });
    let reports = world.sync(ids, minute);
    AT_LOOK.with(|hook| *hook.borrow_mut() = None);
    reports
}

fn append(path: &Path, text: &str) {
    use std::io::Write;
    let mut file = std::fs::File::options().append(true).open(path).unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

fn parsed(path: &Path) -> Value {
    serde_json::from_str(&read(path)).unwrap()
}

/// No temp file anywhere, and no backup of something that was not replaced.
fn nothing_half_done(world: &World, backups: &[&str]) {
    let temp = |path: &Path| path.to_str().unwrap().contains(".traygent-tmp-");
    let left = tree(world.home());
    assert!(!left.iter().any(|(path, _, _)| temp(path)), "{left:?}");
    for id in ["default", "team"] {
        let kept = world.dir(id).join(BACKUP_DIR).exists();
        assert_eq!(kept, backups.contains(&id), "{id}");
    }
}

#[test]
fn a_history_line_typed_during_the_sync_stays_and_travels_next_time() {
    let world = World::new("meanwhile-history");
    let file = |id: &str| world.dir(id).join("history.jsonl");
    let line = |at: u32| format!("{{\"timestamp\":{at}}}\n");
    own(&world, "team");
    write(&file("default"), &(line(1) + &line(3)));
    write(&file("team"), &line(2));
    let (team, typed) = (file("team"), line(4));
    let errors = sync_during(
        &world,
        1,
        |path| path.ends_with(".claude-team/history.jsonl"),
        move || append(&team, &typed),
    );
    assert_eq!(errors, [format!("history.jsonl: {NEXT_TIME}")]);
    assert_eq!(read(&file("team")), line(2) + &line(4));
    assert_eq!(read(&file("default")), line(1) + &line(2) + &line(3));
    nothing_half_done(&world, &[]);
    world.synced(&["team"], 2);
    let all = line(1) + &line(2) + &line(3) + &line(4);
    assert_eq!(
        [read(&file("default")), read(&file("team"))],
        [&*all, &*all]
    );
}

/// With several profiles a second pass follows once the default home changed: the lines a
/// refused profile had handed over reach the others in the same run, and a refusal that pass
/// makes good is no error any more.
#[test]
fn a_refusal_the_second_pass_makes_good_is_not_reported() {
    let world = World::new("meanwhile-second-pass");
    let file = |id: &str| world.dir(id).join("history.jsonl");
    let line = |at: u32| format!("{{\"timestamp\":{at}}}\n");
    world.synced(&["solo", "team"], 1);
    write(&file("default"), &line(1));
    write(&file("team"), &line(2));
    let (team, typed) = (file("team"), line(3));
    // `solo` comes first: only the second pass can hand it what `team` brings.
    let reports = sync_all_during(
        &world,
        &["solo", "team"],
        2,
        |path| path.ends_with(".claude-team/history.jsonl"),
        move || append(&team, &typed),
    );
    let handed_over = line(1) + &line(2);
    assert_eq!(read(&file("solo")), handed_over);
    assert_eq!(read(&file("team")), handed_over + &line(3));
    for (report, id) in reports.iter().zip(["solo", "team"]) {
        assert_eq!(report.errors, Vec::<String>::new(), "{id}");
        assert!(report.changed, "{id}");
        let marker = read_marker(&world.dir(id)).unwrap();
        assert_eq!(marker.synced_at, Some(crate::recents::timestamp(at(2))));
        assert!(!marker.done.iter().any(|rule| rule == "history.jsonl"));
    }
}

/// A refused extra name is no result of the rule for the file of that name.
#[test]
fn a_rule_settles_no_error_about_an_extra_name() {
    let world = World::new("meanwhile-extra-name");
    write(&world.dir("default").join("history.jsonl"), "{}\n");
    let share = ProfileShare {
        files: vec!["history.jsonl".into()],
        ..ProfileShare::default()
    };
    let reports = world.sync_sharing(&["team"], &share, 1);
    assert_eq!(
        reports[0].errors,
        ["history.jsonl: ungültiger Name, wird nicht abgeglichen"]
    );
}

/// What the second pass cannot make good stays reported, once, beside what it settled.
#[test]
fn a_refusal_the_second_pass_meets_again_stays_reported() {
    let world = World::new("meanwhile-second-refusal");
    let file = |id: &str, name: &str| world.dir(id).join(name);
    world.synced(&["team", "solo"], 1);
    write(&file("default", "CLAUDE.md"), "default");
    std::fs::create_dir_all(file("team", "CLAUDE.md")).unwrap();
    write(&file("solo", "keybindings.json"), "{}");
    let reports = world.sync(&["team", "solo"], 2);
    assert_eq!(reports[0].errors, ["CLAUDE.md: ist keine Datei"]);
    assert_eq!(reports[1].errors, Vec::<String>::new());
    assert_eq!(read(&file("team", "keybindings.json")), "{}");
    let stamp = |id: &str| read_marker(&world.dir(id)).unwrap().synced_at;
    assert_eq!(stamp("team"), Some(crate::recents::timestamp(at(1))));
    assert_eq!(stamp("solo"), Some(crate::recents::timestamp(at(2))));
}

/// The profile's `CLAUDE.md` is about to be replaced by the default home's newer one (or
/// created) when a session writes it.
#[test]
fn a_whole_file_written_during_the_sync_is_left_for_the_next_one() {
    // (case, the profile's file before, what the session leaves, both files after the next
    // sync, whether the session's text is in the profile's backup then)
    let cases = [
        ("edited", Some("old"), Some("my edit"), "my edit", false),
        // As long and as old as what was read: only the content tells.
        ("same-size", Some("old"), Some("new"), "default", true),
        ("deleted", Some("old"), None, "default", false),
        ("appeared", None, Some("mine"), "mine", false),
    ];
    for (case, before, session, after, backed_up) in cases {
        let world = World::new(&format!("meanwhile-{case}"));
        let file = |id: &str| world.dir(id).join("CLAUDE.md");
        world.synced(&["team"], 1);
        write(&file("default"), "default");
        touch(&file("default"), 100);
        if let Some(before) = before {
            write(&file("team"), before);
            touch(&file("team"), 10);
        }
        let team = file("team");
        let errors = sync_during(
            &world,
            2,
            |path| path.ends_with(".claude-team/CLAUDE.md"),
            move || match session {
                Some(text) => {
                    write(&team, text);
                    if case == "same-size" {
                        touch(&team, 10);
                    }
                }
                None => std::fs::remove_file(&team).unwrap(),
            },
        );
        assert_eq!(errors, [format!("CLAUDE.md: {NEXT_TIME}")], "{case}");
        let left = std::fs::read_to_string(file("team")).ok();
        assert_eq!(left.as_deref(), session, "{case}");
        assert_eq!(read(&file("default")), "default", "{case}");
        nothing_half_done(&world, &[]);
        world.synced(&["team"], 3);
        assert_eq!(read(&file("team")), after, "{case}");
        assert_eq!(read(&file("default")), after, "{case}");
        if backed_up {
            assert_eq!(
                read(&world.backup("team").join("CLAUDE.md")),
                session.unwrap()
            );
        }
    }
}

/// Both new files are ready before the first one is put in place: a side that changes until
/// then keeps the other one from being written, too.
#[test]
fn a_merged_side_written_while_the_new_files_are_prepared_leaves_both_alone() {
    let world = World::new("meanwhile-prepared");
    let file = |id: &str| world.dir(id).join("settings.json");
    let put = |id: &str, value: Value, at: u64| {
        write(&file(id), &value.to_string());
        touch(&file(id), at);
    };
    put("default", json!({"theme": "dark", "old": 1}), 10);
    world.synced(&["team"], 1);
    let base = world.dir("team").join(".traygent-base/settings.json");
    let known = read(&base);
    put("default", json!({"theme": "dark"}), 200);
    put(
        "team",
        json!({"theme": "dark", "old": 1, "model": "opus"}),
        100,
    );
    let team = file("team");
    let errors = sync_during(
        &world,
        2,
        |path| path.ends_with("settings.json"),
        move || write(&team, r#"{"theme":"light","old":1,"model":"opus"}"#),
    );
    assert_eq!(errors, [format!("settings.json: {NEXT_TIME}")]);
    assert_eq!(read(&file("default")), r#"{"theme":"dark"}"#);
    assert_eq!(parsed(&file("team"))["theme"], "light");
    assert_eq!(read(&base), known);
    nothing_half_done(&world, &[]);
    world.synced(&["team"], 3);
    for id in ["default", "team"] {
        assert_eq!(
            parsed(&file(id)),
            json!({"theme": "light", "model": "opus"}),
            "{id}"
        );
    }
}

/// The last moment: the default home has its merge already when the session writes the
/// profile's state file. The sign-in it wrote stays, and the next sync finishes without
/// losing an edit or bringing back what the session took out.
#[test]
fn a_sign_in_written_after_the_first_side_was_replaced_stays() {
    let world = World::new("meanwhile-sign-in");
    let put = |id: &str, value: Value, at: u64| {
        write(&world.state(id), &value.to_string());
        touch(&world.state(id), at);
    };
    let servers = json!({"docs": {"command": "d"}, "old": {"command": "o"}, "more": {}});
    put("default", json!({"userID": "d", "mcpServers": servers}), 10);
    world.synced(&["team"], 1);
    // The default home drops `old` and adds `new`; the profile adds `gone`.
    let ours = json!({"docs": {"command": "d"}, "more": {}, "new": {}});
    put("default", json!({"userID": "d", "mcpServers": ours}), 100);
    let mut theirs = servers.clone();
    theirs["gone"] = json!({});
    put("team", json!({"userID": "t", "mcpServers": theirs}), 200);
    // The session signs in anew, takes `gone` out again and changes `docs`.
    let mut meanwhile = servers;
    meanwhile["docs"]["command"] = json!("edited");
    let meanwhile = json!({
        "userID": "t",
        "oauthAccount": {"emailAddress": "new@example.test"},
        "mcpServers": meanwhile
    })
    .to_string();
    let (default, team, text) = (
        world.state("default"),
        world.state("team"),
        meanwhile.clone(),
    );
    let errors = sync_during(
        &world,
        2,
        move |path| path.ends_with(".claude-team/.claude.json") && read(&default).contains("gone"),
        move || write(&team, &text),
    );
    assert_eq!(errors, [format!(".claude.json: {NEXT_TIME}")]);
    assert_eq!(read(&world.state("team")), meanwhile);
    world.synced(&["team"], 3);
    let merged = json!({"docs": {"command": "edited"}, "more": {}, "new": {}});
    for id in ["default", "team"] {
        assert_eq!(parsed(&world.state(id))["mcpServers"], merged, "{id}");
    }
    let team = parsed(&world.state("team"));
    assert_eq!(team["oauthAccount"]["emailAddress"], "new@example.test");
    assert!(!read(&world.state("default")).contains("new@example.test"));
}

/// The same moment with a conflict: the value the profile lost is in its backup, although
/// its own file was not replaced until the next sync.
#[test]
fn a_value_that_lost_before_the_session_wrote_is_in_the_backup() {
    let world = World::new("meanwhile-conflict");
    let file = |id: &str| world.dir(id).join("settings.json");
    let put = |id: &str, value: Value, at: u64| {
        write(&file(id), &value.to_string());
        touch(&file(id), at);
    };
    put("default", json!({"model": "opus"}), 10);
    world.synced(&["team"], 1);
    put("default", json!({"model": "sonnet"}), 300);
    put("team", json!({"model": "lost-one", "verbose": true}), 200);
    let (default, team) = (file("default"), file("team"));
    let errors = sync_during(
        &world,
        2,
        move |path| {
            path.ends_with(".claude-team/settings.json") && read(&default).contains("verbose")
        },
        move || {
            write(
                &team,
                r#"{"model":"lost-one","verbose":true,"theme":"dark"}"#,
            )
        },
    );
    assert_eq!(errors, [format!("settings.json: {NEXT_TIME}")]);
    world.synced(&["team"], 3);
    let merged = json!({"model": "sonnet", "verbose": true, "theme": "dark"});
    for id in ["default", "team"] {
        assert_eq!(parsed(&file(id)), merged, "{id}");
    }
    assert!(read(&world.backup("team").join("settings.json")).contains("lost-one"));
}

/// The very first sync of a file both sides already have stops after the default home's file
/// was replaced: the next one merges against the base it left, not as a first sync again, so
/// what the profile changed since wins over its own older value in the default home.
#[test]
fn a_first_sync_stopped_halfway_does_not_start_over() {
    let world = World::new("meanwhile-first-halfway");
    let file = |id: &str| world.dir(id).join("settings.json");
    own(&world, "team");
    write(&file("default"), r#"{"verbose":true}"#);
    write(&file("team"), r#"{"model":"old","theme":"dark"}"#);
    touch(&file("default"), 10);
    touch(&file("team"), 20);
    let (default, team) = (file("default"), file("team"));
    let errors = sync_during(
        &world,
        1,
        move |path| path.ends_with(".claude-team/settings.json") && read(&default).contains("old"),
        move || write(&team, r#"{"model":"NEW"}"#),
    );
    assert_eq!(errors, [format!("settings.json: {NEXT_TIME}")]);
    world.synced(&["team"], 2);
    let both = json!({"model": "NEW", "verbose": true});
    assert_eq!(parsed(&file("team")), both);
    assert_eq!(parsed(&file("default")), both);
}

/// The user moves `CLAUDE.md` away and links it, content and time unchanged, right before it
/// would be replaced: the link stays.
#[cfg(unix)]
#[test]
fn a_file_turned_into_a_link_during_the_sync_stays_a_link() {
    let world = World::new("meanwhile-link");
    let file = |id: &str| world.dir(id).join("CLAUDE.md");
    world.synced(&["team"], 1);
    write(&file("default"), "default");
    touch(&file("default"), 100);
    write(&file("team"), "mine");
    touch(&file("team"), 10);
    let (team, moved) = (file("team"), world.home().join("dotfiles.md"));
    let target = moved.clone();
    let errors = sync_during(
        &world,
        2,
        |path| path.ends_with(".claude-team/CLAUDE.md"),
        move || {
            std::fs::rename(&team, &target).unwrap();
            std::os::unix::fs::symlink(&target, &team).unwrap();
        },
    );
    assert_eq!(errors, [format!("CLAUDE.md: {NEXT_TIME}")]);
    assert_eq!(std::fs::read_link(file("team")).unwrap(), moved);
    assert_eq!(read(&moved), "mine");
    nothing_half_done(&world, &[]);
}
