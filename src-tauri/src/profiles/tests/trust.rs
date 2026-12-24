//! The trust entry of a Docker workspace in the state file (#234).
use super::*;
use crate::profiles::replace::AT_LOOK;
use crate::profiles::trust::trust;

const FOLDER: &str = "/workspace/demo-1234abcd";

fn state(name: &str, text: &str) -> (TempDir, PathBuf) {
    let temp = TempDir::new(name);
    let path = temp.0.join(".claude.json");
    std::fs::write(&path, text).unwrap();
    (temp, path)
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn the_folder_is_trusted_and_every_other_byte_stays() {
    let (temp, path) = state("trust-new", DEFAULT_STATE);
    trust(&path, FOLDER).unwrap();
    let old = "\"C:/Code/demo\": {\n      \"hasTrustDialogAccepted\": true\n    }";
    let new =
        format!("{old},\n    \"{FOLDER}\": {{\n      \"hasTrustDialogAccepted\": true\n    }}");
    assert_eq!(text(&path), DEFAULT_STATE.replace(old, &new));
    assert_eq!(temp.entries(), [".claude.json"]);

    // Inside an entry the CLI has made, in a file without line breaks, behind a BOM.
    let input = format!("\u{feff}{{\"n\":1.50,\"projects\":{{\"{FOLDER}\":{{\"lastCost\":0.10,\"hasTrustDialogAccepted\":false}}}},\"z\":\"\\u00e4\"}}");
    let (_temp, path) = state("trust-compact", &input);
    trust(&path, FOLDER).unwrap();
    assert_eq!(text(&path), input.replace("false", "true"));

    let (_temp, path) = state("trust-crlf", &TEAM_STATE.replace('\n', "\r\n"));
    trust(&path, FOLDER).unwrap();
    let last = "\"numStartups\": 1";
    let entry = format!("{last},\n  \"projects\": {{\n    \"{FOLDER}\": {{\n      \"hasTrustDialogAccepted\": true\n    }}\n  }}");
    assert_eq!(
        text(&path),
        TEAM_STATE.replace(last, &entry).replace('\n', "\r\n")
    );
}

#[test]
fn a_missing_file_gets_only_this_entry() {
    let temp = TempDir::new("trust-missing");
    let path = temp.0.join(".claude.json");
    trust(&path, FOLDER).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text(&path)).unwrap();
    let entry = serde_json::json!({ "projects": { FOLDER: { "hasTrustDialogAccepted": true } } });
    assert_eq!(value, entry);
}

#[test]
fn a_trusted_folder_writes_nothing() {
    let (_temp, path) = state("trust-again", DEFAULT_STATE);
    trust(&path, "C:/Code/demo").unwrap();
    assert_eq!(text(&path), DEFAULT_STATE);
    trust(&path, FOLDER).unwrap();
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(old)
        .unwrap();
    trust(&path, FOLDER).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), old);
}

#[test]
fn a_file_of_another_shape_is_left_alone_and_named() {
    let entry = format!("{{\"projects\":{{\"{FOLDER}\":[]}}}}");
    for (input, reason) in [
        (
            "{\"projects\":null}",
            ".claude.json: „projects“ ist kein Objekt und bleibt unverändert".to_string(),
        ),
        (
            &entry,
            format!(".claude.json: „{FOLDER}“ ist kein Objekt und bleibt unverändert"),
        ),
        (
            "{\"projects\":",
            ".claude.json: ist kein lesbares JSON und bleibt unverändert".into(),
        ),
        (
            "",
            ".claude.json: ist kein lesbares JSON und bleibt unverändert".into(),
        ),
    ] {
        let (_temp, path) = state("trust-odd", input);
        assert_eq!(trust(&path, FOLDER), Err(reason), "{input}");
        assert_eq!(text(&path), input);
    }
}

#[test]
fn a_file_a_session_writes_meanwhile_keeps_what_it_wrote() {
    let (temp, path) = state("trust-meanwhile", DEFAULT_STATE);
    AT_LOOK.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(|path: &Path| {
            std::fs::write(path, TEAM_STATE).unwrap()
        }));
    });
    let result = trust(&path, FOLDER);
    AT_LOOK.with(|hook| *hook.borrow_mut() = None);
    assert_eq!(result, Err(".claude.json: wurde gerade geändert".into()));
    assert_eq!(text(&path), TEAM_STATE);
    assert_eq!(temp.entries(), [".claude.json"]);
}
