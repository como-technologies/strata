//! The diff of two marked rows with `d`, the answer of Palette with `R`, and `same-release` of the
//! marked records with `S`. The reads are answers that the tests give, so no test needs a terminal
//! or a network.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a panic fails the test and shows its message"
)]

use crossterm::event::KeyCode;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Color;
use serde_json::{Value, json};
use strata::api::RawProfile;
use strata::closed_set::ClosedSet;
use strata::diff::{Full, PaletteRepave, PaletteRepaveReason};
use strata::ops::{LIST_SCHEMA, PairStatus, PaletteQuestions, SameReleaseOptions};
use strata::reference::Ref;
use strata::render::{JsonRenderer, Renderer};
use strata::snapshot::{ClusterSource, Snapshot};
use strata_tui::app::{App, Header, MARK_RECORDS, MARK_TWO, View};
use strata_tui::compare::{Compared, DIFF_QUESTION, REPAVE, RefCommand};
use strata_tui::detail::Line;
use strata_tui::draw;
use strata_tui::print;
use strata_tui::read::{Document, Read, Settings};
use strata_tui::screen::Screen;

mod common;
use common::{press, strata_document};

// The routes and the answers of Palette that the tests of strata use. These tests build a pack
// with them, so the others are dead code here.
#[path = "../../../tests/common/palette.rs"]
#[allow(dead_code)]
mod routes;
use routes::PackFixture;

/// A folder with the records `dev.json`, `prod.json`, and `stage.json`, and the settings of its
/// glob.
fn records() -> (tempfile::TempDir, Settings) {
    let dir = tempfile::tempdir().unwrap();
    for name in ["dev.json", "prod.json", "stage.json"] {
        std::fs::write(dir.path().join(name), "{}").unwrap();
    }
    let settings = Settings {
        records: format!("{}/*.json", dir.path().display()),
        project: None,
        project_name: Some("dev".to_string()),
    };
    (dir, settings)
}

/// The path of the record `name` in `dir`, as the glob gives it.
fn path(dir: &tempfile::TempDir, name: &str) -> String {
    dir.path().join(name).display().to_string()
}

/// The ref of the cluster `name`, such as `cluster:payments`: the key of its row of `:clusters`.
fn cluster_ref(name: &str) -> String {
    Ref::Cluster {
        uid: name.to_string(),
        profile: None,
        pending: false,
    }
    .to_string()
}

/// The UI on `view`, with the records of `settings`, and the reads of the view taken.
fn app(settings: &Settings, view: View) -> App {
    let header = Header {
        tenant: "acme.console.spectrocloud.com".to_string(),
        project: "dev".to_string(),
        records: settings.records.clone(),
    };
    let mut app = App::at(header, settings, view);
    app.take_wanted();
    app
}

/// The document of `list profiles --detail` with the versions 1.0.0 and 1.1.0 of aws-stack.
fn profile_listing() -> Vec<Document> {
    let profile = |version: &str, uid: &str| {
        json!({
            "ref": format!("aws-stack@{version}"), "name": "aws-stack", "version": version,
            "uid": uid, "cloudType": "aws", "scope": "project", "type": "cluster",
            "consumers": 0, "published": true, "packs": [],
        })
    };
    strata_document(
        LIST_SCHEMA,
        json!({
            "projectUid": "64f20000000000000000a0d1", "projectName": "dev",
            "profiles": [
                profile("1.0.0", "64e0000000000000000000a1"),
                profile("1.1.0", "64e0000000000000000000b2"),
            ],
        }),
    )
}

/// The document of `list clusters filters --detail`: payments and search in dev, and the saved
/// tag filter production.
fn cluster_listing() -> Vec<Document> {
    let cluster = |name: &str, uid: &str| {
        json!({
            "ref": format!("cluster:{uid}"), "name": name, "uid": uid, "state": "Running",
            "cloudType": "aws", "projectUid": "64f20000000000000000a0d1", "projectName": "dev",
        })
    };
    strata_document(
        LIST_SCHEMA,
        json!({
            "projectUid": "64f20000000000000000a0d1", "projectName": "dev",
            "clusters": [
                cluster("payments", "64f1000000000000000000e1"),
                cluster("search", "64f1000000000000000000e2"),
            ],
            "filters": [{"name": "production", "uid": "64f7000000000000000000a2",
                "conjunction": "and", "conditions": [{"key": "env", "values": ["prod"]}]}],
        }),
    )
}

/// A record of aws-stack@VERSION with `packs`: the name, the layer, the version, and the values
/// of each pack, from the public registry.
fn stack(version: &str, packs: &[(&str, &str, &str, &str)]) -> Snapshot {
    let refs: Vec<Value> = packs
        .iter()
        .map(|(name, layer, version, values)| {
            let uid = format!("pk-{name}-{version}");
            PackFixture::public(name, layer, version, &uid, "", values).pack_ref(&[])
        })
        .collect();
    let raw = RawProfile {
        profile: json!({
            "metadata": {"uid": "64e0000000000000000000c3", "name": "aws-stack"},
            "spec": {"version": version, "published": {"packs": refs}},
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
    Snapshot::from_raw(&raw, &reference, "2026-09-17T09:30:00Z").unwrap()
}

/// A record of the cluster payments, which runs aws-stack@VERSION.
fn payments_record(version: &str) -> Snapshot {
    let mut record = stack(version, &[]);
    record.source.cluster = Some(ClusterSource {
        uid: "64f1000000000000000000e1".to_string(),
        name: "payments".to_string(),
        ..ClusterSource::default()
    });
    record
}

/// Write `record` to the file `path`, as `strata snapshot` writes it.
fn write_record(path: &str, record: &Snapshot) {
    std::fs::write(path, record.to_json(false).unwrap()).unwrap();
}

/// The document of `compare` of `a` and `b`, and of `--repave` with the answer `repave` of
/// Palette when it holds one.
fn compare_documents(a: &Snapshot, b: &Snapshot, repave: Option<PaletteRepave>) -> Vec<Document> {
    let mut diff = strata::ops::compare(a, b, "2026-09-17T09:30:00Z");
    diff.palette_repave = repave;
    let text = JsonRenderer { compact: false }
        .render(&diff, a, b, Full::Off)
        .unwrap();
    vec![Document {
        args: Vec::new(),
        document: serde_json::from_str(&text).unwrap(),
    }]
}

/// The two records of the diff of the tests: kubernetes moves from 1.36.1 to 1.36.2 with another
/// value, and ubuntu-aws and cert-manager stay.
fn two_versions() -> (Snapshot, Snapshot) {
    let pack = |k8s: &str, value: &str| {
        let values = format!("x: {value}\n");
        stack(
            "1.1.0",
            &[
                ("ubuntu-aws", "os", "24.04", "a: 1\n"),
                ("kubernetes", "k8s", k8s, &values),
                ("cert-manager", "addon", "1.21.1", "c: 1\n"),
            ],
        )
    };
    let mut b = pack("1.36.2", "2");
    b.source.version = "1.1.1".to_string();
    (pack("1.36.1", "1"), b)
}

/// The UI on the diff of `a.json` and `b.json`, with the document of [`two_versions`].
fn answered_diff(settings: &Settings) -> App {
    let compared = Compared::new("a.json", "b.json");
    let mut app = app(settings, View::Diff(compared.clone()));
    let (a, b) = two_versions();
    app.answer(
        Read::Compare(compared.a, compared.b),
        Ok(compare_documents(&a, &b, None)),
    );
    app
}

/// The text of each line of `app` as `--print` writes it, with no space at its end.
fn printed(app: &App) -> Vec<String> {
    print::text(app).lines().map(str::to_string).collect()
}

/// The line of `lines` that starts with `start`.
fn starting<'a>(lines: &'a [String], start: &str) -> &'a str {
    lines
        .iter()
        .find(|l| l.starts_with(start))
        .unwrap_or_else(|| panic!("no line starts with {start:?}:\n{}", lines.join("\n")))
}

#[test]
fn space_marks_two_rows_of_records_profiles_or_clusters_and_d_opens_compare_of_the_two() {
    let (dir, settings) = records();
    // records: the order of the table, whatever the order of the marks
    let mut on_records = app(&settings, View::of(Screen::Records));
    press(&mut on_records, &[KeyCode::Char('d')]);
    assert_eq!(on_records.status_line(), MARK_TWO, "no marked row");
    press(
        &mut on_records,
        &[
            KeyCode::Char('j'),
            KeyCode::Char(' '),
            KeyCode::Char('k'),
            KeyCode::Char(' '),
            KeyCode::Char('d'),
        ],
    );
    let (dev, prod) = (path(&dir, "dev.json"), path(&dir, "prod.json"));
    assert_eq!(on_records.view(), &View::Diff(Compared::new(&dev, &prod)));
    assert_eq!(on_records.take_wanted(), [Read::Compare(dev, prod)]);

    let mut on_profiles = app(&settings, View::of(Screen::Profiles));
    on_profiles.answer(Read::Profiles, Ok(profile_listing()));
    let uids: Vec<String> = on_profiles.rows().into_iter().map(|r| r.key).collect();
    press(
        &mut on_profiles,
        &[
            KeyCode::Char(' '),
            KeyCode::Char('j'),
            KeyCode::Char(' '),
            KeyCode::Char('d'),
        ],
    );
    let want = Read::Compare(uids[0].clone(), uids[1].clone());
    assert_eq!(on_profiles.take_wanted(), [want]);

    // Space marks a saved tag filter too: `compare` refuses the set in its read, by the rule of
    // the library (see the tests of --print)
    let mut on_clusters = app(&settings, View::of(Screen::Clusters));
    on_clusters.answer(Read::Clusters, Ok(cluster_listing()));
    press(
        &mut on_clusters,
        &[KeyCode::Char('j'), KeyCode::Char('j'), KeyCode::Char(' ')],
    );
    assert!(on_clusters.marked("filter:production"));
    press(
        &mut on_clusters,
        &[
            KeyCode::Char(' '),
            KeyCode::Char('k'),
            KeyCode::Char(' '),
            KeyCode::Char('k'),
            KeyCode::Char(' '),
            KeyCode::Char('d'),
        ],
    );
    let (payments, search) = (cluster_ref("payments"), cluster_ref("search"));
    assert_eq!(
        on_clusters.view(),
        &View::Diff(Compared::new(&payments, &search))
    );
}

#[test]
fn d_compares_a_record_and_a_cluster_of_two_screens_and_r_adds_the_answer_of_palette() {
    let (dir, settings) = records();
    let dev = path(&dir, "dev.json");
    write_record(&dev, &stack("1.1.1", &[]));
    let mut app = app(&settings, View::of(Screen::Records));
    press(&mut app, &[KeyCode::Char(' '), KeyCode::Char(':')]);
    for c in Screen::Clusters.as_str().chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Enter]);
    app.take_wanted();
    app.answer(Read::Clusters, Ok(cluster_listing()));
    // the table of :clusters holds one mark, so d takes the two marks of the session, in order
    press(&mut app, &[KeyCode::Char(' '), KeyCode::Char('d')]);
    let cluster = cluster_ref("payments");
    let compared = Compared::new(&dev, &cluster);
    assert_eq!(app.view(), &View::Diff(compared.clone()));
    assert_eq!(
        app.take_wanted(),
        [Read::Compare(dev.clone(), cluster.clone())]
    );

    press(&mut app, &[KeyCode::Char('R')]);
    let asked = Compared {
        repave: true,
        ..compared
    };
    assert_eq!(app.view(), &View::Diff(asked));
    let repave = Read::CompareRepave(dev.clone(), cluster.clone());
    assert_eq!(app.take_wanted(), std::slice::from_ref(&repave));
    let question =
        format!("R asks Palette: {DIFF_QUESTION} strata compare {dev} {cluster} {REPAVE}");
    assert_eq!(
        app.status_line(),
        question,
        "the status line names the question"
    );
    assert_eq!(
        print::printed(&app).screen,
        format!(":compare {dev} {cluster} {REPAVE}")
    );
    let on_cluster = payments_record("1.1.0");
    let answer = PaletteRepave {
        cluster_uid: "64f1000000000000000000e1".to_string(),
        required: true,
        reasons: vec![PaletteRepaveReason {
            code: "PackValuesUpdated".to_string(),
            message: "Pack 'kubernetes' values are updated".to_string(),
            pack: "kubernetes".to_string(),
            keys: Vec::new(),
            variable_keys: Vec::new(),
        }],
        agrees: false,
        cluster_template: None,
    };
    let documents = compare_documents(&stack("1.1.1", &[]), &on_cluster, Some(answer));
    app.answer(repave, Ok(documents));
    let lines = printed(&app);
    let heading = format!("does it repave: strata compare {dev} {cluster} {REPAVE}");
    assert!(lines.contains(&heading), "{lines:?}");
    starting(&lines, "  palette: repave: PackValuesUpdated kubernetes");
    starting(&lines, "  the impact table does not agree: impact ");
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(
        app.view(),
        &View::Table(Screen::Clusters),
        "the answer of R takes the place of the diff"
    );
}

#[test]
fn r_asks_palette_when_a_side_is_a_record_of_a_cluster_as_compare_repave_takes_it() {
    let (dir, settings) = records();
    let (on_cluster, version) = (path(&dir, "dev.json"), path(&dir, "prod.json"));
    write_record(&on_cluster, &payments_record("1.1.0"));
    write_record(&version, &stack("1.1.1", &[]));
    let compared = Compared::new(&on_cluster, &version);
    let mut app = app(&settings, View::Diff(compared.clone()));
    press(&mut app, &[KeyCode::Char('R')]);
    assert_eq!(
        app.status_line(),
        format!("R asks Palette: {DIFF_QUESTION} strata compare {on_cluster} {version} {REPAVE}")
    );
    let asked = Compared {
        repave: true,
        ..compared
    };
    assert_eq!(app.view(), &View::Diff(asked));
    assert_eq!(
        app.take_wanted(),
        [Read::CompareRepave(on_cluster, version)]
    );
}

#[test]
fn r_on_a_pair_that_compare_repave_refuses_asks_palette_nothing_and_gives_the_words_of_the_rule() {
    let (dir, settings) = records();
    let (dev, prod) = (path(&dir, "dev.json"), path(&dir, "prod.json"));
    write_record(&dev, &stack("1.1.0", &[]));
    write_record(&prod, &stack("1.1.1", &[]));
    let compared = Compared::new(&dev, &prod);
    let mut app = app(&settings, View::Diff(compared.clone()));
    press(&mut app, &[KeyCode::Char('R')]);
    assert_eq!(app.view(), &View::Diff(compared));
    assert_eq!(app.take_wanted(), []);
    // the status line gives the usage error of `compare --repave`, from the library
    let refused = PaletteQuestions {
        repave: true,
        validate: false,
    }
    .check(&Ref::parse(&dev), &Ref::parse(&prod))
    .unwrap_err();
    assert_eq!(app.status_line(), refused.to_string());
    // a ref in a project is a cluster side too
    let in_project = format!("project:p-1/{}", cluster_ref("payments"));
    Compared::new(&in_project, &prod).repave_check().unwrap();
}

#[test]
fn the_diff_gives_the_two_sides_marks_each_line_that_differs_and_folds_the_layers_with_no_change() {
    let (_dir, settings) = records();
    let app = answered_diff(&settings);
    let lines = printed(&app);
    assert_eq!(lines[0], "diff: strata compare a.json b.json");
    assert!(
        lines[1].starts_with("  changed  impact ") && lines[1].contains("packs changed 1"),
        "{lines:?}"
    );
    // each line of two sides that differ starts with ~, and side B follows the line between
    let subject = starting(&lines, "~ aws-stack@1.1.0");
    assert!(subject.ends_with("│ aws-stack@1.1.1"), "{subject}");
    starting(&lines, "~ root ");
    starting(&lines, "  variables: no change");
    let version = starting(&lines, "~ version 1.36.1");
    assert!(version.ends_with("│ version 1.36.2"), "{version}");
    starting(&lines, "    x");
    let value = starting(&lines, "~ 1 ");
    assert!(value.ends_with("│ 2"), "{value}");
    // a layer with no change folds into one line, before and after the pack that changed
    let folds: Vec<&String> = lines.iter().filter(|l| l.contains("no change:")).collect();
    assert_eq!(
        folds,
        [
            "  1 layer with no change: os/ubuntu-aws",
            "  1 layer with no change: addon/cert-manager"
        ]
    );
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("ubuntu-aws") && l.contains('│')),
        "no side of a pack with no change: {lines:?}"
    );

    // on a terminal with colors, a line that differs has a color
    assert_eq!(color_of(&app, "version 1.36.1", true), Color::Yellow);
    assert_eq!(color_of(&app, "version 1.36.1", false), Color::Reset);
    assert_eq!(color_of(&app, "variables: no change", true), Color::Reset);
}

/// The color of the first cell of `part` in the frame of `app`, with `colors` as the frame takes
/// it. The terminal has 160 columns and 40 lines.
fn color_of(app: &App, part: &str, colors: bool) -> Color {
    let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
    terminal
        .draw(|frame| draw::frame(frame, app, colors))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let text = draw::lines_of(buffer);
    let (y, line) = text
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains(part))
        .unwrap_or_else(|| panic!("{part}:\n{text}"));
    let x = line[..line.find(part).unwrap()].chars().count();
    let cell = buffer
        .cell((u16::try_from(x).unwrap(), u16::try_from(y).unwrap()))
        .unwrap();
    cell.fg
}

#[test]
fn j_and_k_move_the_lines_of_a_diff_and_stop_at_its_last_line() {
    let (_dir, settings) = records();
    let mut app = answered_diff(&settings);
    let count = app.lines().len();
    press(&mut app, &[KeyCode::Char('j'); 3]);
    assert_eq!(app.selected(), 3);
    let first = match &app.lines()[3] {
        Line::Sides { a, .. } => a.clone(),
        line => format!("{line:?}"),
    };
    let text = {
        let mut terminal = Terminal::new(TestBackend::new(160, 20)).unwrap();
        terminal
            .draw(|frame| draw::frame(frame, &app, false))
            .unwrap();
        draw::lines_of(terminal.backend().buffer())
    };
    // the header has two lines, and the frame of the view one more
    let shown = text.lines().nth(3).unwrap();
    assert!(shown.contains(&first), "{first}:\n{text}");
    press(&mut app, &vec![KeyCode::Down; count + 5]);
    assert_eq!(app.selected(), count - 1);
    press(&mut app, &[KeyCode::Char('k'), KeyCode::Up]);
    assert_eq!(app.selected(), count - 3);
}

#[test]
fn s_shows_same_release_for_two_or_more_marked_records_in_the_order_of_the_glob() {
    let (dir, settings) = records();
    let (dev, stage) = (path(&dir, "dev.json"), path(&dir, "stage.json"));
    let mut app = app(&settings, View::of(Screen::Records));
    press(&mut app, &[KeyCode::Char(' '), KeyCode::Char('S')]);
    assert_eq!(app.status_line(), MARK_RECORDS, "one marked record");
    assert_eq!(app.view(), &View::Table(Screen::Records));
    // the marks: stage, then dev
    press(&mut app, &[KeyCode::Char(' ')]);
    press(&mut app, &[KeyCode::Char('j'); 2]);
    press(&mut app, &[KeyCode::Char(' ')]);
    press(&mut app, &[KeyCode::Char('k'); 2]);
    press(&mut app, &[KeyCode::Char(' '), KeyCode::Char('S')]);
    let records = vec![dev.clone(), stage.clone()];
    assert_eq!(app.view(), &View::Release(records.clone()));
    let read = Read::OneRelease(records.clone());
    assert_eq!(app.take_wanted(), std::slice::from_ref(&read));
    let same = RefCommand::SameRelease.as_str();
    assert_eq!(
        print::printed(&app).screen,
        format!(":{same} {dev} {stage}")
    );

    let record = stack("1.1.0", &[]);
    let pairs = [(dev.clone(), record.clone()), (stage.clone(), record)];
    let policy = SameReleaseOptions::default().policy;
    let chain = strata::ops::same_release(&pairs, policy, "2026-09-17T09:30:00Z");
    let text = JsonRenderer { compact: false }
        .render_chain(&chain)
        .unwrap();
    let document = Document {
        args: Vec::new(),
        document: serde_json::from_str(&text).unwrap(),
    };
    app.answer(read, Ok(vec![document]));
    let lines = printed(&app);
    assert_eq!(
        lines,
        [
            format!("one release: strata {same} {dev} {stage}"),
            format!("  {}  {dev} -> {stage}", PairStatus::Identical.as_str()),
            "  one release: 1 pair passed".to_string(),
        ]
    );
}

#[test]
fn colon_compare_and_colon_same_release_open_their_views_as_the_print_names_them() {
    let (compare, same) = (
        RefCommand::Compare.as_str(),
        RefCommand::SameRelease.as_str(),
    );
    let cluster = cluster_ref("payments");
    let diff = Compared::new("a.json", &cluster);
    let records = ["a.json", "b.json", "c.json"].map(str::to_string).to_vec();
    let cases = [
        (
            format!(":{compare} a.json {cluster}"),
            Some(View::Diff(diff.clone())),
        ),
        (
            format!("{compare} a.json {cluster} {REPAVE}"),
            Some(View::Diff(Compared {
                repave: true,
                ..diff
            })),
        ),
        (
            format!(":{same} {}", records.join(" ")),
            Some(View::Release(records.clone())),
        ),
        (format!(":{compare} a.json"), None),
        (format!(":{compare} a.json b.json --full"), None),
        (format!(":{same} a.json"), None),
    ];
    for (text, want) in cases {
        let view = View::named(&text);
        assert_eq!(view, want, "{text}");
        if let Some(view) = view {
            assert_eq!(View::named(&view.command()), Some(view.clone()), "{text}");
            assert_eq!(view.screen(), None, "{text}");
        }
    }
}
