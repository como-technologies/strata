//! The chapter `tui`: the records that the page of `strata tui` shows on the screen `:records`, and
//! the changes that give the rows their findings. The profile versions of the screen `:profiles`
//! have a consumer of each kind. The screen `:clusters` has the clusters and a saved tag filter.
//! The keys `d`, `R`, and `S` compare the records, and ask Palette about the move of search.
//! `just playground tui` opens the UI on its tenant.

use serde_json::json;

use super::edits::RETAIN;
use super::ids::{
    A100, A110, A110_PROD, A111, A130, AWS_STANDARD, CHECKOUT_PROD, DEV, PAYMENTS, PROD,
    PRODUCTION, SEARCH, STORE_1, TUI_USER,
};
use super::{DEV_ENV, DEV_PROJECT};
use crate::book::Runner;
use crate::common_palette::{ProjectRoles, UserRoles};
use crate::tenant::Edit;

/// The command that writes each document of the screen `:records` and of its rows, with the
/// arguments of the command of strata that prints it.
const DOCUMENTS: &str = "strata tui --print :records --json";

/// The command that writes each document of the screen `:profiles` and of its rows.
const PROFILE_DOCUMENTS: &str = "strata tui --print :profiles --json";

/// The command that writes each document of the screen `:clusters` and of its rows.
const CLUSTER_DOCUMENTS: &str = "strata tui --print :clusters --json";

/// The screen `:registries`, as `--print` takes it.
const REGISTRIES: &str = ":registries";

/// The steps of the screens `:registries` and `:packs`: the name of the output, and the screen with
/// its words, as `--print` takes it. A pack, where one of its versions runs, and the diff of two of
/// its versions come last.
const PACK_SCREENS: [(&str, &str); 5] = [
    ("tui-registries", REGISTRIES),
    ("tui-packs", ":packs"),
    ("tui-pack", "':packs cert-manager'"),
    ("tui-pack-runs", "':packs cert-manager 1.21.1'"),
    ("tui-pack-diff", "':packs cert-manager 1.21.0 1.21.1'"),
];

/// The steps of the keys `d`, `R`, and `S`: the name of the output, and the view as `--print` takes
/// it. They are the diff of two records, and the diff of a record and the cluster search with the
/// answer of Palette. The last one says whether two records are one release.
const MARKED_VIEWS: [(&str, &str); 3] = [
    (
        "tui-diff",
        "':compare releases/1.1.0/dev.json releases/1.1.1/dev.json'",
    ),
    (
        "tui-diff-repave",
        "':compare releases/1.1.1/dev.json cluster:search --repave'",
    ),
    (
        "tui-same-release",
        "':same-release releases/1.1.0/dev.json releases/1.1.0/prod.json'",
    ),
];

/// The command that shows the command of `s` on the first version of `:profiles`, with the path of
/// the record. The keys leave the path open.
const RECORD: &str = "strata tui --print :profiles --keys s";

/// The command that writes the record of the first version of `:profiles` with `s` and Enter.
const RECORD_WRITE: &str = "strata tui --print :profiles --keys $'s\\n'";

/// The record that [`RECORD_WRITE`] writes, in the folder of the glob of the records.
const RECORD_FILE: &str = "releases/aws-stack@1.0.1.json";

/// The command that opens the detail of 1.0.0 and asks Palette about the move of its fourth pack
/// line, kubernetes.
const ASK: &str = "strata tui --print :records --keys $'\\njjja'";

/// Build the tenant of the page, write its records, change the tenant, and print the screens.
pub(super) fn run(r: &mut Runner) {
    r.chapter("tui", DEV_ENV);
    r.tenant(|t| t.projects(&[(DEV_PROJECT, DEV), ("prod", PROD)]));
    // behind reads the registries in the scope of each record, and a row of the screen that
    // behind could not check is an error
    for scope in [DEV, PROD] {
        r.tenant(|t| t.registries(scope));
    }
    user(r);
    r.profile(DEV, A100, "1.0.0", "aws-stack@1.0.0", &[]);
    r.profile(DEV, A110, "1.1.0", "aws-stack@1.1.0", &[]);
    r.profile(DEV, A111, "1.1.1", "aws-stack@1.1.1", &[]);
    r.profile(PROD, A110_PROD, "1.1.0", "aws-stack@1.1.0", &[]);
    // a consumer of each kind: a cluster, an edge host, and a cluster template. A version that
    // nobody published has none, and no record holds it
    r.tenant(|t| t.cluster(DEV, PAYMENTS, "payments", &[A111], &[]));
    r.tenant(|t| t.edge_host(DEV, STORE_1, "store-1", &[A110]));
    r.tenant(|t| t.cluster_template(DEV, AWS_STANDARD, "aws-standard", &[A100]));
    r.unpublished(DEV, A130, "1.3.0", "aws-stack@1.1.1", &[]);
    // the playground needs the records too, so they are no step of the book
    for version in ["1.0.0", "1.1.0", "1.1.1"] {
        r.prepare(&format!(
            "strata snapshot aws-stack@{version} -o releases/{version}/dev.json -q"
        ));
    }
    // the record of 1.1.0 in prod, with the variable of the project of the chapter
    let project = DEV_ENV[0].0;
    r.prepare(&format!(
        "{project}=prod strata snapshot aws-stack@1.1.0 -o releases/1.1.0/prod.json -q"
    ));
    clusters(r);
    // after the records: a bump that takes the uid of 1.0.0, a rename, and an edit in place. The
    // edit of 1.1.1 waits for payments, which runs it
    r.tenant(|t| t.edit(DEV, A100, &[Edit::Version("1.0.1")]));
    r.tenant(|t| t.edit(DEV, A110, &[Edit::Name("aws-stack-legacy")]));
    r.tenant(|t| t.edit(DEV, A111, RETAIN));
    // Palette accepts the move of each pin of 1.0.0, which the key a asks about
    r.tenant(|t| t.profile_packs_answer(DEV, Some(A100), None));
    r.step(
        "tui-records",
        0,
        false,
        "strata tui --print :records --records 'releases/**/*.json'",
    );
    r.step(
        "tui-documents",
        0,
        false,
        &format!("{DOCUMENTS} | jq -r '.documents[:4][].args | join(\" \")'"),
    );
    r.step("tui-profiles", 0, false, "strata tui --print :profiles");
    r.step(
        "tui-profile-documents",
        0,
        false,
        &format!("{PROFILE_DOCUMENTS} | jq -r '.documents[].args | join(\" \")'"),
    );
    r.step("tui-clusters", 0, false, "strata tui --print :clusters");
    r.step(
        "tui-cluster-documents",
        0,
        false,
        &format!("{CLUSTER_DOCUMENTS} | jq -r '.documents[].args | join(\" \")'"),
    );
    for (name, screen) in PACK_SCREENS.iter().chain(&MARKED_VIEWS) {
        r.step(name, 0, false, &format!("strata tui --print {screen}"));
    }
    keys(r);
    r.open("strata tui");
}

/// The keys that act on a row, at the end: a record that `s` writes goes into the glob.
///
/// `s` on the first version of `:profiles` shows the command that writes the same record. Then it
/// writes the record, and `verify` passes on it. A second `s` asks before it writes over the file.
/// `o` writes the report of `:registries`. `a` asks Palette about the move of kubernetes, the
/// fourth pack line of the detail of 1.0.0.
fn keys(r: &mut Runner) {
    r.step("tui-key-record", 0, true, &format!("{RECORD} > /dev/null"));
    r.step(
        "tui-key-written",
        0,
        true,
        &format!("{RECORD_WRITE} > /dev/null"),
    );
    r.step(
        "tui-key-verify",
        0,
        false,
        &format!("strata verify {RECORD_FILE} --summary"),
    );
    r.step(
        "tui-key-exists",
        0,
        true,
        &format!("{RECORD_WRITE} > /dev/null"),
    );
    r.step(
        "tui-key-report",
        0,
        true,
        &format!("strata tui --print {REGISTRIES} --keys $'o\\n' > /dev/null; cat registries.md"),
    );
    r.step("tui-key-ask", 0, false, ASK);
}

/// The other clusters of the screen `:clusters`, beside payments, which runs 1.1.1 in dev. search
/// runs 1.1.0 in dev. The saved tag filter `production` selects checkout, which runs 1.1.0 in prod.
/// The record of 1.1.1 is a move of search to a newer version, and Palette says that the move
/// repaves search.
fn clusters(r: &mut Runner) {
    r.tenant(|t| t.cluster(DEV, SEARCH, "search", &[A110], &[]));
    r.tenant(|t| t.repave_answer(DEV, SEARCH, true));
    r.tenant(|t| t.cluster(PROD, CHECKOUT_PROD, "checkout", &[A110_PROD], &[]));
    r.tenant(|t| {
        t.cluster_field(
            PROD,
            CHECKOUT_PROD,
            "/metadata/labels",
            json!({"env": "prod"}),
        )
    });
    r.tenant(|t| t.tag_filter("production", PRODUCTION, "env", "prod"));
}

/// The user of the key, with its roles in dev, the project of the chapter, in prod, and in the
/// tenant. The header of the UI shows the roles in dev and in the tenant. A team of the user also
/// gives Tenant Viewer.
fn user(r: &mut Runner) {
    let tenant = UserRoles {
        own: &["Tenant Viewer"],
        teams: &["Tenant Viewer"],
    };
    let projects = [
        ProjectRoles {
            name: DEV_PROJECT,
            uid: DEV,
            roles: UserRoles {
                own: &["Project Editor"],
                teams: &["Cluster Profile Viewer"],
            },
        },
        ProjectRoles {
            name: "prod",
            uid: PROD,
            roles: UserRoles {
                own: &["Project Viewer"],
                teams: &[],
            },
        },
    ];
    r.tenant(|t| t.user(TUI_USER, tenant, &projects));
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use serde_json::Value;
    use strata::diff::DIFF_SCHEMA;
    use strata::ops::{CHAIN_SCHEMA, LIST_SCHEMA};

    use strata::api::Method;
    use strata::api::codes::ValidateRoute;
    use strata::closed_set::ClosedSet;

    use super::{
        ASK, CLUSTER_DOCUMENTS, DEV, DOCUMENTS, MARKED_VIEWS, PACK_SCREENS, PROFILE_DOCUMENTS,
        RECORD_FILE, RECORD_WRITE, REGISTRIES, SEARCH, run,
    };
    use crate::book::{Mode, Runner, built_examples};
    use crate::common_palette::{
        APP_DEPLOYMENT_LISTING, CLUSTER_SEARCH, EDGE_HOST_SEARCH, PROFILE_SEARCH, cluster_route,
    };
    use crate::palette::route_path;
    use crate::tenant::{CLUSTER_SEARCH_PATH, PROFILE_SEARCH_PATH, file_route};

    /// The times that differ between two runs of one command. They are the time of the document,
    /// of the check of a record, and of the read of the live side of a diff. The record side of a
    /// diff keeps the time of the record, which is the same in both.
    const TIMES: [&str; 3] = ["generatedAt", "checkedAt", "fetchedAt"];

    /// `document` with no field of [`TIMES`], at each depth.
    fn without_times(document: &mut Value) {
        match document {
            Value::Object(fields) => {
                for time in TIMES {
                    fields.remove(time);
                }
                fields.values_mut().for_each(without_times);
            }
            Value::Array(items) => items.iter_mut().for_each(without_times),
            _ => {}
        }
    }

    /// The binaries of strata and of xtask, after a check that the examples and strata-tui are
    /// built too.
    fn binaries() -> (PathBuf, PathBuf) {
        let repo = crate::repository();
        built_examples(&repo).unwrap_or_else(|e| panic!("{e}"));
        let strata = repo.join("target/release/strata");
        let xtask = repo.join("target/debug/xtask");
        for binary in [&strata, &repo.join("target/release/strata-tui")] {
            assert!(binary.is_file(), "no {}. Run: just build", binary.display());
        }
        assert!(xtask.is_file(), "no xtask binary. Run: just stand-in");
        (strata, xtask)
    }

    /// The runner of the book with the chapter `tui` run: its records, and its tenant at the end.
    fn chapter() -> Runner {
        let (strata, xtask) = binaries();
        let mut r = Runner::start(&crate::repository(), &strata, &xtask, Mode::Check).unwrap();
        run(&mut r);
        r
    }

    /// `just playground tui` opens the UI on the tenant of the chapter. The UI reads each record
    /// from the stand-in, and `:profiles` reads the profile versions. `:clusters` shows the
    /// clusters and the saved tag filter. `q` ends the playground with exit 0. The terminal is a
    /// terminal of `script` of util-linux, so the test runs on Linux.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn the_playground_of_the_chapter_opens_the_ui_on_the_stand_in() {
        use std::io::{Read, Write};
        use std::process::{Command, Stdio};
        use std::sync::{Arc, Mutex};
        use std::time::{Duration, Instant};

        use crate::process::CommandExt;

        let (_, xtask) = binaries();
        // the terminal of script has no size, and the UI draws in the size of its terminal
        let command = format!("stty cols 160 rows 30; {} playground tui", xtask.display());
        let mut child = Command::new("script")
            .args(["-q", "-e", "-c", &command, "/dev/null"])
            .current_dir(crate::repository())
            .env("TERM", "xterm")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn_locked()
            .unwrap();
        let shown = Arc::new(Mutex::new(String::new()));
        let mut out = child.stdout.take().unwrap();
        let into = Arc::clone(&shown);
        let reader = std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(count) = out.read(&mut chunk) {
                if count == 0 {
                    break;
                }
                into.lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&chunk[..count]));
            }
        });
        let wait_for = |part: &str| {
            let start = Instant::now();
            while !shown.lock().unwrap().contains(part) {
                let text = shown.lock().unwrap().clone();
                assert!(
                    start.elapsed() < Duration::from_secs(120),
                    "{part}:\n{text}"
                );
                std::thread::sleep(Duration::from_millis(200));
            }
        };
        // the finding of the edit in place shows when the read of the screen answered
        wait_for("published-changed");
        let mut keys = child.stdin.take().unwrap();
        // the note of the version that nobody published shows when the read of list answered
        keys.write_all(b":profiles\r").unwrap();
        wait_for("draft");
        // the saved tag filter shows when the read of the screen :clusters answered
        keys.write_all(b":clusters\r").unwrap();
        wait_for("filter:production");
        keys.write_all(b"q").unwrap();
        drop(keys);
        let status = child.wait().unwrap();
        reader.join().unwrap();
        let text = shown.lock().unwrap().clone();
        assert!(status.success(), "{text}");
        // the UI moves the cursor over each blank, so a part holds no blank. The roles of the key
        // in dev and in the tenant are on the second line of the header.
        for part in [
            "tenant:",
            "127.0.0.1",
            ":records",
            "(4)",
            "overwritten",
            "renamed",
            "PROFILE",
            "aws-stack-legacy@1.1.0",
            "cluster:payments",
            "cluster:search",
            "waits",
            "env=prod",
            "roles:",
            "Editor",
            "(project),",
            "(tenant)",
        ] {
            assert!(text.contains(part), "{part}:\n{text}");
        }
    }

    /// The documents that `print` writes on the tenant of `r`. `print` is a command
    /// `strata tui --print SCREEN --json`. The function makes sure that each document equals the
    /// `--json` of its command, apart from the times. It also gives the name of each command, with
    /// ` --who` for a `verify --who`.
    fn same_documents(r: &Runner, print: &str) -> (Vec<Value>, BTreeSet<String>) {
        let (code, out, err) = r.run(print, false);
        assert_eq!(code, 0, "{print}: {err}");
        let screen: Value = serde_json::from_str(&out).unwrap();
        let documents = screen["documents"].as_array().unwrap().clone();
        let mut commands = BTreeSet::new();
        for document in &documents {
            let (code, command) = same_document(r, document);
            // exit 1 is a drift, a newer version, another release, a consumer, or a change, and the
            // command writes its document. The screen exits 0, so no command exits 2.
            assert!(code < 2, "{command}: exit {code}");
            commands.insert(command);
        }
        (documents, commands)
    }

    /// The exit code and the name of the command of `document` on the tenant of `r`. `document` is
    /// a document of `strata tui --print SCREEN --json`. The function makes sure that the `--json`
    /// of the command equals the document, apart from the times. The name has ` --who` for a
    /// `verify --who`.
    fn same_document(r: &Runner, document: &Value) -> (i32, String) {
        let args: Vec<&str> = document["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        let quoted: Vec<String> = args.iter().map(|a| format!("'{a}'")).collect();
        let command = format!("strata {}", quoted.join(" "));
        let (code, out, err) = r.run(&command, false);
        let mut want: Value = serde_json::from_str(&out)
            .unwrap_or_else(|e| panic!("{command}: exit {code}, no document ({e}): {err}"));
        let mut got = document["document"].clone();
        without_times(&mut want);
        without_times(&mut got);
        assert_eq!(got, want, "{command}");
        let who = if args.contains(&"--who") {
            " --who"
        } else {
            ""
        };
        (code, format!("{}{who}", args[0]))
    }

    /// Each document of the screen `:records` and of its rows equals the `--json` of its command on
    /// the stand-in, apart from the times. The documents cover `verify`, `verify --who`, `behind`,
    /// and `same-release`.
    ///
    /// The test needs the examples and the binaries of strata, strata-tui, and xtask.
    /// `just docs-check` builds them, and then runs it.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn each_document_of_the_screen_records_is_the_json_of_its_command_on_the_stand_in() {
        let (_, commands) = same_documents(&chapter(), DOCUMENTS);
        // the screen is a verify, and each row adds the other three
        assert_eq!(
            commands.into_iter().collect::<Vec<_>>(),
            ["behind", "same-release", "verify", "verify --who"]
        );
    }

    /// Each document of the screen `:profiles` and of its rows equals the `--json` of its command on
    /// the stand-in, apart from the times. The documents cover `list`, `behind`, and `consumers`.
    /// The seeds of the chapter give the rows a consumer of each kind that a version of `list` can
    /// have. They also give a version with no consumer, a version that is behind, and a version
    /// that no record holds.
    ///
    /// The test needs the examples and the binaries, as the test of `:records` does.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn each_document_of_the_screen_profiles_is_the_json_of_its_command_on_the_stand_in() {
        let (documents, commands) = same_documents(&chapter(), PROFILE_DOCUMENTS);
        // the screen is a list, and the rows add the other two
        assert_eq!(
            commands.into_iter().collect::<Vec<_>>(),
            ["behind", "consumers", "list"]
        );
        let of = |command: &str| -> Vec<&Value> {
            documents
                .iter()
                .filter(|d| d["args"][0] == command)
                .map(|d| &d["document"])
                .collect()
        };
        let kinds: BTreeSet<&str> = of("consumers")
            .iter()
            .flat_map(|d| d["consumers"].as_array().unwrap())
            .map(|c| c["kind"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds.into_iter().collect::<Vec<_>>(),
            ["cluster", "edgehost", "template"]
        );
        assert!(
            of("consumers").iter().any(|d| d["count"] == 0),
            "a version that nothing uses"
        );
        let behind = of("behind");
        let held: BTreeSet<&str> = behind[0]["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["uid"].as_str().unwrap())
            .collect();
        let listed = &of("list")[0]["profiles"];
        let rows: Vec<&Value> = listed.as_array().unwrap().iter().collect();
        assert!(
            rows.iter()
                .any(|p| !held.contains(p["uid"].as_str().unwrap())),
            "a version that no record holds"
        );
        let states: BTreeSet<bool> = behind[0]["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["behind"].as_bool().unwrap())
            .collect();
        assert_eq!(
            states.into_iter().collect::<Vec<_>>(),
            [false, true],
            "a version that is behind and one that is current"
        );
    }

    /// Each document of the screen `:clusters` and of its rows equals the `--json` of its command
    /// on the stand-in, apart from the times. The screen is a `list`. A cluster adds the update that
    /// waits, and a compare of each record that names it. A saved tag filter adds the clusters that
    /// it selects. No document asks Palette a question: only the key `R` asks `--repave`.
    ///
    /// The test needs the examples and the binaries, as the test of `:records` does.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn each_document_of_the_screen_clusters_is_the_json_of_its_command_on_the_stand_in() {
        let (documents, _) = same_documents(&chapter(), CLUSTER_DOCUMENTS);
        assert!(
            documents.iter().all(|d| d["args"]
                .as_array()
                .unwrap()
                .iter()
                .all(|a| a != "--repave")),
            "the move of search to 1.1.1 asks Palette nothing before R"
        );
        let documents: Vec<&Value> = documents.iter().map(|d| &d["document"]).collect();
        let schemas: BTreeSet<&str> = documents
            .iter()
            .map(|d| d["schema"].as_str().unwrap())
            .collect();
        assert_eq!(schemas, BTreeSet::from([DIFF_SCHEMA, LIST_SCHEMA]));
        assert!(
            documents.iter().all(|d| d["paletteRepave"].is_null()),
            "no document holds an answer of Palette to --repave"
        );
        assert!(
            documents.iter().any(|d| d["queryFilter"].is_object()),
            "the saved tag filter reads the clusters that it selects"
        );
    }

    /// The searches that strata sends as a `POST`. Each one reads a list, and changes nothing.
    const SEARCHES: [&str; 3] = [
        CLUSTER_SEARCH_PATH,
        PROFILE_SEARCH_PATH,
        route_path(EDGE_HOST_SEARCH),
    ];

    /// True when `request`, a line `METHOD TARGET` of the log of the stand-in, only reads: a `GET`,
    /// or the `POST` of a search.
    fn reads_only(request: &str) -> bool {
        match request.split_once(' ') {
            Some(("GET", _)) => true,
            Some(("POST", target)) => SEARCHES.contains(&route_path(target)),
            _ => false,
        }
    }

    /// Enter on each row of each screen asks Palette no question: each request of the UI is a
    /// `GET`, or the `POST` of a search. `--print SCREEN --json` makes the reads of each row, as
    /// Enter on each row makes them. The stand-in logs each request.
    ///
    /// The test needs the examples and the binaries, as the test of `:records` does.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn enter_on_each_screen_sends_no_post_but_a_search_on_the_stand_in() {
        let r = chapter();
        let tables = [DOCUMENTS, PROFILE_DOCUMENTS, CLUSTER_DOCUMENTS].map(str::to_string);
        let packs = PACK_SCREENS.map(|(_, screen)| format!("strata tui --print {screen} --json"));
        for print in tables.iter().chain(&packs) {
            let before = r.requests().len();
            let (code, _, err) = r.run(print, false);
            assert_eq!(code, 0, "{print}: {err}");
            let sent = r.requests()[before..].to_vec();
            assert!(!sent.is_empty(), "{print} sent no request");
            let asked: Vec<&String> = sent.iter().filter(|line| !reads_only(line)).collect();
            assert!(asked.is_empty(), "{print}: {asked:#?}");
        }
    }

    /// A glob that matches no file makes no read of the screen `:clusters` fail. The screen reads
    /// the update that waits for each cluster, and no compare of a record. Each document equals the
    /// `--json` of its command on the stand-in, apart from the times.
    ///
    /// The test needs the examples and the binaries, as the test of `:records` does.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn a_glob_with_no_record_is_no_failed_read_of_the_screen_clusters_on_the_stand_in() {
        let print = format!("{CLUSTER_DOCUMENTS} --records 'none/*.json'");
        let (documents, _) = same_documents(&chapter(), &print);
        let schemas: BTreeSet<&str> = documents
            .iter()
            .map(|d| d["document"]["schema"].as_str().unwrap())
            .collect();
        assert_eq!(schemas, BTreeSet::from([DIFF_SCHEMA, LIST_SCHEMA]));
        // each compare is the one of the update that waits for a cluster
        for document in documents
            .iter()
            .filter(|d| d["document"]["schema"] == DIFF_SCHEMA)
        {
            let args = document["args"].as_array().unwrap();
            assert!(args[2].as_str().unwrap().ends_with("@pending"), "{args:?}");
        }
    }

    /// A document of `consumers` that counts a cluster that strata could not read, and no consumer,
    /// fails the screen `:profiles` as `strata consumers` fails. Palette refuses the document of
    /// `search`, so strata cannot read it for the version that nobody published. `--print` exits 2
    /// and names the read, and `strata consumers` exits 2 with the same document.
    ///
    /// The test needs the examples and the binaries, as the test of `:records` does.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn a_cluster_that_consumers_could_not_read_fails_the_screen_profiles_as_consumers_exits_2() {
        let mut r = chapter();
        r.tenant(|t| t.forbid(DEV, &file_route(&cluster_route(SEARCH))));
        let (code, out, err) = r.run(PROFILE_DOCUMENTS, false);
        assert_eq!(code, 2, "{err}");
        let screen: Value = serde_json::from_str(&out).unwrap();
        let unknown: Vec<&Value> = screen["documents"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["document"]["count"] == 0 && d["document"]["clustersRead"]["unread"] == 1)
            .collect();
        assert_eq!(unknown.len(), 1, "{out}");
        let uid = unknown[0]["document"]["profile"]["uid"].as_str().unwrap();
        let line = format!("consumers of {uid}: strata could not read 1 cluster");
        let lines: Vec<&str> = err.lines().filter(|l| l.contains("consumers of")).collect();
        assert!(
            matches!(lines.as_slice(), [only] if only.ends_with(&line)),
            "{err}"
        );
        assert_eq!(same_document(&r, unknown[0]), (2, "consumers".to_string()));
    }

    /// Each document of the screens `:registries` and `:packs`, and of their rows, equals the
    /// `--json` of its command on the stand-in, apart from the times. The documents cover
    /// `list registries`, `list profiles --detail`, `behind`, `packs`, `consumers pack:`, and
    /// `compare` of two pack versions.
    ///
    /// The test needs the examples and the binaries, as the test of `:records` does.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn each_document_of_the_screens_registries_and_packs_is_the_json_of_its_command_on_the_stand_in()
     {
        let r = chapter();
        let mut commands = BTreeSet::new();
        for (_, screen) in PACK_SCREENS {
            let screen = format!("strata tui --print {screen} --json");
            commands.extend(same_documents(&r, &screen).1);
        }
        assert_eq!(
            commands.into_iter().collect::<Vec<_>>(),
            ["behind", "compare", "consumers", "list", "packs"]
        );
    }

    /// The document of each view of the keys `d`, `R`, and `S` equals the `--json` of its command
    /// on the stand-in, apart from the times. The diff of two records is one `compare`. After `R`,
    /// the diff of a record and a cluster adds `compare --repave`, and Palette says repave. The
    /// answer of `S` is one `same-release` of the two records.
    ///
    /// The test needs the examples and the binaries, as the test of `:records` does.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn each_document_of_the_diff_of_two_marked_rows_and_of_same_release_is_the_json_of_its_command_on_the_stand_in()
     {
        let r = chapter();
        let views: Vec<Vec<Value>> = MARKED_VIEWS
            .iter()
            .map(|(_, view)| same_documents(&r, &format!("strata tui --print {view} --json")).0)
            .collect();
        let schemas: Vec<Vec<&str>> = views
            .iter()
            .map(|documents| {
                let schemas = documents.iter().map(|d| d["document"]["schema"].as_str());
                schemas.map(Option::unwrap).collect()
            })
            .collect();
        assert_eq!(
            schemas,
            [
                vec![DIFF_SCHEMA],
                vec![DIFF_SCHEMA, DIFF_SCHEMA],
                vec![CHAIN_SCHEMA]
            ],
            "a compare of two records, a compare and its repave, and a same-release"
        );
        assert_eq!(
            views[1][1]["document"]["paletteRepave"]["required"], true,
            "the move of search to 1.1.1 repaves search"
        );
    }

    /// True when the request `line` of the log of the stand-in, `METHOD TARGET`, changes nothing
    /// in Palette. It is a `GET`, or a `POST` that asks: a validate route, or a search of profiles,
    /// of clusters, or of app deployments.
    fn changes_nothing(line: &str) -> bool {
        let Some((method, target)) = line.split_once(' ') else {
            return false;
        };
        let searches = [CLUSTER_SEARCH, PROFILE_SEARCH, APP_DEPLOYMENT_LISTING].map(route_path);
        if method == Method::Get.as_str() {
            return true;
        }
        method == Method::Post.as_str()
            && (ValidateRoute::of(Method::Post, target).is_some()
                || searches.contains(&route_path(target)))
    }

    /// Run `command` on the tenant of `r`. Give each request that it sent to the stand-in, then its
    /// exit code, standard output, and standard error.
    fn sent(r: &Runner, command: &str) -> (Vec<String>, (i32, String, String)) {
        let before = r.requests().len();
        let run = r.run(command, false);
        (r.requests()[before..].to_vec(), run)
    }

    /// The command of strata that the status line names after `keys` on `screen`, which leave the
    /// path of a file open. Then the path, the last word of the command.
    fn command_of_keys(r: &Runner, screen: &str, keys: &str) -> (String, String) {
        let ui = format!("strata tui --print {screen} --keys $'{keys}'");
        let (code, _, err) = r.run(&ui, false);
        assert_eq!(code, 0, "{ui}: {err}");
        let command = err
            .lines()
            .find_map(|l| l.split_once(": strata "))
            .map(|(_, rest)| format!("strata {rest}"))
            .unwrap_or_else(|| panic!("{ui}: no command on the status line: {err}"));
        let path = command.split_whitespace().last().unwrap().to_string();
        (command, path)
    }

    /// `text` with each time of RFC 3339 as `TIME`: two runs of one command differ in it alone.
    fn without_time_texts(text: &str) -> String {
        let time = regex::Regex::new(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?Z").unwrap();
        time.replace_all(text, "TIME").into_owned()
    }

    /// `s`, `c`, and `o` each write the file that their command writes, apart from the times. The
    /// status line names the command, with the path last. The extension `json` of a report gives
    /// the document. No request of the UI changes Palette.
    ///
    /// The test needs the examples and the binaries, as the test of `:records` does.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn each_key_writes_the_file_of_its_command_and_no_request_changes_palette() {
        let r = chapter();
        let cases = [
            (":profiles", "s", "strata snapshot "),
            (":profiles", "c", "strata candidate "),
            (":records", "o", "strata verify "),
            (
                REGISTRIES,
                "o\\x7f\\x7fjson",
                "strata list registries --format json",
            ),
        ];
        let mut requests = Vec::new();
        for (screen, keys, starts) in cases {
            let (command, path) = command_of_keys(&r, screen, keys);
            assert!(command.starts_with(starts), "{command}");
            r.run(&format!("rm -f {path}"), false);
            let ui = format!("strata tui --print {screen} --keys $'{keys}\\n'");
            let (sent, (code, _, err)) = sent(&r, &ui);
            assert_eq!(code, 0, "{ui}: {err}");
            requests.extend(sent);
            let (code, _, err) = r.run(&format!("mv {path} {path}.ui && {command}"), false);
            assert!(code < 2, "{command}: exit {code}: {err}");
            let ui_file = r.run(&format!("cat {path}.ui"), false).1;
            let file = r.run(&format!("cat {path}"), false).1;
            if path.ends_with(".json") {
                let mut want: Value = serde_json::from_str(&file).unwrap();
                let mut got: Value = serde_json::from_str(&ui_file).unwrap();
                without_times(&mut want);
                without_times(&mut got);
                assert_eq!(got, want, "{command}");
            } else {
                assert_eq!(
                    without_time_texts(&ui_file),
                    without_time_texts(&file),
                    "{command}"
                );
            }
        }
        let changes: Vec<&String> = requests.iter().filter(|l| !changes_nothing(l)).collect();
        assert!(changes.is_empty(), "{changes:?}");
    }

    /// The UI writes over a file that exists only after a second yes: `y`. Another key keeps it.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn s_writes_over_a_record_that_exists_only_after_y() {
        let r = chapter();
        let file = || r.run(&format!("cat {RECORD_FILE}"), false).1;
        r.run(&format!("echo kept > {RECORD_FILE}"), false);
        let (code, _, err) = r.run(RECORD_WRITE, false);
        assert_eq!(code, 0, "{err}");
        assert!(err.contains(&format!("{RECORD_FILE} exists")), "{err}");
        assert_eq!(file(), "kept\n");
        let (code, _, err) = r.run(&format!("{RECORD_WRITE}n"), false);
        assert_eq!((code, file().as_str()), (0, "kept\n"), "{err}");
        let (code, _, err) = r.run(&format!("{RECORD_WRITE}y"), false);
        assert_eq!(code, 0, "{err}");
        let record: Value = serde_json::from_str(&file()).unwrap();
        assert!(record["root"].is_string(), "{record}");
    }

    /// Enter on a record reads only, with no `POST`. `a` on the pack line of kubernetes asks
    /// Palette one question: the validate route of a profile version, as `behind --pin` asks it.
    /// Each document of the screen and of the question equals the `--json` of its command.
    ///
    /// The test needs the examples and the binaries, as the test of `:records` does.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn enter_on_a_record_reads_only_and_a_asks_palette_one_question_as_behind_pin() {
        let r = chapter();
        let (requests, (code, _, err)) = sent(&r, "strata tui --print :records --keys $'\\n'");
        assert_eq!(code, 0, "{err}");
        let not_read: Vec<&String> = requests
            .iter()
            .filter(|l| !l.starts_with(Method::Get.as_str()))
            .collect();
        assert!(!requests.is_empty() && not_read.is_empty(), "{not_read:?}");
        let (requests, (code, out, err)) = sent(&r, ASK);
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("palette accepts"), "{out}");
        let questions: Vec<&String> = requests
            .iter()
            .filter(|l| !l.starts_with(Method::Get.as_str()))
            .collect();
        assert!(!questions.is_empty(), "a asks Palette");
        for question in questions {
            let (method, target) = question.split_once(' ').unwrap();
            assert_eq!(
                ValidateRoute::of(Method::Post, target),
                Some(ValidateRoute::ProfilePacks),
                "{method} {target}"
            );
        }
        let (documents, _) = same_documents(&r, &format!("{ASK} --json"));
        assert!(
            documents
                .iter()
                .any(|d| d["args"].as_array().unwrap().iter().any(|a| a == "--pin")),
            "the documents hold the answer of behind --pin"
        );
    }
}
