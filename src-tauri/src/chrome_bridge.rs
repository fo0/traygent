//! Chrome on Windows for Claude Code in Docker (ADR-0022): the running app listens on
//! loopback, a started session shows the ticket its start got, and the app runs the
//! Playwright server for it on Windows. A container is not trusted with the PC, so three
//! things hold: only a ticket opens a connection ([`connection`]), the server is a fixed
//! command that takes nothing from the container ([`server`]), and every message is rebuilt
//! from what is allowed ([`filter`], [`tools`]).
use crate::app_log;
use crate::detect::{host, Host, RealFs};
use connection::lock;
use refusals::Refusals;
use server::Server;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::BufReader;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod connection;
mod entry;
mod filter;
mod random;
mod refusals;
mod server;
mod tools;
pub(crate) use entry::name;
pub use entry::Access;

/// Connections of one ticket; a session needs one, and a second while it reconnects.
const PER_TICKET: usize = 4;
/// Connections that have not shown a ticket yet; each costs a thread for a few seconds.
const WAITING: usize = 32;

/// The SHA-256 of a ticket's token: the token itself is nowhere in the app.
type Key = [u8; 32];

fn key(token: &[u8]) -> Key {
    Sha256::digest(token).into()
}

/// How long the bridge waits for what.
struct Limits {
    first_line: Duration,
    /// For a side that takes no more data.
    stall: Duration,
    /// For a server to end once its input is closed.
    exit: Duration,
    /// For a ticket without a connection to be used again.
    ticket: Duration,
}

/// What a connection takes from the PC; the tests put a stand-in for `npx` here.
struct Setup {
    /// Looked up at every connection: an update of Node.js may move it.
    npx: Box<dyn Fn() -> Option<String> + Send + Sync>,
    temp: PathBuf,
    limits: Limits,
}

/// What the server of a session needs to know about it.
struct Session {
    /// The title of its tab group in Chrome.
    name: String,
    /// The Claude state file, for the token of the extension.
    state: PathBuf,
}

struct Ticket {
    session: Arc<Session>,
    open: usize,
    /// When it was given or its last connection ended.
    used: Instant,
}

#[derive(Default)]
struct State {
    /// The port, once a first start needed the listener.
    port: Option<u16>,
    /// Nobody tells the app that a session has ended, and a running one may reconnect: a
    /// ticket goes once it had no connection for long.
    tickets: HashMap<Key, Ticket>,
    waiting: usize,
    refusals: Refusals,
}

impl State {
    fn forget(&mut self, unused: Duration) {
        let kept = |ticket: &Ticket| ticket.open > 0 || ticket.used.elapsed() < unused;
        self.tickets.retain(|_, ticket| kept(ticket));
    }
}

struct Shared {
    setup: Setup,
    state: Mutex<State>,
}

/// The bridge of the running app; it lives in the service and needs no Tauri.
pub struct Bridge(Arc<Shared>);

impl Default for Bridge {
    fn default() -> Self {
        Self::with(Setup {
            npx: Box::new(|| host::first(&RealFs, host::npx_candidates(&Host::current()))),
            temp: std::env::temp_dir(),
            limits: Limits {
                first_line: Duration::from_secs(5),
                stall: Duration::from_secs(30),
                exit: Duration::from_secs(10),
                ticket: Duration::from_secs(24 * 60 * 60),
            },
        })
    }
}

impl Bridge {
    fn with(setup: Setup) -> Self {
        Self(Arc::new(Shared {
            setup,
            state: Mutex::default(),
        }))
    }

    /// A ticket for one started session in the folder `workspace`, whose Claude state file is
    /// `state`; the first one opens the listener. `None` when the system gives no port or no
    /// random numbers.
    pub fn admit(&self, workspace: &str, state: &str) -> Option<Access> {
        let token = random::token()?;
        let session = Arc::new(Session {
            name: server::session_name(workspace),
            state: state.into(),
        });
        let mut shared = lock(&self.0.state);
        let port = match shared.port {
            Some(port) => port,
            None => listen(&self.0)?,
        };
        shared.port = Some(port);
        shared.forget(self.0.setup.limits.ticket);
        let ticket = Ticket {
            session,
            open: 0,
            used: Instant::now(),
        };
        shared.tickets.insert(key(token.as_bytes()), ticket);
        Some(Access { port, token })
    }

    /// Whether a session holds a connection, from its ticket to the end of its server.
    pub fn in_use(&self) -> bool {
        let state = lock(&self.0.state);
        state.tickets.values().any(|ticket| ticket.open > 0)
    }
}

/// Opens the listener on loopback, where Docker Desktop delivers what a container sends to
/// `host.docker.internal`.
fn listen(shared: &Arc<Shared>) -> Option<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    let port = listener.local_addr().ok()?.port();
    let shared = Arc::clone(shared);
    let accept = move || {
        // Before the first connection, so none of the folders is in use.
        server::sweep(&shared.setup.temp);
        loop {
            match listener.accept() {
                Ok((stream, _)) => greet(&shared, stream),
                // Out of handles, or the peer was gone already; never a busy loop.
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    };
    let thread = std::thread::Builder::new().name("chrome-listen".into());
    thread.spawn(accept).ok()?;
    Some(port)
}

fn refused(shared: &Shared, reason: &str) {
    let lines = lock(&shared.state).refusals.lines(reason, Instant::now());
    lines.iter().for_each(|line| app_log::info(line));
}

fn failed(reason: &str) {
    app_log::info(&format!("chrome bridge: failed: {reason}"));
}

/// Gives a new connection its thread, unless too many wait for their first line.
fn greet(shared: &Arc<Shared>, stream: TcpStream) {
    let Some(waiting) = Waiting::new(shared) else {
        return refused(shared, "too many without a ticket");
    };
    let shared = Arc::clone(shared);
    let thread = std::thread::Builder::new().name("chrome".into());
    if thread
        .spawn(move || serve(&shared, stream, waiting))
        .is_err()
    {
        failed("no thread");
    }
}

/// One connection from its first line to the end of its server.
fn serve(shared: &Arc<Shared>, stream: TcpStream, waiting: Waiting) {
    let setup = &shared.setup;
    let mut reader = BufReader::new(stream);
    let line = connection::first_line(&mut reader, setup.limits.first_line);
    let place = line.and_then(|line| Place::take(shared, &line));
    drop(waiting);
    // Held until the server's processes and its folder are gone.
    let place = match place {
        Ok(place) => place,
        Err(reason) => return refused(shared, reason),
    };
    let npx = (setup.npx)().ok_or("npx was not found");
    match npx.and_then(|npx| Server::start(&npx, &setup.temp, &place.session)) {
        Ok(server) => connection::relay(reader, server, &setup.limits),
        Err(reason) => failed(reason),
    }
}

/// Counts one connection without a ticket while it lives.
struct Waiting(Arc<Shared>);

impl Waiting {
    fn new(shared: &Arc<Shared>) -> Option<Self> {
        let mut state = lock(&shared.state);
        (state.waiting < WAITING).then(|| {
            state.waiting += 1;
            Self(Arc::clone(shared))
        })
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        lock(&self.0.state).waiting -= 1;
    }
}

/// Counts one connection of a ticket while it lives.
struct Place {
    shared: Arc<Shared>,
    key: Key,
    session: Arc<Session>,
}

impl Place {
    /// Looked up by its hash, so how long a wrong token takes says nothing about a right one.
    fn take(shared: &Arc<Shared>, token: &[u8]) -> Result<Self, &'static str> {
        let key = key(token);
        let mut state = lock(&shared.state);
        state.forget(shared.setup.limits.ticket);
        let ticket = state.tickets.get_mut(&key).ok_or("unknown ticket")?;
        if ticket.open >= PER_TICKET {
            return Err("too many for one ticket");
        }
        ticket.open += 1;
        Ok(Self {
            shared: Arc::clone(shared),
            key,
            session: Arc::clone(&ticket.session),
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if let Some(ticket) = lock(&self.shared.state).tickets.get_mut(&self.key) {
            ticket.open -= 1;
            ticket.used = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests;
