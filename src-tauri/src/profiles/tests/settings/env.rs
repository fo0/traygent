//! `env` merges variable by variable (BUG-04, #172), also when a side holds no shared
//! variable any more or no `env` at all: a removal travels, an addition stays, the
//! variables of the sign-in stay in their home.
use super::*;

/// Both homes synced with `start`; then `deleter` gets `removed` and the other home `added`
/// (the newer file), and the pair is synced again. Returns both files, the default home's
/// first.
fn after(name: &str, deleter: &str, [start, removed, added]: [Value; 3]) -> (World, [Value; 2]) {
    let world = World::new(name);
    put(&world, "default", start, 10);
    world.synced(&["team"], 1);
    let other = if deleter == "default" {
        "team"
    } else {
        "default"
    };
    put(&world, deleter, removed, 200);
    put(&world, other, added, 300);
    world.synced(&["team"], 2);
    let files = [
        parsed(&settings(&world, "default")),
        parsed(&settings(&world, "team")),
    ];
    (world, files)
}

/// A third sync changes nothing: neither file, nor what the base holds.
fn settled(world: &World, files: &[Value; 2]) {
    let base_before = parsed(&base(world, "team"));
    world.synced(&["team"], 3);
    assert_eq!(parsed(&settings(world, "default")), files[0]);
    assert_eq!(parsed(&settings(world, "team")), files[1]);
    assert_eq!(parsed(&base(world, "team")), base_before);
}

#[test]
fn the_removal_of_the_last_shared_variable_travels_in_both_directions() {
    for deleter in ["default", "team"] {
        let start = json!({"theme": "dark", "env": {"FOO": "1"}});
        let removed = json!({"theme": "dark", "env": {}});
        let added = json!({"theme": "dark", "env": {"FOO": "1", "BAR": "2"}});
        let name = format!("settings-env-last-{deleter}");
        let (world, files) = after(&name, deleter, [start, removed, added.clone()]);
        let merged = json!({"theme": "dark", "env": {"BAR": "2"}});
        assert_eq!(files, [merged.clone(), merged.clone()], "{deleter}");
        assert_eq!(parsed(&base(&world, "team")), merged, "{deleter}");
        // The side that lost `FOO` keeps its file in its own backup.
        let other = if deleter == "default" {
            "team"
        } else {
            "default"
        };
        assert_eq!(parsed(&world.backup(other).join(FILE)), added, "{deleter}");
        let untouched = world.dir(deleter).join(".traygent-backup");
        assert!(!untouched.exists(), "{deleter}");
        settled(&world, &files);
    }
}

#[test]
fn a_second_shared_variable_stays_while_the_removed_one_goes() {
    for deleter in ["default", "team"] {
        let start = json!({"env": {"FOO": "1", "KEEP": "k"}});
        let removed = json!({"env": {"KEEP": "k"}});
        let added = json!({"env": {"FOO": "1", "KEEP": "k", "BAR": "2"}});
        let name = format!("settings-env-control-{deleter}");
        let (world, files) = after(&name, deleter, [start, removed, added]);
        let merged = json!({"env": {"KEEP": "k", "BAR": "2"}});
        assert_eq!(files, [merged.clone(), merged], "{deleter}");
        settled(&world, &files);
    }
}

#[test]
fn own_variables_stay_in_their_home_when_the_last_shared_one_goes() {
    for deleter in ["default", "team"] {
        let start = json!({"env": {"FOO": "1"}});
        let removed = json!({"env": {"ANTHROPIC_API_KEY": "key-deleter-synthetic"}});
        let added = json!({"env": {
            "FOO": "1",
            "BAR": "2",
            "ANTHROPIC_BASE_URL": "https://other.example.test"
        }});
        let name = format!("settings-env-own-{deleter}");
        let (world, files) = after(&name, deleter, [start, removed, added]);
        let of_deleter = json!({"env": {"BAR": "2", "ANTHROPIC_API_KEY": "key-deleter-synthetic"}});
        let of_other = json!({"env": {
            "BAR": "2",
            "ANTHROPIC_BASE_URL": "https://other.example.test"
        }});
        let expected = match deleter {
            "default" => [of_deleter, of_other],
            _ => [of_other, of_deleter],
        };
        assert_eq!(files, expected, "{deleter}");
        assert_eq!(parsed(&base(&world, "team")), json!({"env": {"BAR": "2"}}));
        settled(&world, &files);
    }
}

#[test]
fn a_side_without_env_removes_what_the_base_knows_and_gets_what_is_new() {
    for deleter in ["default", "team"] {
        let start = json!({"theme": "dark", "env": {"FOO": "1"}});
        let removed = json!({"theme": "dark"});
        let added = json!({"theme": "dark", "env": {"FOO": "1", "BAR": "2"}});
        let name = format!("settings-env-absent-{deleter}");
        let (world, files) = after(&name, deleter, [start, removed, added]);
        let merged = json!({"theme": "dark", "env": {"BAR": "2"}});
        assert_eq!(files, [merged.clone(), merged], "{deleter}");
        settled(&world, &files);
    }
}

#[test]
fn a_variable_the_other_side_changed_outlives_the_removal() {
    for deleter in ["default", "team"] {
        let start = json!({"env": {"FOO": "1"}});
        let changed = json!({"env": {"FOO": "changed"}});
        let name = format!("settings-env-changed-{deleter}");
        let (world, files) = after(&name, deleter, [start, json!({"env": {}}), changed.clone()]);
        assert_eq!(files, [changed.clone(), changed], "{deleter}");
        settled(&world, &files);
    }
}

#[test]
fn no_env_is_invented_and_an_emptied_one_stays_an_object() {
    // Nothing but the removal: the side that still held `FOO` unchanged loses it and keeps
    // its (now empty) object; a home that never had `env` gets none.
    for deleter in ["default", "team"] {
        let start = json!({"theme": "dark", "env": {"FOO": "1"}});
        let name = format!("settings-env-shape-{deleter}");
        let removed = json!({"theme": "dark"});
        let (world, files) = after(&name, deleter, [start.clone(), removed.clone(), start]);
        let emptied = json!({"theme": "dark", "env": {}});
        let expected = match deleter {
            "default" => [removed.clone(), emptied],
            _ => [emptied, removed.clone()],
        };
        assert_eq!(files, expected, "{deleter}");
        assert_eq!(parsed(&base(&world, "team")), removed, "{deleter}");
        settled(&world, &files);
    }
}
