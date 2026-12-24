//! The Playwright tools a container may use and the parameters each takes (ADR-0022). Every
//! argument is rebuilt from this table, so nothing outside it reaches the server on Windows.
//!
//! Left out on purpose: `browser_run_code_unsafe` runs code in the server on Windows,
//! `browser_drop` and the paths of `browser_file_upload` read files there, every `filename`
//! writes one, and `browser_network_request` shows the cookies of a sign-in.
use crate::profiles::node::{get, Entries, Node};
use serde_json::Value;

#[derive(Clone, Copy)]
enum Kind {
    Text,
    TextOrNull,
    Flag,
    Number,
    Texts,
    Url,
    Fields,
}
use Kind::{Fields, Flag, Number, Text, TextOrNull, Texts, Url};

type Parameters = &'static [(&'static str, Kind)];

/// Without its paths this tool only closes a file chooser. Until that happens the server
/// refuses nearly every other tool, so a click on an upload field would be a dead end.
const UPLOAD: &str = "browser_file_upload";
const UPLOAD_HERE: &str = "Close an open file chooser without choosing a file. No file of the PC or of this container can be uploaded.";

const TOOLS: [(&str, Parameters); 22] = [
    (
        "browser_click",
        &[
            ("element", Text),
            ("target", Text),
            ("doubleClick", Flag),
            ("button", Text),
            ("modifiers", Texts),
        ],
    ),
    ("browser_close", &[]),
    (
        "browser_console_messages",
        &[("level", Text), ("all", Flag)],
    ),
    (
        "browser_drag",
        &[
            ("startElement", Text),
            ("startTarget", Text),
            ("endElement", Text),
            ("endTarget", Text),
        ],
    ),
    (
        "browser_emulate_media",
        &[
            ("colorScheme", TextOrNull),
            ("reducedMotion", TextOrNull),
            ("forcedColors", TextOrNull),
            ("contrast", TextOrNull),
            ("media", TextOrNull),
        ],
    ),
    (
        "browser_evaluate",
        &[
            ("element", Text),
            ("target", Text),
            ("function", Text),
            ("format", Text),
        ],
    ),
    (UPLOAD, &[]),
    ("browser_fill_form", &[("fields", Fields)]),
    (
        "browser_find",
        &[("text", Text), ("regex", Text), ("maxResults", Number)],
    ),
    (
        "browser_handle_dialog",
        &[("accept", Flag), ("promptText", Text)],
    ),
    ("browser_hover", &[("element", Text), ("target", Text)]),
    ("browser_navigate", &[("url", Url)]),
    ("browser_navigate_back", &[]),
    (
        "browser_network_requests",
        &[("static", Flag), ("filter", Text), ("all", Flag)],
    ),
    ("browser_press_key", &[("key", Text)]),
    ("browser_resize", &[("width", Number), ("height", Number)]),
    (
        "browser_select_option",
        &[("element", Text), ("target", Text), ("values", Texts)],
    ),
    (
        "browser_snapshot",
        &[("target", Text), ("depth", Number), ("boxes", Flag)],
    ),
    (
        "browser_tabs",
        &[("action", Text), ("index", Number), ("url", Url)],
    ),
    (
        "browser_take_screenshot",
        &[
            ("element", Text),
            ("target", Text),
            ("type", Text),
            ("fullPage", Flag),
            ("scale", Text),
            ("omitBackground", Flag),
        ],
    ),
    (
        "browser_type",
        &[
            ("element", Text),
            ("target", Text),
            ("text", Text),
            ("submit", Flag),
            ("slowly", Flag),
        ],
    ),
    (
        "browser_wait_for",
        &[("time", Number), ("text", Text), ("textGone", Text)],
    ),
];

/// One field of `browser_fill_form`; every key is plain text, all but `element` are required.
const FIELD_KEYS: [&str; 5] = ["target", "element", "name", "type", "value"];
const FIELD_TYPES: [&str; 5] = ["textbox", "checkbox", "radio", "combobox", "slider"];

fn parameters(tool: &str) -> Option<Parameters> {
    let found = TOOLS.iter().find(|(name, _)| *name == tool);
    found.map(|(_, parameters)| *parameters)
}

/// A name of the client as it may stand in a message; anything odd or long stays out of it.
fn shown(name: &str) -> &str {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"_-.".contains(&byte);
    if (1..=64).contains(&name.len()) && name.bytes().all(plain) {
        name
    } else {
        "(unknown name)"
    }
}

/// The arguments of a call to `tool`, built anew from the parameters it may take here.
pub(super) fn arguments(tool: &str, given: Option<&Node>) -> Result<Entries, String> {
    let parameters = parameters(tool).ok_or_else(|| {
        format!(
            "The tool {} is not available for Chrome on this PC.",
            shown(tool)
        )
    })?;
    let given = match given {
        None => &Entries::new(),
        Some(given) => given
            .as_object()
            .ok_or("The arguments of a tool must be an object.")?,
    };
    let mut arguments = Entries::new();
    for (key, value) in given {
        let Some((name, kind)) = parameters.iter().find(|(name, _)| name == key) else {
            return Err(format!(
                "{tool} does not take the parameter {} for Chrome on this PC.",
                shown(key)
            ));
        };
        let value = argument(*kind, value)
            .map_err(|reason| format!("{tool}, parameter {name}: {reason}"))?;
        arguments.push((name.to_string(), value));
    }
    Ok(arguments)
}

fn argument(kind: Kind, value: &Node) -> Result<Node, &'static str> {
    match (kind, value) {
        (Text, Node::Leaf(Value::String(_)))
        | (TextOrNull, Node::Leaf(Value::String(_) | Value::Null))
        | (Flag, Node::Leaf(Value::Bool(_)))
        | (Number, Node::Number(_)) => Ok(value.clone()),
        (Texts, Node::Array(items)) if value.as_strings().is_some() => {
            Ok(Node::Array(items.clone()))
        }
        (Url, Node::Leaf(Value::String(url))) => {
            if openable(url) {
                Ok(value.clone())
            } else {
                Err("only http:// and https:// addresses and about:blank can be opened.")
            }
        }
        (Fields, Node::Array(fields)) => {
            let fields = fields.iter().map(field).collect::<Result<_, _>>()?;
            Ok(Node::Array(fields))
        }
        _ => Err("the value has the wrong type."),
    }
}

/// The browser opens web pages only. `chrome-extension://` would reach the extension's own
/// connect page, which can hand the browser to another endpoint; `file://` shows files.
fn openable(url: &str) -> bool {
    let starts = |scheme: &str| {
        let start = url.as_bytes().get(..scheme.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(scheme.as_bytes()))
    };
    url == "about:blank" || starts("http://") || starts("https://")
}

fn field(given: &Node) -> Result<Node, &'static str> {
    let given = given.as_object().ok_or("a field must be an object.")?;
    let mut field = Entries::new();
    for (key, value) in given {
        if !FIELD_KEYS.contains(&key.as_str()) {
            return Err("a field takes only target, element, name, type and value.");
        }
        if value.as_str().is_none() {
            return Err("every value of a field must be text.");
        }
        field.push((key.clone(), value.clone()));
    }
    let kind = get(&field, "type").and_then(Node::as_str);
    if !kind.is_some_and(|kind| FIELD_TYPES.contains(&kind)) {
        return Err("the type of a field must be textbox, checkbox, radio, combobox or slider.");
    }
    Ok(Node::Object(field))
}

/// The server's list of tools cut to what [`arguments`] accepts. A page can register tools
/// of its own behind the server's: of two with one name only the first counts.
pub(super) fn listed(tools: &[Node]) -> Vec<Node> {
    let mut seen = Vec::new();
    let tools = tools.iter().filter_map(|tool| {
        let tool = tool.as_object()?;
        let name = get(tool, "name")?.as_str()?;
        let parameters = parameters(name)?;
        if seen.contains(&name) {
            return None;
        }
        seen.push(name);
        Some(cut(tool, name, parameters))
    });
    tools.collect()
}

fn cut(tool: &Entries, name: &str, parameters: Parameters) -> Node {
    let known = |key: &str| parameters.iter().any(|(name, _)| *name == key);
    let schema = get(tool, "inputSchema").and_then(Node::as_object);
    let part = |key: &str| schema.and_then(|schema| get(schema, key));
    let properties = part("properties").and_then(Node::as_object);
    let properties: Entries = properties
        .into_iter()
        .flatten()
        .filter(|(key, _)| known(key))
        .cloned()
        .collect();
    let required = part("required").and_then(Node::as_strings);
    let required = required.unwrap_or_default().into_iter();
    let required: Vec<Node> = required.filter(|key| known(key)).map(text).collect();
    let mut listed = vec![("name".into(), text(name))];
    let own_words = (name == UPLOAD).then_some(UPLOAD_HERE);
    let description = own_words.or_else(|| get(tool, "description")?.as_str());
    if let Some(description) = description {
        listed.push(("description".into(), text(description)));
    }
    listed.push((
        "inputSchema".into(),
        Node::Object(vec![
            ("type".into(), text("object")),
            ("properties".into(), Node::Object(properties)),
            ("required".into(), Node::Array(required)),
            (
                "additionalProperties".into(),
                Node::Leaf(Value::Bool(false)),
            ),
        ]),
    ));
    if let Some(given) = get(tool, "annotations").and_then(Node::as_object) {
        let hints = ["readOnlyHint", "destructiveHint", "openWorldHint"];
        let known = |key: &str, value: &Node| match value {
            Node::Leaf(Value::String(_)) => key == "title" && own_words.is_none(),
            Node::Leaf(Value::Bool(_)) => hints.contains(&key),
            _ => false,
        };
        let given = given.iter().filter(|(key, value)| known(key, value));
        listed.push(("annotations".into(), Node::Object(given.cloned().collect())));
    }
    Node::Object(listed)
}

pub(super) fn text(value: &str) -> Node {
    Node::Leaf(Value::from(value))
}
