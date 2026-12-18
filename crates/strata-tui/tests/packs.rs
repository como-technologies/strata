//! The screens `:packs` and `:registries`, and the keys that move to them and in them. The reads
//! are answers that the tests give, so no test needs a terminal or a network.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a panic fails the test and shows its message"
)]

use crossterm::event::KeyCode;
use serde_json::{Value, json};
use strata::api::RawProfile;
use strata::api::codes::Denial;
use strata::diff::Full;
use strata::ops::{
    BEHIND_SCHEMA, CONSUMERS_SCHEMA, LIST_SCHEMA, PACK_CONSUMERS_SCHEMA, PACKS_SCHEMA,
    PackConsumersReport,
};
use strata::reference::Ref;
use strata::render::{JsonRenderer, Renderer};
use strata::snapshot::Snapshot;
use strata_tui::app::{App, Header, Input, KeyState, MARK_TWO, View};
use strata_tui::compare::Compared;
use strata_tui::detail::Line;
use strata_tui::packs::{PackName, Place};
use strata_tui::read::{Document, Read, Settings};
use strata_tui::screen::Screen;
use strata_tui::write::Pending;

mod common;
use common::{press, strata_document};

// The routes and the answers of Palette that the tests of strata use. These tests build a pack and
// a refusal with them, so the others are dead code here.
#[path = "../../../tests/common/palette.rs"]
#[allow(dead_code)]
mod routes;
use routes::{EACH_SCOPE, PUBLIC_REGISTRY, PackFixture, access_denied_message, error_body};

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

/// The uid of the profile version of the tests of `:profiles` and of `:packs NAME VERSION`.
const UID: &str = "64e0000000000000000000e7";

/// The read of `packs NAME` in `registry`.
fn packs_read(name: &str, registry: &str) -> Read {
    Read::Packs {
        name: name.to_string(),
        registry: Some(registry.to_string()),
    }
}

#[test]
fn enter_on_a_pack_line_of_a_profile_version_opens_the_versions_of_the_pack_and_esc_goes_back() {
    let (_dir, settings) = records();
    let mut app = app(&settings, View::of(Screen::Profiles));
    // the key cannot see the registry of kubernetes, so the line names it by its uid
    let profile = json!({
        "ref": "aws-stack@1.1.0", "name": "aws-stack", "version": "1.1.0", "uid": UID,
        "cloudType": "aws", "scope": "project", "type": "cluster", "consumers": 1,
        "published": true,
        "packs": [
            {"layer": "os", "name": "ubuntu-aws", "tag": "24.04", "version": "24.04",
             "registryUid": REGISTRY.1, "registry": REGISTRY.0},
            {"layer": "k8s", "name": "kubernetes", "tag": "1.36.2", "version": "1.36.2",
             "registryUid": OTHER.1},
        ],
    });
    let listing = json!({"projectUid": "p1", "projectName": "dev", "profiles": [profile]});
    app.answer(Read::Profiles, Ok(strata_document(LIST_SCHEMA, listing)));
    press(&mut app, &[KeyCode::Enter]);
    let row = View::Row(Screen::Profiles, UID.to_string());
    assert_eq!(app.view(), &row);
    app.take_wanted();
    press(&mut app, &[KeyCode::Char('j'), KeyCode::Enter]);
    let pack = PackName::new("kubernetes", "", OTHER.1).unwrap();
    assert_eq!(app.view(), &View::Packs(Place::Versions(pack)));
    assert_eq!(app.take_wanted(), [packs_read("kubernetes", OTHER.1)]);
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(app.view(), &row, "Esc goes back to the profile version");
}

/// The document of `list profiles --detail` with one profile version. Its packs are the manifest
/// `namespace-policy`, which no registry offers, and `kubernetes` of [`REGISTRY`].
fn with_a_manifest() -> Vec<Document> {
    let profile = json!({
        "ref": "platform@1.0.0", "name": "platform", "version": "1.0.0", "uid": UID,
        "cloudType": "all", "scope": "project", "type": "add-on", "consumers": 0,
        "published": true,
        "packs": [
            {"layer": "addon", "name": "namespace-policy", "tag": "1.0.0", "version": "1.0.0"},
            {"layer": "k8s", "name": "kubernetes", "tag": "1.30.0", "version": "1.30.0",
             "registryUid": REGISTRY.1, "registry": REGISTRY.0},
        ],
    });
    let listing = json!({"projectUid": "p1", "projectName": "dev", "profiles": [profile]});
    strata_document(LIST_SCHEMA, listing)
}

#[test]
fn a_pack_that_no_registry_offers_is_no_row_of_packs_and_gets_no_read_of_packs() {
    let (dir, settings) = records();
    let dev = dir.path().join("dev.json").display().to_string();
    let mut app = app(&settings, View::of(Screen::Packs));
    assert_eq!(app.take_wanted(), [Read::Profiles, Read::BehindAll]);
    app.answer(Read::Profiles, Ok(with_a_manifest()));
    app.answer(Read::BehindAll, Ok(behind(&dev, &[REGISTRY])));
    let names: Vec<String> = app.rows().into_iter().map(|r| r.cells[0].clone()).collect();
    assert_eq!(names, ["kubernetes"], "the manifest is no row");
    // `--print :packs --json` asks for the reads of each row so, and exits 0 with no failure
    app.ask_details();
    let read = packs_read("kubernetes", REGISTRY.0);
    assert_eq!(app.take_wanted(), std::slice::from_ref(&read));
    app.answer(read, Ok(versions(&["1.30.0"])));
    assert_eq!(app.failures(), Vec::<String>::new());
}

#[test]
fn a_pack_that_no_registry_offers_is_no_pack_line_of_a_profile_version() {
    let (_dir, settings) = records();
    let mut app = app(&settings, View::of(Screen::Profiles));
    app.answer(Read::Profiles, Ok(with_a_manifest()));
    press(&mut app, &[KeyCode::Enter]);
    app.take_wanted();
    let manifest = app.lines().into_iter().find(
        |l| matches!(l, Line::Text(text) | Line::Pack(text) if text.contains("namespace-policy")),
    );
    assert!(
        matches!(&manifest, Some(Line::Text(text)) if text.ends_with("no registry")),
        "{manifest:?}"
    );
    // the first pack line is kubernetes, after the manifest
    press(&mut app, &[KeyCode::Enter]);
    let pack = PackName::new("kubernetes", REGISTRY.0, REGISTRY.1).unwrap();
    assert_eq!(app.view(), &View::Packs(Place::Versions(pack)));
    assert_eq!(app.take_wanted(), [packs_read("kubernetes", REGISTRY.0)]);
}

/// A record of aws-stack@1.1.1 with the pack `kubernetes` of [`PUBLIC_REGISTRY`] at `version`.
fn runs_kubernetes(version: &str) -> Snapshot {
    let uid = format!("pk-kubernetes-{version}");
    let pack = PackFixture::public("kubernetes", "k8s", version, &uid, "", "values\n");
    let raw = RawProfile {
        profile: json!({
            "metadata": {"uid": "64e0000000000000000000c3", "name": "aws-stack"},
            "spec": {"version": "1.1.1", "published": {"packs": [pack.pack_ref(&[])]}},
        }),
        manifests: json!({"items": []}),
        variables: json!({"variables": []}),
        variables_unavailable: false,
        project_uid: None,
        fetched_at: None,
        manifest_entities: None,
        resolved_values: None,
    };
    Snapshot::from_raw(&raw, "aws-stack@1.1.1", "2026-09-17T09:30:00Z").unwrap()
}

#[test]
fn enter_on_a_pack_that_the_update_of_a_cluster_changes_opens_the_versions_of_the_pack() {
    let (_dir, settings) = records();
    let mut app = app(&settings, View::of(Screen::Clusters));
    let payments = json!({
        "ref": "cluster:64f1000000000000000000e1", "name": "payments",
        "uid": "64f1000000000000000000e1", "state": "Running", "cloudType": "aws",
        "projectUid": "p1", "projectName": "dev", "updatesPending": true,
        "profiles": [{"uid": "64e0000000000000000000c3", "name": "aws-stack", "version": "1.1.1",
            "type": "cluster"}],
    });
    let listing = json!({"projectUid": "p1", "projectName": "dev", "clusters": [payments]});
    app.answer(Read::Clusters, Ok(strata_document(LIST_SCHEMA, listing)));
    press(&mut app, &[KeyCode::Enter]);
    let row = View::Row(Screen::Clusters, "cluster:payments".to_string());
    assert_eq!(app.view(), &row);
    app.take_wanted();
    // the update moves kubernetes from 1.36.1 to 1.36.2
    let (cluster, update) = (runs_kubernetes("1.36.1"), runs_kubernetes("1.36.2"));
    let diff = strata::ops::compare(&cluster, &update, "2026-09-17T09:30:00Z");
    let compare = JsonRenderer { compact: false }
        .render(&diff, &cluster, &update, Full::Off)
        .unwrap();
    let pending = Read::Compare(
        "cluster:payments".to_string(),
        "cluster:payments@pending".to_string(),
    );
    let document = Document {
        args: Vec::new(),
        document: serde_json::from_str(&compare).unwrap(),
    };
    app.answer(pending, Ok(vec![document]));
    let packs: Vec<Line> = app
        .lines()
        .into_iter()
        .filter(|l| matches!(l, Line::Pack(_)))
        .collect();
    assert!(
        matches!(packs.as_slice(), [Line::Pack(text)] if text.starts_with("k8s/kubernetes  changed")),
        "{packs:?}"
    );
    press(&mut app, &[KeyCode::Enter]);
    let pack = PackName::new("kubernetes", "", PUBLIC_REGISTRY).unwrap();
    assert_eq!(app.view(), &View::Packs(Place::Versions(pack)));
    assert_eq!(
        app.take_wanted(),
        [packs_read("kubernetes", PUBLIC_REGISTRY)]
    );
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(app.view(), &row, "Esc goes back to the cluster");
}

#[test]
fn a_failed_search_of_a_profile_version_that_pins_the_version_is_a_read_that_failed() {
    let (_dir, settings) = records();
    let reference = Ref::pack(None, "kubernetes", "1.36.2").to_string();
    let read = Read::PackConsumers(reference.clone());
    let mut app = app(&settings, View::Packs(Place::Version(reference.clone())));
    assert_eq!(app.take_wanted(), std::slice::from_ref(&read));
    // Palette refuses the cluster search, so strata finds no consumer of the profile version
    let denied = json!({
        "kind": "api", "message": "POST failed", "status": 403,
        "body": error_body(Denial::Route.as_str(), &access_denied_message("cluster.list", EACH_SCOPE)),
    });
    let consumers = strata_document(
        CONSUMERS_SCHEMA,
        json!({
            "profile": {"uid": UID, "name": "aws-stack", "version": "1.1.0"},
            "count": 0,
            "consumers": [],
            "clustersRead": {"read": 0, "unread": 0, "error": denied},
        }),
    );
    let runs = strata_document(
        PACK_CONSUMERS_SCHEMA,
        json!({
            "pack": {"name": "kubernetes", "version": "1.36.2"},
            "count": 0,
            "profiles": [{
                "ref": "aws-stack@1.1.0", "uid": UID, "name": "aws-stack", "version": "1.1.0",
                "layer": "k8s", "registry": REGISTRY.0, "registryUid": REGISTRY.1,
                "consumers": consumers[0].document,
            }],
        }),
    );
    // strata consumers pack: exits 2 for this document
    let report: PackConsumersReport = serde_json::from_value(runs[0].document.clone()).unwrap();
    assert_eq!(report.exit_code(), 2);
    app.answer(read, Ok(runs));
    // --print exits 2 when a read failed, and writes the line of each one to standard error
    let failed = format!(
        "consumers of {reference}: HTTP 403: {}",
        Denial::Route.as_str()
    );
    let failures = app.failures();
    assert!(
        matches!(failures.as_slice(), [line] if line.starts_with(&failed)),
        "{failures:?}"
    );
    assert!(
        app.status_line().starts_with(&failed),
        "{}",
        app.status_line()
    );
    assert!(
        matches!(app.key_state(), KeyState::Refused(words) if words.contains("cluster.list")),
        "{:?}",
        app.key_state()
    );
    let search = format!("  the cluster search: HTTP 403: {}", Denial::Route.as_str());
    assert!(
        app.lines()
            .iter()
            .any(|l| matches!(l, Line::Failed(text) if text.starts_with(&search))),
        "{:?}",
        app.lines()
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
    assert_eq!(app.view(), &View::Diff(Compared::new(&older, &newer)));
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
            Some(View::Diff(Compared::new(&pack("1.29.0"), &pack("1.30.0")))),
        ),
        (":registries", Some(View::Table(Screen::Registries))),
        (":records dev", None),
        (":packs a b c d", None),
    ];
    for (text, want) in cases {
        assert_eq!(View::named(text), want, "{text}");
    }
}

#[test]
fn s_on_a_pack_version_asks_for_its_record_and_o_for_the_report_of_packs() {
    let (dir, settings) = records();
    let mut app = app(&settings, View::named(":packs kubernetes").unwrap());
    let read = app.take_wanted().remove(0);
    app.answer(read, Ok(versions(&["1.31.0", "1.30.0"])));
    let record = |version: &str| Input::Path {
        pending: Pending::Record(version_ref(version)),
        path: dir
            .path()
            .join(format!("kubernetes@{version}.json"))
            .display()
            .to_string(),
    };
    press(&mut app, &[KeyCode::Char('j'), KeyCode::Char('s')]);
    assert_eq!(app.input(), Some(&record("1.30.0")));
    press(&mut app, &[KeyCode::Esc, KeyCode::Char('o')]);
    assert!(matches!(
        app.input(),
        Some(Input::Path { pending: Pending::Report(_), path }) if path == "packs-kubernetes.md"
    ));
    // where the version runs records the same version
    press(
        &mut app,
        &[KeyCode::Esc, KeyCode::Enter, KeyCode::Char('s')],
    );
    assert_eq!(app.input(), Some(&record("1.30.0")));
}
