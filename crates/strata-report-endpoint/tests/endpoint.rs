//! The endpoint end to end. The send of strata posts to the real service, and the service writes
//! to a stand-in of GitHub on this machine. The stand-in keeps the issues and records each call.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a panic fails the test and shows its message"
)]

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use strata::api::JSON_TYPE;
use strata::closed_set::unknown::log::SCHEMA as LOG_SCHEMA;
use strata::closed_set::unknown::report::{Report, SCHEMA as REPORT_SCHEMA};
use strata::closed_set::unknown::send::post;
use strata_report_endpoint::merge::DONE_WHEN;
use strata_report_endpoint::server::{Limits, MOST_AT_ONCE, Service, serve};
use strata_report_endpoint::settings::{DEFAULT_LABEL, DEFAULT_MILESTONE};
use strata_report_endpoint::tracker::GitHub;

mod common;

const TOKEN: &str = "ghp_test_token_0123456789";

/// An issue of the stand-in of GitHub.
#[derive(Debug, Clone)]
struct Stored {
    number: u64,
    title: String,
    body: String,
    labels: Vec<String>,
    milestone: Option<u64>,
    state: &'static str,
    pull_request: bool,
}

/// One call that the stand-in of GitHub took.
#[derive(Debug, Clone)]
struct Call {
    method: String,
    path: String,
    authorization: Option<String>,
    body: Value,
}

/// The stand-in of GitHub: the issues, the calls, and a switch that makes it refuse.
#[derive(Default)]
struct GitHubState {
    issues: Vec<Stored>,
    calls: Vec<Call>,
    refuse: bool,
}

type Shared = Arc<Mutex<GitHubState>>;

/// A gate that the stand-in of GitHub waits at before each write. A test closes it to hold the
/// merge of the service, as a slow GitHub does, and opens it again.
#[derive(Default)]
struct Gate {
    closed: Mutex<bool>,
    opened: Condvar,
}

impl Gate {
    fn close(&self) {
        *self.closed.lock().unwrap() = true;
    }

    fn open(&self) {
        *self.closed.lock().unwrap() = false;
        self.opened.notify_all();
    }

    fn pass(&self) {
        let mut closed = self.closed.lock().unwrap();
        while *closed {
            closed = self.opened.wait(closed).unwrap();
        }
    }
}

/// Serve the API of issues of GitHub on a free port. Gives the address and the state.
fn stand_in_github() -> (String, Shared) {
    stand_in_github_behind(Arc::default())
}

/// Serve the API of issues of GitHub, where each write waits at `gate`.
fn stand_in_github_behind(gate: Arc<Gate>) -> (String, Shared) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.server_addr().to_ip().unwrap());
    let state: Shared = Arc::default();
    let shared = Arc::clone(&state);
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let mut text = String::new();
            request.as_reader().read_to_string(&mut text).unwrap();
            let body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            let method = request.method().as_str().to_string();
            let url = request.url().to_string();
            if method != "GET" {
                gate.pass();
            }
            let authorization = request
                .headers()
                .iter()
                .find(|h| h.field.equiv("Authorization"))
                .map(|h| h.value.as_str().to_string());
            let mut state = shared.lock().unwrap();
            state.calls.push(Call {
                method: method.clone(),
                path: url.clone(),
                authorization,
                body: body.clone(),
            });
            let (status, answer) = if state.refuse {
                (401, json!({"message": "Bad credentials"}))
            } else {
                github_answer(&mut state, &method, &url, &body)
            };
            let response = tiny_http::Response::from_string(answer.to_string())
                .with_status_code(status)
                .with_header(tiny_http::Header::from_bytes("Content-Type", JSON_TYPE).unwrap());
            let _ = request.respond(response);
        }
    });
    (address, state)
}

/// The answer of the stand-in to one call.
fn github_answer(state: &mut GitHubState, method: &str, url: &str, body: &Value) -> (u16, Value) {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let path = path.strip_prefix("/repos/o/r").unwrap_or("?");
    match (method, path) {
        ("GET", "/milestones") => (
            200,
            json!([{"title": "Wave", "number": 8}, {"title": "Backlog", "number": 7}]),
        ),
        ("GET", "/issues") => {
            let param = |name: &str| {
                query
                    .split('&')
                    .find_map(|p| p.strip_prefix(&format!("{name}=")))
            };
            let page: usize = param("page").and_then(|n| n.parse().ok()).unwrap_or(1);
            // GitHub lists the issues of one label, and the open ones unless `state` says another
            let label = param("labels");
            let wanted = param("state").unwrap_or("open");
            let items: Vec<Value> = state
                .issues
                .iter()
                .filter(|i| label.is_none_or(|l| i.labels.iter().any(|x| x == l)))
                .filter(|i| wanted == "all" || i.state == wanted)
                .skip((page - 1) * 100)
                .take(100)
                .map(|i| {
                    let mut item = json!({"number": i.number, "title": i.title, "body": i.body,
                        "state": i.state});
                    if i.pull_request {
                        item["pull_request"] = json!({});
                    }
                    item
                })
                .collect();
            (200, json!(items))
        }
        ("POST", "/issues") => {
            let number = state.issues.len() as u64 + 1;
            state.issues.push(Stored {
                number,
                title: body["title"].as_str().unwrap().into(),
                body: body["body"].as_str().unwrap().into(),
                labels: serde_json::from_value(body["labels"].clone()).unwrap(),
                milestone: body["milestone"].as_u64(),
                state: "open",
                pull_request: false,
            });
            (201, json!({"number": number}))
        }
        ("PATCH", p) if p.starts_with("/issues/") => {
            let number: u64 = p["/issues/".len()..].parse().unwrap();
            let issue = state
                .issues
                .iter_mut()
                .find(|i| i.number == number)
                .unwrap();
            issue.body = body["body"].as_str().unwrap().into();
            (200, json!({"number": number}))
        }
        _ => (404, json!({"message": "Not Found"})),
    }
}

/// The real service that a test started: its address, and the service itself.
struct Running {
    address: String,
    service: Arc<Service<GitHub>>,
}

impl Running {
    /// Wait until the service writes the merge of the last report. The service answers 202 first.
    fn settle(&self) {
        self.service.wait_for_merge();
    }
}

/// Start the real service against the stand-in.
fn start_service(github: &str) -> Running {
    start_service_behind(github, false)
}

/// Start the real service. With `proxy`, it reads the sender from `X-Forwarded-For`, as it does
/// behind the front end of Cloud Run.
fn start_service_behind(github: &str, proxy: bool) -> Running {
    start_service_with(github, proxy, MOST_AT_ONCE)
}

/// Start the real service, where at most `most_at_once` requests run at the same time.
fn start_service_with(github: &str, proxy: bool, most_at_once: usize) -> Running {
    start_service_limited(github, proxy, most_at_once, Limits::default())
}

/// Start the real service with the limits `limits`, as when other senders spent part of the hour.
fn start_service_limited(
    github: &str,
    proxy: bool,
    most_at_once: usize,
    limits: Limits,
) -> Running {
    let tracker = GitHub::new(github, "o/r", TOKEN, DEFAULT_LABEL, Some(DEFAULT_MILESTONE));
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
    let address = format!("http://{}/", server.server_addr().to_ip().unwrap());
    let service = Arc::new(Service::with_limits(tracker, limits));
    let serving = Arc::clone(&service);
    std::thread::spawn(move || serve(&server, &serving, proxy, most_at_once));
    Running { address, service }
}

fn report(entries: &[Value]) -> Report {
    serde_json::from_value(json!({"schema": REPORT_SCHEMA, "unknown": entries})).unwrap()
}

fn entry(value: &str, count: u64) -> Value {
    json!({"strata": "0.26.0", "set": "ProfileType", "value": value,
        "route": "/v1/clusterprofiles/{uid}", "count": count})
}

/// A client with no limit of time but ten seconds, so that a service that hangs fails a test.
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into()
}

/// What a raw POST of `body` to the service answers: the status and the JSON.
fn raw_post(address: &str, content_type: &str, body: &str) -> (u16, Value) {
    let mut answer = agent()
        .post(address)
        .content_type(content_type)
        .send(body)
        .unwrap();
    let status = answer.status().as_u16();
    let text = answer.body_mut().read_to_string().unwrap();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn writes(state: &Shared) -> usize {
    state
        .lock()
        .unwrap()
        .calls
        .iter()
        .filter(|c| c.method != "GET")
        .count()
}

#[test]
fn two_sends_of_strata_for_one_value_are_one_issue_with_a_count_of_both() {
    let (github, state) = stand_in_github();
    let running = start_service(&github);
    post(&running.address, &report(&[entry("later", 2)]), 0).unwrap();
    running.settle();
    post(&running.address, &report(&[entry("later", 3)]), 1).unwrap();
    running.settle();
    let state = state.lock().unwrap();
    assert_eq!(state.issues.len(), 1, "{:?}", state.issues);
    let issue = &state.issues[0];
    assert_eq!(issue.labels, [DEFAULT_LABEL]);
    assert_eq!(issue.milestone, Some(7), "the milestone Backlog");
    assert_eq!(issue.state, "open");
    assert!(
        issue
            .body
            .starts_with("<!-- strata-report: values ProfileType later -->\n")
    );
    assert!(issue.body.contains("| Lines | 5 |"), "{}", issue.body);
    assert!(issue.body.contains("| Reports | 2 |"), "{}", issue.body);
    // one list, one milestone lookup, one open for the first send; one list and one change for the second
    let calls: Vec<(&str, &str)> = state
        .calls
        .iter()
        .map(|c| (c.method.as_str(), c.path.split('?').next().unwrap()))
        .collect();
    assert_eq!(
        calls,
        [
            ("GET", "/repos/o/r/issues"),
            ("GET", "/repos/o/r/milestones"),
            ("POST", "/repos/o/r/issues"),
            ("GET", "/repos/o/r/issues"),
            ("PATCH", "/repos/o/r/issues/1"),
        ]
    );
}

#[test]
fn the_issue_that_the_service_opens_has_the_line_done_when_and_a_second_send_keeps_the_text_after_it()
 {
    let (github, state) = stand_in_github();
    let running = start_service(&github);
    post(&running.address, &report(&[entry("later", 1)]), 0).unwrap();
    running.settle();
    let written = {
        let mut state = state.lock().unwrap();
        let body = state.issues[0].body.clone();
        let at = body
            .find(&format!("\n\n{DONE_WHEN}\n"))
            .unwrap_or_else(|| panic!("the body has no line {DONE_WHEN:?}: {body}"));
        // a person adds a line in the editor of GitHub, which sends CRLF
        let written = format!("{}A line of a person.\n", &body[at..]);
        state.issues[0].body = format!("{}{written}", &body[..at]).replace('\n', "\r\n");
        written
    };
    post(&running.address, &report(&[entry("later", 1)]), 1).unwrap();
    running.settle();
    let state = state.lock().unwrap();
    assert_eq!(state.issues.len(), 1);
    let body = &state.issues[0].body;
    assert!(body.contains("| Lines | 2 |"), "{body}");
    assert!(
        body.ends_with(&written),
        "the line of the person stays: {body}"
    );
}

#[test]
fn the_service_writes_with_the_token_and_the_token_is_in_no_issue_and_no_answer() {
    let (github, state) = stand_in_github();
    let running = start_service(&github);
    post(&running.address, &report(&[entry("later", 1)]), 0).unwrap();
    let (status, answer) = raw_post(
        &running.address,
        JSON_TYPE,
        &report_text(&[entry("later", 1)]),
    );
    assert_eq!(status, 202);
    assert!(!answer.to_string().contains(TOKEN));
    running.settle();
    let state = state.lock().unwrap();
    for call in &state.calls {
        assert_eq!(
            call.authorization.as_deref(),
            Some(format!("Bearer {TOKEN}").as_str())
        );
    }
    for issue in &state.issues {
        assert!(!issue.body.contains(TOKEN) && !issue.title.contains(TOKEN));
    }
}

fn report_text(entries: &[Value]) -> String {
    json!({"schema": REPORT_SCHEMA, "unknown": entries}).to_string()
}

#[test]
fn a_report_with_another_field_is_refused_and_nothing_is_written() {
    let (github, state) = stand_in_github();
    let running = start_service(&github);
    let mut with = entry("later", 1);
    with["name"] = json!("payments-prod");
    let (status, answer) = raw_post(&running.address, JSON_TYPE, &report_text(&[with]));
    assert_eq!(status, 422);
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("is not in the list"),
        "the answer for the field name is not the fixed text"
    );
    assert!(
        !answer.to_string().contains("payments-prod"),
        "the answer for the field name repeats its value"
    );
    assert!(
        !answer.to_string().contains("name"),
        "the answer for the field name names the field"
    );
    assert!(
        state.lock().unwrap().calls.is_empty(),
        "the endpoint did not even read the issues"
    );
}

#[test]
fn a_field_of_the_wrong_type_is_refused_and_the_answer_never_repeats_its_value() {
    let (github, state) = stand_in_github();
    let running = start_service(&github);
    for (field, value) in [
        ("count", json!("hunter2")),
        ("status", json!("my-secret-token")),
        ("strata", json!(["payments-prod"])),
    ] {
        let mut with = entry("later", 1);
        with[field] = value;
        let (status, answer) = raw_post(&running.address, JSON_TYPE, &report_text(&[with]));
        assert_eq!(status, 422, "{field}");
        let text = answer.to_string();
        for clear in ["hunter2", "my-secret-token", "payments-prod"] {
            assert!(
                !text.contains(clear),
                "the answer for the field {field} repeats a value of the body"
            );
        }
        assert!(
            text.contains("has the wrong type, at line 1 column"),
            "the answer for the field {field} is not the fixed text"
        );
    }
    assert!(state.lock().unwrap().calls.is_empty());
}

#[test]
fn a_route_that_is_not_a_template_is_refused_and_nothing_is_written() {
    let (github, state) = stand_in_github();
    let running = start_service(&github);
    for route in [
        "/v1/packs\n\n@someone read [this](http://example.invalid)",
        "/v1/packs\r\n![x](http://example.invalid/x.png)",
        "/v1/packs`x`",
        "/v1/packs|x",
        "/v1/@someone",
        "/v1/pa cks",
        "/v1/<b>packs</b>",
        "/v1/packs\u{202e}",
        "/other/packs",
        "v1/packs",
    ] {
        let mut with = entry("later", 1);
        with["route"] = json!(route);
        let (status, answer) = raw_post(&running.address, JSON_TYPE, &report_text(&[with]));
        assert_eq!(status, 422, "{route:?}");
        assert!(
            answer["error"]
                .as_str()
                .unwrap()
                .contains("the route is not a template of a route"),
            "{answer}"
        );
        assert!(!answer.to_string().contains("someone"), "{answer}");
    }
    assert!(
        state.lock().unwrap().calls.is_empty(),
        "the endpoint did not even read the issues"
    );
    // the refusals above spent no request of the sender, so a template of a route passes
    let (status, _) = raw_post(
        &running.address,
        JSON_TYPE,
        &report_text(&[entry("later", 1)]),
    );
    assert_eq!(status, 202, "a template of a route passes");
}

#[test]
fn a_request_that_is_not_json_or_not_a_report_is_refused_with_its_status() {
    let (github, state) = stand_in_github();
    let running = start_service(&github);
    let service = &running.address;
    assert_eq!(raw_post(service, "text/plain", "x").0, 415);
    assert_eq!(raw_post(service, JSON_TYPE, "x").0, 400);
    assert_eq!(raw_post(service, JSON_TYPE, &"x".repeat(70_000)).0, 413);
    assert_eq!(agent().get(service).call().unwrap().status().as_u16(), 405);
    assert_eq!(
        agent()
            .post(&format!("{service}other"))
            .send("{}")
            .unwrap()
            .status()
            .as_u16(),
        404
    );
    assert_eq!(writes(&state), 0);
}

#[test]
fn the_eleventh_request_of_a_sender_in_an_hour_gets_429() {
    let (github, _) = stand_in_github();
    let running = start_service(&github);
    let text = report_text(&[entry("later", 1)]);
    for _ in 0..10 {
        assert_eq!(raw_post(&running.address, JSON_TYPE, &text).0, 202);
    }
    assert_eq!(raw_post(&running.address, JSON_TYPE, &text).0, 429);
}

#[test]
fn an_issue_on_the_second_page_is_found_and_a_pull_request_with_a_marker_is_not() {
    let (github, state) = stand_in_github();
    {
        let mut state = state.lock().unwrap();
        for number in 1..=150 {
            state.issues.push(Stored {
                number,
                title: format!("issue {number}"),
                body: format!("<!-- strata-contract: {number} -->"),
                labels: vec![DEFAULT_LABEL.into()],
                milestone: None,
                state: "open",
                pull_request: false,
            });
        }
        // the first page holds a pull request with our marker, and the second page the issue
        state.issues[0].body = "<!-- strata-report: values ProfileType later -->\nx".into();
        state.issues[0].pull_request = true;
        state.issues[120].body = "<!-- strata-report: values ProfileType later -->\nx".into();
        state.issues[120].state = "closed";
    }
    let running = start_service(&github);
    post(&running.address, &report(&[entry("later", 1)]), 0).unwrap();
    running.settle();
    let state = state.lock().unwrap();
    assert_eq!(state.issues.len(), 150, "no issue was opened");
    assert!(state.issues[120].body.contains("| Lines | 1 |"));
    assert_eq!(
        state.issues[120].state, "closed",
        "the merge does not open a closed issue"
    );
    assert_eq!(
        state.issues[0].body,
        "<!-- strata-report: values ProfileType later -->\nx"
    );
    let patch = state.calls.iter().find(|c| c.method == "PATCH").unwrap();
    assert_eq!(patch.path, "/repos/o/r/issues/121");
    assert_eq!(
        patch.body.as_object().unwrap().len(),
        1,
        "only the body changes: {}",
        patch.body
    );
}

#[test]
fn a_github_that_refuses_the_token_gives_the_sender_a_502_and_no_detail() {
    let (github, state) = stand_in_github();
    state.lock().unwrap().refuse = true;
    let running = start_service(&github);
    let (status, answer) = raw_post(
        &running.address,
        JSON_TYPE,
        &report_text(&[entry("later", 1)]),
    );
    assert_eq!(status, 502);
    assert!(!answer.to_string().contains("Bad credentials"), "{answer}");
    assert!(!answer.to_string().contains(TOKEN));
    let error = post(&running.address, &report(&[entry("later", 1)]), 0)
        .unwrap_err()
        .to_string();
    assert!(error.contains("HTTP 502"), "{error}");
}

#[test]
fn the_report_of_the_send_of_strata_passes_the_check_of_the_endpoint_for_each_set_of_the_log() {
    // the entries that strata makes from its own log pass: the client and the endpoint share one check
    let (github, _) = stand_in_github();
    let running = start_service(&github);
    let lines: Vec<strata::closed_set::unknown::log::Line> = serde_json::from_value(json!([
        {"schema": LOG_SCHEMA, "strata": "0.26.0", "set": "PackState", "value": "retired",
            "route": "/v1/packs"},
        {"schema": LOG_SCHEMA, "strata": "0.26.0", "set": "ProfileType", "value": "later",
            "route": "/v1/clusterprofiles/{uid}"},
    ]))
    .unwrap();
    post(&running.address, &Report::of(&lines), 0).unwrap();
}

/// A POST of `body` that says in `X-Forwarded-For` that it comes from `address`. Gives the status.
fn post_from(service: &str, address: &str, body: &str) -> u16 {
    agent()
        .post(service)
        .header("X-Forwarded-For", address)
        .content_type(JSON_TYPE)
        .send(body)
        .unwrap()
        .status()
        .as_u16()
}

#[test]
fn a_service_that_no_proxy_fronts_ignores_the_forwarded_header_and_limits_the_connection() {
    let (github, _) = stand_in_github();
    let running = start_service(&github);
    let text = report_text(&[entry("later", 1)]);
    // a client that sends a new address with each request is still one sender
    let statuses: Vec<u16> = (0..11)
        .map(|n| post_from(&running.address, &format!("203.0.113.{n}"), &text))
        .collect();
    assert_eq!(&statuses[..10], [202; 10]);
    assert_eq!(statuses[10], 429, "{statuses:?}");
}

#[test]
fn a_service_behind_the_proxy_limits_each_address_that_the_proxy_names_by_its_last_entry() {
    let (github, _) = stand_in_github();
    let running = start_service_behind(&github, true);
    let text = report_text(&[entry("later", 1)]);
    // the sender writes the first entry, and the proxy adds the true address at the end
    for n in 0..11 {
        let header = format!("198.51.100.{n}, 203.0.113.9");
        let status = post_from(&running.address, &header, &text);
        if n < 10 {
            assert_eq!(status, 202, "{header}");
        } else {
            assert_eq!(status, 429, "the 11th request of 203.0.113.9: {header}");
        }
    }
    // another true address has its own limit
    assert_eq!(
        post_from(&running.address, "198.51.100.1, 203.0.113.10", &text),
        202
    );
}

#[test]
fn a_service_behind_the_proxy_limits_an_ipv6_network_as_one_sender() {
    let (github, _) = stand_in_github();
    let running = start_service_behind(&github, true);
    let text = report_text(&[entry("later", 1)]);
    for n in 0..10 {
        let header = format!("198.51.100.1, 2001:db8:1:2::{n:x}");
        assert_eq!(post_from(&running.address, &header, &text), 202, "{header}");
    }
    let eleventh = "198.51.100.1, 2001:db8:1:2:ffff:ffff:ffff:ffff";
    assert_eq!(post_from(&running.address, eleventh, &text), 429);
    assert_eq!(
        post_from(&running.address, "198.51.100.1, 2001:db8:1:3::1", &text),
        202,
        "another /64 is another sender"
    );
}

#[test]
fn more_issues_than_the_service_reads_give_502_and_no_second_issue_for_the_value() {
    let (github, state) = stand_in_github();
    {
        let mut state = state.lock().unwrap();
        for number in 1..=1000 {
            state.issues.push(Stored {
                number,
                title: format!("issue {number}"),
                body: format!("<!-- strata-contract: {number} -->"),
                labels: vec![DEFAULT_LABEL.into()],
                milestone: None,
                state: "open",
                pull_request: false,
            });
        }
    }
    let running = start_service(&github);
    let (status, _) = raw_post(
        &running.address,
        JSON_TYPE,
        &report_text(&[entry("later", 1)]),
    );
    assert_eq!(status, 502);
    assert_eq!(
        writes(&state),
        0,
        "the service opened no issue it could not find again"
    );
    assert_eq!(state.lock().unwrap().issues.len(), 1000);
}

#[test]
fn closed_issues_of_the_contract_run_do_not_count_toward_the_limit_of_the_service() {
    // the weekly contract run writes its issues with a label of its own, and it closes them
    let contract = common::contract_label();
    let (github, state) = stand_in_github();
    {
        let mut state = state.lock().unwrap();
        for number in 1..=1000 {
            state.issues.push(Stored {
                number,
                title: format!("issue {number}"),
                body: format!("<!-- strata-contract: values fact {number} -->"),
                labels: vec![contract.clone()],
                milestone: None,
                state: "closed",
                pull_request: false,
            });
        }
    }
    let running = start_service(&github);
    let (status, _) = raw_post(
        &running.address,
        JSON_TYPE,
        &report_text(&[entry("later", 1)]),
    );
    assert_eq!(status, 202);
    running.settle();
    let state = state.lock().unwrap();
    assert_eq!(state.issues.len(), 1001, "the service opened the issue");
    assert_eq!(state.issues[1000].labels, [DEFAULT_LABEL]);
    let lists = state
        .calls
        .iter()
        .filter(|c| c.method == "GET" && c.path.contains("/issues?"))
        .count();
    assert_eq!(lists, 1, "one page: the service reads its own label only");
}

#[test]
fn a_closed_issue_of_the_label_of_the_service_still_counts_toward_its_limit() {
    // the service lists closed issues too, so that a closed issue of a value gets the new count
    let (github, state) = stand_in_github();
    {
        let mut state = state.lock().unwrap();
        for number in 1..=1000 {
            state.issues.push(Stored {
                number,
                title: format!("issue {number}"),
                body: format!("<!-- strata-report: values ProfileType closed-{number} -->"),
                labels: vec![DEFAULT_LABEL.into()],
                milestone: None,
                state: "closed",
                pull_request: false,
            });
        }
    }
    let running = start_service(&github);
    let (status, _) = raw_post(
        &running.address,
        JSON_TYPE,
        &report_text(&[entry("later", 1)]),
    );
    assert_eq!(status, 502);
    assert_eq!(writes(&state), 0);
}

/// `count` entries, each a value of its own.
fn values(count: usize) -> Vec<Value> {
    (0..count)
        .map(|n| entry(&format!("later-{n:03}"), 1))
        .collect()
}

#[test]
fn a_send_that_a_slow_github_holds_is_answered_at_once_and_its_second_try_counts_once() {
    let gate = Arc::new(Gate::default());
    let (github, state) = stand_in_github_behind(Arc::clone(&gate));
    let running = start_service(&github);
    // GitHub holds each write, as a slow GitHub does
    gate.close();
    let report = report(&values(10));
    let start = Instant::now();
    post(&running.address, &report, 0).expect("the send has its answer before the 3 seconds end");
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(
        state.lock().unwrap().issues.len(),
        0,
        "the merge waits at the gate: the service answered first"
    );
    // the run saw no answer in the old design, so it sends the same lines again: same key
    post(&running.address, &report, 0).expect("the second try has its answer at once");
    gate.open();
    running.settle();
    let state = state.lock().unwrap();
    assert_eq!(state.issues.len(), 10);
    for issue in &state.issues {
        assert!(issue.body.contains("| Reports | 1 |"), "{}", issue.body);
    }
    let lists = state.calls.iter().filter(|c| c.method == "GET").count();
    assert_eq!(lists, 2, "one list of the issues and one milestone lookup");
}

#[test]
fn a_request_that_a_check_refuses_is_answered_while_a_slow_github_holds_a_merge() {
    let gate = Arc::new(Gate::default());
    let (github, state) = stand_in_github_behind(Arc::clone(&gate));
    let running = start_service(&github);
    gate.close();
    post(&running.address, &report(&values(3)), 0).unwrap();
    let address = &running.address;
    // the agent gives up after ten seconds, so a service that waits for the merge fails the test
    let start = Instant::now();
    assert_eq!(agent().get(address).call().unwrap().status().as_u16(), 405);
    assert_eq!(raw_post(address, JSON_TYPE, "junk").0, 400);
    assert_eq!(raw_post(address, "text/plain", "x").0, 415);
    let mut wrong = entry("later", 1);
    wrong["uid"] = json!("x");
    assert_eq!(raw_post(address, JSON_TYPE, &report_text(&[wrong])).0, 422);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(
        state.lock().unwrap().issues.len(),
        0,
        "the merge still waits"
    );
    gate.open();
    running.settle();
    assert_eq!(state.lock().unwrap().issues.len(), 3);
}

#[test]
fn a_request_over_the_most_at_once_gets_503_with_a_time_to_wait_and_is_taken_after_the_merge() {
    let gate = Arc::new(Gate::default());
    let (github, state) = stand_in_github_behind(Arc::clone(&gate));
    let running = start_service_with(&github, false, 1);
    gate.close();
    post(&running.address, &report(&values(2)), 0).unwrap();
    // the thread of the first report lives until its merge ends, after its answer
    let mut answer = agent()
        .post(&running.address)
        .content_type(JSON_TYPE)
        .send(report_text(&[entry("other", 1)]))
        .unwrap();
    assert_eq!(answer.status().as_u16(), 503);
    assert_eq!(
        answer
            .headers()
            .get("Retry-After")
            .and_then(|v| v.to_str().ok()),
        Some("60")
    );
    assert!(answer.body_mut().read_to_string().unwrap().contains("busy"));
    gate.open();
    running.settle();
    // the thread ends a moment after the merge: the service takes requests again
    let text = report_text(&[entry("other", 1)]);
    let mut status = 503;
    for _ in 0..100 {
        status = raw_post(&running.address, JSON_TYPE, &text).0;
        if status != 503 {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(status, 202);
    running.settle();
    assert_eq!(state.lock().unwrap().issues.len(), 3);
}

/// A log of `count` lines, each a value of its own, in a state folder of its own. Gives the path.
fn write_log(dir: &std::path::Path, count: usize) -> std::path::PathBuf {
    use strata::closed_set::unknown::log::FILE;
    let file = dir.join(FILE);
    let lines: String = (0..count)
        .map(|n| {
            format!(
                "{}\n",
                json!({"schema": LOG_SCHEMA, "strata": "0.26.0", "set": "ProfileType",
                    "value": format!("later-{n:03}"), "route": "/v1/packs"})
            )
        })
        .collect();
    std::fs::write(&file, lines).unwrap();
    file
}

#[test]
fn a_log_of_21_values_sends_20_and_marks_them_and_the_21st_waits_for_the_hour() {
    use strata::closed_set::unknown::log::SENT_FILE;
    let (github, state) = stand_in_github();
    let running = start_service(&github);
    let dir = tempfile::tempdir().unwrap();
    let log = write_log(dir.path(), 21);
    // the client cuts the log into reports of 20 values: the first opens 20 issues
    let error = strata::ops::send_unknown_report(&log, &running.address).unwrap_err();
    running.settle();
    // the second report has 1 value, and the hour holds no more new issue: 429, and a later try works
    assert_eq!(error.kind(), "report-send");
    assert!(error.to_string().contains("HTTP 429"), "{error}");
    let sent = std::fs::read_to_string(dir.path().join(SENT_FILE)).unwrap();
    assert_eq!(sent.trim(), "20", "the first report was taken and marked");
    assert_eq!(state.lock().unwrap().issues.len(), 20);
    // the next run of the same hour sends only the 21st line, and counts no line twice
    let again = strata::ops::send_unknown_report(&log, &running.address).unwrap_err();
    assert!(again.to_string().contains("HTTP 429"), "{again}");
    running.settle();
    let state = state.lock().unwrap();
    assert_eq!(state.issues.len(), 20);
    for issue in &state.issues {
        assert!(issue.body.contains("| Lines | 1 |"), "{}", issue.body);
    }
}

#[test]
fn a_log_of_5_values_where_the_hour_has_room_for_3_marks_3_and_the_next_hour_sends_the_rest() {
    use strata::closed_set::unknown::log::SENT_FILE;
    use strata::ops::Sent;
    let (github, state) = stand_in_github();
    // other senders spent all but 3 of the 20 new issues of the hour
    let limits = Limits {
        new_issues: 3,
        ..Limits::default()
    };
    let running = start_service_limited(&github, false, MOST_AT_ONCE, limits);
    let dir = tempfile::tempdir().unwrap();
    let log = write_log(dir.path(), 5);
    let sent = strata::ops::send_unknown_report(&log, &running.address).unwrap();
    running.settle();
    assert_eq!(
        sent,
        Sent {
            marked: 3,
            waiting: 2,
            skipped: Vec::new()
        }
    );
    let mark = std::fs::read_to_string(dir.path().join(SENT_FILE)).unwrap();
    assert_eq!(mark.trim(), "3", "the 2 values that wait are not marked");
    assert_eq!(state.lock().unwrap().issues.len(), 3);
    // the next hour: the second service has its own limits, and it takes the 2 lines that remain
    let next = start_service(&github);
    let sent = strata::ops::send_unknown_report(&log, &next.address).unwrap();
    next.settle();
    assert_eq!((sent.marked, sent.waiting), (2, 0));
    let state = state.lock().unwrap();
    assert_eq!(state.issues.len(), 5, "one issue for each value");
    for issue in &state.issues {
        assert!(issue.body.contains("| Lines | 1 |"), "{}", issue.body);
    }
}

#[test]
fn an_issue_with_the_label_removed_gets_a_second_issue_when_a_user_sends_the_value_again() {
    // a maintainer removed the label of the issue of a value to stay under the limit of 1000 issues.
    // The service lists only its label, so it does not find that issue.
    let (github, state) = stand_in_github();
    state.lock().unwrap().issues.push(Stored {
        number: 1,
        title: "A user of strata reports the `ProfileType` value `later` that strata does not know"
            .into(),
        body: "<!-- strata-report: values ProfileType later -->\n".into(),
        labels: Vec::new(),
        milestone: None,
        state: "closed",
        pull_request: false,
    });
    let running = start_service(&github);
    let (status, _) = raw_post(
        &running.address,
        JSON_TYPE,
        &report_text(&[entry("later", 1)]),
    );
    assert_eq!(status, 202);
    running.settle();
    let state = state.lock().unwrap();
    assert_eq!(state.issues.len(), 2, "the value has a second issue");
    assert_eq!(state.issues[1].labels, [DEFAULT_LABEL]);
    assert!(
        state.issues[1]
            .body
            .contains("<!-- strata-report: values ProfileType later -->")
    );
    assert_eq!(state.issues[0].state, "closed");
}
