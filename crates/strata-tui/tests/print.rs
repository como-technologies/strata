//! `--print SCREEN` of the binary, on a record that strata cannot check: no key, or no connection,
//! or a pair of refs that `compare` refuses. Also on a glob that is no valid pattern, and on a glob
//! that matches no file.
//! The run gets an empty home and no setting of the machine, so it makes no request that answers.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a panic fails the test and shows its message"
)]

use std::path::Path;
use std::process::Command;

use serde_json::json;
use strata::api::RawProfile;
use strata::closed_set::ClosedSet;
use strata::config::{KEY_VARS, URL_VARS};
use strata::ops::{PaletteQuestions, RecordStatus, expand_records};
use strata::reference::Ref;
use strata::snapshot::Snapshot;
use strata::term::color::Paint;
use strata::term::progress::error_line;
use strata_tui::app::NOTHING_WRITTEN;
use strata_tui::compare::RefCommand;
use strata_tui::screen::Screen;

// The routes and the answers of Palette that the tests of strata use. These tests name the route of
// a profile version, so the others are dead code here.
#[path = "../../../tests/common/palette.rs"]
#[allow(dead_code)]
mod routes;
use routes::{UID_A, profile_route};

// The lock of the tests of strata: a process that a test starts takes it. These tests write no
// script, so they do not call `executable`.
#[path = "../../../tests/common/process.rs"]
#[allow(dead_code)]
mod process;
use process::CommandExt;

/// An address that refuses each connection: no program listens on the port 9 of the machine.
const REFUSED: &str = "http://127.0.0.1:9";

/// The binary of the package.
fn bin() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_strata-tui"))
}

/// A folder with a record of the profile version [`UID_A`] in `a.json`, and an empty home.
fn record() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let raw = RawProfile {
        profile: json!({
            "metadata": {"uid": UID_A, "name": "aws-stack"},
            "spec": {"version": "1.1.1", "published": {"packs": []}},
        }),
        manifests: json!({"items": []}),
        variables: json!({"variables": []}),
        variables_unavailable: false,
        project_uid: None,
        fetched_at: None,
        manifest_entities: None,
        resolved_values: None,
    };
    let snap = Snapshot::from_raw(&raw, "aws-stack@1.1.1", "2026-09-17T09:30:00Z").unwrap();
    std::fs::write(dir.path().join("a.json"), snap.to_json(false).unwrap()).unwrap();
    std::fs::create_dir(dir.path().join("home")).unwrap();
    dir
}

/// Run `strata-tui --print :records` on the record of `dir`, with only the settings `envs`, and
/// give the exit code, standard output, and standard error.
fn print_records(dir: &Path, envs: &[(&str, &str)]) -> (i32, String, String) {
    print(dir, &Screen::Records.command(), "a.json", envs)
}

/// Run `strata-tui --print SCREEN` in `dir`, with the glob `records` and only the settings `envs`.
/// Give the exit code, standard output, and standard error.
fn print(dir: &Path, screen: &str, records: &str, envs: &[(&str, &str)]) -> (i32, String, String) {
    let o = Command::new(bin())
        .args(["--print", screen, "--records", records])
        .current_dir(dir)
        .env_clear()
        .env("HOME", dir.join("home"))
        .env("NO_COLOR", "1")
        .env("STRATA_RETRIES", "0")
        .envs(envs.iter().copied())
        .output_locked()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// The line of standard error that names the read of the screen `:records`.
fn records_line(err: &str) -> &str {
    read_line(err, &Screen::Records.command())
}

/// The line of standard error that names the read `read`, such as `:records`.
fn read_line<'a>(err: &'a str, read: &str) -> &'a str {
    let start = error_line(strata_tui::TOOL_NAME, &format!("{read}: "), &Paint::off());
    err.lines()
        .find(|l| l.starts_with(&start))
        .unwrap_or_else(|| panic!("no line names the read {start:?}:\n{err}"))
}

#[test]
fn print_with_no_key_writes_the_row_and_exits_2_and_standard_error_names_the_read() {
    let dir = record();
    let (code, out, err) = print_records(dir.path(), &[]);
    assert_eq!(code, 2, "{out}{err}");
    let row = out.lines().find(|l| l.starts_with("a.json")).unwrap();
    assert!(
        row.contains(RecordStatus::Error.as_str()) && row.contains(KEY_VARS[0]),
        "{out}"
    );
    assert!(records_line(&err).contains(KEY_VARS[0]), "{err}");
}

#[test]
fn print_with_no_connection_writes_the_row_and_exits_2_and_standard_error_names_the_read() {
    let dir = record();
    let envs = [(KEY_VARS[0], "k"), (URL_VARS[0], REFUSED)];
    let (code, out, err) = print_records(dir.path(), &envs);
    assert_eq!(code, 2, "{out}{err}");
    let route = profile_route(UID_A);
    let row = out.lines().find(|l| l.starts_with("a.json")).unwrap();
    assert!(
        row.contains(RecordStatus::Error.as_str()) && row.contains(&route),
        "{out}"
    );
    assert!(records_line(&err).contains(&route), "{err}");
}

#[test]
fn print_of_the_compare_of_a_saved_tag_filter_exits_2_with_the_refusal_of_the_library() {
    let dir = record();
    let set = "filter:production";
    let screen = format!(":{} a.json {set}", RefCommand::Compare.as_str());
    let envs = [(KEY_VARS[0], "k"), (URL_VARS[0], REFUSED)];
    let (code, out, err) = print(dir.path(), &screen, "a.json", &envs);
    assert_eq!(code, 2, "{out}{err}");
    // the library refuses a set of clusters before a request, with one error for `compare` and
    // for its questions
    let refused = PaletteQuestions {
        repave: true,
        validate: false,
    }
    .check(&Ref::parse(set), &Ref::parse("a.json"))
    .unwrap_err();
    assert!(err.contains(&refused.to_string()), "{err}");
}

#[test]
fn print_with_keys_presses_each_key_before_the_print_and_writes_the_status_line_to_standard_error()
{
    let dir = record();
    // a filter that no row holds, then o and Esc: the path of the report, and no write
    let o = Command::new(bin())
        .args(["--print", &Screen::Records.command(), "--records", "a.json"])
        .args(["--keys", "/no such row\no\u{1b}"])
        .current_dir(dir.path())
        .env_clear()
        .env("HOME", dir.path().join("home"))
        .env("NO_COLOR", "1")
        .output_locked()
        .unwrap();
    let (out, err) = (
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr),
    );
    assert_eq!(
        o.status.code(),
        Some(2),
        "the read of the screen failed: {out}{err}"
    );
    assert!(!out.contains("a.json"), "the filter keeps no row: {out}");
    assert_eq!(err.lines().next(), Some(NOTHING_WRITTEN), "{err}");
    assert!(!dir.path().join("records.md").exists());
}

#[test]
fn print_of_a_glob_that_is_no_valid_pattern_exits_2_and_names_it_and_a_glob_with_no_file_exits_0() {
    let dir = record();
    let bad = "bad[glob/*.json";
    let words = expand_records(&[bad.to_string()]).unwrap_err().to_string();
    let (code, out, err) = print(dir.path(), &Screen::Records.command(), bad, &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert_eq!(out.lines().count(), 1, "the columns, and no row:\n{out}");
    assert!(records_line(&err).ends_with(&words), "{err}");
    let (code, out, err) = print(dir.path(), &Screen::Packs.command(), bad, &[]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        read_line(&err, &format!("behind of {bad}")).ends_with(&words),
        "{err}"
    );

    // a glob that matches no file holds no record, and no screen reads it
    let none = "none/*.json";
    let (code, out, err) = print(dir.path(), &Screen::Records.command(), none, &[]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let (_, out, err) = print(dir.path(), &Screen::Packs.command(), none, &[]);
    assert!(!err.contains(none), "{out}{err}");
}
