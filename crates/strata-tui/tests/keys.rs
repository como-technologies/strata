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
use strata::api::{KeyRoles, RawProfile};
use strata::diff::{Full, PaletteRepave, PaletteRepaveReason};
use strata::error::unread_reason;
use strata::ops::{BEHIND_SCHEMA, CONSUMERS_SCHEMA, LIST_SCHEMA, VERIFY_SUMMARY_SCHEMA};
use strata::render::{JsonRenderer, Renderer};
use strata::snapshot::{ClusterSource, Snapshot};
use strata::{TOOL_NAME, TOOL_VERSION};
use strata_tui::TOOL_NAME as TUI_NAME;
use strata_tui::app::{App, Header, KEYS, READING_AGAIN, Roles, View};
use strata_tui::clusters::{self, UPDATE_WAITS};
use strata_tui::detail::READING;
use strata_tui::draw::{self, lines_of};
use strata_tui::failure::Failure;
use strata_tui::read::{Document, Read, Settings};
use strata_tui::records::{COLUMNS, Finding};
use strata_tui::screen::Screen;
use strata_tui::{print, profiles};

// The routes and the answers of Palette that the tests of strata use. These tests build a refusal
// with them, so the others are dead code here.
#[path = "../../../tests/common/palette.rs"]
#[allow(dead_code)]
mod routes;
use routes::{KEY_UNKNOWN_CODE, audits_denied, key_unknown, user_projects_denied};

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
    app_on(settings, Screen::Records)
}

/// The UI on `screen`, with the records of `settings`.
fn app_on(settings: &Settings, screen: Screen) -> App {
    let header = Header {
        tenant: "acme.console.spectrocloud.com".to_string(),
        project: "dev".to_string(),
        records: settings.records.clone(),
    };
    App::new(header, settings, screen)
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
    drawn_in(app, 160)
}

/// The text of the frame of `app`, on a terminal of `columns` columns and 20 lines.
fn drawn_in(app: &App, columns: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(columns, 20)).unwrap();
    terminal.draw(|frame| draw::frame(frame, app)).unwrap();
    lines_of(terminal.backend().buffer())
}

/// The second line of the header of `app`, on a terminal of `columns` columns: the roles of the
/// key.
fn roles_line(app: &App, columns: u16) -> String {
    drawn_in(app, columns).lines().nth(1).unwrap().to_string()
}

/// The roles of the user `u-fred`: `project` in the project of the read, and `tenant` in the
/// tenant.
fn roles(project: Option<&[&str]>, tenant: &[&str]) -> KeyRoles {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    KeyRoles {
        user: "u-fred".to_string(),
        tenant: names(tenant),
        project: project.map(names),
    }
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
    type_text(&mut app, "nodes");
    assert!(drawn(&app).lines().last().unwrap().starts_with(":nodes"));
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(
        app.status_line(),
        format!("no screen 'nodes': the screens are {}", Screen::listed())
    );
    // the first open of a screen asks for its read, and a move back and forth asks for no other
    for (screen, wanted) in [
        (Screen::Profiles, vec![Read::Profiles]),
        (Screen::Records, Vec::new()),
        (Screen::Clusters, vec![Read::Clusters]),
        (Screen::Records, Vec::new()),
        (Screen::Clusters, Vec::new()),
    ] {
        press(&mut app, &[KeyCode::Char(':')]);
        type_text(&mut app, screen.as_str());
        press(&mut app, &[KeyCode::Enter]);
        assert_eq!(app.view(), &View::Table(screen));
        assert_eq!(app.take_wanted(), wanted, "{screen:?}");
        assert_eq!(app.status_line(), "");
    }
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
    assert_eq!(app.view(), &View::Row(Screen::Records, dev.clone()));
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
    assert!(matches!(app.view(), View::Row(..)), "the screen stays");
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

/// The uid of the version `aws-stack@1.0.0` of the tests of `:profiles`.
const OLD: &str = "64e0000000000000000000a1";

/// The uid of the version `aws-stack@1.1.0` of the tests of `:profiles`.
const NEW: &str = "64e0000000000000000000b2";

/// A document of strata with `schema` and the fields of `fields`.
fn strata_document(schema: &str, fields: Value) -> Vec<Document> {
    let mut document = json!({
        "schema": schema,
        "tool": {"name": TOOL_NAME, "version": TOOL_VERSION},
        "generatedAt": "2026-09-17T09:30:00Z",
    });
    for (key, value) in fields.as_object().unwrap() {
        document[key] = value.clone();
    }
    vec![Document {
        args: Vec::new(),
        document,
    }]
}

/// A version of `list --detail`: `name@version` with the uid `uid`, one pack, and `error` when
/// strata could not read it.
fn listed(version: &str, uid: &str, error: Option<Value>) -> Value {
    let mut profile = json!({
        "ref": format!("aws-stack@{version}"), "name": "aws-stack", "version": version,
        "uid": uid, "cloudType": "aws", "scope": "project", "type": "cluster", "consumers": 1,
        "published": true,
        "packs": [{"layer": "k8s", "name": "kubernetes", "tag": "1.36.2", "version": "1.36.2",
                   "registryUid": "r1", "registry": "Public Repo"}],
    });
    if let Some(error) = error {
        profile["error"] = error;
    }
    profile
}

/// The document of `list profiles --detail` with the versions `profiles`.
fn listing(profiles: Vec<Value>) -> Vec<Document> {
    strata_document(
        LIST_SCHEMA,
        json!({"projectUid": "p1", "projectName": "dev", "profiles": profiles}),
    )
}

/// The document of `consumers` for the version `uid`: one cluster, and `failed`, the error of the
/// cluster search, when it failed.
fn consumers(uid: &str, failed: Option<Value>) -> Vec<Document> {
    strata_document(
        CONSUMERS_SCHEMA,
        json!({
            "profile": {"uid": uid, "name": "aws-stack", "version": "1.1.0"},
            "count": 1,
            "consumers": [{"kind": "cluster", "uid": "c1", "name": "payments", "projectUid": "p1",
                           "projectName": "dev", "state": "Running"}],
            "clustersRead": {"read": 0, "unread": 0, "error": failed},
        }),
    )
}

/// The UI on `:profiles` with the records of the folder of [`records`], and the answer of `list`:
/// the versions 1.0.0 and 1.1.0.
fn profiles_answered() -> (tempfile::TempDir, App) {
    let (dir, settings) = records();
    let mut app = app_on(&settings, Screen::Profiles);
    assert_eq!(
        app.take_wanted(),
        [Read::Profiles],
        "no verify of the records"
    );
    let versions = vec![listed("1.0.0", OLD, None), listed("1.1.0", NEW, None)];
    app.answer(Read::Profiles, Ok(listing(versions)));
    (dir, app)
}

#[test]
fn the_screen_profiles_has_a_row_for_each_version_of_list_and_waits_for_its_read() {
    let (_dir, settings) = records();
    let waiting = app_on(&settings, Screen::Profiles);
    assert!(drawn(&waiting).contains(&format!("{} (0) {READING}", Screen::Profiles.command())));
    let (_dir, app) = profiles_answered();
    let text = drawn(&app);
    assert!(text.contains(":profiles (2)"), "{text}");
    for heading in profiles::COLUMNS {
        assert!(text.contains(heading), "{heading}:\n{text}");
    }
    let row = text
        .lines()
        .find(|l| l.contains("aws-stack@1.1.0"))
        .unwrap();
    for cell in ["project", "cluster", "1"] {
        assert!(row.contains(cell), "{cell}: {row}");
    }
    let printed = print::text(&app, Screen::Profiles);
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines.len(), 3, "{printed}");
    assert!(lines[0].starts_with(profiles::COLUMNS[0]), "{printed}");
    assert!(lines[1].starts_with("aws-stack@1.0.0"), "{printed}");
}

#[test]
fn enter_on_a_version_reads_behind_on_the_glob_one_time_and_the_consumers_of_the_version() {
    let (dir, mut app) = profiles_answered();
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.view(), &View::Row(Screen::Profiles, OLD.to_string()));
    assert_eq!(
        app.take_wanted(),
        [Read::BehindAll, Read::Consumers(OLD.to_string())]
    );
    let glob = format!("{}/*.json", dir.path().display());
    let text = drawn(&app);
    for heading in [
        "packs: strata list profiles --detail".to_string(),
        format!("newer versions: strata behind '{glob}'"),
        format!("consumers: strata consumers {OLD}"),
    ] {
        assert!(text.contains(&heading), "{heading}:\n{text}");
    }
    assert!(
        text.contains("aws-stack@1.0.0  uid"),
        "the title and the version:\n{text}"
    );
    assert!(
        text.contains("k8s  kubernetes 1.36.2  registry Public Repo"),
        "{text}"
    );
    app.answer(Read::Consumers(OLD.to_string()), Ok(consumers(OLD, None)));
    assert!(drawn(&app).contains("cluster payments  project dev  Running"));
    // the next version reads its consumers, and the answer of behind stays
    press(
        &mut app,
        &[KeyCode::Esc, KeyCode::Char('j'), KeyCode::Enter],
    );
    assert_eq!(app.take_wanted(), [Read::Consumers(NEW.to_string())]);
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(app.view(), &View::Table(Screen::Profiles));
}

#[test]
fn a_glob_with_no_record_asks_for_no_behind_and_the_row_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let settings = Settings {
        records: format!("{}/*.json", dir.path().display()),
        project: None,
        project_name: None,
    };
    let mut app = app_on(&settings, Screen::Profiles);
    app.answer(
        Read::Profiles,
        Ok(listing(vec![listed("1.0.0", OLD, None)])),
    );
    app.ask_details();
    assert_eq!(
        app.take_wanted(),
        [Read::Profiles, Read::Consumers(OLD.to_string())]
    );
    press(&mut app, &[KeyCode::Enter]);
    assert!(
        drawn(&app).contains("the glob holds no record: strata snapshot aws-stack@1.0.0"),
        "{}",
        drawn(&app)
    );
}

#[test]
fn print_json_of_profiles_gives_list_then_behind_then_the_consumers_of_each_row_in_order() {
    let (_dir, mut app) = profiles_answered();
    app.ask_details();
    assert_eq!(
        app.take_wanted(),
        [
            Read::BehindAll,
            Read::Consumers(OLD.to_string()),
            Read::Consumers(NEW.to_string())
        ]
    );
    // the answers come in another order, and the documents keep the order of the asks
    app.answer(Read::Consumers(NEW.to_string()), Ok(consumers(NEW, None)));
    app.answer(Read::Consumers(OLD.to_string()), Ok(consumers(OLD, None)));
    let behind = strata_document(
        BEHIND_SCHEMA,
        json!({"records": [], "pins": [], "profiles": [],
               "summary": {"pins": 0, "behind": 0, "floating": 0, "errors": 0, "arrived": 0}}),
    );
    app.answer(Read::BehindAll, Ok(behind));
    let schemas: Vec<&str> = print::printed(&app, Screen::Profiles)
        .documents
        .iter()
        .map(|d| d.document["schema"].as_str().unwrap())
        .collect();
    assert_eq!(
        schemas,
        [
            LIST_SCHEMA,
            BEHIND_SCHEMA,
            CONSUMERS_SCHEMA,
            CONSUMERS_SCHEMA
        ]
    );
    let uids: Vec<&str> = print::printed(&app, Screen::Profiles)
        .documents
        .iter()
        .filter_map(|d| d.document.pointer("/profile/uid")?.as_str())
        .collect();
    assert_eq!(uids, [OLD, NEW]);
    assert_eq!(app.failures(), Vec::<String>::new());
}

#[test]
fn a_version_or_a_search_that_strata_could_not_read_is_a_read_that_failed() {
    let (_dir, settings) = records();
    let mut app = app_on(&settings, Screen::Profiles);
    let versions = vec![
        listed("1.0.0", OLD, Some(denied_document())),
        listed("1.1.0", NEW, None),
    ];
    app.answer(Read::Profiles, Ok(listing(versions)));
    let row = drawn(&app)
        .lines()
        .find(|l| l.contains("aws-stack@1.0.0"))
        .unwrap()
        .to_string();
    assert!(row.contains(&denied_code()), "{row}");
    assert!(
        app.status_line()
            .starts_with(&format!(":profiles: {}", denied_code())),
        "{}",
        app.status_line()
    );
    app.answer(
        Read::Consumers(NEW.to_string()),
        Ok(consumers(NEW, Some(denied_document()))),
    );
    let failures = app.failures();
    assert_eq!(failures.len(), 2, "{failures:?}");
    assert!(
        failures[1].starts_with(&format!("consumers of {NEW}: {}", denied_code())),
        "{failures:?}"
    );
}

// ---- the screen :clusters ----------------------------------------------------------------------

/// The uid of the project dev, which the listing reads.
const DEV_UID: &str = "64f20000000000000000a0d1";

/// The document of `list` in the project dev, with the fields of `fields`.
fn cluster_listing(mut fields: Value) -> Vec<Document> {
    fields["projectUid"] = json!(DEV_UID);
    fields["projectName"] = json!("dev");
    strata_document(LIST_SCHEMA, fields)
}

/// The row of the cluster `name` of the project `project` in a document of `list`.
fn listed_cluster(name: &str, uid: &str, project: &str) -> Value {
    json!({
        "ref": format!("cluster:{uid}"), "name": name, "uid": uid, "state": "Running",
        "cloudType": "aws", "projectUid": project, "projectName": "dev",
        "labels": {"env": "prod"},
    })
}

/// The document of the screen: payments, which runs aws-stack@1.1.1 and waits for an update,
/// and the saved tag filter production.
fn cluster_screen() -> Vec<Document> {
    let mut payments = listed_cluster("payments", "64f1000000000000000000e1", DEV_UID);
    payments["profiles"] = json!([{"uid": "64e0000000000000000000c3", "name": "aws-stack",
        "version": "1.1.1", "type": "cluster"}]);
    payments["updatesPending"] = json!(true);
    cluster_listing(json!({
        "clusters": [payments],
        "filters": [{"name": "production", "uid": "64f7000000000000000000a2",
            "conjunction": "and", "conditions": [{"key": "env", "values": ["prod"]}]}],
    }))
}

/// A record of aws-stack@VERSION, and of the cluster payments when `cluster` is true.
fn aws_stack(version: &str, cluster: bool) -> Snapshot {
    let raw = RawProfile {
        profile: json!({
            "metadata": {"uid": "64e0000000000000000000c3", "name": "aws-stack"},
            "spec": {"version": version, "published": {"packs": []}},
        }),
        manifests: json!({"items": []}),
        variables: json!({"variables": []}),
        variables_unavailable: false,
        project_uid: None,
        fetched_at: None,
        manifest_entities: None,
        resolved_values: None,
    };
    let reference = format!("aws-stack@{version}");
    let mut snap = Snapshot::from_raw(&raw, &reference, "2026-09-17T09:30:00Z").unwrap();
    if cluster {
        snap.source.cluster = Some(ClusterSource {
            uid: "64f1000000000000000000e1".to_string(),
            name: "payments".to_string(),
            ..ClusterSource::default()
        });
    }
    snap
}

/// The documents of the records of payments. They are the compare of the record of aws-stack@1.1.2
/// and the cluster, which runs 1.1.1, and the answer of Palette to `--repave`.
fn releases(record: &str) -> Vec<Document> {
    let (a, b) = (aws_stack("1.1.2", false), aws_stack("1.1.1", true));
    let mut diff = strata::ops::compare(&a, &b, "2026-09-17T09:30:00Z");
    let compare = JsonRenderer { compact: false }
        .render(&diff, &a, &b, Full::Off)
        .unwrap();
    diff.palette_repave = Some(PaletteRepave {
        cluster_uid: "64f1000000000000000000e1".to_string(),
        required: true,
        reasons: vec![PaletteRepaveReason {
            code: "PackValuesUpdated".to_string(),
            message: "Pack 'kubernetes' values are updated".to_string(),
            pack: "kubernetes".to_string(),
            keys: Vec::new(),
            variable_keys: Vec::new(),
        }],
        agrees: true,
        cluster_template: None,
    });
    let repave = JsonRenderer { compact: false }
        .render(&diff, &a, &b, Full::Off)
        .unwrap();
    let args = |flags: &[&str]| -> Vec<String> {
        ["compare", record, "cluster:payments"]
            .iter()
            .chain(flags)
            .map(|a| a.to_string())
            .collect()
    };
    vec![
        Document {
            args: args(&["--json"]),
            document: serde_json::from_str(&compare).unwrap(),
        },
        Document {
            args: args(&["--repave", "--json"]),
            document: serde_json::from_str(&repave).unwrap(),
        },
    ]
}

/// The line of `text` that holds `part`.
fn line_with<'a>(text: &'a str, part: &str) -> &'a str {
    text.lines()
        .find(|l| l.contains(part))
        .unwrap_or_else(|| panic!("no line holds {part:?}:\n{text}"))
}

#[test]
fn the_screen_clusters_shows_each_cluster_with_its_profiles_and_each_saved_tag_filter() {
    let (_dir, settings) = records();
    let mut app = app_on(&settings, Screen::Clusters);
    assert_eq!(
        app.take_wanted(),
        [Read::Clusters],
        "no verify of the records"
    );
    assert!(drawn(&app).contains(":clusters (0)"));
    app.answer(Read::Clusters, Ok(cluster_screen()));
    let text = drawn(&app);
    assert!(text.contains(":clusters (2)"), "{text}");
    let payments = line_with(&text, "cluster:payments");
    assert!(
        payments.contains("aws-stack@1.1.1") && payments.contains(UPDATE_WAITS),
        "{payments}"
    );
    assert!(line_with(&text, "filter:production").contains("env=prod"));
    assert!(text.contains("key: each read works"), "{text}");
    let printed = print::text(&app, Screen::Clusters);
    assert!(printed.starts_with(clusters::COLUMNS[0]), "{printed}");
    assert_eq!(printed.lines().count(), 3, "{printed}");
}

#[test]
fn enter_on_a_cluster_reads_the_update_that_waits_and_the_records_that_name_it() {
    let (dir, settings) = records();
    let mut app = app_on(&settings, Screen::Clusters);
    app.answer(Read::Clusters, Ok(cluster_screen()));
    app.take_wanted();
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(
        app.view(),
        &View::Row(Screen::Clusters, "cluster:payments".to_string())
    );
    let wanted = app.take_wanted();
    let pending = Read::Compare(
        "cluster:payments".to_string(),
        "cluster:payments@pending".to_string(),
    );
    assert_eq!(wanted[0], pending);
    assert!(
        matches!(&wanted[1], Read::Releases(c) if c.name == "payments" && c.profiles == ["aws-stack"]),
        "{wanted:?}"
    );
    let text = drawn(&app);
    assert!(text.contains("aws-stack@1.1.1  cluster"), "{text}");
    assert!(
        text.contains(
            "the update that waits: strata compare cluster:payments cluster:payments@pending"
        ),
        "{text}"
    );
    assert!(text.contains(READING), "{text}");

    // the records: the compare of a newer version, and the answer of Palette to --repave
    let record = path(dir.path(), "dev.json");
    app.answer(wanted[1].clone(), Ok(releases(&record)));
    let text = drawn(&app);
    // the two records hold no pack, so the content is the same, and the versions differ
    let compare = line_with(&text, "aws-stack@1.1.2 -> aws-stack@1.1.1");
    assert!(
        compare.contains(&record) && compare.contains("identical"),
        "{compare}"
    );
    assert!(
        line_with(&text, "palette:").contains("repave: PackValuesUpdated kubernetes"),
        "{text}"
    );

    // the read of the update fails: the part and the status line give the error code
    app.answer(pending, Err(Failure::of_reason(&denied_reason())));
    let text = drawn(&app);
    assert!(
        app.status_line().starts_with(&format!(
            "compare of cluster:payments cluster:payments@pending: {}",
            denied_code()
        )),
        "{}",
        app.status_line()
    );
    assert!(
        text.lines().filter(|l| l.contains(&denied_code())).count() >= 2,
        "{text}"
    );
    let order: Vec<&str> = app
        .documents()
        .iter()
        .map(|d| d.document["schema"].as_str().unwrap())
        .collect();
    assert_eq!(order.len(), 3, "the screen, then the two of the records");
    assert_eq!(order[0], LIST_SCHEMA);
}

#[test]
fn enter_on_a_saved_tag_filter_reads_the_clusters_that_it_selects() {
    let (_dir, settings) = records();
    let mut app = app_on(&settings, Screen::Clusters);
    app.answer(Read::Clusters, Ok(cluster_screen()));
    press(&mut app, &[KeyCode::Char('j'), KeyCode::Enter]);
    let selects = Read::Selects("production".to_string());
    assert_eq!(app.take_wanted(), [Read::Clusters, selects.clone()]);
    let checkout = listed_cluster("checkout", "64f1000000000000000000f2", DEV_UID);
    app.answer(
        selects,
        Ok(cluster_listing(json!({"clusters": [checkout]}))),
    );
    let text = drawn(&app);
    assert!(
        text.contains("the clusters that it selects: strata list clusters --filter production"),
        "{text}"
    );
    assert!(line_with(&text, "checkout").contains("env=prod"), "{text}");
}

#[test]
fn a_cluster_that_list_could_not_read_is_a_read_that_failed_and_its_row_gives_the_code() {
    let (_dir, settings) = records();
    let mut app = app_on(&settings, Screen::Clusters);
    let mut payments = listed_cluster("payments", "64f1000000000000000000e1", DEV_UID);
    payments["error"] = denied_document();
    app.answer(
        Read::Clusters,
        Ok(cluster_listing(
            json!({"clusters": [payments], "filters": []}),
        )),
    );
    let text = drawn(&app);
    assert!(
        line_with(&text, "cluster:payments").contains(&denied_code()),
        "{text}"
    );
    assert!(
        text.contains("key: Palette refused 'audit.list' (HTTP 403 AccessDenied)"),
        "{text}"
    );
    assert_eq!(app.failures().len(), 1, "{:?}", app.failures());
}

#[test]
fn the_second_line_of_the_header_names_the_roles_of_the_key_in_the_project_and_in_the_tenant() {
    let (_dir, mut app) = answered();
    assert_eq!(roles_line(&app, 160), format!("roles: {READING}"));
    app.answer_roles(Ok(roles(
        Some(&["Project Viewer", "Cluster Admin"]),
        &["Tenant Viewer"],
    )));
    assert_eq!(
        roles_line(&app, 160),
        "roles: Project Viewer (project), Cluster Admin (project), Tenant Viewer (tenant)"
    );
    // the first line keeps the tenant, the project, the glob, and what the reads show
    let head = drawn(&app).lines().next().unwrap().to_string();
    assert!(
        head.contains("project: dev") && head.contains("key: each read works"),
        "{head}"
    );
}

#[test]
fn a_key_with_tenant_roles_only_shows_its_roles_in_the_tenant_and_no_role_shows_none() {
    let (_dir, mut app) = answered();
    app.answer_roles(Ok(roles(Some(&[]), &["Tenant Admin"])));
    assert_eq!(roles_line(&app, 160), "roles: Tenant Admin (tenant)");
    app.answer_roles(Ok(roles(None, &[])));
    assert_eq!(roles_line(&app, 160), "roles: none");
}

#[test]
fn a_refusal_of_the_roles_shows_its_error_code_in_the_header_and_each_screen_still_works() {
    // a key with project roles only: Palette refuses the roles in each project, as no role of the
    // key gives user.get in the tenant
    let (dir, mut app) = answered();
    let projects = Failure::of_reason(&unread_reason(403, &user_projects_denied()));
    app.answer_roles(Err(projects));
    assert!(matches!(app.roles(), Roles::Failed(_)));
    assert_eq!(
        roles_line(&app, 160),
        format!(
            "roles: Palette refused 'user.get' (HTTP 403 {})",
            Denial::Route.as_str()
        )
    );
    // a key that Palette does not know
    app.answer_roles(Err(Failure::of_reason(&unread_reason(401, &key_unknown()))));
    assert_eq!(
        roles_line(&app, 160),
        format!("roles: Palette refused the key (HTTP 401 {KEY_UNKNOWN_CODE})")
    );
    // the screen keeps its rows, its keys, and its status line, and --print names no failure
    let text = drawn(&app);
    assert!(text.contains(":records (2)"), "{text}");
    assert!(app.failures().is_empty(), "{:?}", app.failures());
    assert_eq!(app.status_line(), "");
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(
        app.view(),
        &View::Row(Screen::Records, path(dir.path(), "dev.json"))
    );
}

#[test]
fn the_roles_of_the_header_stay_in_a_terminal_of_80_columns_and_a_longer_line_ends_with_a_mark() {
    let (_dir, mut app) = answered();
    app.answer_roles(Err(Failure::of_reason(&unread_reason(
        403,
        &user_projects_denied(),
    ))));
    let refused = roles_line(&app, 80);
    assert!(
        refused.chars().count() <= 80 && !refused.ends_with('…'),
        "{refused}"
    );
    app.answer_roles(Ok(roles(
        Some(&["Project Admin", "Project Viewer", "Cluster Admin"]),
        &["Tenant Viewer", "Tenant Cluster Profile Editor"],
    )));
    let long = roles_line(&app, 80);
    assert_eq!(long.chars().count(), 80, "{long}");
    assert!(
        long.starts_with("roles: Project Admin (project)") && long.ends_with('…'),
        "{long}"
    );
}
