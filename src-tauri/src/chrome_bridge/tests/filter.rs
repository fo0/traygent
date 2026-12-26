//! Every message in both directions, and attempts to get around the rules.
use super::super::filter::{Filter, Step};
use serde_json::{json, Value};

const HELLO: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{"roots":{"listChanged":true},"sampling":{}},"clientInfo":{"name":"claude-code","version":"2.1","title":"x"},"_meta":{"x":1}}}"#;

fn to_server(step: Step) -> Value {
    match step {
        Step::Server(line) => one_line(&line),
        other => panic!("not for the server: {other:?}"),
    }
}

fn to_client(step: Step) -> Value {
    match step {
        Step::Client(line) => one_line(&line),
        other => panic!("not for the client: {other:?}"),
    }
}

fn one_line(line: &str) -> Value {
    assert!(!line.contains(['\n', '\r']), "{line}");
    let value: Value = serde_json::from_str(line).unwrap();
    assert_eq!(value["jsonrpc"], "2.0");
    value
}

/// The error a request gets back: its id and code.
fn refused(step: Step) -> (Value, i64) {
    let answer = to_client(step);
    assert_eq!(answer.as_object().unwrap().len(), 3, "{answer}");
    assert!(!answer["error"]["message"].as_str().unwrap().is_empty());
    let code = answer["error"]["code"].as_i64().unwrap();
    (answer["id"].clone(), code)
}

fn client(filter: &mut Filter, message: Value) -> Step {
    filter.client_line(message.to_string().as_bytes())
}

fn server(filter: &mut Filter, message: Value) -> Step {
    filter.server_line(message.to_string().as_bytes())
}

fn greeting(name: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": "2025-06-18",
        "capabilities": { "tools": { "listChanged": true }, "resources": {}, "experimental": {} },
        "serverInfo": { "name": name, "version": "1.67.0", "websiteUrl": "x" },
        "instructions": "from the server", "_meta": {}
    } })
}

/// A connection after its handshake; the server's next request id is 2.
fn ready() -> Filter {
    let mut filter = Filter::new();
    to_server(filter.client_line(HELLO.as_bytes()));
    to_client(server(&mut filter, greeting("Playwright")));
    filter
}

#[test]
fn initialize_offers_the_server_nothing_and_answers_with_known_parts() {
    let mut filter = Filter::new();
    let asked = to_server(filter.client_line(HELLO.as_bytes()));
    // Without `roots` the server never asks the container for folders on Windows.
    assert_eq!(
        asked,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": { "name": "claude-code", "version": "2.1" }
        } })
    );
    let answer = to_client(server(&mut filter, greeting("Playwright")));
    let instructions = answer["result"]["instructions"].as_str().unwrap();
    for part in [
        "browser_snapshot",
        "published",
        "http://127.0.0.1:<port>",
        crate::launch::docker::publish::PORTS_VAR,
    ] {
        assert!(instructions.contains(part), "{part}");
    }
    assert_eq!(
        answer,
        json!({ "jsonrpc": "2.0", "id": 0, "result": {
            "protocolVersion": "2025-06-18",
            "capabilities": { "tools": { "listChanged": true } },
            "serverInfo": { "name": "Playwright", "version": "1.67.0" },
            "instructions": instructions
        } })
    );
}

#[test]
fn a_server_that_is_not_playwright_ends_the_connection() {
    let ends = |answer: Value| {
        let mut filter = Filter::new();
        to_server(filter.client_line(HELLO.as_bytes()));
        assert_eq!(
            server(&mut filter, answer.clone()),
            Step::End("the server is not Playwright"),
            "{answer}"
        );
    };
    ends(greeting("playwright"));
    ends(greeting("Other"));
    ends(json!({ "jsonrpc": "2.0", "id": 1, "result": {} }));
    ends(json!({ "jsonrpc": "2.0", "id": 1 }));
    ends(json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": 1, "message": "x" } }));
}

#[test]
fn odd_client_names_do_not_pass() {
    let name = |info: Value| {
        let mut filter = Filter::new();
        let params = json!({ "protocolVersion": "1", "clientInfo": info });
        let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": params });
        to_server(client(&mut filter, hello))["params"]["clientInfo"].clone()
    };
    let unknown = json!({ "name": "unknown", "version": "unknown" });
    assert_eq!(name(json!(null)), unknown);
    assert_eq!(name(json!({ "name": 1, "version": { "x": 1 } })), unknown);
    assert_eq!(name(json!({ "name": "x".repeat(500) })), unknown);
    let mut filter = Filter::new();
    let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} });
    assert_eq!(refused(client(&mut filter, hello)), (json!(1), -32602));
}

#[test]
fn nothing_is_listed_or_called_before_the_server_named_itself() {
    let list = json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/list" });
    let call = json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": { "name": "browser_close" } });
    let done = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let mut filter = Filter::new();
    for _ in 0..2 {
        assert_eq!(refused(client(&mut filter, list.clone())).1, -32600);
        assert_eq!(refused(client(&mut filter, call.clone())).1, -32600);
        assert_eq!(client(&mut filter, done.clone()), Step::Drop);
        // The second round: asked, but not answered.
        let _ = filter.client_line(HELLO.as_bytes());
    }
    let mut filter = ready();
    assert_eq!(refused(filter.client_line(HELLO.as_bytes())).1, -32600);
    assert_eq!(
        to_server(client(&mut filter, done)),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
    );
}

#[test]
fn a_call_is_rebuilt_and_its_answer_finds_its_own_id() {
    let mut filter = ready();
    let call = json!({ "jsonrpc": "2.0", "id": "a-1", "method": "tools/call", "extra": 1, "params": {
        "name": "browser_navigate", "arguments": { "url": "https://example.com" },
        "_meta": { "progressToken": 7 }, "task": {}
    } });
    assert_eq!(
        to_server(client(&mut filter, call)),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
            "name": "browser_navigate", "arguments": { "url": "https://example.com" }
        } })
    );
    let answer = json!({ "jsonrpc": "2.0", "id": 2, "extra": 1, "result": {
        "content": [
            { "type": "text", "text": "page\n\u{2028}x", "annotations": {} },
            { "type": "image", "data": "aGk=", "mimeType": "image/png", "uri": "file:///C:/x" },
            { "type": "resource_link", "uri": "file:///C:/x" },
            { "type": "text" }, "x"
        ],
        "structuredContent": { "x": 1 }, "_meta": {}
    } });
    assert_eq!(
        to_client(server(&mut filter, answer.clone())),
        json!({ "jsonrpc": "2.0", "id": "a-1", "result": {
            "content": [
                { "type": "text", "text": "page\n\u{2028}x" },
                { "type": "image", "data": "aGk=", "mimeType": "image/png" }
            ],
            "isError": false
        } })
    );
    assert_eq!(server(&mut filter, answer), Step::Drop, "answered twice");
}

#[test]
fn a_refused_call_never_reaches_the_server() {
    let mut filter = ready();
    let mut call = |params: &str| {
        let line = format!(r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{params}}}"#);
        assert_eq!(
            refused(filter.client_line(line.as_bytes())),
            (json!(9), -32602),
            "{params}"
        );
    };
    call(r#"{"name":"browser_run_code_unsafe","arguments":{"code":"x"}}"#);
    call(r#"{"name":"browser_close","name":"browser_run_code_unsafe"}"#);
    call(r#"{"name":"browser_snapshot","arguments":{"_meta":{"cwd":"C:\\Users\\max"}}}"#);
    call(r#"{"name":"browser_snapshot","arguments":{"filename":"x"}}"#);
    call(r#"{"name":"browser_navigate","arguments":{"url":" https://x"}}"#);
    call(
        r#"{"name":"browser_navigate","arguments":{"url":"https://x"},"arguments":{"url":"file:///C:/x"}}"#,
    );
    call(r#"{"name":"browser_close","arguments":[]}"#);
    call(r#"{"name":["browser_close"]}"#);
    call(r#"{"arguments":{}}"#);
    call(r#"["browser_close"]"#);
}

#[test]
fn unknown_requests_get_an_error_and_unknown_notifications_nothing() {
    let mut filter = ready();
    for method in [
        "resources/list",
        "resources/read",
        "prompts/list",
        "roots/list",
        "sampling/createMessage",
        "logging/setLevel",
        "completion/complete",
        "tasks/list",
        "Tools/List",
        "notifications/initialized",
        "",
    ] {
        let mut message = json!({ "jsonrpc": "2.0", "id": 3, "method": method });
        assert_eq!(
            refused(client(&mut filter, message.clone())),
            (json!(3), -32601),
            "{method}"
        );
        if method != "notifications/initialized" {
            message.as_object_mut().unwrap().remove("id");
            assert_eq!(client(&mut filter, message), Step::Drop, "{method}");
        }
    }
    // A request sent as a notification would run unseen.
    for method in ["tools/call", "tools/list", "initialize", "ping"] {
        let message =
            json!({ "jsonrpc": "2.0", "method": method, "params": { "name": "browser_close" } });
        assert_eq!(client(&mut filter, message), Step::Drop, "{method}");
    }
    for method in [
        "notifications/roots/list_changed",
        "notifications/progress",
        "notifications/message",
    ] {
        let message = json!({ "jsonrpc": "2.0", "method": method });
        assert_eq!(client(&mut filter, message), Step::Drop, "{method}");
    }
}

#[test]
fn what_is_no_single_message_is_refused() {
    let mut filter = ready();
    let call =
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"browser_close"}}"#;
    for line in [
        format!("[{call}]"),
        format!(" [{call},{call}]"),
        format!("{call}{call}"),
        format!("{call} x"),
        "[]".into(),
        "".into(),
        "null".into(),
        "x".into(),
        "{".into(),
        format!(r#"{{"a":{}1{}}}"#, "[".repeat(500), "]".repeat(500)),
    ] {
        let got = refused(filter.client_line(line.as_bytes()));
        assert_eq!(got, (Value::Null, -32600), "{line}");
    }
    let got = refused(filter.client_line(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"\xff\"}"));
    assert_eq!(got.0, Value::Null, "no UTF-8");
    for id in [
        json!(null),
        json!({}),
        json!([1]),
        json!(true),
        json!("x".repeat(129)),
    ] {
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": "ping" });
        let got = refused(client(&mut filter, message));
        assert_eq!(got, (Value::Null, -32600), "{id}");
    }
    for version in [json!("1.0"), json!(2), json!(null)] {
        let message = json!({ "jsonrpc": version, "id": 1, "method": "ping" });
        assert_eq!(refused(client(&mut filter, message)), (json!(1), -32600));
        let message = json!({ "jsonrpc": version, "method": "notifications/initialized" });
        assert_eq!(client(&mut filter, message), Step::Drop);
    }
    // An answer of the client belongs to no request.
    for answer in [
        json!({ "result": { "roots": [{ "uri": "file:///C:/" }] } }),
        json!({ "error": {} }),
        json!({}),
    ] {
        let mut message = answer;
        message["jsonrpc"] = json!("2.0");
        message["id"] = json!(1);
        assert_eq!(client(&mut filter, message), Step::Drop);
    }
}

#[test]
fn the_list_and_the_ping_are_rebuilt() {
    let mut filter = ready();
    let list = json!({ "jsonrpc": "2.0", "id": 1.5, "method": "tools/list", "params": { "cursor": "x", "_meta": {} } });
    assert_eq!(
        to_server(client(&mut filter, list)),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })
    );
    let answer = json!({ "jsonrpc": "2.0", "id": 2, "result": {
        "tools": [{ "name": "browser_run_code_unsafe" }, { "name": "browser_close" }], "nextCursor": "x"
    } });
    let answer = to_client(server(&mut filter, answer));
    assert_eq!(answer["id"], json!(1.5));
    assert_eq!(answer["result"].as_object().unwrap().len(), 1);
    assert_eq!(answer["result"]["tools"].as_array().unwrap().len(), 1);
    assert_eq!(answer["result"]["tools"][0]["name"], "browser_close");

    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping", "params": { "x": 1 } });
    assert_eq!(
        to_server(client(&mut filter, ping.clone())),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "ping" })
    );
    let answer = json!({ "jsonrpc": "2.0", "id": 3, "result": { "x": 1 } });
    assert_eq!(
        to_client(server(&mut filter, answer)),
        json!({ "jsonrpc": "2.0", "id": 1, "result": {} })
    );
    // An error keeps its code and message, an answer without either becomes one.
    client(&mut filter, ping.clone());
    let failed =
        json!({ "jsonrpc": "2.0", "id": 4, "error": { "code": -5, "message": "no", "data": "x" } });
    assert_eq!(
        to_client(server(&mut filter, failed)),
        json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -5, "message": "no" } })
    );
    client(&mut filter, ping);
    let empty = json!({ "jsonrpc": "2.0", "id": 5, "result": "x" });
    assert_eq!(refused(server(&mut filter, empty)), (json!(1), -32603));
}

#[test]
fn a_cancelled_request_is_named_by_the_servers_id_and_forgotten() {
    let mut filter = ready();
    let call = json!({ "jsonrpc": "2.0", "id": 40, "method": "tools/call", "params": { "name": "browser_close" } });
    to_server(client(&mut filter, call));
    let cancel = |id: Value| json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": id, "reason": "x" } });
    // The server's own number means nothing to the client.
    for id in [json!(2), json!("40"), json!(null), json!({})] {
        assert_eq!(client(&mut filter, cancel(id)), Step::Drop);
    }
    let bare = json!({ "jsonrpc": "2.0", "method": "notifications/cancelled" });
    assert_eq!(client(&mut filter, bare), Step::Drop);
    assert_eq!(
        to_server(client(&mut filter, cancel(json!(40)))),
        json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 2 } })
    );
    let late = json!({ "jsonrpc": "2.0", "id": 2, "result": { "content": [] } });
    assert_eq!(server(&mut filter, late), Step::Drop);
    // `initialize` cannot be cancelled: the check of the server would be skipped.
    let mut filter = Filter::new();
    to_server(filter.client_line(HELLO.as_bytes()));
    assert_eq!(client(&mut filter, cancel(json!(0))), Step::Drop);
}

#[test]
fn the_servers_own_requests_stop_here() {
    let mut filter = ready();
    let asked = |method: &str| json!({ "jsonrpc": "2.0", "id": "s1", "method": method, "params": { "x": 1 } });
    assert_eq!(
        to_server(server(&mut filter, asked("ping"))),
        json!({ "jsonrpc": "2.0", "id": "s1", "result": {} })
    );
    for method in ["roots/list", "sampling/createMessage", "elicitation/create"] {
        let answer = to_server(server(&mut filter, asked(method)));
        assert_eq!(
            (&answer["id"], &answer["error"]["code"]),
            (&json!("s1"), &json!(-32601))
        );
    }
    let changed = json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed", "params": { "x": 1 } });
    assert_eq!(
        to_client(server(&mut filter, changed.clone())),
        json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" })
    );
    assert_eq!(server(&mut Filter::new(), changed), Step::Drop);
    for line in [
        json!({ "jsonrpc": "2.0", "method": "notifications/message", "params": { "data": "x" } })
            .to_string(),
        json!({ "jsonrpc": "2.0", "id": 99, "result": {} }).to_string(),
        json!({ "jsonrpc": "2.0", "id": "2", "result": {} }).to_string(),
        "npm warn deprecated".into(),
        "[]".into(),
        String::new(),
    ] {
        assert_eq!(filter.server_line(line.as_bytes()), Step::Drop, "{line}");
    }
}

#[test]
fn waiting_requests_are_bounded() {
    let mut filter = ready();
    let ping = |id: usize| json!({ "jsonrpc": "2.0", "id": id, "method": "ping" });
    for id in 0..256 {
        to_server(client(&mut filter, ping(id)));
    }
    assert_eq!(refused(client(&mut filter, ping(256))).0, json!(256));
    to_client(server(
        &mut filter,
        json!({ "jsonrpc": "2.0", "id": 2, "result": {} }),
    ));
    to_server(client(&mut filter, ping(257)));
}

#[test]
fn a_text_cut_inside_an_emoji_passes_unchanged() {
    // Page text is cut by length; JSON holds the half, a strict reader would lose the line.
    let mut filter = ready();
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"browser_type","arguments":{"text":"a\ud83d"}}}"#;
    let Step::Server(line) = filter.client_line(call.as_bytes()) else {
        panic!("refused");
    };
    assert!(line.contains(r#""text":"a\ud83d""#), "{line}");
    let answer =
        r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"b\ud83d"}]}}"#;
    let Step::Client(line) = filter.server_line(answer.as_bytes()) else {
        panic!("dropped");
    };
    assert!(line.contains(r#""text":"b\ud83d""#), "{line}");
}
