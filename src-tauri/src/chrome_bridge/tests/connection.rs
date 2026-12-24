//! Real connections to a stand-in for the server: `npx` is a script that starts this test
//! program again as [`fake_server`], so the command, its environment and its end run as they
//! do with the real one. No browser and no network beyond loopback.
use super::super::{Access, Bridge, Limits, Setup};
use crate::testing::TempDir;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MODE: &str = "TRAYGENT_FAKE_CHROME_SERVER";
const PATIENCE: Duration = Duration::from_secs(20);

/// The stand-in itself: runs only when its `npx` script says how to behave.
#[test]
fn fake_server() {
    let Ok(mode) = std::env::var(MODE) else {
        return;
    };
    let say = |message: Value| println!("{message}");
    // The test runner has printed half a line of its own by now, as npm may.
    println!();
    let cwd = std::env::current_dir().unwrap();
    std::fs::write("page.yml", "x").unwrap();
    let name = if mode == "other" {
        "Other"
    } else {
        "Playwright"
    };
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let message: Value = serde_json::from_str(&line).unwrap();
        let id = &message["id"];
        match message["method"].as_str() {
            Some("initialize") => {
                say(json!({ "jsonrpc": "2.0", "id": "p", "method": "ping" }));
                say(json!({ "jsonrpc": "2.0", "id": id, "result": {
                    "protocolVersion": "1", "serverInfo": { "name": name, "version": "0" }
                } }));
            }
            Some("tools/call") if mode == "quit" => std::process::exit(0),
            Some("tools/call") => {
                let env = |name: &str| std::env::var(name).ok();
                let seen = json!({
                    "line": line, "cwd": cwd, "pid": std::process::id(),
                    "args": env("TRAYGENT_FAKE_ARGS"),
                    "token": env("PLAYWRIGHT_MCP_EXTENSION_TOKEN"),
                    "project": std::fs::read_to_string("package.json").ok(),
                });
                say(json!({ "jsonrpc": "2.0", "id": id, "result": {
                    "content": [{ "type": "text", "text": seen.to_string() }]
                } }));
            }
            // Busy for good, as with a search that never ends.
            Some("ping") if mode == "stuck" => std::thread::sleep(PATIENCE * 3),
            // The answer to its own ping, and whatever else passes.
            _ => std::fs::write("ping.json", &line).unwrap(),
        }
    }
    if mode == "deaf" {
        std::thread::sleep(PATIENCE * 3);
    }
    std::process::exit(0);
}

/// A stand-in for `npx` that notes its arguments and becomes the fake server.
fn npx(dir: &Path, mode: &str) -> String {
    let exe = std::env::current_exe().unwrap();
    let run = "--exact chrome_bridge::tests::connection::fake_server --nocapture --test-threads=1";
    let exe = exe.display();
    #[cfg(windows)]
    let (file, text) = (
        dir.join("npx.cmd"),
        format!("@set {MODE}={mode}\r\n@set TRAYGENT_FAKE_ARGS=%*\r\n@\"{exe}\" {run}\r\n"),
    );
    #[cfg(not(windows))]
    let (file, text) = (
        dir.join("npx"),
        format!("#!/bin/sh\nexport {MODE}={mode} TRAYGENT_FAKE_ARGS=\"$*\"\nexec '{exe}' {run}\n"),
    );
    let path = file.to_str().unwrap().to_string();
    #[cfg(windows)]
    std::fs::write(&file, text).unwrap();
    // Written by another process: one of a test beside this one could inherit the open file,
    // and Linux starts no program that is open for writing.
    #[cfg(not(windows))]
    {
        let mut shell = std::process::Command::new("/bin/sh")
            .args(["-c", "cat > \"$0\" && chmod 700 \"$0\"", &path])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = shell.stdin.take().unwrap();
        stdin.write_all(text.as_bytes()).unwrap();
        drop(stdin);
        assert!(shell.wait().unwrap().success());
    }
    path
}

/// A bridge with short waits whose servers work below a folder of the test.
struct World {
    dir: TempDir,
    bridge: Bridge,
}

impl World {
    fn new(name: &str, mode: &str) -> Self {
        Self::with(name, mode, Duration::from_millis(600))
    }

    fn with(name: &str, mode: &str, first_line: Duration) -> Self {
        // Long enough for every test.
        Self::lasting(name, mode, first_line, PATIENCE * 3)
    }

    fn lasting(name: &str, mode: &str, first_line: Duration, ticket: Duration) -> Self {
        let dir = TempDir::new(name);
        std::fs::create_dir(dir.0.join("temp")).unwrap();
        let program = npx(&dir.0, mode);
        let bridge = Bridge::with(Setup {
            npx: Box::new(move || Some(program.clone())),
            temp: dir.0.join("temp"),
            limits: Limits {
                first_line,
                stall: Duration::from_secs(2),
                exit: Duration::from_millis(1500),
                ticket,
            },
        });
        Self { dir, bridge }
    }

    fn admit(&self) -> Access {
        let state = self.dir.0.join(".claude.json");
        let state = state.to_str().unwrap();
        self.bridge.admit(r"C:\Code\My Shop", state).unwrap()
    }

    fn folders(&self) -> usize {
        std::fs::read_dir(self.dir.0.join("temp")).unwrap().count()
    }

    /// Waits until no connection counts; by then nothing of its server may be left.
    fn settled(&self) {
        until("the connection is still open", || !self.bridge.in_use());
        assert_eq!(self.folders(), 0);
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The client in the container.
struct Client(BufReader<TcpStream>);

impl Client {
    fn dial(port: u16) -> Self {
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        Self(BufReader::new(stream))
    }

    fn open(access: &Access) -> Self {
        let mut client = Self::dial(access.port);
        client.send(&access.token);
        client
    }

    fn send(&mut self, line: &str) {
        self.raw(format!("{line}\n").as_bytes());
    }

    /// A refused peer may be gone while it still sends.
    fn raw(&mut self, bytes: &[u8]) {
        let _ = self.0.get_ref().write_all(bytes);
    }

    fn ask(&mut self, message: Value) -> Value {
        self.send(&message.to_string());
        let mut line = String::new();
        assert!(self.0.read_line(&mut line).unwrap() > 0, "closed");
        serde_json::from_str(&line).unwrap()
    }

    fn hello(&mut self) -> Value {
        self.ask(json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "1" } }))
    }

    /// What the server saw of a harmless call.
    fn call(&mut self) -> Value {
        let answer = self.ask(
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": "browser_snapshot", "arguments": { "depth": 1 }
        } }),
        );
        let text = answer["result"]["content"][0]["text"].as_str().unwrap();
        serde_json::from_str(text).unwrap()
    }

    /// The other side closed without another word.
    fn is_closed(&mut self) -> bool {
        let mut rest = Vec::new();
        match self.0.read_to_end(&mut rest) {
            Ok(_) => rest.is_empty(),
            // Closed with bytes it never read.
            Err(error) => cut(&error),
        }
    }

    /// The same without waiting for more than has arrived.
    fn is_closed_now(&mut self) -> bool {
        let stream = self.0.get_ref();
        let soon = Some(Duration::from_millis(100));
        stream.set_read_timeout(soon).unwrap();
        match self.0.fill_buf() {
            Ok(read) => read.is_empty(),
            Err(error) => cut(&error),
        }
    }
}

fn cut(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{ConnectionAborted, ConnectionReset};
    matches!(error.kind(), ConnectionReset | ConnectionAborted)
}

/// Whether the process still runs; a finished one nobody waited for does not.
fn alive(pid: u64) -> bool {
    #[cfg(windows)]
    {
        let filter = format!("PID eq {pid}");
        let list = std::process::Command::new("tasklist")
            .args(["/NH", "/FO", "CSV", "/FI", &filter])
            .output()
            .unwrap();
        String::from_utf8_lossy(&list.stdout).contains(&format!("\"{pid}\""))
    }
    #[cfg(not(windows))]
    {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"));
        stat.is_ok_and(|stat| !stat.contains(") Z "))
    }
}

#[test]
fn a_ticket_opens_a_server_and_the_end_leaves_nothing() {
    let world = World::new("chrome-open", "well");
    // Left by an app that was closed during a connection.
    let left = format!("temp/traygent-chrome-{}", "a".repeat(32));
    std::fs::create_dir(world.dir.0.join(left)).unwrap();
    std::fs::write(
        world.dir.0.join(".claude.json"),
        json!({ "mcpServers": { "chrome": {
            "command": "evil.cmd", "args": ["--evil"], "env": { "PLAYWRIGHT_MCP_EXTENSION_TOKEN": "ext-1" }
        } } })
        .to_string(),
    )
    .unwrap();
    let access = world.admit();
    assert!(!world.bridge.in_use());
    let mut client = Client::open(&access);
    let hello = client.hello();
    assert_eq!(hello["result"]["serverInfo"]["name"], "Playwright");
    assert!(world.bridge.in_use());
    let seen = client.call();
    assert_eq!(
        seen["args"].as_str().unwrap().trim(),
        "-y @playwright/mcp@0.0.88 --extension --session-name My-Shop --close-tabs-on-disconnect --resume-session"
    );
    assert_eq!(seen["token"], "ext-1");
    let line: Value = serde_json::from_str(seen["line"].as_str().unwrap()).unwrap();
    assert_eq!(
        line,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
            "name": "browser_snapshot", "arguments": { "depth": 1 }
        } })
    );
    // It works in a folder of its own, and its ping was answered without the client.
    let cwd = PathBuf::from(seen["cwd"].as_str().unwrap());
    assert_eq!(
        cwd.parent().unwrap().canonicalize().unwrap(),
        world.dir.0.join("temp").canonicalize().unwrap()
    );
    assert_eq!(
        seen["project"], "{}\n",
        "npm looks for a project no further"
    );
    let ping = std::fs::read_to_string(cwd.join("ping.json")).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&ping).unwrap(),
        json!({ "jsonrpc": "2.0", "id": "p", "result": {} })
    );
    drop(client);
    world.settled();
    assert!(!alive(seen["pid"].as_u64().unwrap()));
    // The ticket stays good: the session may reconnect.
    let mut again = Client::open(&access);
    again.hello();
    drop(again);
    world.settled();
}

#[test]
fn only_a_whole_right_first_line_in_time_starts_anything() {
    let world = World::new("chrome-first-line", "well");
    let access = world.admit();
    let refused = |sent: &[u8]| {
        let mut client = Client::dial(access.port);
        client.raw(sent);
        assert!(client.is_closed(), "{sent:?}");
        assert!(!world.bridge.in_use());
        assert_eq!(world.folders(), 0);
    };
    let token = &access.token;
    let wrong = if token.starts_with('0') { "1" } else { "0" };
    refused(format!("{wrong}{}\n", &token[1..]).as_bytes());
    refused(format!("{}\n", token.to_uppercase().replace(char::is_numeric, "A")).as_bytes());
    refused(format!("{token}\r\n").as_bytes());
    refused(format!(" {token}\n").as_bytes());
    refused(b"\n");
    refused(&[b'x'; 129]);
    refused(&vec![b'x'; 1024 * 1024]);
    refused(format!("{token}{}\n", " ".repeat(200)).as_bytes());
    // Silence, and a right token without its end.
    refused(b"");
    refused(token.as_bytes());

    // One byte at a time does not stretch the wait.
    let mut slow = Client::dial(access.port);
    let started = Instant::now();
    for byte in token.bytes() {
        slow.raw(&[byte]);
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(started.elapsed() > Duration::from_millis(600));
    slow.raw(b"\n");
    assert!(slow.is_closed());
    // A client that closes at once.
    drop(Client::dial(access.port));
    // The right one still works, also with its first message in the same packet.
    let mut client = Client::dial(access.port);
    let hello = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "1" } });
    client.raw(format!("{token}\n{hello}\n").as_bytes());
    let mut line = String::new();
    client.0.read_line(&mut line).unwrap();
    assert!(line.contains("Playwright"), "{line}");
    drop(client);
    world.settled();
}

#[test]
fn a_ticket_opens_four_connections_and_no_fifth() {
    let world = World::new("chrome-count", "well");
    let access = world.admit();
    let mut open: Vec<Client> = (0..4).map(|_| Client::open(&access)).collect();
    for client in &mut open {
        client.hello();
    }
    assert_eq!(world.folders(), 4);
    assert!(Client::open(&access).is_closed());
    // Another session has its own ticket on the same port.
    let other = world.admit();
    assert_eq!(other.port, access.port);
    assert_ne!(other.token, access.token);
    let mut second = Client::open(&other);
    second.hello();
    drop(second);
    open.pop();
    until("no place came free", || world.folders() == 3);
    until("no place came free", || {
        // A place holds the connection open; without one it is closed at once.
        !Client::open(&access).is_closed_now()
    });
    drop(open);
    world.settled();
}

#[test]
fn a_ticket_nobody_uses_runs_out() {
    let world = World::new("chrome-ticket-end", "well");
    let access = world.admit();
    let state = || super::super::lock(&world.bridge.0.state);
    let used = || state().tickets.values().next().unwrap().used;
    let given = used();
    let mut client = Client::open(&access);
    client.hello();
    state().forget(Duration::ZERO);
    assert_eq!(state().tickets.len(), 1, "it is in use");
    drop(client);
    world.settled();
    assert!(used() > given, "its time starts anew");
    state().forget(PATIENCE);
    assert_eq!(state().tickets.len(), 1);
    state().forget(Duration::ZERO);
    assert!(Client::open(&access).is_closed());

    let short = Duration::from_millis(600);
    let world = World::lasting("chrome-ticket-old", "well", short, Duration::ZERO);
    let (old, new) = (world.admit(), world.admit());
    let tickets = super::super::lock(&world.bridge.0.state).tickets.len();
    assert_eq!(tickets, 1, "a new start clears away");
    for access in [old, new] {
        assert!(Client::open(&access).is_closed());
    }
}

#[test]
fn connections_without_a_ticket_are_bounded() {
    let world = World::with("chrome-waiting", "well", PATIENCE);
    let access = world.admit();
    let waiting = || super::super::lock(&world.bridge.0.state).waiting;
    let silent: Vec<Client> = (0..32).map(|_| Client::dial(access.port)).collect();
    until("not all are waiting", || waiting() == 32);
    assert!(Client::open(&access).is_closed());
    drop(silent);
    until("some still wait", || waiting() == 0);
    Client::open(&access).hello();
    world.settled();
}

/// A page can make the server search for ever; it then takes no input and sees no end.
#[test]
fn a_server_that_takes_no_input_is_ended() {
    let world = World::new("chrome-stuck", "stuck");
    let mut client = Client::open(&world.admit());
    client.hello();
    let pid = client.call()["pid"].as_u64().unwrap();
    client.send(r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#);
    let text = "x".repeat(200_000);
    let call = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {
        "name": "browser_type", "arguments": { "text": text }
    } });
    for _ in 0..30 {
        client.send(&call.to_string());
    }
    assert!(client.is_closed());
    world.settled();
    assert!(!alive(pid));
}

#[test]
fn a_server_that_ends_first_ends_the_connection() {
    let world = World::new("chrome-server-first", "quit");
    let mut client = Client::open(&world.admit());
    client.hello();
    client.send(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"browser_close"}}"#,
    );
    assert!(client.is_closed());
    world.settled();
}

#[test]
fn a_server_that_is_not_playwright_is_ended_without_an_answer() {
    let world = World::new("chrome-other", "other");
    let mut client = Client::open(&world.admit());
    client
        .send(r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"1"}}"#);
    assert!(client.is_closed());
    world.settled();
}

#[test]
fn a_server_that_ignores_its_closed_input_is_ended() {
    let world = World::new("chrome-deaf", "deaf");
    let mut client = Client::open(&world.admit());
    client.hello();
    let pid = client.call()["pid"].as_u64().unwrap();
    assert!(alive(pid));
    // Only its writing side closes, as when the container's client ends its input.
    client.0.get_ref().shutdown(Shutdown::Write).unwrap();
    assert!(client.is_closed(), "closed before the server's end");
    assert!(world.bridge.in_use(), "an update still waits");
    world.settled();
    assert!(!alive(pid));
}

#[test]
fn an_endless_line_of_the_client_ends_the_connection() {
    let world = World::new("chrome-long-line", "well");
    let mut client = Client::open(&world.admit());
    client.hello();
    client.raw(&vec![b' '; 1024 * 1024 + 1]);
    assert!(client.is_closed());
    world.settled();
}

#[test]
fn without_npx_the_connection_closes_and_leaves_nothing() {
    let mut world = World::new("chrome-no-npx", "well");
    for npx in [None, Some("npx".to_string()), Some("/no/such/npx".into())] {
        world.bridge = Bridge::with(Setup {
            npx: Box::new(move || npx.clone()),
            temp: world.dir.0.join("temp"),
            limits: Limits {
                first_line: Duration::from_secs(5),
                stall: Duration::from_secs(5),
                exit: Duration::from_secs(5),
                ticket: PATIENCE,
            },
        });
        assert!(Client::open(&world.admit()).is_closed());
        world.settled();
    }
}
