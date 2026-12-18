//! The screens `:packs` and `:registries`, and the keys that move to them and in them. The reads
//! are answers that the tests give, so no test needs a terminal or a network.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a panic fails the test and shows its message"
)]

use crossterm::event::KeyCode;
use serde_json::{Value, json};
use strata::ops::{BEHIND_SCHEMA, LIST_SCHEMA, PACKS_SCHEMA};
use strata::reference::Ref;
use strata_tui::app::{App, Header, MARK_TWO, View};
use strata_tui::packs::{PackName, Place};
use strata_tui::read::{Document, Read, Settings};
use strata_tui::screen::Screen;

mod common;
use common::{press, strata_document};

/// The registry of the packs of the tests, by name and by uid.
const REGISTRY: (&str, &str) = ("Public Repo", "5eecc89d0b150045ae661cef");

/// A second registry, whose packs no screen of the first one shows.
const OTHER: (&str, &str) = ("Palette Registry", "64ec000000000000000000a1");

/// A folder with the record `dev.json`, and the settings of its glob.
fn records() -> (tempfile::TempDir, Settings) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("dev.json"), "{}").unwrap();
    let settings = Settings {
        records: format!("{}/*.json", dir.path().display()),
        project: None,
        project_name: None,
    };
    (dir, settings)
}

/// The UI on `view`, with the records of `settings`.
fn app(settings: &Settings, view: View) -> App {
    let header = Header {
        tenant: "acme.console.spectrocloud.com".to_string(),
        project: "dev".to_string(),
        records: settings.records.clone(),
    };
    App::at(header, settings, view)
}

/// The document of `behind` for the record `path`, with a pin of `kubernetes` from each registry
/// of `registries`.
fn behind(path: &str, registries: &[(&str, &str)]) -> Vec<Document> {
    let pins: Vec<Value> = registries
        .iter()
        .map(|(name, uid)| {
            json!({
                "name": "kubernetes", "layer": "k8s", "registry": name, "registryUid": uid,
                "version": "1.30.0", "tag": "1.30.0", "pinnedBy": [{"path": path, "subject": "aws-stack@1.1.1"}],
                "newer": [], "behind": false,
            })
        })
        .collect();
    strata_document(
        BEHIND_SCHEMA,
        json!({
            "records": [path],
            "pins": pins,
            "summary": {"pins": pins.len(), "behind": 0, "floating": 0, "errors": 0, "arrived": 0},
        }),
    )
}

/// The document of `packs kubernetes` with the versions `versions` in [`REGISTRY`], newest first.
fn versions(versions: &[&str]) -> Vec<Document> {
    let builds: Vec<Value> = versions
        .iter()
        .map(|v| json!({"version": v, "packUid": format!("uid-{v}"), "digest": "", "type": "spectro", "cloudTypes": ["all"], "tags": [v], "latest": false}))
        .collect();
    strata_document(
        PACKS_SCHEMA,
        json!({
            "name": "kubernetes",
            "registries": [{
                "registry": REGISTRY.0, "registryUid": REGISTRY.1, "layer": "k8s",
                "versions": builds, "versionsOffered": versions.len(),
            }],
        }),
    )
}

/// The ref of the version `version` of `kubernetes` in [`REGISTRY`], as a row of `:packs NAME`
/// names it.
fn version_ref(version: &str) -> String {
    Ref::pack(Some(REGISTRY.0), "kubernetes", version).to_string()
}

#[test]
fn enter_on_a_pack_line_of_a_record_opens_the_versions_of_the_pack_and_esc_goes_back() {
    let (dir, settings) = records();
    let dev = dir.path().join("dev.json").display().to_string();
    let mut app = app(&settings, View::of(Screen::Records));
    app.take_wanted();
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.view(), &View::Row(Screen::Records, dev.clone()));
    app.take_wanted();
    app.answer(Read::Behind(dev.clone()), Ok(behind(&dev, &[REGISTRY])));
    press(&mut app, &[KeyCode::Char('j'), KeyCode::Enter]);
    let pack = PackName {
        name: "kubernetes".to_string(),
        registry: Some(REGISTRY.0.to_string()),
    };
    assert_eq!(app.view(), &View::Packs(Place::Versions(pack.clone())));
    assert_eq!(
        app.take_wanted(),
        [Read::Packs {
            name: pack.name,
            registry: pack.registry
        }]
    );
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(
        app.view(),
        &View::Row(Screen::Records, dev),
        "Esc goes back to the record"
    );
}

#[test]
fn space_marks_two_versions_and_d_opens_their_diff_the_older_first() {
    let (_dir, settings) = records();
    let mut app = app(&settings, View::named(":packs kubernetes").unwrap());
    let read = Read::Packs {
        name: "kubernetes".to_string(),
        registry: None,
    };
    assert_eq!(app.take_wanted(), std::slice::from_ref(&read));
    app.answer(read, Ok(versions(&["1.31.0", "1.30.0", "1.29.0"])));
    let keys: Vec<String> = app.rows().into_iter().map(|r| r.key).collect();
    assert_eq!(keys, ["1.31.0", "1.30.0", "1.29.0"].map(version_ref));
    press(&mut app, &[KeyCode::Char('d')]);
    assert_eq!(app.status_line(), MARK_TWO, "no two marked versions");
    press(
        &mut app,
        &[
            KeyCode::Char(' '),
            KeyCode::Char('j'),
            KeyCode::Char('j'),
            KeyCode::Char(' '),
            KeyCode::Char('d'),
        ],
    );
    let (older, newer) = (version_ref("1.29.0"), version_ref("1.31.0"));
    assert_eq!(
        app.view(),
        &View::Packs(Place::Diff(older.clone(), newer.clone()))
    );
    assert_eq!(app.take_wanted(), [Read::Compare(older, newer)]);
}

#[test]
fn enter_on_a_version_reads_where_it_runs() {
    let (_dir, settings) = records();
    let mut app = app(&settings, View::named(":packs kubernetes").unwrap());
    let read = app.take_wanted().remove(0);
    app.answer(read, Ok(versions(&["1.30.0"])));
    press(&mut app, &[KeyCode::Enter]);
    let reference = version_ref("1.30.0");
    assert_eq!(app.view(), &View::Packs(Place::Version(reference.clone())));
    assert_eq!(app.take_wanted(), [Read::PackConsumers(reference)]);
}

#[test]
fn enter_on_a_registry_opens_the_packs_of_the_registry_that_the_records_name() {
    let (dir, settings) = records();
    let dev = dir.path().join("dev.json").display().to_string();
    let mut app = app(&settings, View::of(Screen::Registries));
    assert_eq!(app.take_wanted(), [Read::Registries]);
    let listing = strata_document(
        LIST_SCHEMA,
        json!({
            "projectUid": "",
            "projectName": "",
            "registries": [
                {"name": OTHER.0, "uid": OTHER.1, "kind": "oci"},
                {"name": REGISTRY.0, "uid": REGISTRY.1, "kind": "pack"},
            ],
        }),
    );
    app.answer(Read::Registries, Ok(listing));
    let names: Vec<String> = app.rows().into_iter().map(|r| r.cells[0].clone()).collect();
    assert_eq!(names, [OTHER.0, REGISTRY.0]);
    press(&mut app, &[KeyCode::Char('j'), KeyCode::Enter]);
    assert_eq!(
        app.view(),
        &View::Packs(Place::Named {
            registry: Some(REGISTRY.1.to_string())
        })
    );
    assert_eq!(app.take_wanted(), [Read::Profiles, Read::BehindAll]);
    app.answer(Read::BehindAll, Ok(behind(&dev, &[REGISTRY, OTHER])));
    let rows = app.rows();
    assert_eq!(rows.len(), 1, "the pin of the other registry is not here");
    assert_eq!(rows[0].cells[..2], ["kubernetes", REGISTRY.0]);
}

#[test]
fn colon_packs_takes_a_name_a_version_or_two_versions() {
    let pack = |v: &str| Ref::pack(None, "kubernetes", v).to_string();
    let cases = [
        (":packs", Some(View::Packs(Place::Named { registry: None }))),
        (
            ":packs kubernetes 1.30.0",
            Some(View::Packs(Place::Version(pack("1.30.0")))),
        ),
        (
            "packs kubernetes 1.29.0 1.30.0",
            Some(View::Packs(Place::Diff(pack("1.29.0"), pack("1.30.0")))),
        ),
        (":registries", Some(View::Table(Screen::Registries))),
        (":records dev", None),
        (":packs a b c d", None),
    ];
    for (text, want) in cases {
        assert_eq!(View::named(text), want, "{text}");
    }
}
