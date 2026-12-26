use super::*;
use crate::detect::{RunError, RunOutput};
use crate::i18n::testing::with_lang;

struct Docker(&'static str);

impl Runner for Docker {
    fn run(&self, program: &str, _: &[&str]) -> Result<RunOutput, RunError> {
        if program != r"C:\docker.exe" {
            return Err(RunError::Missing);
        }
        Ok(RunOutput {
            success: true,
            stdout: self.0.into(),
        })
    }
}

fn run(args: &[&str], published: &'static str) -> (Option<i32>, String) {
    let mut out = Vec::new();
    // The CLI switches the language; `with_lang` puts it back.
    let code = with_lang(Lang::De, || {
        let args = args.iter().map(OsString::from);
        handle_with(args, &mut out, &Docker(published), "netstat", |_, _| true)
    });
    (code, String::from_utf8(out).unwrap())
}

#[test]
fn the_cli_names_the_moved_port_and_passes_the_result_on() {
    let args = |lang| {
        let docker = r"C:\docker.exe";
        [
            CLI_ARG,
            lang,
            docker,
            "-p",
            "127.0.0.1:3000:3000",
            "-p",
            "127.0.0.1:53:53/udp",
        ]
    };
    let rest = "-p\n127.0.0.1:3001:3000\n-p\n127.0.0.1:53:53/udp\n-e\n\
                TRAYGENT_PORTS=127.0.0.1:3001:3000,127.0.0.1:53:53/udp\n";
    for (lang, notice) in [
        ("de", "[traygent] Port 3000 ist belegt, diese Session nutzt stattdessen 3001 (Container-Port 3000)."),
        ("en", "[traygent] Port 3000 is in use, this session uses 3001 instead (container port 3000)."),
    ] {
        assert!(notice.is_ascii());
        let (code, out) = run(&args(lang), "127.0.0.1:3000->3000/tcp");
        assert_eq!((code, out), (Some(0), format!("{notice}\n{rest}")));
    }
    let (code, out) = run(&args("de"), "");
    assert_eq!(code, Some(0));
    assert!(out.starts_with("-p\n127.0.0.1:3000:3000\n"), "{out}");
}

#[test]
fn the_cli_ignores_other_calls_and_refuses_broken_ones() {
    assert_eq!(run(&[], ""), (None, String::new()));
    assert_eq!(run(&["--autostart"], ""), (None, String::new()));
    assert_eq!(run(&[CLI_ARG, "de"], ""), (Some(1), String::new()));
    let forged = [CLI_ARG, "de", r"C:\docker.exe", "-p", "--privileged"];
    assert_eq!(run(&forged, ""), (Some(1), String::new()));
}
