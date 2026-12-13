use super::*;
use serde_json::json;
use std::cell::Cell;
use std::collections::VecDeque;

/// Answers from a script, records every request and lets a fake clock advance per request.
/// No socket is opened anywhere in these tests.
struct Fake<'a> {
    answers: VecDeque<Result<Answer, Failure>>,
    calls: Vec<(Scope, Option<String>, Duration, usize)>,
    clock: &'a Cell<Duration>,
    takes: Duration,
}

impl Backend for Fake<'_> {
    fn get(
        &mut self,
        scope: Scope,
        cursor: Option<&str>,
        budget: Duration,
        max_bytes: usize,
    ) -> Result<Answer, Failure> {
        self.calls
            .push((scope, cursor.map(str::to_string), budget, max_bytes));
        self.clock.set(self.clock.get() + self.takes);
        self.answers.pop_front().expect("an unexpected request")
    }
}

struct Run {
    result: Result<Vec<CodexCloudEnvironment>, Failure>,
    calls: Vec<(Scope, Option<String>, Duration, usize)>,
    trace: Trace,
}

fn run_taking(answers: Vec<Result<Answer, Failure>>, takes: Duration) -> Run {
    let clock = Cell::new(Duration::ZERO);
    let mut fake = Fake {
        answers: answers.into(),
        calls: Vec::new(),
        clock: &clock,
        takes,
    };
    let mut trace = Trace::default();
    let result = collect(&mut fake, &|| clock.get(), &mut trace);
    assert!(fake.answers.is_empty(), "requests the read did not send");
    Run {
        result,
        calls: fake.calls,
        trace,
    }
}

fn run(answers: Vec<Result<Answer, Failure>>) -> Run {
    run_taking(answers, Duration::from_millis(10))
}

fn ok(body: Value) -> Result<Answer, Failure> {
    raw(200, body.to_string().into_bytes())
}

fn raw(status: u16, body: Vec<u8>) -> Result<Answer, Failure> {
    Ok(Answer { status, body })
}

fn entry(id: &str, name: &str) -> Value {
    json!({"id": id, "name": name, "status": "ready", "latestReadyVersionId": "v2", "versionRevision": 2})
}

fn page(entries: &[Value], next: Option<&str>) -> Result<Answer, Failure> {
    ok(json!({"data": entries, "nextCursor": next}))
}

fn env(id: &str, name: &str) -> CodexCloudEnvironment {
    CodexCloudEnvironment {
        id: id.into(),
        name: name.into(),
    }
}

/// A valid page of exactly `len` bytes without entries.
fn padded(len: usize, next: Option<&str>) -> Result<Answer, Failure> {
    let mut body = json!({"data": [], "nextCursor": next})
        .to_string()
        .into_bytes();
    body.resize(len, b' ');
    raw(200, body)
}

#[test]
fn both_scopes_are_read_user_first_following_the_cursor() {
    let read = run(vec![
        page(&[entry("a", "A")], Some("c 1")),
        page(&[entry("b", "B")], None),
        page(&[entry("c", "C")], None),
    ]);
    assert_eq!(
        read.result,
        Ok(vec![env("a", "A"), env("b", "B"), env("c", "C")])
    );
    let sent: Vec<_> = read.calls.iter().map(|c| (c.0, c.1.as_deref())).collect();
    assert_eq!(
        sent,
        [
            (Scope::User, None),
            (Scope::User, Some("c 1")),
            (Scope::Workspace, None),
        ]
    );
    assert_eq!(
        read.trace,
        Trace {
            requested: true,
            status: Some(200),
            listed: 3,
        }
    );
    assert_eq!(Scope::ALL.map(Scope::id), ["user", "workspace"]);
}

#[test]
fn entries_are_de_duplicated_by_id_in_server_order() {
    let read = run(vec![
        page(
            &[entry("b", "Mine"), entry("a", "A"), entry("b", "Again")],
            None,
        ),
        page(&[entry("a", "Workspace A"), entry("c", "C")], None),
    ]);
    assert_eq!(
        read.result,
        Ok(vec![env("b", "Mine"), env("a", "A"), env("c", "C")])
    );
}

#[test]
fn only_published_usable_entries_are_kept_and_invalid_ones_are_skipped() {
    let with = |change: fn(&mut Value)| {
        let mut entry = entry("skipped", "Skipped");
        change(&mut entry);
        entry
    };
    let entries = [
        entry("first", "  Trimmed name  "),
        with(|e| e["versionRevision"] = json!(1)),
        with(|e| e["versionRevision"] = json!(0)),
        with(|e| e["versionRevision"] = json!(-3)),
        with(|e| e["versionRevision"] = json!("2")),
        with(|e| e["versionRevision"] = Value::Null),
        with(|e| e["latestReadyVersionId"] = Value::Null),
        with(|e| {
            e.as_object_mut().unwrap().remove("latestReadyVersionId");
        }),
        with(|e| e["status"] = json!("draft")),
        with(|e| e["status"] = json!("READY")),
        with(|e| e["status"] = Value::Null),
        with(|e| e["id"] = json!("asenvcfg_base")),
        with(|e| e["id"] = json!("-flag")),
        with(|e| e["id"] = json!("has space")),
        with(|e| e["id"] = json!("quote'")),
        with(|e| e["id"] = json!("")),
        with(|e| e["id"] = json!("x".repeat(65))),
        with(|e| e["id"] = json!(7)),
        with(|e| e["name"] = json!("   ")),
        with(|e| e["name"] = json!("line\nbreak")),
        with(|e| e["name"] = json!("bidi\u{202e}override")),
        with(|e| e["name"] = json!("n".repeat(61))),
        with(|e| e["name"] = Value::Null),
        json!("no object"),
        Value::Null,
        json!({"id": "pending", "name": "Pending", "status": "pending", "latestReadyVersionId": "v", "versionRevision": 2, "more": {"nested": true}}),
        json!({"id": "failed", "name": "Failed", "status": "failed", "latestReadyVersionId": "v", "versionRevision": 9}),
    ];
    let read = run(vec![page(&entries, None), page(&[], None)]);
    assert_eq!(
        read.result,
        Ok(vec![
            env("first", "Trimmed name"),
            env("pending", "Pending"),
            env("failed", "Failed"),
        ])
    );
}

#[test]
fn every_valid_entry_is_passed_on_beyond_the_panels_cap_of_fifty() {
    let many: Vec<Value> = (0..100).map(|n| entry(&format!("e{n}"), "Name")).collect();
    let read = run(vec![
        page(&many, Some("next")),
        page(&many[..10], None),
        page(&[], None),
    ]);
    let found = read.result.unwrap();
    assert_eq!(found.len(), 100);
    assert!(found.len() > crate::settings::codex_cloud::MAX_ENVIRONMENTS);
}

#[test]
fn an_error_on_a_later_page_discards_everything_already_read() {
    for failure in [
        Err(Failure::Unreachable),
        Err(Failure::Timeout),
        raw(500, Vec::new()),
        raw(200, b"not json".to_vec()),
        ok(json!({"nextCursor": null})),
        ok(json!({"data": {}, "nextCursor": null})),
        ok(json!({"data": [], "nextCursor": 5})),
        ok(json!([])),
    ] {
        // On the second page of the first scope and on the second scope alike.
        let later_page = run(vec![page(&[entry("a", "A")], Some("c")), clone(&failure)]);
        assert!(later_page.result.is_err());
        let later_scope = run(vec![page(&[entry("a", "A")], None), clone(&failure)]);
        assert!(later_scope.result.is_err());
        assert_eq!(later_page.result, later_scope.result);
    }
}

fn clone(answer: &Result<Answer, Failure>) -> Result<Answer, Failure> {
    match answer {
        Ok(answer) => raw(answer.status, answer.body.clone()),
        Err(failure) => Err(*failure),
    }
}

#[test]
fn a_status_outside_2xx_ends_the_read_with_its_line_and_no_second_request() {
    for (status, line) in [
        (
            401,
            "Anmeldung abgelaufen oder ungültig. Bitte im CLI erneut anmelden.",
        ),
        (
            403,
            "Der Anbieter verweigert den Zugriff auf die Cloud-Environments.",
        ),
        (429, "Zu viele Abfragen. Bitte später erneut versuchen."),
        (302, "Der Anbieter hat die Abfrage umgeleitet (HTTP 302)."),
        (307, "Der Anbieter hat die Abfrage umgeleitet (HTTP 307)."),
        (
            404,
            "Cloud-Environments konnten nicht abgerufen werden (HTTP 404).",
        ),
        (
            503,
            "Cloud-Environments konnten nicht abgerufen werden (HTTP 503).",
        ),
        (
            101,
            "Cloud-Environments konnten nicht abgerufen werden (HTTP 101).",
        ),
    ] {
        // A body the backend never reads for such a status is not parsed either.
        let read = run(vec![raw(
            status,
            page(&[entry("a", "A")], None).unwrap().body,
        )]);
        assert_eq!(read.result, Err(Failure::Status(status)));
        assert_eq!(Failure::Status(status).reason(), line);
        assert_eq!(read.trace.status, Some(status));
        assert_eq!(read.calls.len(), 1);
    }
    let unreachable = run(vec![Err(Failure::Unreachable)]);
    assert_eq!(
        unreachable.trace,
        Trace {
            requested: true,
            status: None,
            listed: 0,
        }
    );
    assert_eq!(
        Failure::Unreachable.reason(),
        "Der Anbieter ist nicht erreichbar."
    );
    assert_eq!(
        Failure::Timeout.reason(),
        "Der Anbieter hat nicht rechtzeitig geantwortet."
    );
    assert_eq!(
        Failure::TooLarge.reason(),
        "Die Antwort des Anbieters ist zu groß."
    );
    assert_eq!(
        Failure::Unreadable.reason(),
        "Die Antwort des Anbieters konnte nicht gelesen werden."
    );
}

#[test]
fn a_scope_ends_after_five_pages_and_a_sixth_cursor_is_an_error() {
    let cursors = ["c1", "c2", "c3", "c4"];
    let mut answers: Vec<_> = cursors.iter().map(|c| page(&[], Some(c))).collect();
    answers.push(page(&[entry("a", "A")], None));
    answers.push(page(&[], None));
    let read = run(answers);
    assert_eq!(read.result, Ok(vec![env("a", "A")]));
    assert_eq!(read.calls.len(), MAX_PAGES_PER_SCOPE + 1);

    let mut answers: Vec<_> = cursors
        .iter()
        .map(|c| page(&[entry("a", "A")], Some(c)))
        .collect();
    answers.push(page(&[], Some("c5")));
    let read = run(answers);
    assert_eq!(read.result, Err(Failure::TooLarge));
    assert_eq!(read.calls.len(), MAX_PAGES_PER_SCOPE);
    assert_eq!(MAX_PAGES_PER_SCOPE, 5);

    // The limit is per scope: five pages each are fine.
    let mut answers = Vec::new();
    for _ in Scope::ALL {
        answers.extend(cursors.iter().map(|c| page(&[], Some(c))));
        answers.push(page(&[], None));
    }
    assert_eq!(run(answers).calls.len(), 2 * MAX_PAGES_PER_SCOPE);
}

#[test]
fn a_cursor_is_opaque_bounded_and_never_repeated() {
    // Sent back byte for byte, whatever it looks like.
    let odd = "https://evil.example/?a=b&c#d ü";
    let read = run(vec![page(&[], Some(odd)), page(&[], None), page(&[], None)]);
    assert_eq!(read.calls[1].1.as_deref(), Some(odd));
    assert!(read.result.is_ok());

    let longest = "c".repeat(MAX_CURSOR_BYTES);
    let read = run(vec![
        page(&[], Some(&longest)),
        page(&[], None),
        page(&[], None),
    ]);
    assert!(read.result.is_ok());
    let too_long = "c".repeat(MAX_CURSOR_BYTES + 1);
    let read = run(vec![page(&[entry("a", "A")], Some(&too_long))]);
    assert_eq!(read.result, Err(Failure::Unreadable));
    // Bytes, not characters.
    let wide = "ü".repeat(MAX_CURSOR_BYTES / 2 + 1);
    assert_eq!(
        run(vec![page(&[], Some(&wide))]).result,
        Err(Failure::Unreadable)
    );
    assert_eq!(MAX_CURSOR_BYTES, 512);

    // The same cursor again, directly or after another one.
    let read = run(vec![
        page(&[entry("a", "A")], Some("x")),
        page(&[], Some("x")),
    ]);
    assert_eq!(read.result, Err(Failure::Unreadable));
    assert_eq!(read.calls.len(), 2);
    let read = run(vec![
        page(&[], Some("x")),
        page(&[], Some("y")),
        page(&[], Some("x")),
    ]);
    assert_eq!(read.result, Err(Failure::Unreadable));
    // An empty or missing cursor ends the scope.
    let read = run(vec![page(&[], Some("")), ok(json!({"data": []}))]);
    assert_eq!(read.result, Ok(Vec::new()));
}

#[test]
fn a_page_is_capped_at_one_mebibyte_and_the_read_at_two() {
    assert_eq!((MAX_PAGE_BYTES, MAX_TOTAL_BYTES), (1 << 20, 2 << 20));
    // Exactly at the page limit is fine; the backend is asked for no more than that.
    let read = run(vec![padded(MAX_PAGE_BYTES, None), page(&[], None)]);
    assert!(read.result.is_ok());
    assert_eq!(read.calls[0].3, MAX_PAGE_BYTES);
    // One byte over (all a backend ever returns beyond the limit).
    let read = run(vec![
        page(&[entry("a", "A")], Some("c")),
        padded(MAX_PAGE_BYTES + 1, None),
    ]);
    assert_eq!(read.result, Err(Failure::TooLarge));

    // Over all pages: what is left of the two mebibytes bounds the next page.
    let half = MAX_PAGE_BYTES / 2;
    let read = run(vec![
        padded(MAX_PAGE_BYTES, Some("a")),
        padded(half, Some("b")),
        padded(half, None),
    ]);
    // The total is used up, so the next scope cannot be read: nothing is cut silently.
    assert_eq!(read.result, Err(Failure::TooLarge));
    let limits: Vec<usize> = read.calls.iter().map(|call| call.3).collect();
    assert_eq!(limits, [MAX_PAGE_BYTES, MAX_PAGE_BYTES, half]);
    assert_eq!(
        run(vec![
            padded(MAX_PAGE_BYTES, Some("a")),
            padded(half, Some("b")),
            padded(half + 1, None),
        ])
        .result,
        Err(Failure::TooLarge)
    );
    // Just under the total: the last page gets the few bytes that are left.
    let last = page(&[], None).unwrap().body.len();
    let read = run(vec![
        padded(MAX_PAGE_BYTES, Some("a")),
        padded(MAX_PAGE_BYTES - last, None),
        page(&[], None),
    ]);
    assert_eq!(read.result, Ok(Vec::new()));
    assert_eq!(read.calls[2].3, last);
}

#[test]
fn one_deadline_of_ten_seconds_covers_all_requests() {
    assert_eq!(DEADLINE, Duration::from_secs(10));
    // Each request gets what is left, not ten seconds of its own.
    let three = Duration::from_secs(3);
    let read = run_taking(
        vec![
            page(&[], Some("a")),
            page(&[], Some("b")),
            page(&[], None),
            page(&[], None),
        ],
        three,
    );
    let budgets: Vec<Duration> = read.calls.iter().map(|call| call.2).collect();
    assert_eq!(budgets, [10, 7, 4, 1].map(Duration::from_secs));
    // The fourth answer arrives after 12 s: everything is discarded.
    assert_eq!(read.result, Err(Failure::Timeout));

    // Used up between two requests: no further request is sent.
    let read = run_taking(
        vec![page(&[entry("a", "A")], Some("a")), page(&[], None)],
        Duration::from_secs(5),
    );
    assert_eq!(read.result, Err(Failure::Timeout));
    assert_eq!(read.calls.len(), 2);
    let read = run_taking(
        vec![page(&[entry("a", "A")], None)],
        Duration::from_secs(11),
    );
    assert_eq!(read.result, Err(Failure::Timeout));
    assert_eq!(read.calls.len(), 1);
}

#[test]
fn no_error_line_carries_anything_of_the_exchange() {
    let secret = "SECRET-cursor-or-body";
    let body = json!({"data": [entry("SECRET-id", secret)], "nextCursor": secret});
    for answers in [
        vec![ok(body.clone()), ok(body.clone())],
        vec![ok(body.clone()), raw(302, secret.as_bytes().to_vec())],
        vec![ok(body.clone()), raw(200, secret.as_bytes().to_vec())],
        vec![ok(json!({"data": [], "nextCursor": secret.repeat(40)}))],
    ] {
        let reason = run(answers).result.unwrap_err().reason();
        assert!(!reason.contains("SECRET"), "{reason}");
    }
}

/// #191: a list the filter emptied still counts what the provider listed.
#[test]
fn filtered_entries_are_counted_as_listed() {
    let draft = json!({"id": "d", "name": "D", "status": "ready", "latestReadyVersionId": "v1", "versionRevision": 1});
    let read = run(vec![page(&[draft], None), page(&[], None)]);
    assert_eq!(read.result, Ok(vec![]));
    assert_eq!(read.trace.listed, 1);
}

#[test]
fn every_failure_reads_in_english_too() {
    crate::i18n::testing::english(|| {
        assert_eq!(
            Failure::Status(302).reason(),
            "The provider redirected the request (HTTP 302)."
        );
        assert_eq!(
            Failure::Status(503).reason(),
            "The cloud environments could not be fetched (HTTP 503)."
        );
        assert_eq!(
            Failure::Status(401).reason(),
            "Sign-in expired or invalid. Please sign in again in the CLI."
        );
        assert_eq!(
            Failure::TooLarge.reason(),
            "The answer from the provider is too large."
        );
    });
}
