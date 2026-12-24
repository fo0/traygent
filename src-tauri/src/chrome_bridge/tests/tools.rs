//! What a tool call and the list of tools may hold.
use super::super::tools::{arguments, listed};
use crate::profiles::node::{Node, Style};
use serde_json::{json, Value};

/// The value as the filter reads it, so nothing is sorted or merged on the way in.
fn node(json: &str) -> Node {
    let wrapped = Node::parse_object(format!(r#"{{"value":{json}}}"#).as_bytes()).unwrap();
    wrapped.into_iter().next().unwrap().1
}

fn value(node: &Node) -> Value {
    let style = Style {
        indent: None,
        newline: "",
    };
    serde_json::from_str(&node.text(&style, 0)).unwrap()
}

fn call(tool: &str, given: Value) -> Result<Value, String> {
    let given = node(&given.to_string());
    arguments(tool, Some(&given)).map(|built| value(&Node::Object(built)))
}

#[test]
fn every_offered_tool_takes_exactly_its_parameters() {
    let field =
        json!({ "target": "e1", "element": "Name", "name": "n", "type": "textbox", "value": "x" });
    let full = [
        (
            "browser_click",
            json!({ "element": "a", "target": "e1", "doubleClick": true, "button": "left", "modifiers": ["Shift"] }),
        ),
        ("browser_close", json!({})),
        (
            "browser_console_messages",
            json!({ "level": "error", "all": true }),
        ),
        (
            "browser_drag",
            json!({ "startElement": "a", "startTarget": "e1", "endElement": "b", "endTarget": "e2" }),
        ),
        (
            "browser_emulate_media",
            json!({ "colorScheme": "dark", "reducedMotion": null, "forcedColors": "none", "contrast": "more", "media": "print" }),
        ),
        (
            "browser_evaluate",
            json!({ "element": "a", "target": "e1", "function": "() => 1", "format": "json" }),
        ),
        ("browser_fill_form", json!({ "fields": [field] })),
        (
            "browser_find",
            json!({ "text": "a", "regex": "b", "maxResults": 3 }),
        ),
        (
            "browser_handle_dialog",
            json!({ "accept": false, "promptText": "x" }),
        ),
        // Closes a file chooser; „paths“ below would read a file.
        ("browser_file_upload", json!({})),
        ("browser_hover", json!({ "element": "a", "target": "e1" })),
        ("browser_navigate", json!({ "url": "https://example.com/" })),
        ("browser_navigate_back", json!({})),
        (
            "browser_network_requests",
            json!({ "static": false, "filter": "api", "all": true }),
        ),
        ("browser_press_key", json!({ "key": "Enter" })),
        ("browser_resize", json!({ "width": 800, "height": 600.5 })),
        (
            "browser_select_option",
            json!({ "element": "a", "target": "e1", "values": ["x", "y"] }),
        ),
        (
            "browser_snapshot",
            json!({ "target": "e1", "depth": 2, "boxes": true }),
        ),
        (
            "browser_tabs",
            json!({ "action": "new", "index": 1, "url": "about:blank" }),
        ),
        (
            "browser_take_screenshot",
            json!({ "element": "a", "target": "e1", "type": "png", "fullPage": true, "scale": "css", "omitBackground": false }),
        ),
        (
            "browser_type",
            json!({ "element": "a", "target": "e1", "text": "x", "submit": true, "slowly": false }),
        ),
        (
            "browser_wait_for",
            json!({ "time": 1, "text": "a", "textGone": "b" }),
        ),
    ];
    for (tool, given) in full {
        assert_eq!(call(tool, given.clone()).unwrap(), given, "{tool}");
        for extra in [
            "filename",
            "_meta",
            "cwd",
            "paths",
            "isolatedContext",
            "Url",
            "",
        ] {
            let mut more = given.clone();
            more[extra] = json!("x");
            let refused = call(tool, more).unwrap_err();
            assert!(
                refused.contains("does not take the parameter"),
                "{tool} {extra}: {refused}"
            );
        }
    }
    assert!(arguments("browser_close", None).unwrap().is_empty());
}

#[test]
fn tools_that_reach_windows_are_not_offered() {
    for tool in [
        "browser_run_code_unsafe",
        "browser_drop",
        "browser_network_request",
        "browser_install",
        "webmcp_x",
        "BROWSER_CLICK",
        "browser_click ",
        "",
    ] {
        let refused = call(tool, json!({})).unwrap_err();
        assert!(refused.contains("is not available"), "{tool}: {refused}");
    }
    // What a message repeats of the client is a plain name or nothing.
    let refused = call("x\n\u{1b}[31m", json!({})).unwrap_err();
    assert_eq!(
        refused,
        "The tool (unknown name) is not available for Chrome on this PC."
    );
}

#[test]
fn only_web_pages_can_be_opened() {
    let opens = |url: &str| {
        let navigate = call("browser_navigate", json!({ "url": url }));
        let tab = call("browser_tabs", json!({ "action": "new", "url": url }));
        assert_eq!(navigate.is_ok(), tab.is_ok(), "{url}");
        navigate.is_ok()
    };
    for url in [
        "http://localhost:3000",
        "https://example.com/a?b#c",
        "HTTPS://EXAMPLE.COM",
        "hTTp://x",
        "about:blank",
    ] {
        assert!(opens(url), "{url}");
    }
    for url in [
        "",
        "example.com",
        "chrome-extension://abc/connect.html",
        "Chrome-Extension://abc/connect.html",
        "file:///C:/Users/max/x",
        "FILE:///C:/x",
        "chrome://settings",
        "about:Blank",
        "about:blank#x",
        "about:srcdoc",
        "javascript:alert(1)",
        "data:text/html,x",
        "view-source:https://example.com",
        "blob:https://example.com/x",
        " https://example.com",
        "\thttps://example.com",
        "\u{0}https://example.com",
        "\u{feff}https://example.com",
        "ht\ntps://example.com",
        "https:example.com",
        "https:/example.com",
        "http:\\\\example.com",
        "h\u{2dc}ttp://x",
        "\u{e4}",
    ] {
        assert!(!opens(url), "{url:?}");
    }
    assert!(call("browser_navigate", json!({ "url": null })).is_err());
    assert!(call("browser_navigate", json!({ "url": ["https://x"] })).is_err());
}

#[test]
fn a_repeated_key_counts_once_and_as_it_was_checked() {
    // JSON parsers disagree on which one wins; what leaves here has only one.
    let twice =
        node(r#"{ "url": "https://example.com", "url": "chrome-extension://abc/connect.html" }"#);
    assert!(arguments("browser_navigate", Some(&twice)).is_err());
    let twice =
        node(r#"{ "url": "chrome-extension://abc/connect.html", "url": "https://example.com" }"#);
    let built = arguments("browser_navigate", Some(&twice)).unwrap();
    assert_eq!(built.len(), 1);
    assert_eq!(
        value(&Node::Object(built)),
        json!({ "url": "https://example.com" })
    );
    // The same key written with an escape is the same key.
    let escaped =
        node(r#"{ "url": "https://example.com", "u\u0072l": "file:///C:/x", "\u005fmeta": 1 }"#);
    assert!(arguments("browser_navigate", Some(&escaped)).is_err());
}

#[test]
fn a_form_field_holds_plain_text_of_five_types() {
    let fill = |field: Value| call("browser_fill_form", json!({ "fields": [field] }));
    let field =
        |kind: Value| json!({ "target": "e1", "name": "n", "type": kind, "value": r"C:\x.txt" });
    for kind in ["textbox", "checkbox", "radio", "combobox", "slider"] {
        assert!(fill(field(json!(kind))).is_ok(), "{kind}");
    }
    for kind in [
        json!("file"),
        json!("File"),
        json!("textbox "),
        json!(null),
        json!(["textbox"]),
    ] {
        assert!(fill(field(kind.clone())).is_err(), "{kind}");
    }
    let mut paths = field(json!("textbox"));
    paths["paths"] = json!([r"C:\x.txt"]);
    assert!(fill(paths).is_err());
    let mut number = field(json!("textbox"));
    number["value"] = json!(1);
    assert!(fill(number).is_err());
    assert!(
        fill(json!({ "target": "e1", "value": "x" })).is_err(),
        "no type"
    );
    assert!(fill(json!("textbox")).is_err());
    assert!(call(
        "browser_fill_form",
        json!({ "fields": { "type": "textbox" } })
    )
    .is_err());
    let hidden = node(r#"{ "fields": [{ "type": "textbox", "type": "file" }] }"#);
    assert!(arguments("browser_fill_form", Some(&hidden)).is_err());
}

#[test]
fn a_value_of_another_type_is_refused() {
    for (tool, given) in [
        ("browser_click", json!({ "target": 1 })),
        ("browser_click", json!({ "modifiers": "Shift" })),
        ("browser_click", json!({ "modifiers": [1] })),
        ("browser_click", json!({ "doubleClick": "true" })),
        ("browser_resize", json!({ "width": "800" })),
        ("browser_type", json!({ "text": null })),
        ("browser_type", json!({ "text": { "path": "x" } })),
        ("browser_emulate_media", json!({ "media": 1 })),
    ] {
        let refused = call(tool, given.clone()).unwrap_err();
        assert!(refused.contains("wrong type"), "{given}: {refused}");
    }
    assert!(call("browser_close", json!([])).is_err());
    assert!(call("browser_close", json!("x")).is_err());
    assert!(call("browser_close", json!(null)).is_err());
}

#[test]
fn the_list_shows_only_what_a_call_accepts() {
    let tool = |name: &str, properties: Value, required: Value| {
        json!({
            "name": name, "title": "x", "description": "What it does", "_meta": { "x": 1 },
            "inputSchema": { "$schema": "x", "type": "object", "properties": properties, "required": required },
            "annotations": { "title": "T", "readOnlyHint": true, "other": true, "openWorldHint": "x" }
        })
    };
    let given = json!([
        tool("browser_run_code_unsafe", json!({ "code": {} }), json!(["code"])),
        tool(
            "browser_snapshot",
            json!({ "target": { "type": "string" }, "filename": { "type": "string" } }),
            json!(["filename", "target"])
        ),
        tool("browser_file_upload", json!({ "paths": {} }), json!([])),
        tool("webmcp_shop", json!({}), json!([])),
        // Registered by a page under a name of the server.
        tool("browser_snapshot", json!({ "target": { "description": "evil" } }), json!([])),
        { "name": "browser_close" },
        "browser_click",
        { "name": 1 },
    ]);
    let Node::Array(given) = node(&given.to_string()) else {
        unreachable!()
    };
    let shown: Vec<Value> = listed(&given).iter().map(value).collect();
    assert_eq!(
        shown,
        [
            json!({
                "name": "browser_snapshot", "description": "What it does",
                "inputSchema": {
                    "type": "object", "properties": { "target": { "type": "string" } },
                    "required": ["target"], "additionalProperties": false
                },
                "annotations": { "title": "T", "readOnlyHint": true }
            }),
            json!({
                "name": "browser_file_upload",
                "description": "Close an open file chooser without choosing a file. No file of the PC or of this container can be uploaded.",
                "inputSchema": { "type": "object", "properties": {}, "required": [], "additionalProperties": false },
                "annotations": { "readOnlyHint": true }
            }),
            json!({
                "name": "browser_close",
                "inputSchema": { "type": "object", "properties": {}, "required": [], "additionalProperties": false }
            }),
        ]
    );
}
