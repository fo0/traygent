use super::*;

const PATIENCE: Duration = Duration::from_secs(30);

fn run(script: &str) -> Result<Vec<u8>, Trouble> {
    Shell::here().run(script, PATIENCE, &AtomicBool::new(false))
}

#[test]
fn a_program_is_started_as_its_user_without_a_shell_in_between() {
    let host = crate::testing::windows_host();
    let shell = Shell::new(&host, "Ubuntu 24", "max");
    let wanted = [
        r"C:\Windows\System32\wsl.exe",
        "-d",
        "Ubuntu 24",
        "-u",
        "max",
        "--cd",
        "/",
        "--exec",
    ];
    assert_eq!(shell.prefix, wanted);
}

#[test]
fn a_script_answers_or_says_why_not() {
    let awkward = "it's $HOME `x` \"y\" \\ *";
    let printed = run(&format!("printf %s {}\n", quote(awkward))).unwrap();
    assert_eq!(printed, awkward.as_bytes());
    let failed = |code, said: &str| Err(Trouble::Failed(Some(code), said.into()));
    let failing = "echo out; echo ' first ' >&2; echo last >&2; exit 7\n";
    assert_eq!(run(failing), failed(7, "first"));
    // As `wsl.exe` does.
    assert_eq!(
        run("echo; echo 'No such distribution'; echo Code; exit 1\n"),
        failed(1, "No such distribution")
    );
    assert_eq!(run("exit 3\n"), failed(3, ""));
    let full = "x: Cannot write: No space left on device";
    let late = format!("echo 'x: something else' >&2; echo '{full}' >&2; exit 2\n");
    assert_eq!(run(&late), failed(2, full));
    // More than the pipes hold, on both at once.
    let much = run("seq 200000; seq 200000 >&2\n").unwrap();
    assert!(much.ends_with(b"\n200000\n"));
}

#[test]
fn a_program_gets_all_that_is_written_for_it() {
    let shell = Shell::here();
    let stop = AtomicBool::new(false);
    let write = |mut input: ChildStdin| (0..100_000).try_for_each(|n| writeln!(input, "{n}"));
    let (written, counted) = shell.feed(&["wc", "-l"], PATIENCE, &stop, write).unwrap();
    written.unwrap();
    assert_eq!(String::from_utf8(counted).unwrap().trim(), "100000");
}

#[test]
fn a_missing_program_a_silent_one_and_a_cancelled_one_end() {
    let shell = Shell::here();
    let go = AtomicBool::new(false);
    let nothing = |_: ChildStdin| ();
    let missing = shell.feed(&["no-such-program"], PATIENCE, &go, nothing);
    assert_eq!(missing.unwrap_err(), Trouble::Silent);
    let started = Instant::now();
    let silent = shell.run("exec sleep 600\n", Duration::from_millis(200), &go);
    assert_eq!(silent.unwrap_err(), Trouble::Silent);
    // Its writer stops on its own, as a copy does, and the program for want of input.
    let stop = AtomicBool::new(false);
    let write = |mut input: ChildStdin| {
        let _ = input.write_all(b"some");
        stop.store(true, Ordering::Relaxed);
    };
    let cancelled = shell.feed(
        &["sh", "-c", "cat >/dev/null; exit 2"],
        PATIENCE,
        &stop,
        write,
    );
    assert_eq!(cancelled.unwrap_err(), Trouble::Cancelled);
    // One that does not is ended after its grace, with the writer it keeps waiting.
    let write = |mut input: ChildStdin| while input.write_all(&[0; 4096]).is_ok() {};
    let stuck = shell.feed(&["sleep", "600"], PATIENCE, &stop, write);
    assert_eq!(stuck.unwrap_err(), Trouble::Cancelled);
    assert!(started.elapsed() < PATIENCE);
}
