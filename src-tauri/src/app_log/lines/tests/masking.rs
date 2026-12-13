//! The hard cases of the #193 masking: a path with spaces, a UNC path, a “ inside a quoted
//! value, flag-shaped extra arguments, a value that holds `reason=` or a line break, and the
//! real `Err` texts of the codebase. Every value below is a synthetic fixture.
use super::*;
use crate::app_log::sanitise;
use crate::detect::{RunError, RunOutput, Runner};
use crate::models::AgentProfile;

/// What a line reads as in the file: the write point's mask, then [`sanitise`].
fn written(line: &str) -> String {
    sanitise(&mask_reason(line))
}

#[test]
fn a_path_with_spaces_or_a_unc_path_is_masked_to_the_end_of_the_reason() {
    let cases = [
        (
            r"Ordner C:\Users\Max Mustermann\My Repo fehlt.",
            "Ordner <v>.",
        ),
        (
            r"Ordner \\fileserver\Max Mustermann\Kunde Geheim ist nicht erreichbar.",
            "Ordner <v>.",
        ),
        ("Der Pfad ~/Max Mustermann/repo fehlt!", "Der Pfad <v>!"),
    ];
    for (error, expected) in cases {
        let masked = reason(error);
        assert_eq!(masked, expected);
        assert_clean(
            &masked,
            &["Max", "Mustermann", "Repo", "fileserver", "Kunde", "Geheim"],
        );
    }
}

#[test]
fn a_closing_quote_inside_a_quoted_value_does_not_end_the_mask() {
    let error = "Profilname „Privat “Max Mustermann GmbH“ für Claude Code ist doppelt vergeben.";
    let masked = reason(error);
    assert_eq!(
        masked,
        "Profilname „<v>“ für Claude Code ist doppelt vergeben."
    );
    assert_clean(&masked, &["Privat", "Max", "Mustermann", "GmbH"]);
    // Two quoted values: everything from the first „ to the last “ goes.
    let masked = reason("Name „Max“ und „Erika“ sind doppelt.");
    assert_eq!(masked, "Name „<v>“ sind doppelt.");
}

#[test]
fn a_value_holding_reason_or_a_line_break_cannot_forge_or_split_a_line() {
    let error = "Profilname „x reason=ok\nINFO forged C:\\Users\\Max“ ist doppelt vergeben.";
    let line = written(&format!("ipc save_settings -> failed 1ms reason={error}"));
    assert_eq!(
        line,
        "ipc save_settings -> failed 1ms reason=Profilname „<v>“ ist doppelt vergeben."
    );
    // A raw error a call site pasted unmasked is masked at the write point.
    let raw = "update install failed: reason=Ordner C:\\Users\\Max Mustermann\\x\nfehlt";
    let line = written(raw);
    assert_eq!(line, "update install failed: reason=Ordner <v>");
    assert_clean(&line, &["Max", "\n", "fehlt"]);
    assert_eq!(written("popup show cause=tray"), "popup show cause=tray");
}

#[test]
fn flag_shaped_extra_arguments_are_masked_whatever_they_look_like() {
    let argv: Vec<String> = [
        "--permission-mode",
        "auto",
        "-m",
        "gpt-private",
        // The user's extra arguments: a flag lookalike, glued values, `--flag=value`, and
        // even a copy of one of Traygent's own flags.
        "--janedoe-secret-project",
        "-mgpt-private",
        "-pMyClientName",
        "--flag=value",
        "--model",
    ]
    .iter()
    .map(|arg| arg.to_string())
    .collect();
    let shape = argv_shape(&argv, 5);
    assert_eq!(shape, "--permission-mode <v> -m <v> <v> <v> <v> <v> <v>");
    assert_clean(
        &shape,
        &["janedoe", "gpt-private", "MyClientName", "flag", "value"],
    );
    // A glued value outside the extras is no exact own flag either.
    assert_eq!(argv_shape(&argv[5..7], 0), "<v> <v>");
}

#[test]
fn a_sync_problem_keeps_recipe_names_and_masks_user_added_ones() {
    let fixed = |name: &str| name == "settings.json" || name == ".claude.json";
    let problems = "settings.json: Datei ist gesperrt. · Max-Kundenakten: Link fehlt. · \
                    .claude.json: Ordner C:\\Users\\Max Mustermann fehlt.";
    let line = sync_problems(problems, fixed);
    assert_eq!(
        line,
        "settings.json: Datei ist gesperrt. · <v>: Link fehlt. · .claude.json: Ordner <v>."
    );
    assert_clean(&line, &["Max", "Kundenakten", "Mustermann"]);
}

struct Origin(&'static str);

impl Runner for Origin {
    fn run(&self, _program: &str, _args: &[&str]) -> Result<RunOutput, RunError> {
        Ok(RunOutput {
            success: true,
            stdout: self.0.into(),
        })
    }
}

fn profile(id: &str, label: &str) -> AgentProfile {
    AgentProfile {
        id: id.into(),
        label: label.into(),
        icon: None,
    }
}

/// The real refusals of the codebase, driven through their own validators, lose every user
/// value on the way into a `reason=`.
#[test]
fn real_refusals_of_the_codebase_lose_their_user_values() {
    let mut settings = AppSettings::default();
    settings.profiles.claude = vec![
        profile("work", "Max “Privat"),
        profile("home", "max “privat"),
    ];
    let duplicate = crate::settings::validate(&settings).unwrap_err();
    assert!(duplicate.contains("“privat“"), "{duplicate}");

    let read = crate::service::OriginRead {
        git: r"C:\Program Files\Git\cmd\git.exe".into(),
        folder: r"C:\Users\Max Mustermann\Kunde".into(),
        expected: Some(crate::models::RepoRef {
            owner: "max-mustermann".into(),
            name: "kunde-geheim".into(),
        }),
    };
    let foreign = read
        .run(&Origin("https://github.com/someone/else.git\n"))
        .unwrap_err();
    assert!(foreign.contains("max-mustermann/kunde-geheim"), "{foreign}");

    let (cli, _) = crate::github::fakes::FakeGh::default().cli();
    let api = crate::github::fakes::FakeApi::default().user(6, "someone-else");
    let vault = crate::github::vault::MemoryVault::default();
    let login = crate::github::import_local("fixture-alex", &cli, &vault, &api).unwrap_err();
    assert!(login.contains("fixture-alex"), "{login}");

    for error in [&duplicate, &foreign, &login] {
        let line = written(&format!("ipc x -> failed 1ms reason={}", reason(error)));
        assert_clean(
            &line,
            &["Max", "max", "Privat", "privat", "kunde", "fixture-alex"],
        );
        assert!(line.contains("reason="), "{line}");
    }
}
