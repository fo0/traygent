//! What passes between Claude in the container and the Playwright server on Windows
//! (ADR-0022). Every line is parsed and a new message is built from the parts known here:
//! nothing is handed on as it came, so whatever is not checked is not sent either. The
//! container is the untrusted side; what comes back shows it web pages, so it is rebuilt
//! as well.
use super::tools::{self, text};
use crate::profiles::node::{get, Entries, Node, Style};
use serde_json::Value;
use std::collections::HashMap;

/// Requests that wait for the server at one time.
const MAX_OPEN: usize = 256;
/// The longest id of a request and the longest name or version a side may give.
const MAX_SHORT: usize = 128;
const INVALID_REQUEST: i64 = -32600;
const UNKNOWN_METHOD: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const INTERNAL: i64 = -32603;
const SERVER: &str = "Playwright";
const LIST_CHANGED: &str = "notifications/tools/list_changed";
const NOT_PLAYWRIGHT: &str = "the server is not Playwright";
const INSTRUCTIONS: &str = "This server controls Chrome on the user's Windows PC, not a browser in this container. Files it writes stay on that PC, so read a page with browser_snapshot, not through a linked file. No file can be uploaded. A web server in this container is reachable only when its port is published, as http://127.0.0.1:<port>, with the host port from TRAYGENT_PORTS (IP:HOST:CONTAINER), which can differ from the container's; under localhost Chrome would also send it the cookies of the user's other local apps.";

/// What becomes of one line.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Server(String),
    Client(String),
    Drop,
    /// The connection ends.
    End(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    New,
    /// `initialize` is on its way.
    Asked,
    /// The server named itself Playwright.
    Ready,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Initialize,
    Ping,
    List,
    Call,
}

/// A request the server has not answered: the client's own id and what it asked.
struct Open {
    id: Node,
    method: Method,
}

pub(super) struct Filter {
    stage: Stage,
    /// The server sees ids counted here, never the client's.
    next: u64,
    open: HashMap<u64, Open>,
}

fn object(entries: Vec<(&str, Node)>) -> Node {
    let entries = entries.into_iter();
    Node::Object(entries.map(|(key, value)| (key.into(), value)).collect())
}

fn line(mut message: Vec<(&str, Node)>) -> String {
    message.insert(0, ("jsonrpc", text("2.0")));
    let one_line = Style {
        indent: None,
        newline: "",
    };
    object(message).text(&one_line, 0)
}

fn result(id: Node, result: Node) -> String {
    line(vec![("id", id), ("result", result)])
}

fn error(id: Node, code: i64, message: &str) -> String {
    let error = object(vec![
        ("code", Node::Number(code.to_string())),
        ("message", text(message)),
    ]);
    line(vec![("id", id), ("error", error)])
}

fn refuse(id: Option<Node>, code: i64, message: &str) -> Step {
    let id = id.unwrap_or(Node::Leaf(Value::Null));
    Step::Client(error(id, code, message))
}

/// The id of a request, when it is one: a text or a number, not too long.
fn request_id(id: &Node) -> Option<Node> {
    let length = match id {
        Node::Leaf(Value::String(id)) | Node::Number(id) => id.len(),
        _ => return None,
    };
    (length <= MAX_SHORT).then(|| id.clone())
}

fn short<'a>(entries: &'a Entries, key: &str) -> Option<&'a str> {
    let value = get(entries, key).and_then(Node::as_str);
    value.filter(|value| (1..=MAX_SHORT).contains(&value.len()))
}

impl Filter {
    pub(super) fn new() -> Self {
        Self {
            stage: Stage::New,
            next: 1,
            open: HashMap::new(),
        }
    }

    pub(super) fn client_line(&mut self, bytes: &[u8]) -> Step {
        let Some(message) = Node::parse_object(bytes) else {
            // Also a batch: an array is no message here.
            let reason = "Only single JSON-RPC messages are accepted.";
            return refuse(None, INVALID_REQUEST, reason);
        };
        // The server is never asked anything, so an answer belongs to nothing.
        let Some(method) = get(&message, "method") else {
            return Step::Drop;
        };
        let version = get(&message, "jsonrpc").and_then(Node::as_str) == Some("2.0");
        let method = method.as_str().filter(|_| version);
        let Some(id) = get(&message, "id") else {
            return method.map_or(Step::Drop, |method| self.notification(method, &message));
        };
        let Some(id) = request_id(id) else {
            let reason = "The id of a request must be a short text or a number.";
            return refuse(None, INVALID_REQUEST, reason);
        };
        let Some(method) = method else {
            return refuse(
                Some(id),
                INVALID_REQUEST,
                "This is no JSON-RPC 2.0 request.",
            );
        };
        match self.request(method, &message) {
            Ok((asked, forwarded)) => self.forward(id, asked, forwarded),
            Err((code, reason)) => refuse(Some(id), code, &reason),
        }
    }

    fn notification(&mut self, method: &str, message: &Entries) -> Step {
        match method {
            "notifications/initialized" if self.stage == Stage::Ready => {
                Step::Server(line(vec![("method", text(method))]))
            }
            "notifications/cancelled" => {
                let params = get(message, "params").and_then(Node::as_object);
                let Some(id) = params.and_then(|params| get(params, "requestId")) else {
                    return Step::Drop;
                };
                let cancelled = |open: &Open| open.id == *id && open.method != Method::Initialize;
                let own = self.open.iter().find(|(_, open)| cancelled(open));
                let Some(own) = own.map(|(own, _)| *own) else {
                    return Step::Drop;
                };
                // A late answer then belongs to no request and is dropped.
                self.open.remove(&own);
                let params = object(vec![("requestId", Node::Number(own.to_string()))]);
                Step::Server(line(vec![("method", text(method)), ("params", params)]))
            }
            _ => Step::Drop,
        }
    }

    /// What the server is asked instead: the method and its new parameters.
    #[allow(clippy::type_complexity)]
    fn request(
        &self,
        method: &str,
        message: &Entries,
    ) -> Result<(Method, Vec<(&'static str, Node)>), (i64, String)> {
        let refused = |code, reason: &str| Err((code, reason.to_string()));
        if self.open.len() >= MAX_OPEN {
            return refused(INTERNAL, "Too many requests are waiting for an answer.");
        }
        let none = Entries::new();
        let params = match get(message, "params") {
            None => &none,
            Some(Node::Object(params)) => params,
            Some(_) => return refused(INVALID_PARAMS, "The parameters must be an object."),
        };
        let ready = self.stage == Stage::Ready;
        match method {
            "ping" => Ok((Method::Ping, vec![("method", text("ping"))])),
            "initialize" if self.stage == Stage::New => {
                let Some(version) = short(params, "protocolVersion") else {
                    return refused(INVALID_PARAMS, "The protocol version is missing.");
                };
                let info = get(params, "clientInfo").and_then(Node::as_object);
                let known = |key| info.and_then(|info| short(info, key)).unwrap_or("unknown");
                // No capability is passed on: with `roots` the server would ask the
                // container for folders it may use on Windows.
                let params = object(vec![
                    ("protocolVersion", text(version)),
                    ("capabilities", object(Vec::new())),
                    (
                        "clientInfo",
                        object(vec![
                            ("name", text(known("name"))),
                            ("version", text(known("version"))),
                        ]),
                    ),
                ]);
                let asked = vec![("method", text("initialize")), ("params", params)];
                Ok((Method::Initialize, asked))
            }
            "initialize" => refused(INVALID_REQUEST, "The connection is already initialized."),
            "tools/list" if ready => Ok((Method::List, vec![("method", text("tools/list"))])),
            "tools/call" if ready => {
                let Some(name) = get(params, "name").and_then(Node::as_str) else {
                    return refused(INVALID_PARAMS, "The name of the tool is missing.");
                };
                let arguments = tools::arguments(name, get(params, "arguments"))
                    .map_err(|reason| (INVALID_PARAMS, reason))?;
                let params = object(vec![
                    ("name", text(name)),
                    ("arguments", Node::Object(arguments)),
                ]);
                let asked = vec![("method", text("tools/call")), ("params", params)];
                Ok((Method::Call, asked))
            }
            "tools/list" | "tools/call" => {
                refused(INVALID_REQUEST, "The connection is not initialized yet.")
            }
            _ => refused(UNKNOWN_METHOD, "This method is not available."),
        }
    }

    fn forward(&mut self, id: Node, method: Method, mut message: Vec<(&str, Node)>) -> Step {
        if method == Method::Initialize {
            self.stage = Stage::Asked;
        }
        let own = self.next;
        self.next += 1;
        self.open.insert(own, Open { id, method });
        message.insert(0, ("id", Node::Number(own.to_string())));
        Step::Server(line(message))
    }

    pub(super) fn server_line(&mut self, bytes: &[u8]) -> Step {
        // npm can print to the same stream before the server starts.
        let Some(message) = Node::parse_object(bytes) else {
            return Step::Drop;
        };
        if let Some(method) = get(&message, "method") {
            return self.asked_by_server(method.as_str(), get(&message, "id"));
        }
        let own = match get(&message, "id") {
            Some(Node::Number(id)) => id.parse::<u64>().ok(),
            _ => None,
        };
        let Some(open) = own.and_then(|own| self.open.remove(&own)) else {
            return Step::Drop;
        };
        let answer = get(&message, "result").and_then(Node::as_object);
        if open.method == Method::Initialize {
            let Some(greeting) = answer.and_then(greeting) else {
                return Step::End(NOT_PLAYWRIGHT);
            };
            self.stage = Stage::Ready;
            return Step::Client(result(open.id, greeting));
        }
        if let Some(failed) = get(&message, "error").and_then(Node::as_object) {
            let code = match get(failed, "code") {
                Some(Node::Number(code)) => code.parse().unwrap_or(INTERNAL),
                _ => INTERNAL,
            };
            let reason = get(failed, "message").and_then(Node::as_str);
            let reason = reason.unwrap_or("The Playwright server reported an error.");
            return Step::Client(error(open.id, code, reason));
        }
        let rebuilt = answer.and_then(|answer| match open.method {
            Method::Call => Some(called(answer)),
            Method::List => match get(answer, "tools") {
                Some(Node::Array(tools)) => {
                    Some(object(vec![("tools", Node::Array(tools::listed(tools)))]))
                }
                _ => None,
            },
            Method::Ping | Method::Initialize => Some(object(Vec::new())),
        });
        Step::Client(match rebuilt {
            Some(rebuilt) => result(open.id, rebuilt),
            None => error(open.id, INTERNAL, "The Playwright server sent no answer."),
        })
    }

    /// The server's own messages: its `ping` is answered here, any other request refused.
    fn asked_by_server(&self, method: Option<&str>, id: Option<&Node>) -> Step {
        match (method, id.map(request_id)) {
            (Some(LIST_CHANGED), None) if self.stage == Stage::Ready => {
                Step::Client(line(vec![("method", text(LIST_CHANGED))]))
            }
            (Some("ping"), Some(Some(id))) => Step::Server(result(id, object(Vec::new()))),
            (_, Some(Some(id))) => {
                Step::Server(error(id, UNKNOWN_METHOD, "This method is not available."))
            }
            _ => Step::Drop,
        }
    }
}

/// The answer to `initialize`; `None` when the server is not Playwright.
fn greeting(answer: &Entries) -> Option<Node> {
    let info = get(answer, "serverInfo").and_then(Node::as_object)?;
    if get(info, "name").and_then(Node::as_str) != Some(SERVER) {
        return None;
    }
    let tools = object(vec![("listChanged", Node::Leaf(Value::Bool(true)))]);
    Some(object(vec![
        ("protocolVersion", text(short(answer, "protocolVersion")?)),
        ("capabilities", object(vec![("tools", tools)])),
        (
            "serverInfo",
            object(vec![
                ("name", text(SERVER)),
                ("version", text(short(info, "version").unwrap_or("unknown"))),
            ]),
        ),
        ("instructions", text(INSTRUCTIONS)),
    ]))
}

/// The result of a tool: its texts and images, the only content the server sends.
fn called(answer: &Entries) -> Node {
    let content = match get(answer, "content") {
        Some(Node::Array(items)) => items.as_slice(),
        _ => &[],
    };
    let content = content.iter().filter_map(|item| {
        let item = item.as_object()?;
        let part = |key: &str| get(item, key).and_then(Node::as_str).map(text);
        match get(item, "type")?.as_str()? {
            "text" => Some(object(vec![
                ("type", text("text")),
                ("text", part("text")?),
            ])),
            "image" => Some(object(vec![
                ("type", text("image")),
                ("data", part("data")?),
                ("mimeType", part("mimeType")?),
            ])),
            _ => None,
        }
    });
    let failed = matches!(get(answer, "isError"), Some(Node::Leaf(Value::Bool(true))));
    object(vec![
        ("content", Node::Array(content.collect())),
        ("isError", Node::Leaf(Value::Bool(failed))),
    ])
}
