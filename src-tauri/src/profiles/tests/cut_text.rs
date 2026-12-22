//! Half a surrogate pair in a CLI file (#220): `JSON.stringify` writes it for a cut emoji. It
//! is valid JSON that no Rust string holds, and it must not stop the sync. Synthetic data only.
use super::*;
use crate::profiles::node::{to_file, Node};

fn object(text: &str) -> Node {
    Node::Object(Node::parse_object(text.as_bytes()).unwrap_or_else(|| panic!("{text}")))
}

fn settings(world: &World, id: &str) -> PathBuf {
    world.dir(id).join("settings.json")
}

/// Neither file holds anything but its text; the layout is the one of [`to_file`].
fn compact(path: &Path) -> String {
    read(path).replace([' ', '\n'], "")
}

#[test]
fn a_cut_emoji_does_not_stop_the_state_file_and_unchanged_entries_keep_their_bytes() {
    let world = World::new("cut-state");
    // In a shared field, in a field of its own side, and in a key nothing reads.
    let project = r#""C:/a":{"display":"\u0063ut \uD83D","lastPrompt":"own \ud83d","n":1.50}"#;
    let ours = format!(
        r#"{{"userID":"d","tip \ud83d":"x \ud83d","mcpServers":{{"docs":{{"command":"d"}}}},"projects":{{{project}}}}}"#
    );
    write(&world.state("default"), &ours);
    write(
        &world.state("team"),
        r#"{"userID":"t","mcpServers":{"gh":{"command":"g"}},"projects":{"C:/b":{}}}"#,
    );
    world.synced(&["team"], 1);
    let (default, team) = (read(&world.state("default")), read(&world.state("team")));
    // The changed keys are written anew, the project entry in them is not.
    assert_eq!(
        default,
        format!(
            r#"{{"userID":"d","tip \ud83d":"x \ud83d","mcpServers":{{"docs":{{"command":"d"}},"gh":{{"command":"g"}}}},"projects":{{{project},"C:/b":{{}}}}}}"#
        )
    );
    // It travels without its own field, written as the CLI writes it.
    assert!(
        team.contains(r#""C:/a":{"display":"cut \ud83d","n":1.50}"#),
        "{team}"
    );
    assert!(!team.contains("own ") && !team.contains("tip "), "{team}");
    let base = read(&world.dir("team").join(".traygent-base/.claude.json"));
    assert!(base.contains(r#""display": "cut \ud83d""#) && !base.contains("own "));
    let settled = |world: &World| -> Vec<_> {
        let files = tree(world.home()).into_iter();
        files
            .filter(|(path, _, _)| !path.ends_with(MARKER))
            .collect()
    };
    let before = settled(&world);
    world.synced(&["team"], 2);
    assert_eq!(settled(&world), before);
    // The base knows the entry by its value: its removal travels.
    write(
        &world.state("team"),
        &team.replace(
            r#""C:/a":{"display":"cut \ud83d","n":1.50}"#,
            r#""C:/c":{}"#,
        ),
    );
    world.synced(&["team"], 3);
    assert!(!read(&world.state("default")).contains("C:/a"));
}

#[test]
fn a_key_with_half_a_pair_is_a_key_of_its_own() {
    let world = World::new("cut-keys");
    write(
        &world.state("default"),
        r#"{"projects":{"C:/\ud83d":{"n":1},"C:/\ud83e":{"n":2},"C:/\ufffd":{"n":3}}}"#,
    );
    // The same key in other escapes, one more, and a field that belongs to its side.
    write(
        &world.state("team"),
        r#"{"projects":{"\u0043:/\uD83D":{"n":1,"last\ud83d":"own"},"C:/\ude00":{"n":4}}}"#,
    );
    world.synced(&["team"], 1);
    assert_eq!(
        read(&world.state("default")),
        r#"{"projects":{"C:/\ud83d":{"n":1},"C:/\ud83e":{"n":2},"C:/�":{"n":3},"C:/\ude00":{"n":4}}}"#
    );
    assert_eq!(
        read(&world.state("team")),
        r#"{"projects":{"C:/\ud83d":{"n":1,"last\ud83d":"own"},"C:/\ude00":{"n":4},"C:/\ud83e":{"n":2},"C:/�":{"n":3}}}"#
    );
}

#[test]
fn the_settings_merge_and_keep_the_sign_in_apart_with_half_a_pair_anywhere() {
    let world = World::new("cut-settings");
    own(&world, "team");
    write(
        &settings(&world, "default"),
        r#"{"permissions":{"allow":["A","Bash(\ud83d)","Bash(\ud83e)"]},"env":{"ANTHROPIC_\ud83d":"d"}}"#,
    );
    write(
        &settings(&world, "team"),
        r#"{"apiKeyHelper":"t \ud83d","permissions":{"allow":["Bash(\uD83D)","B"]}}"#,
    );
    world.synced(&["team"], 1);
    let allow = r#""permissions":{"allow":["A","Bash(\ud83d)","Bash(\ud83e)","B"]}"#;
    assert_eq!(
        compact(&settings(&world, "default")),
        format!(r#"{{{allow},"env":{{"ANTHROPIC_\ud83d":"d"}}}}"#)
    );
    assert_eq!(
        compact(&settings(&world, "team")),
        format!(r#"{{"apiKeyHelper":"t\ud83d",{allow}}}"#)
    );
    let base = world.dir("team").join(".traygent-base/settings.json");
    assert_eq!(compact(&base), format!("{{{allow}}}"));
    // An item one side removed goes on the other, the one beside it stays.
    write(
        &settings(&world, "team"),
        r#"{"apiKeyHelper":"t \ud83d","permissions":{"allow":["A","Bash(\uD83E)","B"]}}"#,
    );
    world.synced(&["team"], 2);
    assert!(compact(&settings(&world, "default")).contains(r#"["A","Bash(\ud83e)","B"]"#));
}

#[test]
fn half_a_pair_equals_itself_in_any_spelling_and_nothing_else() {
    let same = [
        r#"{"a":"cut \ud83d"}"#,
        r#"{"a":"cut \uD83D"}"#,
        r#"{"\u0061":"\u0063ut \uD83d"}"#,
    ];
    for text in same {
        assert_eq!(object(text), object(same[0]), "{text}");
        let printed = to_file(&Node::parse_object(text.as_bytes()).unwrap());
        assert_eq!(printed, b"{\n  \"a\": \"cut \\ud83d\"\n}\n", "{text}");
    }
    let others = [
        r#"{"a":"cut \ud83e"}"#,
        r#"{"a":"cut \ude00"}"#,
        r#"{"a":"cut \\ud83d"}"#,
        r#"{"a":"cut \ufffd"}"#,
        r#"{"a":"cut d83d"}"#,
        // The last code point there is, with and without what looks like an escape behind it.
        r#"{"a":"cut \udbff\udfff"}"#,
        r#"{"a":"cut \udbff\udfffd83d"}"#,
        r#"{"a":"cut \udbff\udfff\ud83d"}"#,
        r#"{"a":"cut \udbff\udfff\udbff\udfff"}"#,
        "{\"a\":\"cut \u{10FFFF}\u{10FFFF}d83d\"}",
        // A whole pair, and two halves in the wrong order.
        r#"{"a":"cut \ud83d\ude00"}"#,
        r#"{"a":"cut \ude00\ud83d"}"#,
        r#"{"a":"cut \ud83d\ud83d"}"#,
        r#"{"a":"cut \ud83d\n"}"#,
    ];
    let mut all = others.map(object).to_vec();
    all.push(object(same[0]));
    for (at, one) in all.iter().enumerate() {
        for (other, two) in all.iter().enumerate() {
            assert_eq!(one == two, at == other, "{one:?} {two:?}");
        }
        let Node::Object(entries) = one else {
            panic!("{one:?}");
        };
        let printed = String::from_utf8(to_file(entries)).unwrap();
        assert_eq!(&object(&printed), one, "{printed}");
    }
    assert_eq!(object(r#"{"a":"\ud83d\ude00"}"#), object(r#"{"a":"😀"}"#));
}

#[test]
fn text_that_is_no_json_is_still_refused() {
    for bad in [
        r#""\ud83""#,
        r#""\ud83d\u12""#,
        r#""\uD8ZZ""#,
        r#""\ud83d\x""#,
        "\"\\ud83d\n\"",
        "\"\\ud83d\u{1}\"",
        r#""\ud83d"#,
    ] {
        for text in [
            format!(r#"{{"mcpServers":{{"a":{bad}}}}}"#),
            format!(r#"{{"mcpServers":{{{bad}:1}}}}"#),
            format!(r#"{{{bad}:1}}"#),
        ] {
            let world = World::new("cut-invalid");
            write(&world.state("default"), &text);
            write(&settings(&world, "default"), &text);
            write(&world.state("team"), "{}");
            write(&settings(&world, "team"), "{}");
            let reports = world.sync(&["team"], 1);
            assert_eq!(
                reports[0].errors,
                [
                    "settings.json: ist kein lesbares JSON-Objekt und bleibt unverändert",
                    ".claude.json: ist kein lesbares JSON und bleibt unverändert"
                ],
                "{text}"
            );
            assert_eq!(read(&world.state("default")), text);
            assert_eq!(read(&settings(&world, "default")), text);
        }
    }
}

#[test]
fn the_account_is_shown_beside_half_a_pair() {
    let world = World::new("cut-status");
    write(
        &world.state("team"),
        r#"{"tip \ud83d":1,"oauthAccount":{"emailAddress":"team@example.test","organizationName":"Team \ud83d GmbH","x\ud83d":1}}"#,
    );
    let facts = status::read(&world.homes, CLAUDE, "team");
    assert_eq!(facts.account.as_deref(), Some("team@example.test"));
    assert_eq!(facts.organization.as_deref(), Some("Team � GmbH"));
}
