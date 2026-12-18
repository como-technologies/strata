//! The frame and each key, drawn on the `TestBackend` of ratatui. The reads are answers that the
//! tests give, so no test needs a terminal or a network.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a panic fails the test and shows its message"
)]

use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use serde_json::{Value, json};
use strata::api::codes::Denial;
use strata::error::unread_reason;
use strata::ops::{BEHIND_SCHEMA, VERIFY_SUMMARY_SCHEMA};
use strata::{TOOL_NAME, TOOL_VERSION};
use strata_tui::TOOL_NAME as TUI_NAME;
use strata_tui::app::{App, Header, KEYS, READING_AGAIN, View};
use strata_tui::draw::{self, lines_of};
use strata_tui::failure::Failure;
use strata_tui::read::{Document, Read, Settings};
use strata_tui::records::{COLUMNS, Finding, READING};
use strata_tui::screen::Screen;

// The routes and the answers of Palette that the tests of strata use. These tests build a refusal
// with them, so the others are dead code here.
#[path = "../../../tests/common/palette.rs"]
#[allow(dead_code)]
mod routes;
use routes::audits_denied;

/// The reason that strata keeps for the answer of [`audits_denied`].
fn denied_reason() -> String {
    unread_reason(403, &audits_denied())
}

/// The status and the code of Palette at the start of the words of [`audits_denied`]. The row, the
/// status line, and the header give these words.
fn denied_code() -> String {
    format!("HTTP 403: {}", Denial::Route.as_str())
}

/// A folder with the records `dev.json` and `prod.json`, and the settings of its glob.
fn records() -> (tempfile::TempDir, Settings) {
    let dir = tempfile::tempdir().unwrap();
    for name in ["dev.json", "prod.json"] {
        std::fs::write(dir.path().join(name), "{}").unwrap();
    }
    let settings = Settings {
        records: format!("{}/*.json", dir.path().display()),
        project: None,
        project_name: Some("dev".to_string()),
    };
    (dir, settings)
}

/// The UI on the records of `settings`.
fn app(settings: &Settings) -> App {
    let header = Header {
        tenant: "acme.console.spectrocloud.com".to_string(),
        project: "dev".to_string(),
        records: settings.records.clone(),
    };
    App::new(header, settings)
}

/// The path of the record `name` in `dir`, as the glob gives it.
fn path(dir: &Path, name: &str) -> String {
    dir.join(name).display().to_string()
}

/// One row of a document of `verify`: the record `path` with `status`, and `error` when strata
/// could not check it.
fn row(path: &str, status: &str, error: Option<Value>) -> Value {
    let mut row = json!({
        "path": path,
        "status": status,
        "name": "aws-stack",
        "version": "1.1.1",
        "subject": "aws-stack@1.1.1",
        "uid": "64f0000000000000000000a1",
        "projectUid": "",
        "recordedAt": "2026-09-17T09:30:00Z",
        "rootRecorded": "b9f3",
    });
    if let Some(error) = error {
        row["error"] = error;
    }
    row
}

/// The document of `verify` with `rows`.
fn summary(rows: Vec<Value>) -> Vec<Document> {
    let document = json!({
        "schema": VERIFY_SUMMARY_SCHEMA,
        "tool": {"name": TOOL_NAME, "version": TOOL_VERSION},
        "generatedAt": "2026-09-17T09:30:00Z",
        "legend": {"status": {}},
        "summary": {"records": rows.len(), "unchanged": 0, "drifted": 0, "errors": 0, "status": "unchanged"},
        "records": rows,
    });
    vec![Document {
        args: Vec::new(),
        document,
    }]
}

/// The error document of a read that Palette refused with [`audits_denied`].
fn denied_document() -> Value {
    json!({"kind": "api", "message": "GET /v1/audits failed", "method": "GET", "path": "/v1/audits", "status": 403, "body": audits_denied()})
}

/// The text of the frame of `app`, on a terminal of 160 columns and 20 lines.
fn drawn(app: &App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(160, 20)).unwrap();
    terminal.draw(|frame| draw::frame(frame, app)).unwrap();
    lines_of(terminal.backend().buffer())
}

/// Press the keys of `keys` in order.
fn press(app: &mut App, keys: &[KeyCode]) {
    for code in keys {
        app.key(KeyEvent::new(*code, KeyModifiers::NONE));
    }
}

/// Type `text`, one key for each character.
fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, &[KeyCode::Char(c)]);
    }
}

/// The app of the two records, with the answer of `verify`: dev drifted, and prod unchanged.
fn answered() -> (tempfile::TempDir, App) {
    let (dir, settings) = records();
    let mut app = app(&settings);
    assert_eq!(app.take_wanted(), [Read::Records]);
    let rows = vec![
        row(&path(dir.path(), "dev.json"), "drifted", None),
        row(&path(dir.path(), "prod.json"), "unchanged", None),
    ];
    app.answer(Read::Records, Ok(summary(rows)));
    (dir, app)
}

#[test]
fn the_header_names_the_tenant_the_project_the_glob_and_what_the_reads_show_about_the_key() {
    let (_dir, settings) = records();
    let mut app = app(&settings);
    let first = drawn(&app);
    let head = first.lines().next().unwrap();
    for part in [
        TUI_NAME,
        "tenant: acme.console.spectrocloud.com",
        "project: dev",
        &format!("records: {}", settings.records),
        "key: no read yet",
    ] {
        assert!(head.contains(part), "{part} is not in the header: {head}");
    }
    app.answer(Read::Records, Ok(summary(Vec::new())));
    assert!(drawn(&app).contains("key: each read works"));
    app.answer(
        Read::Who("dev.json".to_string()),
        Err(Failure::of_reason(&denied_reason())),
    );
    assert!(
        drawn(&app).contains("key: Palette refused 'audit.list' (HTTP 403 AccessDenied)"),
        "{}",
        drawn(&app)
    );
}

#[test]
fn a_document_whose_rows_are_errors_is_a_read_that_failed_in_the_header_and_on_the_status_line() {
    let (dir, settings) = records();
    let mut app = app(&settings);
    let no_key = json!({"kind": "missing-credential", "message": "no key"});
    let rows = ["dev.json", "prod.json"]
        .map(|name| row(&path(dir.path(), name), "error", Some(no_key.clone())))
        .to_vec();
    app.answer(Read::Records, Ok(summary(rows)));
    let text = drawn(&app);
    let head = text.lines().next().unwrap();
    assert!(head.contains("key: a read failed: no key"), "{head}");
    assert!(!text.contains("each read works"), "{text}");
    let line = format!("{}: no key", Screen::Records.command());
    assert_eq!(app.status_line(), line);
    assert_eq!(app.failures(), [line]);

    // a read that works later keeps the failure in the header, and a refusal of the key replaces it
    let dev = path(dir.path(), "dev.json");
    let unchanged = row(&dev, "unchanged", None);
    app.answer(Read::Who(dev.clone()), Ok(summary(vec![unchanged])));
    assert!(drawn(&app).contains("key: a read failed: no key"));
    let prod = path(dir.path(), "prod.json");
    let refused = row(&prod, "error", Some(denied_document()));
    app.answer(Read::Who(prod.clone()), Ok(summary(vec![refused])));
    assert!(
        drawn(&app).contains("key: Palette refused 'audit.list' (HTTP 403 AccessDenied)"),
        "{}",
        drawn(&app)
    );
    let failures = app.failures();
    assert_eq!(
        failures.len(),
        2,
        "the table and the who of prod: {failures:?}"
    );
    assert!(failures[1].starts_with(&format!("who of {prod}: {}", denied_code())));
}

#[test]
fn a_pin_that_behind_could_not_check_shows_its_error_in_the_detail_and_on_the_status_line() {
    let (dir, mut app) = answered();
    let dev = path(dir.path(), "dev.json");
    press(&mut app, &[KeyCode::Enter]);
    let pin = json!({
        "name": "kubernetes", "layer": "k8s", "registry": "", "registryUid": "r1",
        "version": "1.29.4", "tag": "1.29.4", "pinnedBy": [], "newer": [], "behind": false,
        "error": denied_document(),
    });
    let report = json!({
        "schema": BEHIND_SCHEMA,
        "tool": {"name": TOOL_NAME, "version": TOOL_VERSION},
        "generatedAt": "2026-09-17T09:30:00Z",
        "records": [dev],
        "pins": [pin],
        "summary": {"pins": 1, "behind": 0, "floating": 0, "errors": 1, "arrived": 0},
    });
    let document = Document {
        args: Vec::new(),
        document: report,
    };
    app.answer(Read::Behind(dev.clone()), Ok(vec![document]));
    let text = drawn(&app);
    let line = text
        .lines()
        .find(|l| l.contains("pack kubernetes 1.29.4"))
        .unwrap_or_else(|| panic!("no line of the pin:\n{text}"));
    assert!(line.contains(&denied_code()), "{line}");
    assert!(!text.contains("no newer version"), "{text}");
    assert!(
        app.status_line()
            .starts_with(&format!("behind of {dev}: {}", denied_code())),
        "{}",
        app.status_line()
    );
}

#[test]
fn each_row_of_the_glob_waits_for_its_read_and_then_shows_the_answer_of_verify() {
    let (dir, settings) = records();
    let app_waiting = app(&settings);
    let waiting = drawn(&app_waiting);
    for name in ["dev.json", "prod.json"] {
        let line = waiting
            .lines()
            .find(|l| l.contains(&path(dir.path(), name)))
            .unwrap();
        assert!(line.contains(READING), "{line}");
    }
    let (dir, app) = answered();
    let text = drawn(&app);
    assert!(text.contains(":records (2)"), "{text}");
    let dev = text
        .lines()
        .find(|l| l.contains(&path(dir.path(), "dev.json")))
        .unwrap();
    assert!(
        dev.contains("drifted") && dev.contains(Finding::PublishedChanged.as_str()),
        "{dev}"
    );
    let prod = text
        .lines()
        .find(|l| l.contains(&path(dir.path(), "prod.json")))
        .unwrap();
    assert!(
        prod.contains("unchanged") && !prod.contains(READING),
        "{prod}"
    );
}

#[test]
fn colon_opens_a_screen_and_another_name_lists_the_screens() {
    let (_dir, mut app) = answered();
    press(&mut app, &[KeyCode::Char(':')]);
    type_text(&mut app, "profiles");
    assert!(drawn(&app).lines().last().unwrap().starts_with(":profiles"));
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(
        app.status_line(),
        "no screen 'profiles': the screens are :records"
    );
    press(&mut app, &[KeyCode::Enter, KeyCode::Char(':')]);
    type_text(&mut app, Screen::Records.as_str());
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(
        app.view(),
        &View::Table(strata_tui::screen::Screen::Records)
    );
    assert_eq!(app.status_line(), "");
}

#[test]
fn slash_keeps_the_rows_that_hold_the_text_and_esc_clears_the_filter() {
    let (dir, mut app) = answered();
    press(&mut app, &[KeyCode::Char('/')]);
    type_text(&mut app, "PROD");
    let text = drawn(&app);
    assert!(text.contains(":records (1) /PROD"), "{text}");
    assert!(!text.contains(&path(dir.path(), "dev.json")), "{text}");
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.filter(), "PROD", "Enter keeps the filter");
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(app.filter(), "");
    assert!(drawn(&app).contains(":records (2)"));
}

#[test]
fn enter_opens_the_row_and_reads_its_detail_one_time_and_esc_goes_back() {
    let (dir, mut app) = answered();
    let dev = path(dir.path(), "dev.json");
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.view(), &View::Row(dev.clone()));
    assert_eq!(
        app.take_wanted(),
        [
            Read::Who(dev.clone()),
            Read::Behind(dev.clone()),
            Read::SameRelease(dev.clone())
        ]
    );
    let text = drawn(&app);
    for heading in [
        format!("findings: strata verify {dev}"),
        format!("who changed it: strata verify {dev} --who"),
        format!("newer versions: strata behind {dev}"),
        format!("one release with it: strata same-release {dev} OTHER"),
    ] {
        assert!(text.contains(&heading), "{heading}:\n{text}");
    }
    assert!(
        text.contains(READING),
        "each part waits for its read:\n{text}"
    );
    app.answer(Read::SameRelease(dev.clone()), Ok(Vec::new()));
    assert!(drawn(&app).contains("the glob holds no other record"));
    press(&mut app, &[KeyCode::Esc]);
    assert!(matches!(app.view(), View::Table(_)));
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(
        app.take_wanted(),
        [],
        "a move back and forth reads Palette one time"
    );
}

#[test]
fn j_and_k_move_the_selection_and_space_marks_the_selected_row() {
    let (dir, mut app) = answered();
    press(&mut app, &[KeyCode::Char('j'), KeyCode::Char(' ')]);
    assert_eq!(app.selected(), 1);
    assert!(app.marked(&path(dir.path(), "prod.json")));
    let line = drawn(&app)
        .lines()
        .find(|l| l.contains(&path(dir.path(), "prod.json")))
        .unwrap()
        .to_string();
    assert!(
        line.trim_start_matches('│').trim_start().starts_with('*'),
        "{line}"
    );
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Up, KeyCode::Char('k')],
    );
    assert!(
        !app.marked(&path(dir.path(), "prod.json")),
        "a second Space clears the mark"
    );
    assert_eq!(app.selected(), 0, "the selection stops at the first row");
}

#[test]
fn question_mark_shows_each_key_and_goes_back() {
    let (_dir, mut app) = answered();
    press(&mut app, &[KeyCode::Char('?')]);
    let text = drawn(&app);
    for (key, does) in KEYS {
        assert!(text.contains(key) && text.contains(does), "{key}:\n{text}");
    }
    press(&mut app, &[KeyCode::Char('?')]);
    assert!(drawn(&app).contains(":records (2)"));
}

#[test]
fn r_reads_the_table_or_the_row_again() {
    let (dir, mut app) = answered();
    press(&mut app, &[KeyCode::Char('r')]);
    assert_eq!(app.take_wanted(), [Read::Records]);
    assert!(drawn(&app).contains(READING));
    press(&mut app, &[KeyCode::Enter]);
    app.take_wanted();
    press(&mut app, &[KeyCode::Char('r')]);
    assert_eq!(app.take_wanted().len(), 3, "the three reads of the row");
    assert_eq!(app.status_line(), READING_AGAIN);
    let who = Read::Who(path(dir.path(), "dev.json"));
    app.answer(who, Ok(summary(Vec::new())));
    assert_eq!(
        app.status_line(),
        "",
        "an answer that works clears the status of r"
    );
}

#[test]
fn q_and_ctrl_c_quit_and_q_in_a_filter_is_a_letter() {
    let (_dir, mut app) = answered();
    press(&mut app, &[KeyCode::Char('/'), KeyCode::Char('q')]);
    assert!(!app.quit());
    press(&mut app, &[KeyCode::Esc, KeyCode::Char('q')]);
    assert!(app.quit());
    let (_dir, mut app) = answered();
    app.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(app.quit());
}

#[test]
fn a_read_that_fails_shows_the_error_code_on_the_row_and_on_the_status_line_and_the_screen_stays() {
    let (dir, settings) = records();
    let mut app = app(&settings);
    // a row that strata could not check holds the error document of Palette
    let rows = vec![
        row(
            &path(dir.path(), "dev.json"),
            "error",
            Some(denied_document()),
        ),
        row(&path(dir.path(), "prod.json"), "unchanged", None),
    ];
    app.answer(Read::Records, Ok(summary(rows)));
    let text = drawn(&app);
    let dev = text
        .lines()
        .find(|l| l.contains(&path(dir.path(), "dev.json")))
        .unwrap();
    assert!(dev.contains(&denied_code()), "{dev}");

    // a read of the detail fails: the part and the status line give the code, and the row stays
    press(&mut app, &[KeyCode::Enter]);
    let who = Read::Who(path(dir.path(), "dev.json"));
    app.answer(who, Err(Failure::of_reason(&denied_reason())));
    let text = drawn(&app);
    assert!(matches!(app.view(), View::Row(_)), "the screen stays");
    assert!(
        text.lines().last().unwrap().contains(&denied_code()),
        "{text}"
    );
    assert!(
        text.lines().filter(|l| l.contains(&denied_code())).count() >= 2,
        "the part and the status line:\n{text}"
    );

    // the read of the whole table fails: the rows stay, and the status line gives the code
    press(&mut app, &[KeyCode::Esc]);
    app.answer(
        Read::Records,
        Err(Failure::of_reason(
            r#"HTTP 500: {"code":"InternalError","message":"no"}"#,
        )),
    );
    let text = drawn(&app);
    assert!(text.contains(":records (2)"), "{text}");
    assert!(
        text.lines()
            .last()
            .unwrap()
            .contains("HTTP 500: InternalError: no"),
        "{text}"
    );
}

#[test]
fn the_print_of_a_screen_is_its_table_with_no_frame_and_no_column_of_marks() {
    let (dir, app) = answered();
    let text = strata_tui::print::text(&app, strata_tui::screen::Screen::Records);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].starts_with(COLUMNS[0]), "{text}");
    assert!(
        lines[1].starts_with(&path(dir.path(), "dev.json")),
        "{text}"
    );
    assert!(
        !text.contains('│') && !text.contains('─'),
        "no frame:\n{text}"
    );
    assert!(
        lines.iter().all(|l| l == &l.trim_end()),
        "no space at the end of a line"
    );
}
