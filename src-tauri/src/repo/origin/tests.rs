use super::*;
use std::sync::Mutex;

const GIT: &str = r"C:\Program Files\Git\cmd\git.exe";
const FOLDER: &str = r"C:\Code\demo";

/// One fixed answer; records every call.
struct FakeGit {
    reply: Result<RunOutput, RunError>,
    calls: Mutex<Vec<String>>,
}

impl FakeGit {
    fn new(reply: Result<RunOutput, RunError>) -> Self {
        Self {
            reply,
            calls: Mutex::new(Vec::new()),
        }
    }
    fn prints(stdout: &str) -> Self {
        Self::new(Ok(RunOutput {
            success: true,
            stdout: stdout.into(),
        }))
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Runner for FakeGit {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, RunError> {
        let call = format!("{program} {}", args.join(" "));
        self.calls.lock().unwrap().push(call);
        self.reply.clone()
    }
}

fn repo(owner: &str, name: &str) -> Option<RepoRef> {
    Some(RepoRef {
        owner: owner.into(),
        name: name.into(),
    })
}

#[test]
fn only_the_three_github_url_forms_classify() {
    let demo = repo("fo0", "traygent");
    let cases = [
        // The accepted forms, with and without `.git`, as Git prints them.
        ("https://github.com/fo0/traygent.git\n", demo.clone()),
        ("https://github.com/fo0/traygent", demo.clone()),
        ("git@github.com:fo0/traygent.git\n", demo.clone()),
        ("git@github.com:fo0/traygent\r\n", demo.clone()),
        ("ssh://git@github.com/fo0/traygent.git", demo.clone()),
        ("ssh://git@github.com/fo0/traygent", demo.clone()),
        ("HTTPS://GitHub.com/fo0/traygent.git", demo.clone()),
        // A userinfo part is dropped before the host is compared.
        ("https://max@github.com/fo0/traygent.git", demo.clone()),
        (
            "https://max:synthetic-secret@github.com/fo0/traygent.git",
            demo.clone(),
        ),
        ("https://github.com@example.org/fo0/traygent.git", None),
        (
            "https://max@example.org@github.com/fo0/traygent",
            demo.clone(),
        ),
        ("git@github.com@example.org:fo0/traygent.git", None),
        // The SSH forms take exactly the user `git`.
        ("SSH://git@GitHub.com/fo0/traygent", demo),
        ("github.com:fo0/traygent", None),
        ("anyuser@github.com:fo0/traygent", None),
        ("Git@github.com:fo0/traygent", None),
        ("ssh://github.com/fo0/traygent", None),
        ("ssh://anyuser@github.com/fo0/traygent", None),
        ("max@example.org@github.com:fo0/traygent", None),
        ("git@git@github.com:fo0/traygent", None),
        ("ssh://max@example.org@github.com/fo0/traygent", None),
        // A fragment, query or backslash cannot hide another host in front.
        ("https://evil.tld#@github.com/fo0/traygent", None),
        ("https://evil.tld?@github.com/fo0/traygent", None),
        ("https://evil.tld\\@github.com/fo0/traygent", None),
        ("git@github.com:fo0/traygent#x", None),
        // Whitespace or a control character anywhere.
        ("https://github.com/fo0/tray\tgent", None),
        ("https://evil.tld @github.com/fo0/traygent", None),
        ("git@github.com:fo0/traygent\u{7f}", None),
        // The folder field's slug and search forms are no origin.
        ("fo0/traygent", None),
        ("fo0/traygent.git", None),
        ("traygent", None),
        ("github.com/fo0/traygent", None),
        ("www.github.com/fo0/traygent", None),
        // Another host, scheme or port.
        ("https://gitlab.com/fo0/traygent.git", None),
        ("https://github.com.example.org/fo0/traygent.git", None),
        ("https://example.org/github.com/fo0/traygent", None),
        ("https://www.github.com/fo0/traygent", None),
        ("http://github.com/fo0/traygent.git", None),
        ("git://github.com/fo0/traygent.git", None),
        ("https://github.com:443/fo0/traygent.git", None),
        ("ssh://git@github.com:22/fo0/traygent.git", None),
        ("git@gitlab.com:fo0/traygent.git", None),
        // Relative and local paths.
        ("../traygent", None),
        ("./fo0/traygent", None),
        (r"C:\Code\traygent", None),
        ("C:/fo0/traygent", None),
        ("/srv/git/fo0/traygent.git", None),
        ("file:///srv/git/fo0/traygent.git", None),
        // More or less than owner and name, and invalid names.
        ("https://github.com/fo0", None),
        ("https://github.com/fo0/", None),
        ("https://github.com/fo0/traygent/", None),
        ("https://github.com/fo0/traygent/tree/main", None),
        ("https://github.com/fo0/traygent?x=1", None),
        ("https://github.com/fo0/traygent#readme", None),
        ("https://github.com/-fo0/traygent", None),
        ("https://github.com/fo0/..", None),
        ("git@github.com:fo0/tray gent.git", None),
        // Garbage.
        ("", None),
        ("\n", None),
        ("not a url", None),
        (
            "https://github.com/fo0/traygent\nhttps://github.com/a/b\n",
            None,
        ),
        (" https://github.com/fo0/traygent", None),
        ("https://github.com/fo0/traygent\u{0}", None),
        ("://github.com/fo0/traygent", None),
        ("@github.com", None),
    ];
    for (origin, expected) in cases {
        assert_eq!(classify(origin), expected, "{origin:?}");
    }
}

#[test]
fn the_search_stops_above_the_folders_parent() {
    let args = |folder| ["-C", folder, "config"];
    assert_eq!(ceiling(&args(r"C:\Code\demo")), Some(r"C:\Code"));
    assert_eq!(ceiling(&args(r"C:\Code\demo\")), Some(r"C:\Code"));
    assert_eq!(ceiling(&args(r"C:\Code")), Some(r"C:\"));
    assert_eq!(ceiling(&args("/srv/demo")), Some("/srv"));
    assert_eq!(ceiling(&args("/srv")), Some("/"));
    // A drive root has no parent: no ceiling.
    assert_eq!(ceiling(&args(r"C:\")), None);
    assert_eq!(ceiling(&args("C:")), None);
    assert_eq!(ceiling(&args("/")), None);
    // Only a leading `-C` names the folder.
    assert_eq!(ceiling(&["config", "-C", r"C:\Code\demo"]), None);
    assert_eq!(ceiling(&["-C"]), None);
}

#[test]
fn a_parent_holding_the_list_separator_is_no_single_ceiling() {
    assert!(is_single_entry(r"C:\Code", ';'));
    assert!(is_single_entry("/srv", ':'));
    // A drive letter's colon is no separator on Windows.
    assert!(is_single_entry(r"C:\", ';'));
    assert!(!is_single_entry(r"C:\Code;old", ';'));
    assert!(!is_single_entry("/srv/a:b", ':'));
}

#[test]
fn the_read_is_one_config_call_and_returns_only_owner_and_name() {
    let git = FakeGit::prints("https://max:synthetic-secret@github.com/fo0/traygent.git\n");
    assert_eq!(
        read(&git, GIT, FOLDER),
        Ok(repo("fo0", "traygent").unwrap())
    );
    assert_eq!(
        git.calls(),
        [format!(
            "{GIT} -C {FOLDER} config --local --no-includes --get remote.origin.url"
        )]
    );
}

#[test]
fn a_network_path_is_refused_before_git_runs() {
    let git = FakeGit::prints("https://github.com/fo0/traygent.git\n");
    assert_eq!(
        read(&git, GIT, r"\\nas\share\demo"),
        Err("Cloud braucht einen lokalen Ordner.".into())
    );
    assert_eq!(
        read(&git, "git.exe", FOLDER),
        Err("Der Pfad zu Git ist kein absoluter Windows-Pfad.".into())
    );
    assert!(git.calls().is_empty());
}

#[test]
fn every_other_outcome_is_no_github_repository_without_the_origin_in_the_error() {
    let needs_repo = Err("Cloud braucht ein GitHub-Repository.".to_string());
    let secret = "https://max:synthetic-secret@example.org/fo0/traygent.git\n";
    let failed = |stdout: &str| {
        Ok(RunOutput {
            success: false,
            stdout: stdout.into(),
        })
    };
    for reply in [
        FakeGit::prints(secret).reply,
        FakeGit::prints("fo0/traygent\n").reply,
        FakeGit::prints("").reply,
        // No repository, no origin, dubious ownership: Git exits non-zero.
        failed(""),
        failed("https://github.com/fo0/traygent.git\n"),
        Err(RunError::Timeout),
        Err(RunError::Failed),
    ] {
        let git = FakeGit::new(reply);
        assert_eq!(read(&git, GIT, FOLDER), needs_repo);
        assert_eq!(git.calls().len(), 1);
    }
    let gone = FakeGit::new(Err(RunError::Missing));
    assert_eq!(
        read(&gone, GIT, FOLDER),
        Err("Git ist nicht installiert.".into())
    );
}

/// The real runner against synthetic programs only; never the developer machine's Git.
#[cfg(unix)]
mod process {
    use super::*;

    fn sh(script: &str, timeout: Duration) -> Result<RunOutput, RunError> {
        GitRunner { timeout }.run("/bin/sh", &["-c", script])
    }

    #[test]
    fn the_child_gets_a_cleared_environment_without_git_variables() {
        std::env::set_var("GIT_DIR", "/synthetic/inherited");
        std::env::set_var("GIT_CONFIG_GLOBAL", "/synthetic/inherited");
        std::env::set_var("GIT_ASKPASS", "/synthetic/inherited");
        std::env::set_var("TRAYGENT_SYNTHETIC", "inherited");
        let script = "test -z \"$GIT_DIR$GIT_CONFIG_GLOBAL$GIT_ASKPASS$TRAYGENT_SYNTHETIC\" \
                      && test -z \"${GIT_CEILING_DIRECTORIES+set}\" \
                      && test \"$GIT_TERMINAL_PROMPT\" = 0 && test \"$PWD\" = / \
                      && ! read -r line && printf fixture-output && printf diagnostic >&2";
        let output = sh(script, TIMEOUT).unwrap();
        assert!(output.success);
        assert_eq!(output.stdout, "fixture-output");
        assert!(!sh("exit 3", TIMEOUT).unwrap().success);
    }

    /// GNU `env -C <dir>` stands in for `git -C <folder>`: the runner sets the ceiling from
    /// the arguments of every run it makes.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_child_gets_the_folders_parent_as_ceiling() {
        let ceiling = |folder: &str| {
            let script = "printf %s \"${GIT_CEILING_DIRECTORIES-unset}\"";
            GitRunner::default()
                .run("/usr/bin/env", &["-C", folder, "/bin/sh", "-c", script])
                .unwrap()
                .stdout
        };
        assert_eq!(ceiling("/usr/bin"), "/usr");
        assert_eq!(ceiling("/usr"), "/");
        assert_eq!(ceiling("/"), "unset");
    }

    /// A parent that Git would split is refused before anything starts.
    #[test]
    fn a_folder_whose_parent_holds_the_list_separator_is_refused() {
        let script = "printf started";
        assert_eq!(
            GitRunner::default().run("/bin/sh", &["-C", "/srv/a:b/demo", "-c", script]),
            Err(RunError::Failed)
        );
    }

    #[test]
    fn output_is_capped_and_a_hanging_child_times_out() {
        assert_eq!(
            sh("head -c 4096 /dev/zero | tr '\\0' a", TIMEOUT)
                .unwrap()
                .stdout
                .len(),
            MAX_OUTPUT
        );
        assert_eq!(
            sh("head -c 4097 /dev/zero | tr '\\0' a", TIMEOUT),
            Err(RunError::Failed)
        );
        assert_eq!(sh("printf '\\377'", TIMEOUT), Err(RunError::Failed));
        let start = std::time::Instant::now();
        assert_eq!(
            sh("sleep 10", Duration::from_millis(100)),
            Err(RunError::Timeout)
        );
        assert!(start.elapsed() < Duration::from_secs(3));
        assert_eq!(TIMEOUT, Duration::from_secs(5));
    }

    #[test]
    fn a_relative_or_missing_program_does_not_run() {
        let runner = GitRunner::default();
        assert_eq!(runner.run("git", &["--version"]), Err(RunError::Failed));
        assert_eq!(
            runner.run("/nonexistent/git", &["--version"]),
            Err(RunError::Missing)
        );
    }
}
