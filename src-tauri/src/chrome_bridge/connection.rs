//! One connection from the container: its first line proves the ticket, then every line runs
//! through the filter to the server of this connection and back (ADR-0022). Each direction
//! has a thread of its own, and so has the server's input: a server that takes nothing must
//! not keep the end of the connection from being seen.
use super::filter::{Filter, Step};
use super::server::Server;
use super::Limits;
use crate::app_log;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::process::ChildStdin;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The first line is a token; nobody who holds one sends more.
const FIRST_LINE: usize = 128;
const CLIENT_LINE: usize = 1024 * 1024;
/// A screenshot comes as one line.
const SERVER_LINE: usize = 32 * 1024 * 1024;
/// Lines that wait for a server that is busy.
const QUEUE: usize = 16;
const POLL: Duration = Duration::from_millis(250);
/// What an ended server wrote last may still be on its way.
const LAST_LINES: Duration = Duration::from_secs(1);
const CLIENT_CLOSED: &str = "the container closed it";
const SERVER_ENDED: &str = "the server ended";
const TOO_LONG: &str = "a line was too long";
const NO_THREAD: &str = "no thread";

type End = &'static str;

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The first line without its line break, read before anything about the peer is known: in
/// `wait` as a whole and never more than [`FIRST_LINE`] bytes.
pub(super) fn first_line(
    reader: &mut BufReader<TcpStream>,
    wait: Duration,
) -> Result<Vec<u8>, End> {
    let deadline = Instant::now() + wait;
    let mut line = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        // A zero timeout would mean none at all.
        if left.is_zero() || reader.get_ref().set_read_timeout(Some(left)).is_err() {
            return Err("no ticket in time");
        }
        let read = match reader.fill_buf() {
            Ok([]) => return Err("closed without a ticket"),
            Ok(read) => read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Err("no ticket in time");
            }
            Err(_) => return Err("closed without a ticket"),
        };
        let end = read.iter().position(|byte| *byte == b'\n');
        let taken = end.unwrap_or(read.len());
        if line.len() + taken > FIRST_LINE {
            return Err("the first line was too long");
        }
        line.extend_from_slice(&read[..taken]);
        reader.consume(end.map_or(taken, |end| end + 1));
        if end.is_some() {
            let forever = reader.get_ref().set_read_timeout(None);
            return forever.map(|()| line).map_err(|_| CLIENT_CLOSED);
        }
    }
}

/// The next line without its line break; `None` at the end, also after half a line.
fn next_line(reader: &mut impl BufRead, max: usize) -> Result<Option<Vec<u8>>, End> {
    let mut line = Vec::new();
    let read = reader.take(max as u64 + 1).read_until(b'\n', &mut line);
    if read.is_err() {
        return Ok(None);
    }
    if line.pop_if(|last| *last == b'\n').is_some() {
        return Ok(Some(line));
    }
    if line.len() > max {
        Err(TOO_LONG)
    } else {
        Ok(None)
    }
}

/// What both directions share.
struct Link {
    filter: Mutex<Filter>,
    client: Mutex<TcpStream>,
    /// Taken away at the end, which closes the server's input.
    server: Mutex<Option<SyncSender<String>>>,
    stall: Duration,
}

impl Link {
    fn step(&self, step: Step) -> Result<(), End> {
        match step {
            Step::Server(line) => self.to_server(line),
            Step::Client(line) => self.to_client(line),
            Step::Drop => Ok(()),
            Step::End(reason) => Err(reason),
        }
    }

    fn to_client(&self, mut line: String) -> Result<(), End> {
        line.push('\n');
        let sent = lock(&self.client).write_all(line.as_bytes());
        sent.map_err(|_| CLIENT_CLOSED)
    }

    fn to_server(&self, mut line: String) -> Result<(), End> {
        let deadline = Instant::now() + self.stall;
        loop {
            let sent = match &*lock(&self.server) {
                Some(queue) => queue.try_send(line),
                None => return Err(SERVER_ENDED),
            };
            line = match sent {
                Ok(()) => return Ok(()),
                Err(TrySendError::Disconnected(_)) => return Err(SERVER_ENDED),
                Err(TrySendError::Full(line)) => line,
            };
            if Instant::now() >= deadline {
                return Err("the server took no more input");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn read_client(&self, mut reader: impl BufRead) -> End {
        loop {
            let line = match next_line(&mut reader, CLIENT_LINE) {
                Ok(Some(line)) => line,
                Ok(None) => return CLIENT_CLOSED,
                Err(reason) => return reason,
            };
            let step = lock(&self.filter).client_line(&line);
            if let Err(reason) = self.step(step) {
                return reason;
            }
        }
    }

    fn read_server(&self, reader: &mut impl BufRead) -> End {
        loop {
            let line = match next_line(reader, SERVER_LINE) {
                Ok(Some(line)) => line,
                Ok(None) => return SERVER_ENDED,
                Err(reason) => return reason,
            };
            let step = lock(&self.filter).server_line(&line);
            if let Err(reason) = self.step(step) {
                return reason;
            }
        }
    }
}

fn write_lines(mut stdin: ChildStdin, lines: Receiver<String>) {
    for mut line in lines {
        line.push('\n');
        if stdin.write_all(line.as_bytes()).is_err() {
            return;
        }
    }
}

fn spawn(work: impl FnOnce() + Send + 'static) -> Result<(), End> {
    let thread = std::thread::Builder::new().name("chrome".into());
    thread.spawn(work).map(drop).map_err(|_| NO_THREAD)
}

/// Runs the connection until either side ends it, then ends the other one.
pub(super) fn relay(reader: BufReader<TcpStream>, mut server: Server, limits: &Limits) {
    let started = Instant::now();
    // A handle of its own: the other one is locked while a write to the client waits.
    let socket = reader.get_ref().try_clone();
    let reason = match connect(reader, &mut server, limits) {
        Ok((link, ended)) => {
            app_log::info("chrome bridge: connected");
            let reason = wait(&ended, &mut server);
            lock(&link.server).take();
            reason
        }
        Err(reason) => reason,
    };
    if let Ok(socket) = socket {
        let _ = socket.shutdown(Shutdown::Both);
    }
    server.finish(limits.exit);
    app_log::info(&format!(
        "chrome bridge: ended after {}s: {reason}",
        started.elapsed().as_secs()
    ));
}

/// Starts both directions; the first one that ends says why.
fn connect(
    reader: BufReader<TcpStream>,
    server: &mut Server,
    limits: &Limits,
) -> Result<(Arc<Link>, Receiver<End>), End> {
    let client = reader.get_ref().try_clone();
    let client = client.and_then(|client| {
        // A client that stopped reading must not hold the connection open for good.
        client.set_write_timeout(Some(limits.stall))?;
        client.set_nodelay(true)?;
        Ok(client)
    });
    let client = client.map_err(|_| CLIENT_CLOSED)?;
    let (stdin, stdout) = server.pipes().ok_or(SERVER_ENDED)?;
    let (queue, lines) = mpsc::sync_channel(QUEUE);
    let (end, ended) = mpsc::channel();
    let link = Arc::new(Link {
        filter: Mutex::new(Filter::new()),
        client: Mutex::new(client),
        server: Mutex::new(Some(queue)),
        stall: limits.stall,
    });
    spawn(move || write_lines(stdin, lines))?;
    let (own, end_of_server) = (Arc::clone(&link), end.clone());
    spawn(move || {
        let mut stdout = BufReader::new(stdout);
        let _ = end_of_server.send(own.read_server(&mut stdout));
        // A server that ends by itself may still write; a full pipe would keep it alive.
        let _ = std::io::copy(&mut stdout, &mut std::io::sink());
    })?;
    let own = Arc::clone(&link);
    spawn(move || {
        let _ = end.send(own.read_client(reader));
    })?;
    Ok((link, ended))
}

fn wait(ended: &Receiver<End>, server: &mut Server) -> End {
    loop {
        match ended.recv_timeout(POLL) {
            Ok(reason) => return reason,
            Err(RecvTimeoutError::Timeout) if server.running() => {}
            Err(_) => return ended.recv_timeout(LAST_LINES).unwrap_or(SERVER_ENDED),
        }
    }
}
