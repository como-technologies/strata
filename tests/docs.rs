//! The book's own consistency: every use case is listed everywhere it belongs, in one order.
//!
//! `docs/src/use-cases/index.md` lists every page in the order that teaches the tool, and
//! `docs/src/SUMMARY.md` is the navigation beside it. A page added to one and forgotten in the
//! other is invisible to a reader who came the other way. That happened to "What changed between
//! two pack versions", which reached the navigation and never reached the list.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::{
    BOOK_FOLDER, BUILD_TEST_PAGE, CHANGES_PAGE, CommandExt, ERRORS_PAGE, FACTS_PAGE,
    GITHUB_DROP_IN, GITLAB_DROP_IN, GITLAB_PAGE, INSTALL_PAGE, INSTALLING_WORKFLOWS,
    LIVE_EXAMPLE_PAGE, LIVE_RUN_PASSED, LIVE_RUNS_PAGE, LOOP_PAGE, MOST_WORDS, NO_RESULT_YET,
    OBSERVER_CHECKS_PAGE, OBSERVER_DEPLOY_PAGE, OBSERVER_PAGE, OBSERVER_PAGES, OUTPUT_FOLDER,
    PALETTE_API_PAGE, Part, RECORD_QUESTIONS_PAGE, REPORT_ENDPOINT_PAGE, REPORT_REFERENCE_PAGE,
    block_sentences, book_file, cells, code_of, code_spans, comment_blocks, comment_lines,
    first_cells, gitlab_drop_in, go_line, has_a_result, headings, live_script, marks_of, name_char,
    observer_book_pages, observer_style_pages, one_line, output_file, parts, recipe, repo_file,
    repo_yaml, rows_with_a_result, schema, script, section, sentences, strings, table_rows,
    toml_entries, toml_table, toml_value, version_of, walk, without_code, without_link_targets,
    word_faults,
};
use strata::TOOL_NAME;
use strata::api::codes::{
    CLUSTER_UPDATE_FAILURE_CODE, INVALID_VARIABLE_CODE, K8S_UPGRADE_NOT_SUPPORTED_CODE,
    ValidateRoute,
};
use strata::closed_set::ClosedSet;
use strata::content::canonical_json;
use strata::diff::ChangeFlag;
use strata::model::scope::ProfileScope;
use strata::ops::{ConsumerKind, RecordStatus};
use strata::reference::version::compare;
use strata::reference::{
    APP_PROFILE_PREFIX, CLUSTER_GROUP_PREFIX, CLUSTER_PREFIX, EDGE_HOST_PREFIX, PACK_PREFIX,
};
use strata::render::{LabelWord, Verdict, palette_line};
use strata::snapshot::Template;

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(BOOK_FOLDER)
}

/// The folder of the outputs of the book, [`OUTPUT_FOLDER`], in this repository.
fn output_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(OUTPUT_FOLDER)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The use-case pages one markdown text links to, in the order it links to them, without repeats.
///
/// A link is `<prefix><name>.md)`: the prefix is `use-cases/` in the navigation, and `](./` on
/// the index page, whose links are relative.
fn linked(text: &str, prefix: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        rest = &rest[at + prefix.len()..];
        let Some(end) = rest.find(".md)") else { break };
        let name = &rest[..end];
        if !name.is_empty()
            && name != "index"
            && !name.contains('/')
            && seen.insert(name.to_string())
        {
            out.push(name.to_string());
        }
    }
    out
}

#[test]
fn a_heading_section_ends_at_the_next_heading_of_its_level_or_of_a_higher_level_outside_a_block() {
    let page = "# Page\n## A\n### A1\none\n```bash\n# a comment\n## no heading\n```\n### A2\ntwo\n\
                ## B\n### B1\nthree\n";
    let of = |heading| common::heading_section(page, heading);
    let block = "```bash\n# a comment\n## no heading\n```";
    assert_eq!(of("### A1"), Some(format!("### A1\none\n{block}").as_str()));
    assert_eq!(of("### A2"), Some("### A2\ntwo"));
    assert_eq!(
        of("## A"),
        Some(format!("## A\n### A1\none\n{block}\n### A2\ntwo").as_str())
    );
    assert_eq!(of("### B1"), Some("### B1\nthree"));
    assert_eq!(of("## no heading"), None);
}

#[test]
fn the_headings_of_a_level_are_the_heading_lines_with_its_marks_outside_a_block() {
    let page = "# Page\n## A\n### A1\n```bash\n## no heading\n```\n  ## B\n##C\n";
    assert_eq!(common::headings(page, 2), ["## A", "  ## B"]);
    assert_eq!(common::headings(page, 3), ["### A1"]);
}

#[test]
fn every_use_case_is_in_the_navigation_and_the_list_in_one_order() {
    let index = read(&docs().join(USE_CASES_PAGE));
    let summary = read(&docs().join(SUMMARY_PAGE));

    let nav = linked(&summary, "use-cases/");
    let listed_in_order = linked(section(&index, "## The pages, in order"), "](./");

    assert_eq!(
        nav, listed_in_order,
        "the navigation and the list of pages name different pages, or name them in another order"
    );

    // and every page on disk is one of them
    let mut on_disk: Vec<String> = std::fs::read_dir(docs().join("use-cases"))
        .expect("the use-cases directory")
        .filter_map(|e| {
            let name = e.ok()?.file_name().to_string_lossy().into_owned();
            let stem = name.strip_suffix(".md")?.to_string();
            (stem != "index").then_some(stem)
        })
        .collect();
    on_disk.sort();
    let mut listed = nav.clone();
    listed.sort();
    assert_eq!(
        listed, on_disk,
        "a use-case page exists that the book does not list, or the book lists one that is gone"
    );
}

/// The version badge in the README is static, so it names the version of the commit and needs no
/// request to GitHub. Static means it can drift, so the drift is a test failure instead of a wrong
/// number on the front page.
#[test]
fn the_readme_version_badge_is_the_version_in_cargo_toml() {
    let version = version_of("Cargo.toml");
    let readme = repo_file("README.md");
    let badge = format!("badge/version-{version}-blue");
    assert!(
        readme.contains(&badge),
        "the README badge does not name version {version}: bump it with the version in Cargo.toml"
    );
}

/// The book is the Pages site of the repository, at the address that GitHub gives to a public
/// repository. A reader with no login opens it (#65).
#[test]
fn the_address_of_the_book_is_the_public_pages_site_of_the_repository() {
    let repository = env!("CARGO_PKG_REPOSITORY");
    let path = repository
        .strip_prefix("https://github.com/")
        .expect("the repository is on GitHub");
    let (owner, name) = path
        .split_once('/')
        .expect("the address names an owner and a repository");
    assert_eq!(
        strata::BOOK_URL,
        format!("https://{owner}.github.io/{name}/")
    );
}

/// GitHub gives the Pages site of a private repository an address on a host of its own. Only a
/// member of the organization opens it. No tracked file names that host (#65). The text of the host
/// is in two parts, so that this file does not name it.
#[test]
fn no_tracked_file_names_the_host_of_a_private_pages_site() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let host = concat!("pages", ".github.io");
    let faults = tracked_files_whose_text(root, &[], |text| text.contains(host));
    assert!(
        faults.is_empty(),
        "these files name {host}; give the address of strata::BOOK_URL:\n{}",
        faults.join("\n")
    );
}

/// A reader outside the organization installs a release with one `curl` command, and with no token
/// and no `gh` (#65). The README and the page "Install" give the same command.
#[test]
fn the_readme_and_the_book_give_one_install_command_with_curl_and_no_token() {
    let readme = common::code_blocks(&common::page_section("README.md", "## Install"), "bash");
    let book = common::code_blocks(
        &common::page_section(&book_file(INSTALL_PAGE), "## One command"),
        "bash",
    );
    assert_eq!(readme.first(), book.first(), "the README and install.md");
    let block = readme.first().expect("the README gives the command");
    let command = one_line(&block.replace("\\\n", " "));
    let download = format!(
        "curl -fsSL {}/releases/latest/download/install-strata.sh | bash -s --",
        env!("CARGO_PKG_REPOSITORY")
    );
    assert!(command.starts_with(&download), "{command}");
    for word in ["gh ", "TOKEN", "token"] {
        assert!(!command.contains(word), "{command} names {word:?}");
    }
}

/// A package of strata carries the sources, the license, and the README, and not the book, the
/// examples, or the tests. crates.io keeps each version that it takes, so the list is a test (#65).
#[test]
fn the_package_of_strata_carries_the_sources_the_license_and_the_readme_and_no_other_folder() {
    let o = std::process::Command::new(env!("CARGO"))
        .args([
            "package",
            "--list",
            "--allow-dirty",
            "--offline",
            "-p",
            env!("CARGO_PKG_NAME"),
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output_locked()
        .unwrap();
    assert!(o.status.success(), "{}", common::text(&o.stderr));
    let listed = common::text(&o.stdout);
    let files: BTreeSet<&str> = listed.lines().collect();
    for wanted in [
        "Cargo.toml",
        "Cargo.lock",
        "LICENSE",
        "README.md",
        "src/main.rs",
    ] {
        assert!(
            files.contains(wanted),
            "the package has no {wanted}:\n{listed}"
        );
    }
    let cargo = [
        "Cargo.toml",
        "Cargo.toml.orig",
        "Cargo.lock",
        ".cargo_vcs_info.json",
    ];
    let other: Vec<&&str> = files
        .iter()
        .filter(|f| {
            !f.starts_with("src/") && !cargo.contains(f) && !["LICENSE", "README.md"].contains(f)
        })
        .collect();
    assert!(other.is_empty(), "the package carries {other:?}");
}

/// The manifest of each package of a binary that a release ships beside `strata`.
const OTHER_BINARY_MANIFESTS: [&str; 2] = [
    "crates/strata-preflight/Cargo.toml",
    "crates/strata-tui/Cargo.toml",
];

/// A release ships `strata`, `strata-preflight`, and `strata-tui` together, and the book says that
/// `strata-preflight --version` is the version of `strata`. Each of the two other crates has its
/// own manifest, so it can drift: `just version` rewrites it only while it names the same version.
#[test]
fn the_crates_of_the_other_binaries_of_a_release_have_the_version_of_strata() {
    let strata = version_of("Cargo.toml");
    for manifest in OTHER_BINARY_MANIFESTS {
        let version = version_of(manifest);
        assert_eq!(
            version, strata,
            "{manifest} is {version} and Cargo.toml is {strata}: a release keeps them equal"
        );
    }
}

/// The pages that the navigation links to, in its order, each as a path from the book.
fn navigation_pages() -> Vec<String> {
    let summary = read(&docs().join(SUMMARY_PAGE));
    let mut pages = Vec::new();
    let mut rest = summary.as_str();
    while let Some(at) = rest.find("](./") {
        rest = &rest[at + "](./".len()..];
        let Some(end) = rest.find(')') else { break };
        pages.push(rest[..end].to_string());
        rest = &rest[end..];
    }
    assert!(
        pages.len() > 40,
        "only {} pages in the navigation; the parsing broke",
        pages.len()
    );
    pages
}

#[test]
fn every_page_the_navigation_names_exists() {
    for page in navigation_pages() {
        assert!(
            docs().join(&page).is_file(),
            "{SUMMARY_PAGE} names ./{page}, which is not a file"
        );
    }
}

/// True when the first line of `text` is a title: one `#`, a space, and a text.
fn starts_with_a_title(text: &str) -> bool {
    text.lines()
        .next()
        .and_then(|line| line.strip_prefix("# "))
        .is_some_and(|title| !title.trim().is_empty())
}

#[test]
fn a_page_starts_with_a_title_only_when_its_first_line_is_one_mark_a_space_and_a_text() {
    assert!(starts_with_a_title(
        "# Palette API requests\n\nStrata reads.\n"
    ));
    for text in [
        " `compare` reads it. |# Palette API requests\n",
        "Strata reads.\n# Palette API requests\n",
        "## Palette API requests\n",
        "#Palette API requests\n",
        "# \n",
        "",
    ] {
        assert!(!starts_with_a_title(text), "{text:?}");
    }
}

/// Each page of the navigation starts with its title. A sentence for a row of [`PALETTE_API_PAGE`]
/// went in front of its title, and the page showed no title. No check found it. No page has a
/// reason to start in another way.
#[test]
fn each_page_of_the_navigation_starts_with_its_title() {
    let faults: Vec<String> = navigation_pages()
        .into_iter()
        .filter(|page| !starts_with_a_title(&read(&docs().join(page))))
        .map(|page| format!("{page}: the first line is not its `# ` title"))
        .collect();
    assert_no_faults(&faults);
}

/// `strata schema` grew the kind `packs`, and the two hand-written tables that list the kinds did
/// not. One of them sits above the generated help that names it.
#[test]
fn the_kind_tables_list_every_kind_the_help_names() {
    let kinds = schema_kinds();
    assert!(kinds.len() > 5, "only {} kinds parsed", kinds.len());

    for (page, cell) in [(SCHEMA_PAGE, "| `{}` |"), (DOCUMENTS_PAGE, "| `{}` |")] {
        let text = read(&docs().join(page));
        for kind in &kinds {
            if *kind == Template::Candidate.as_str() && page == DOCUMENTS_PAGE {
                continue; // the candidate file has no schema id, so that table omits it
            }
            let row = cell.replace("{}", kind);
            assert!(
                text.contains(&row),
                "{page} does not list the schema kind {kind}"
            );
        }
    }
}

/// The text of `reference/errors.md` that names `route`. The table of its codes follows the first
/// place that holds this text.
fn route_anchor(route: ValidateRoute) -> &'static str {
    match route {
        ValidateRoute::ClusterPacks => "`POST /v1/spectroclusters/{uid}/validate/packs`",
        ValidateRoute::ProfilePacks => "`POST /v1/clusterprofiles/validate/packs`",
        ValidateRoute::ProfileName => "`GET /v1/clusterprofiles/validate/name`",
        ValidateRoute::ProfileImport => "`POST /v1/clusterprofiles/import/validate`",
        ValidateRoute::ClusterCreate => "`POST /v1/spectroclusters/{cloudType}/validate`",
    }
}

/// The codes of the first table of codes after `anchor`, sorted: the first cell of each row,
/// without its backticks. A code that the table holds two times is two entries.
fn codes_after(text: &str, anchor: &str) -> Vec<String> {
    let at = text
        .find(anchor)
        .unwrap_or_else(|| panic!("errors.md does not name {anchor}"));
    let mut codes = first_cells(&text[at..], "| Code |");
    codes.sort();
    codes
}

/// `codes.rs` keeps the codes of each validate route, and `errors.md` copies them by hand. A code
/// added to one place and not to the other is a wrong answer in the book.
#[test]
fn the_code_table_of_each_validate_route_in_the_book_holds_the_codes_of_the_route() {
    let errors = read(&docs().join(ERRORS_PAGE));
    for route in ValidateRoute::ALL {
        let mut kept: Vec<String> = route.refusal_codes().map(str::to_string).collect();
        kept.sort();
        let book = codes_after(&errors, route_anchor(route));
        assert!(
            !book.is_empty(),
            "{route:?}: errors.md has no table of codes"
        );
        assert_eq!(
            book, kept,
            "{route:?}: the table in errors.md and ValidateRoute::refusal_codes differ"
        );
    }
}

/// `behind` and `compare --validate` name each refusal of a move before the update: a check of
/// strata, or the answer of a validate route. The table of `errors.md` lists the code of each
/// refusal of the update, as `codes.rs` holds it.
#[test]
fn the_book_lists_each_refusal_of_the_update_that_strata_names_first() {
    let errors = read(&docs().join(ERRORS_PAGE));
    let book = codes_after(&errors, "## Refusals of the update that strata names first");
    let mut kept = [
        CLUSTER_UPDATE_FAILURE_CODE,
        INVALID_VARIABLE_CODE,
        K8S_UPGRADE_NOT_SUPPORTED_CODE,
    ];
    kept.sort_unstable();
    assert_eq!(book, kept);
}

/// Four pages and two doc comments state the minor step of Kubernetes. Each block says that no
/// validate route checks it, and names the update, the `PUT` of a draft, and the publish. Each
/// block of a page links to the checks of an update (#1029). No block says "these two checks",
/// because a reader can take the words to mean the two rules (#1063).
#[test]
fn the_blocks_of_the_minor_step_name_the_update_the_put_of_a_draft_and_the_publish() {
    let link = "profiles.md#the-checks-of-an-update)";
    let mut blocks = Vec::new();
    for (page, anchor) in [
        (BOUNDARY_PAGE, "No validate route checks the minor step"),
        (BEHIND_CASES_PAGE, "no validate route checks the minor step"),
        (
            COMPARE_CASES_PAGE,
            "No validate route checks the minor step",
        ),
        (
            BEHIND_USE_CASE_PAGE,
            "no validate route checks the minor step",
        ),
    ] {
        let found = block(&read(&docs().join(page)), anchor);
        assert!(
            found.contains(link),
            "{page}: the block lacks {link}: {found}"
        );
        blocks.push((page, found));
    }
    let update = "src/model/update.rs";
    for anchor in [
        "No validate route checks either rule",
        "It checks two rules that no validate route checks",
    ] {
        blocks.push((update, comment(update, anchor)));
    }
    for (place, found) in blocks {
        for words in ["only at the update", "these two checks"] {
            assert!(
                !found.contains(words),
                "{place}: the block says {words:?}: {found}"
            );
        }
        for words in [
            "at the update",
            "at the `PUT` of a draft and at the publish",
            "a profile version that a cluster runs",
        ] {
            assert!(
                found.contains(words),
                "{place}: the block lacks {words:?}: {found}"
            );
        }
    }
}

/// The fields that release 0.18.0 added to a record, with no new schema id. A reader of an older
/// record must know the release, and what a field that is absent or null means.
const RELEASE_0_18_0_FIELDS: &[&str] = &[
    "pendingRepave",
    "rbacs",
    "namespaces",
    "resources",
    "rbac",
    "updateWorkerPoolsInParallel",
    "controlPlaneHealthCheckTimeout",
    "clusterMetaAttribute",
    "applySetting",
    "agentUpgrades",
    "cloudType",
    "invalid",
    "invalidReason",
    "masked",
    "installOrder",
    "containerRegistryUid",
];

/// The page of the compatibility rules named the release of Wave 4 as "after 0.17.0". It also did
/// not name most of the fields of that wave. A reader who holds an older record cannot tell a field
/// that Palette did not give from a field that the release did not write.
#[test]
fn compatibility_names_release_0_18_0_and_what_each_absent_field_of_wave_4_means() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let table = section(&page, "### The fields of release 0.18.0");
    let rows: Vec<&str> = table.lines().filter(|l| l.starts_with('|')).collect();
    for field in RELEASE_0_18_0_FIELDS {
        let name = format!("`{field}`");
        assert!(
            rows.iter().any(|row| row.contains(&name)),
            "the table of release 0.18.0 in compatibility.md has no row for {name}"
        );
    }

    let flat = one_line(&page);
    assert!(
        flat.contains("`repavePending` joined `source.cluster` in 0.18.0"),
        "compatibility.md does not name the release that added repavePending"
    );
    assert!(
        flat.contains("One root changed in 0.18.0"),
        "compatibility.md does not name the release that changed the root of an app profile"
    );
    assert!(
        !flat.contains("after 0.17.0"),
        "compatibility.md names the release before 0.18.0 in place of 0.18.0"
    );
}

/// The heading of the section of `release` in the compatibility page, such as "0.25.0".
fn release_heading(release: &str) -> String {
    format!("## Release {release}: changes that need action")
}

/// The section of `release` in the compatibility page, such as "0.25.0", with each run of white
/// space as one space.
fn release_section(page: &str, release: &str) -> String {
    one_line(section(page, &release_heading(release)))
}

/// The compatibility page `page` has the sections of release `newer` and of release `older`, and
/// `newer` comes first.
fn assert_release_above(page: &str, newer: &str, older: &str) {
    let at = |release: &str| {
        page.find(&format!("\n{}\n", release_heading(release)))
            .unwrap_or_else(|| panic!("the page has no section for release {release}"))
    };
    assert!(
        at(newer) < at(older),
        "release {newer} comes above release {older}"
    );
}

/// The changes of Wave 11 were in a few paragraphs. The page had no section that tells a
/// reader of the release notes what to do. The section sits above the one of release 0.24.0, and
/// the section of the Rust library links to both.
#[test]
fn compatibility_has_a_section_for_release_0_25_0_above_release_0_24_0_and_links_to_both() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    assert_release_above(&page, "0.25.0", "0.24.0");

    let rust_library = section(&page, "## The Rust library");
    for anchor in [
        "(#release-0250-changes-that-need-action)",
        "(#release-0240-changes-that-need-action)",
    ] {
        assert!(
            rust_library.contains(anchor),
            "the section of the Rust library lacks {anchor}"
        );
    }

    let release = section(&page, "## Release 0.25.0: changes that need action");
    for heading in [
        "### For a user of the command line or of a document\n",
        "### For a user of the CI drop-ins\n",
        "### For a user of the library of strata\n",
        "### For a user of the library of strata-preflight\n",
    ] {
        assert!(release.contains(heading), "the section lacks {heading:?}");
    }
}

/// Each reusable workflow that installs strata runs the action of `cosign` and checks the
/// signature. A caller whose organization limits the actions, or whose runner is not on GitHub,
/// failed at that step. The page had no word of it. The section names each workflow, the
/// action to allow, and the `strata-version` that has the option which the workflows give.
#[test]
fn the_section_of_release_0_25_0_names_each_workflow_that_checks_the_signature_and_what_a_caller_does()
 {
    let checking: Vec<String> = common::workflow_files()
        .into_iter()
        // `observer-image.yml` is for `release.yml` alone. It signs an image and installs for no caller.
        .filter(|file| file != "observer-image.yml")
        .filter(|file| {
            let text = common::workflow_text(file);
            text.contains("workflow_call:") && text.contains("sigstore/cosign-installer@")
        })
        .collect();
    assert_eq!(
        checking, INSTALLING_WORKFLOWS,
        "a reusable workflow runs cosign, and the list of the tests lacks it"
    );

    let release = release_section(&read(&docs().join(COMPATIBILITY_PAGE)), "0.25.0");
    for file in INSTALLING_WORKFLOWS {
        assert!(
            release.contains(&format!("`{file}`")),
            "the section of release 0.25.0 does not name {file}"
        );
    }
    for needle in [
        "installs `cosign` with the action `sigstore/cosign-installer`",
        "runs the `install-strata.sh` of the tag in `strata-version`, with `--require-signature`",
        "`cosign verify-blob`",
        "must permit `sigstore/cosign-installer`",
        "`retire-gate.yml` also runs `actions/checkout`",
        "permit `actions/checkout` too",
        "reach github.com",
        "**`strata-version` must be v0.25.0 or later.**",
        "so the job stops with `unknown option`",
        "It exits `2` and installs nothing.",
    ] {
        assert!(
            release.contains(needle),
            "the section of release 0.25.0 lacks {needle:?}"
        );
    }
}

/// The values that the generated help of `strata <command>` lists for one argument or option.
/// The line of that argument or option starts with `name`, such as `<KIND>` or `--allow `.
///
/// The values are on that line, or on the next line. When the help of one option is too wide, clap
/// puts the help of each option on the line after its name.
fn possible_values(command: &str, name: &str) -> Vec<String> {
    let help = repo_file(&output_file(&format!("help-{command}")));
    let lines: Vec<&str> = help.lines().collect();
    lines
        .iter()
        .position(|line| line.trim_start().starts_with(name))
        .and_then(|at| {
            lines[at..lines.len().min(at + 2)]
                .iter()
                .find_map(|line| line.split("[possible values: ").nth(1))
        })
        .and_then(|rest| rest.split(']').next())
        .unwrap_or_else(|| panic!("the help of {command} lists no values of {name:?}"))
        .split(", ")
        .map(str::to_string)
        .collect()
}

/// The kinds that `strata schema` takes, from its generated help.
fn schema_kinds() -> Vec<String> {
    possible_values("schema", "<KIND>")
}

/// The rename of the two read errors reached `strata-diff/1` and `strata-verify-summary/1`, which
/// carry the record of a cluster too. The page named only the record. A document that strata
/// only writes has no older place to read. So the page names each one, with the id rule that
/// allows the move.
#[test]
fn the_page_names_each_document_that_carries_the_record_of_a_cluster_with_the_rename_of_its_errors()
{
    let mut carrying = Vec::new();
    for kind in schema_kinds() {
        let document = schema(&kind);
        let cluster = &document["$defs"]["ClusterSource"]["properties"];
        if !cluster.is_object() {
            continue;
        }
        assert!(cluster["errors"].is_object(), "{kind}: no errors");
        for older in ["updatesPendingError", "pendingRepaveError"] {
            assert!(cluster.get(older).is_none(), "{kind} still has {older}");
        }
        carrying.push(
            document["properties"]["schema"]["const"]
                .as_str()
                .unwrap_or_else(|| panic!("{kind} has no id"))
                .to_string(),
        );
    }
    for id in [
        "strata-snapshot/1",
        "strata-diff/1",
        "strata-verify-summary/1",
    ] {
        assert!(
            carrying.iter().any(|c| c == id),
            "{id} has no cluster: {carrying:?}"
        );
    }

    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let release = release_section(&page, "0.25.0");
    let documents = one_line(section(&page, "## The documents"));
    for id in &carrying {
        assert!(
            release.contains(&format!("`{id}`")),
            "the section of release 0.25.0 does not name {id}"
        );
        assert!(
            documents.contains(&format!("`{id}`")),
            "the rules of the ids do not name {id}"
        );
    }
    for needle in [
        "One exception is a field outside the root that only says why another field is absent.",
        "It can move with no new id.",
        "Releases 0.8.0 to 0.24.0 wrote `updatesPendingError`",
        "Strata only writes these two documents",
    ] {
        assert!(documents.contains(needle), "the rules lack {needle:?}");
    }
    assert!(
        !documents.contains("Release 0.24.0 wrote"),
        "only release 0.24.0 is named as the writer of the older fields"
    );
}

/// The page of the fan-out showed the installer with no word of the signature check. A reader who
/// copies the command then installs a binary that nothing proved.
#[test]
fn publish_fan_out_runs_the_installer_with_the_signature_check_and_says_what_it_checks() {
    let page = read(&docs().join(PUBLISH_FAN_OUT_PAGE));
    let commands: Vec<&str> = page
        .lines()
        .filter(|l| l.contains("install-strata.sh") && !l.starts_with('#'))
        .collect();
    assert!(
        !commands.is_empty(),
        "publish-fan-out.md has no install-strata.sh command"
    );
    for command in commands {
        assert!(
            command.contains("--require-signature"),
            "publish-fan-out.md runs the installer with no --require-signature: {command}"
        );
    }

    let flat = one_line(&page);
    assert!(
        flat.contains("signed `SHA256SUMS`"),
        "publish-fan-out.md does not say that the installer checks the signature of SHA256SUMS"
    );
    assert!(
        flat.contains("(../install.md#check-the-signature)"),
        "publish-fan-out.md does not link to the identity that the signature must have"
    );
}

/// Each variable of the GitLab preflight job has its description on `gitlab.md`, and no other page
/// lists them. Two pages that list them need two changes for one default. A page can name one
/// variable to explain a behavior, and then it links to `gitlab.md`.
#[test]
fn the_variables_of_the_gitlab_preflight_job_are_described_on_gitlab_md_and_listed_nowhere_else() {
    let drop_in = gitlab_drop_in();
    let names: Vec<&str> = drop_in["variables"]
        .as_mapping()
        .unwrap()
        .keys()
        .filter_map(|k| k.as_str())
        .filter(|k| k.starts_with("STRATA_PREFLIGHT_"))
        .collect();
    assert!(names.len() >= 17, "the drop-in sets {names:?}");

    // the table abbreviates a run of names: `STRATA_PREFLIGHT_CLOUD`, `_TIER`, `_RECORDS`
    let gitlab = read(&docs().join(GITLAB_PAGE));
    let table = section(&gitlab, "## The variables");
    for name in &names {
        let short = format!("`{}`", name.trim_start_matches("STRATA_PREFLIGHT"));
        assert!(
            table.contains(name) || table.contains(&short),
            "the table of gitlab.md does not describe {name}"
        );
    }

    // the generated output holds what strata prints, and live-runs.md holds the checks of the lab
    for page in walk(&docs()) {
        if page.extension().is_none_or(|e| e != "md")
            || page.starts_with(output_folder())
            || page.ends_with(GITLAB_PAGE)
            || page.ends_with(LIVE_RUNS_PAGE)
        {
            continue;
        }
        let text = read(&page);
        // a list can write the prefix once, and then each name as `CLOUD`
        let named = names
            .iter()
            .filter(|n| {
                let bare = format!("`{}`", n.trim_start_matches("STRATA_PREFLIGHT_"));
                text.contains(**n) || text.contains(&bare)
            })
            .count();
        assert!(
            named <= 2,
            "{} names {named} variables of the preflight job: link to gitlab.md in place of a list",
            page.display()
        );
    }
    let preflight = read(&docs().join(PREFLIGHT_PIPELINE_PAGE));
    assert!(preflight.contains("(./gitlab.md#the-variables)"));
}

/// The use case gave the fix for a team and omitted two steps of the workflow: the report as a
/// comment, and the watch. A reader who follows the use case then builds the old job.
#[test]
fn stop_a_build_shows_the_comment_and_the_watch_of_the_workflow() {
    let page = read(&docs().join(STOP_A_BUILD_PAGE));
    let runs = section(&page, "## Where this runs");
    let flat = one_line(runs);
    for needle in [
        "`preflight-comment.yml`, or `pr-comment.sh --preflight` on another host, posts the report as a comment",
        "(../automation/preflight.md#the-report-as-a-comment)",
        "In the workflow, give the input `watch`",
        "(../automation/preflight.md#the-watch-in-the-workflow)",
    ] {
        assert!(flat.contains(needle), "stop-a-build.md lacks {needle:?}");
    }
    let preflight = read(&docs().join(PREFLIGHT_PIPELINE_PAGE));
    for heading in [
        "### The report as a comment",
        "### The watch in the workflow",
    ] {
        assert!(
            preflight.contains(heading),
            "preflight.md has no {heading:?}"
        );
    }
}

// ---- the style review of Wave 11 -------------------------------------------------------------

/// The length of the mark of a list item at the start of `line`: `- `, `* `, or a number and `. `.
/// It is 0 when `line` starts no item.
fn list_marker(line: &str) -> usize {
    if line.starts_with("- ") || line.starts_with("* ") {
        return 2;
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && line[digits..].starts_with(". ") {
        return digits + 2;
    }
    0
}

/// The blocks of `text`: each paragraph, each list item without its nested items, and each table
/// row. A heading and a fenced block are no block. A block is one line, without the mark of the
/// list.
fn blocks_of(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    let mut fenced = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            out.extend(current.take());
            fenced = !fenced;
            continue;
        }
        let ends_block = line.is_empty() || line.starts_with('#') || line.starts_with('|');
        let marker = list_marker(line);
        if fenced || ends_block || marker > 0 {
            out.extend(current.take());
        }
        if fenced || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('|') {
            out.push(line.to_string());
            continue;
        }
        let line = line[marker..].trim_start_matches('>').trim();
        if line.starts_with("{{#") {
            continue;
        }
        match current.as_mut() {
            Some(text) => {
                text.push(' ');
                text.push_str(line);
            }
            None => current = Some(line.to_string()),
        }
    }
    out.extend(current);
    out
}

/// The block of `text` that holds `anchor`. It is the first block of [`blocks_of`] with the text.
fn block(text: &str, anchor: &str) -> String {
    blocks_of(text)
        .into_iter()
        .find(|block| block.contains(anchor))
        .unwrap_or_else(|| panic!("no block holds {anchor:?}"))
}

/// The most words in a sentence of a procedure. "The style rules" of `documentation.md` give it.
const MOST_WORDS_IN_A_PROCEDURE: usize = 20;

/// The most sentences in a paragraph, a list item, or a table cell.
const MOST_SENTENCES: usize = 6;

/// The faults of the block `block`, which `place` holds. A sentence of more than `MOST_WORDS` words
/// is a fault. A block that is no table row and has more than `MOST_SENTENCES` sentences is one too.
fn block_faults(place: &str, block: &str) -> Vec<String> {
    let found = block_sentences(block);
    let mut faults = word_faults(place, &found, MOST_WORDS);
    if !block.starts_with('|') && found.len() > MOST_SENTENCES {
        faults.push(format!("{place}: {} sentences: {block}", found.len()));
    }
    faults
}

/// The faults of the text `text`, which `place` holds: a sentence of more than `MOST_WORDS` words.
fn sentence_faults(place: &str, text: &str) -> Vec<String> {
    word_faults(place, &sentences(text), MOST_WORDS)
}

/// Stop the test when `faults` has an entry. The message has each fault on a line of its own.
fn assert_no_faults(faults: &[String]) {
    assert!(
        faults.is_empty(),
        "{} faults:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// Stop the test when a comment that `comments` names has a sentence of more than `MOST_WORDS`
/// words. Each entry is a file and the start of a comment in it.
fn assert_comments_keep_to_the_limit(comments: &[(&str, &str)]) {
    let faults: Vec<String> = comments
        .iter()
        .flat_map(|(file, anchor)| sentence_faults(file, &comment(file, anchor)))
        .collect();
    assert_no_faults(&faults);
}

#[test]
fn the_faults_of_a_block_name_a_sentence_over_the_limit_and_a_block_over_the_most_sentences() {
    let at_limit = format!("{}.", vec!["word"; MOST_WORDS].join(" "));
    let over = format!("{}.", vec!["word"; MOST_WORDS + 1].join(" "));
    assert!(block_faults("page.md", &at_limit).is_empty());
    let faults = block_faults("page.md", &over);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(
        faults[0].starts_with(&format!(
            "page.md: {} words in a sentence of {MOST_WORDS} at most: ",
            MOST_WORDS + 1
        )),
        "{faults:?}"
    );

    let many = ["A short one."; MOST_SENTENCES + 1].join(" ");
    assert_eq!(block_faults("page.md", &many).len(), 1);
    assert!(
        block_faults("page.md", &format!("| {many} |")).is_empty(),
        "a table row has no limit of sentences"
    );

    let procedure = word_faults("page.md", &sentences(&at_limit), MOST_WORDS_IN_A_PROCEDURE);
    assert_eq!(procedure.len(), 1, "a procedure has a shorter limit");
}

/// The style review of Wave 11 found sentences over the limits of "The style rules". The pages
/// are in `docs/src/`, and the other files are in the repository. A procedure has 20 words at most,
/// and a description has 25.
#[test]
fn the_sentences_that_the_style_review_of_wave_11_named_keep_to_the_limits() {
    let sentences_to_check = [
        (
            PREFLIGHT_PIPELINE_PAGE,
            "checks the signature of `SHA256SUMS`, installs the binaries of the release,",
            MOST_WORDS,
        ),
        (
            PREFLIGHT_PIPELINE_PAGE,
            "markdown to the job summary",
            MOST_WORDS,
        ),
        (
            PREFLIGHT_PIPELINE_PAGE,
            "reads one variable for each input",
            MOST_WORDS,
        ),
        (BUILD_TEST_PAGE, "names it. For each option", MOST_WORDS),
        (
            DOCUMENTS_PAGE,
            "`actorType` and `action`, as Palette",
            MOST_WORDS,
        ),
        (
            GITLAB_PAGE,
            "downloads one release. When `cosign` 3 or later is on the",
            MOST_WORDS,
        ),
        (
            GITLAB_PAGE,
            "To require the check, install",
            MOST_WORDS_IN_A_PROCEDURE,
        ),
        (
            PR_COMMENTS_PAGE,
            "The workflow installs the release binary",
            MOST_WORDS,
        ),
        (LIVE_RUNS_PAGE, "makes a checkout of the caller", MOST_WORDS),
        (
            LIVE_RUNS_PAGE,
            "#419: with `CLUSTER`, the record of the cluster",
            MOST_WORDS,
        ),
        (
            LIVE_RUNS_PAGE,
            "#158: `verify-report.sh --who` puts",
            MOST_WORDS,
        ),
        (LIBRARY_PAGE, "`with_palette` adds the profiles", MOST_WORDS),
        (
            EDITED_IN_PLACE_PAGE,
            "Then the issue also lists each write",
            MOST_WORDS_IN_A_PROCEDURE,
        ),
        (
            NO_DIGEST_PAGE,
            "Then give `--allow-no-digest`",
            MOST_WORDS_IN_A_PROCEDURE,
        ),
        (
            NO_DIGEST_PAGE,
            "Give `--allow no-digest` to",
            MOST_WORDS_IN_A_PROCEDURE,
        ),
    ];
    for (page, anchor, limit) in sentences_to_check {
        let text = read(&docs().join(page));
        let found = sentences(&block(&text, anchor));
        let sentence = found
            .iter()
            .find(|s| s.contains(anchor.split(". ").last().unwrap()))
            .unwrap_or_else(|| panic!("{page}: no sentence holds {anchor:?}"));
        assert_no_faults(&word_faults(page, std::slice::from_ref(sentence), limit));
    }

    // the cells of the table of the drop-ins: one short sentence for each trigger
    let table = repo_file("examples/ci/README.md");
    for row in ["| `github/strata.yml` |", "| `gitlab/strata.yml` |"] {
        assert_no_faults(&sentence_faults(
            "examples/ci/README.md",
            &block(&table, row),
        ));
    }
}

/// The style review of Wave 11 found paragraphs and list items over six sentences. A nested list
/// item counts as a block of its own.
#[test]
fn the_blocks_that_the_style_review_of_wave_11_named_have_six_sentences_or_fewer() {
    let blocks = [
        (
            COMPATIBILITY_PAGE,
            "After 0.24.0, a record of a cluster holds why",
        ),
        (
            COMPATIBILITY_PAGE,
            "A script that reads `updatesPendingError`",
        ),
        (
            COMPATIBILITY_PAGE,
            "After 0.24.0, the schema states the shape",
        ),
        (COMPATIBILITY_PAGE, "One case differs."),
        (
            COMPATIBILITY_PAGE,
            "Strata does not read a record that holds `name: null`",
        ),
        (COMPATIBILITY_PAGE, "A field can also become absent"),
        (COMPATIBILITY_PAGE, "In 0.7.0 `source.consumers`"),
        (DOCUMENTS_PAGE, "`tiers`: each tier that the record carries"),
        (DOCUMENTS_PAGE, "`who`, only with `--who`"),
        (DOCUMENTS_PAGE, "Each changed value is a leaf"),
        (DOCUMENTS_PAGE, "`segments` is the path as a list"),
        (DOCUMENTS_PAGE, "`consumers[]`: `kind`"),
        (DOCUMENTS_PAGE, "`ref`, `name`, `uid`, `state`"),
        (BUILD_TEST_PAGE, "Each reusable workflow in"),
        (NO_DIGEST_PAGE, "Where a pack has none"),
    ];
    for (page, anchor) in blocks {
        let found = sentences(&block(&read(&docs().join(page)), anchor)).len();
        assert!(
            found <= MOST_SENTENCES,
            "{page}: {found} sentences in the block of {anchor:?}"
        );
    }
}

/// The mark of the line comments of the file at `path`, as [`marks_of`] gives it.
fn line_mark(path: &str) -> Option<&'static str> {
    marks_of(path).and_then(|marks| marks.line)
}

/// The comment blocks of a file of the repository, with the mark that [`line_mark`] gives.
fn comments_of(file: &str) -> Vec<String> {
    let mark = line_mark(file).unwrap_or_else(|| panic!("{file} has no line comments"));
    comment_blocks(&repo_file(file), mark)
}

/// The comment of a file of the repository that holds `anchor`.
fn comment(file: &str, anchor: &str) -> String {
    comments_of(file)
        .into_iter()
        .find(|block| block.contains(anchor))
        .unwrap_or_else(|| panic!("{file}: no comment holds {anchor:?}"))
}

/// The style review of Wave 11 found comments in the Rust files with a sentence over the limit of
/// 25 words for a description.
#[test]
fn the_rust_comments_that_the_style_review_of_wave_11_named_keep_to_25_words() {
    let comments = [
        (
            "src/snapshot/cluster.rs",
            "The two fields of a record of strata 0.24 and before",
        ),
        (
            "src/snapshot/cluster.rs",
            "The parts of the cluster in `raw` that strata could not read",
        ),
        ("src/snapshot/pack.rs", "The schema of [`Pack::params`]"),
        (
            "src/snapshot/variable.rs",
            "The variable that strata keeps of `v`",
        ),
        (
            "xtask/src/chapters/repave.rs",
            "the table says repave for a new Kubernetes version",
        ),
        (
            "tests/ci_scripts.rs",
            "The options of a tool that a wrapper neither sets",
        ),
        (
            "tests/ci_scripts.rs",
            "A script passes to its command the options",
        ),
        (
            "tests/ci_scripts.rs",
            "the stand-in runs the real comparison without the option",
        ),
        (
            "tests/ci_scripts.rs",
            "a pull request with a comparison comment and no preflight",
        ),
        (
            "tests/cli.rs",
            "a value that Palette has today in one of these fields",
        ),
        (
            "tests/cli.rs",
            "True when the name of a property is the name of a time field",
        ),
        (
            "tests/live_scripts.rs",
            "`strata behind --json` gives `report`",
        ),
        (
            "tests/live_scripts.rs",
            "the stage edits the add-on through the API",
        ),
        ("tests/workflows.rs", "`act` is not in every container"),
        (
            "tests/workflows.rs",
            "GitHub fails a call from a caller that grants less",
        ),
        (
            "tests/workflows.rs",
            "The comment takes the report from the artifact",
        ),
        ("tests/docs.rs", "The block of `text` that holds"),
        ("tests/common/sentences.rs", "The sentences of `block`."),
        (
            "tests/docs.rs",
            "The comment of a file of the repository that holds",
        ),
    ];
    assert_comments_keep_to_the_limit(&comments);
}

/// The review of Wave 11 named phrasal verbs and "would" for a fact. Each file below held one.
#[test]
fn the_phrasal_verbs_and_the_would_of_the_wave_11_review_are_gone() {
    let install = book_file(INSTALL_PAGE);
    let install_cases = book_file(common::INSTALL_CASES_PAGE);
    let build_test = book_file(BUILD_TEST_PAGE);
    let live_runs = book_file(LIVE_RUNS_PAGE);
    let phrases = [
        (install.as_str(), "and goes on"),
        (install_cases.as_str(), "and goes on"),
        (build_test.as_str(), "leave it out"),
        (live_runs.as_str(), "turns the markdown report"),
        (live_runs.as_str(), "checks out the caller"),
        ("examples/ci/README.md", "turn it on"),
        (GITHUB_DROP_IN, "turn on the comment"),
        (GITHUB_DROP_IN, "to turn it on"),
        ("examples/live/loop.sh", "turns the markdown report"),
        ("examples/library-preflight/src/main.rs", "program would"),
        ("scripts/ci/pr-comment.sh", "goes on with the table"),
        ("tests/workflows.rs", "they would run two times"),
    ];
    for (file, phrase) in phrases {
        assert!(
            !repo_file(file).contains(phrase),
            "{file} still holds {phrase:?}"
        );
    }
}

// ---- the style sweep of Wave 12 ----------------------------------------------------------------

/// The pages that Wave 8 touched. The style review of Wave 8 found sentences of more than 25
/// words and blocks of more than six sentences in them. A More cases page holds text that a
/// command page of the list held before (#1157).
const WAVE_8_PAGES: [&str; 38] = [
    DRIFT_ISSUES_PAGE,
    GATES_PAGE,
    GITLAB_PAGE,
    LIBRARY_PAGE,
    MERGE_GATE_PAGE,
    PR_COMMENTS_PAGE,
    PREFLIGHT_PIPELINE_PAGE,
    BEHIND_PAGE,
    BEHIND_CASES_PAGE,
    CONSUMERS_PAGE,
    CONSUMERS_CASES_PAGE,
    PACKS_PAGE,
    PACKS_CASES_PAGE,
    SAME_RELEASE_PAGE,
    SAME_RELEASE_CASES_PAGE,
    SNAPSHOT_PAGE,
    SNAPSHOT_CLUSTER_PAGE,
    SNAPSHOT_PROFILE_VERSION_PAGE,
    SNAPSHOT_CASES_PAGE,
    VERIFY_PAGE,
    VERIFY_CASES_PAGE,
    BUILD_TEST_PAGE,
    CHANGES_PAGE,
    CODE_PAGE,
    DOCUMENTATION_PAGE,
    LIVE_RUNS_PAGE,
    INSTALL_PAGE,
    common::INSTALL_CASES_PAGE,
    PALETTE_PACKS_PAGE,
    PALETTE_PROFILES_PAGE,
    CANDIDATE_FILE_PAGE,
    COMPATIBILITY_PAGE,
    DOCUMENTS_PAGE,
    ERRORS_PAGE,
    FORMATS_PAGE,
    PALETTE_API_PAGE,
    REFS_PAGE,
    PUBLISH_FAN_OUT_PAGE,
];

/// A description has 25 words at most, and a paragraph, a list item, or a table row has six
/// sentences at most.
#[test]
fn the_pages_that_wave_8_touched_keep_to_25_words_and_six_sentences() {
    let mut faults = Vec::new();
    for page in WAVE_8_PAGES {
        for block in blocks_of(&read(&docs().join(page))) {
            faults.extend(block_faults(page, &block));
        }
    }
    assert_no_faults(&faults);
}

/// The Rust comments that the style review of Wave 8 named: the crate doc and the comments of the
/// types of `same_release.rs`. Each sentence has 25 words at most.
#[test]
fn the_rust_comments_that_the_style_review_of_wave_8_named_keep_to_25_words() {
    let comments = [
        ("src/lib.rs", "Strata records, compares, and verifies"),
        ("src/lib.rs", "A profile is a stack of layers"),
        ("src/lib.rs", "A snapshot is the record of one published"),
        ("src/ops/same_release.rs", "The roots differ only by the"),
        ("src/ops/same_release.rs", "The key of each pack whose only"),
        (
            "src/ops/same_release.rs",
            "The differences between the records",
        ),
        (
            "src/ops/same_release.rs",
            "such a pair is `unknown-upstream`",
        ),
    ];
    assert_comments_keep_to_the_limit(&comments);
}

/// The legend of a pair status is plain words for a reader without the book. Each sentence has 25
/// words at most. No sentence is a fragment after a semicolon.
#[test]
fn the_legend_of_a_pair_status_keeps_to_25_words_and_has_no_semicolon() {
    let legend = strata::closed_set::legend::legend::<strata::ops::PairStatus>();
    assert!(!legend.is_empty());
    for (status, text) in legend {
        assert!(!text.contains(';'), "{status}: {text}");
        assert_no_faults(&sentence_faults(&status, &text));
    }
}

/// Each phrase in `text` where "leave", "leaves", "left", or "leaving" has "out" within the next
/// four words in the same sentence.
fn leave_out_phrases(text: &str) -> Vec<String> {
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| !matches!(*w, "//" | "///" | "//!" | "#" | "*" | "-" | "|"))
        .collect();
    let bare = |w: &str| {
        w.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let mut found = Vec::new();
    for (at, word) in words.iter().enumerate() {
        if !matches!(bare(word).as_str(), "leave" | "leaves" | "left" | "leaving") {
            continue;
        }
        for offset in 1..=4 {
            let Some(next) = words.get(at + offset) else {
                break;
            };
            if bare(next) == "out" {
                found.push(words[at..=at + offset].join(" "));
                break;
            }
            if next.ends_with(['.', ';', ':', '?', '!']) {
                break;
            }
        }
    }
    found
}

/// The folders and the files that the scan for "leave out" reads, from the root of the repository.
const LEAVE_OUT_SCAN: [&str; 15] = [
    "benches",
    "crates",
    "deploy",
    BOOK_FOLDER,
    "examples",
    "fuzz",
    "scripts",
    "src",
    "tests",
    "xtask",
    ".github",
    "README.md",
    "CONTRIBUTING.md",
    "CLAUDE.md",
    "justfile",
];

/// The files under `paths` that Git tracks in the tree of `root`, or each tracked file when `paths`
/// is empty. A file that Git ignores is not one of them. A run of the live example writes such
/// files to `examples/live/runs`, and they hold the text of a cluster, not the text of the
/// repository. The option `safe.directory` lets Git read a tree that another user owns.
fn tracked_files(root: &Path, paths: &[&str]) -> Vec<PathBuf> {
    let mut args = vec!["-c", "safe.directory=*", "ls-files", "-z", "--"];
    args.extend(paths);
    let listing = common::git(root, &args).stdout;
    String::from_utf8(listing)
        .expect("Git lists paths in UTF-8")
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(|path| root.join(path))
        .collect()
}

/// The path in the repository of each file of [`tracked_files`] whose text `matches`. A file that
/// is not text, such as an image, does not match.
fn tracked_files_whose_text(
    root: &Path,
    paths: &[&str],
    matches: impl Fn(&str) -> bool,
) -> Vec<String> {
    tracked_files(root, paths)
        .into_iter()
        .filter(|file| std::fs::read_to_string(file).is_ok_and(|text| matches(&text)))
        .map(|file| {
            file.strip_prefix(root)
                .unwrap_or(&file)
                .display()
                .to_string()
        })
        .collect()
}

/// Each phrase "leave out" in the tracked files of the tree of `root`, with the path of its file. The
/// scan skips `tests/docs.rs`, which holds the phrase in its own test data. It skips the packs of
/// `examples/packs/` too, which are the text of other projects.
fn leave_out_faults(root: &Path) -> Vec<String> {
    let mut faults = Vec::new();
    for file in tracked_files(root, &LEAVE_OUT_SCAN) {
        let path = file.strip_prefix(root).unwrap_or(&file).to_string_lossy();
        if path == "tests/docs.rs" || path.starts_with("examples/packs/") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        faults.extend(
            leave_out_phrases(&text)
                .into_iter()
                .map(|phrase| format!("{path}: {phrase}")),
        );
    }
    faults
}

/// The house word for "leave out" is "omit". A phrasal verb is not STE, and one word for one thing
/// keeps the text clear. This file holds the phrase in its own test data, so the scan skips it.
#[test]
fn no_file_of_the_tree_uses_the_phrasal_verb_leave_out() {
    let faults = leave_out_faults(Path::new(env!("CARGO_MANIFEST_DIR")));
    assert!(
        faults.is_empty(),
        "write \"omit\" for \"leave out\":\n{}",
        faults.join("\n")
    );
}

/// The scan reads the files that Git tracks, and no other. A live window writes `examples/live/runs`,
/// which Git ignores, and the output of a run can hold the phrase. The test makes a tree with one
/// tracked file, one untracked file, and one ignored file that holds the phrase. Only the tracked
/// file is a fault.
#[test]
fn the_scan_for_leave_out_reads_the_tracked_files_and_not_the_runs_of_the_live_example() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    common::init_repo(root);
    let write = |path: &str, text: &str| {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write(".gitignore", "examples/live/runs/\n");
    write("examples/live/run.sh", "# Leave out the tracked file.\n");
    write("examples/live/runs/2026/steps.log", "Leave out the run.\n");
    write("examples/live/clean.sh", "# Omit the file.\n");
    common::git(
        root,
        &[
            "add",
            ".gitignore",
            "examples/live/run.sh",
            "examples/live/clean.sh",
        ],
    );
    write(&book_file("untracked.md"), "Leave out the new page.\n");

    let tracked: Vec<String> = tracked_files(root, &LEAVE_OUT_SCAN)
        .iter()
        .map(|p| p.strip_prefix(root).unwrap().display().to_string())
        .collect();
    assert_eq!(tracked, ["examples/live/clean.sh", "examples/live/run.sh"]);
    assert_eq!(
        leave_out_faults(root),
        ["examples/live/run.sh: Leave out"],
        "the tracked file is a fault, and the ignored and the untracked file are not"
    );
}

/// The checks that the live window of Wave 16 ran have their result in the book: draft.sh,
/// projects.sh, scope.sh, loop.sh, and stage 4 of export.sh. A row that says "no result yet" for one
/// of them tells a reader that nobody ran the check. `download-limit` is not in the list: #815
/// sends its two downloads at once, and no live window ran that form.
#[test]
fn the_rows_of_the_checks_that_the_wave_16_live_window_ran_state_a_result() {
    let page = read(&docs().join(LIVE_RUNS_PAGE));
    rows_with_a_result(
        &page,
        &[
            "| `route-names` |",
            "| `copy-create` |",
            "| `record-a`, `record-a-project` |",
            "| `record-b`, `record-b-project` |",
            "| `verify-both` |",
            "| `same-release`, `same-release-projects` |",
            "| `same-release-line` |",
            "| `compare-projects` |",
            "| `records-same` |",
            "| `copy-delete` |",
            "| `same-release-renumber` |",
            "| `cluster-plain` |",
            "| `ask-repave-plain`, `ask-repave-plain-says` |",
            "| `preflight-job`, `preflight-job-says` |",
            "| `preflight-job-key`, `preflight-job-key-says` |",
            "| `other-project-read` |",
            "| `versions-tenant`, `versions-project` |",
            "| `behind-profile`, `behind-profile-names` |",
            "| `download-<name>` |",
            "| `download-layout-<name>` |",
            "| `download-archive-<name>` |",
            "| `download-no-archive` |",
            "| `download-accepts-json`, ",
            "| `cidr-overlap`, `cidr-overlap-says` |",
            "| `cidr-overlap-body` |",
            "| `cidr-overlap-status`, `cidr-overlap-code` |",
            "| `download-chart-reason` |",
            "| `download-limit` |",
            "| `behind-carrier` |",
            "| `behind-profile-move`, `compare-profile-move`, `behind-profile-move-says` |",
            "| `no-pull-secret` |",
            "| `registry-no-login` |",
            "| `sync-no-login` |",
            "| `chart-no-login` |",
            "| `registry-gone` |",
        ],
    );
}

/// The checks of public.sh ran after the repository and its packages became public (#65, #483). A
/// row that says "no result yet" for one of them tells a reader that nobody ran the check.
#[test]
fn the_rows_of_the_checks_of_public_sh_state_a_result() {
    let page = read(&docs().join(LIVE_RUNS_PAGE));
    let public = section(&page, "## public.sh");
    rows_with_a_result(
        public,
        &[
            "| `book-opens` |",
            "| `install-no-token`, `install-runs` |",
            "| `gitlab-install-no-token` |",
            "| `image-no-login`, `chart-no-login` |",
            "| `repository-public` |",
            "| `advisory-form` |",
        ],
    );
}

/// The checks that the live window of Wave 11 ran have their result in the book. A row that says
/// "no result yet" for one of them tells a reader that nobody ran the check.
#[test]
fn the_rows_of_the_checks_that_the_wave_11_live_window_ran_state_a_result() {
    let page = read(&docs().join(LIVE_RUNS_PAGE));
    rows_with_a_result(
        &page,
        &[
            "| `ask-repave-comment`",
            "| `preflight-comment`",
            "| `preflight-key-pair`",
            "| `nightly-who`",
            "| `bump-cluster-same`",
            "| `bump-cluster-asked`",
            "| `bump-cluster-refused`",
            "| `cluster-route-doc`",
            "| `validate`",
        ],
    );

    // stage 6 needs a cluster two minor versions behind, and a baseline check needs the same
    let packs = section(&page, "## validate-packs.sh");
    for needle in ["-var k8s_version=1.35.8", "TF_VAR_k8s_version=1.35.8"] {
        assert!(
            packs.contains(needle),
            "the section of validate-packs.sh does not give {needle}"
        );
    }
}

/// A rule that waits for a call of the route says why (#409). A rule that a live run showed the
/// route answers waits no more. The lab has cloud accounts of AWS and GCP only, so the cases of the
/// other clouds have no result. A case of AWS that no live window ran yet says so (#816).
#[test]
fn a_rule_that_waits_for_the_route_says_why_and_a_rule_that_the_route_answers_does_not_wait() {
    let page = read(&docs().join(PREFLIGHT_RULES_PAGE));
    let answers = section(&page, "### The checks that the route answers");
    let waits = section(&page, "### The checks that wait for a call of the route");
    let gaps = section(&page, "### The gaps that preflight fills");
    assert!(answers.contains("| `eks-ami-type` |"), "{answers}");
    for (name, table) in [("waits", waits), ("gaps", gaps)] {
        assert!(
            !table.contains("`eks-ami-type`"),
            "the rule eks-ami-type left the catalog, and the table {name} names it"
        );
    }
    let rows = table_rows(waits, "|");
    assert!(!rows.is_empty(), "{waits}");
    for row in rows {
        assert!(
            row.len() == 3 && !row[2].is_empty(),
            "the rule {} waits with no reason: {row:?}",
            row[0]
        );
    }

    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    let route = section(&runs, "## validate-route.sh");
    for row in route
        .lines()
        .filter(|l| l.starts_with('|') && !has_a_result(l))
    {
        assert!(
            ["the lab has no cloud account of", "no live window ran"]
                .iter()
                .any(|reason| row.contains(reason)),
            "a case with no result gives no reason: {row}"
        );
    }
    let row = rows_with_a_result(route, &["| `eks-ami-type-al2`"])[0];
    for needle in ["UnsupportedAmiType", "IsValidValue"] {
        assert!(row.contains(needle), "{row}");
    }
}

// ---- the everyday loop -------------------------------------------------------------------------

/// The text of `docs/src/loop.md`, and of `docs/src/walkthrough.md`, which holds each step of it.
fn the_loop() -> String {
    read(&docs().join(LOOP_PAGE)) + &read(&docs().join(WALKTHROUGH_PAGE))
}

/// The words that start the command of a person: the commands of strata and the scripts of
/// `scripts/ci/`.
fn command_words() -> Vec<String> {
    let mut words = common::command_names();
    words.extend(
        std::fs::read_dir(script("ci"))
            .expect("scripts/ci exists")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned()),
    );
    words
}

/// Whether `text` shows a command to a person: a code span that starts with a command of strata,
/// a script, or an option.
fn names_a_command(text: &str, names: &[String]) -> bool {
    code_spans(text).iter().any(|span| {
        let first = span.split_whitespace().next().unwrap_or_default();
        first.starts_with('-') || first == "strata" || names.iter().any(|n| n == first)
    })
}

/// A newcomer reads this page first. It opens with the reason for strata. Then it answers three
/// questions, in order: when to use strata, how to start, and what a day holds. A diagram of the
/// loop stands between the first two (#1157).
#[test]
fn the_everyday_loop_gives_the_reason_then_when_to_use_strata_how_to_start_and_a_day() {
    let page = read(&docs().join(LOOP_PAGE));
    let first = blocks_of(&page).into_iter().next().unwrap_or_default();
    assert!(
        first.contains("its content can still change, and its name and number stay the same."),
        "the page does not open with the reason: {first}"
    );
    assert_eq!(
        headings(&page, 2),
        [
            "## When to use strata",
            "## The loop",
            "## Start from nothing",
            "## A day of work",
            "## See all of it"
        ]
    );
    // the jobs of the file that a team copies, in the order of the page
    let start = section(&page, "## Start from nothing");
    for job in [
        "`comment`",
        "`verify`",
        "`gate`",
        "`promote-gate`",
        "`retire-gate`",
        "`upstream`",
        "`preflight`",
    ] {
        assert!(start.contains(job), "the page does not name the job {job}");
        let name = job.trim_matches('`');
        assert!(
            repo_file(GITHUB_DROP_IN).contains(&format!("\n  {name}:\n")),
            "the file that a team copies has no job {name}"
        );
    }
}

#[test]
fn a_day_of_work_gives_each_step_what_you_do_what_strata_tells_you_and_where_it_runs() {
    let text = the_loop();
    let part = section(&text, "## Each step at a glance");
    let header = part
        .lines()
        .find(|l| l.starts_with('|'))
        .expect("the section has a table");
    assert_eq!(
        header, "| You do this | Strata tells you | Where it runs |",
        "the table of the day has three columns"
    );

    let names = command_words();
    let rows = table_rows(part, "|");
    assert_eq!(rows.len(), 11, "the table of the day has eleven steps");
    for row in rows {
        assert_eq!(row.len(), 3, "a row has three cells: {row:?}");
        for cell in &row {
            assert!(!cell.is_empty(), "a cell is empty in {row:?}");
        }
        for cell in &row[..2] {
            assert!(
                !names_a_command(cell, &names) && !cell.contains(".sh"),
                "the cell {cell:?} names a command"
            );
        }
    }
}

#[test]
fn the_chart_of_the_everyday_loop_has_a_lane_for_you_the_pipeline_and_the_night_and_no_box_names_a_command()
 {
    let text = the_loop();
    let part = section(&text, "## Each step at a glance");
    let chart = common::code_blocks(part, "mermaid")
        .into_iter()
        .next()
        .expect("the part has a chart");
    let names = command_words();

    let mut lanes: Vec<(String, Vec<String>)> = Vec::new();
    let mut nodes = BTreeSet::new();
    let mut edges = Vec::new();
    for line in chart.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("subgraph ") {
            let title = rest.split('"').nth(1).expect("a lane has a title");
            lanes.push((title.to_string(), Vec::new()));
        } else if line.contains("-->") {
            edges.extend(line.split("-->").map(|id| id.trim().to_string()));
        } else if let Some((id, label)) = line.split_once("[\"") {
            let (_, boxes) = lanes.last_mut().expect("a box is inside a lane");
            boxes.push(label.trim_end_matches("\"]").to_string());
            nodes.insert(id.to_string());
        }
    }

    let titles: Vec<&str> = lanes.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(
        titles,
        ["You, in a pull request", "Your pipeline", "Each night"]
    );
    for (title, boxes) in &lanes {
        assert!(!boxes.is_empty(), "the lane {title:?} has no box");
        for label in boxes {
            assert!(
                !names_a_command(label, &names) && !label.contains(".sh") && !label.contains('`'),
                "the box {label:?} names a command"
            );
        }
    }
    for id in edges {
        assert!(
            nodes.contains(&id),
            "an arrow starts or ends at {id:?}, which is no box"
        );
    }
}

/// The table of today became "The jobs and their commands", for the person who writes the
/// pipeline. It keeps each command and each page that the table had. Since #1157, the page of the
/// jobs of the loop holds it, so each link starts from `automation/`.
#[test]
fn the_jobs_and_their_commands_keep_each_command_and_each_link_of_the_table_of_today() {
    let text = read(&docs().join(JOBS_PAGE));
    let part = section(&text, "## The jobs and their commands");
    let header = part
        .lines()
        .find(|l| l.starts_with('|'))
        .expect("the section has a table");
    assert_eq!(header, "| When | Who | The question | What runs | Page |");
    assert_eq!(
        table_rows(part, "|").len(),
        13,
        "the table has thirteen jobs"
    );

    let spans = code_spans(part);
    for command in [
        "snapshot --from-candidate --validate",
        "merge-gate.sh",
        "compare cluster:<name> <version> --repave",
        "pr-comment.sh --repave",
        "pr-comment.sh --preflight",
        "verify-report.sh",
        "snapshot filter:<name> --dir --prune",
        "upstream-report.sh",
        "list --pack",
        "consumers",
        "same-release",
        "verify --who",
        "report --link",
    ] {
        assert!(
            spans.iter().any(|s| s.starts_with(command)),
            "the table does not show `{command}`"
        );
    }
    for link in [
        "(../use-cases/review.md)",
        "(./merge-gate.md)",
        "(../commands/compare/validate.md)",
        "(../use-cases/promote.md)",
        "(./drift-issues.md)",
        "(../use-cases/fleet.md)",
        "(./upstream-issues.md)",
        "(../use-cases/find-a-pack.md)",
        "(../use-cases/retire.md)",
    ] {
        assert!(part.contains(link), "the table does not link {link}");
    }
    for page in [COMPARE_REPAVE_PAGE, STOP_A_BUILD_PAGE, UNKNOWN_VALUE_PAGE] {
        let link = format!("(../{page})");
        assert!(part.contains(&link), "the table does not link {link}");
    }
}

/// The heading "Who runs what, and when" became two sections. `just docs-check` fails a link to a
/// heading that a page does not have. So this test needs only the headings and the two new links.
/// Since #1157, the page of the jobs of the loop holds the second section.
#[test]
fn the_everyday_loop_has_the_two_new_sections_and_the_quick_start_and_the_commands_link_them() {
    let text = the_loop();
    let jobs = read(&docs().join(JOBS_PAGE));
    for (page, heading) in [
        (&text, "\n## A day of work\n"),
        (&jobs, "\n## The jobs and their commands\n"),
    ] {
        assert!(
            page.contains(heading),
            "the loop has no heading {heading:?}"
        );
    }
    assert!(
        !text.contains("## Who runs what, and when"),
        "loop.md still has the old heading"
    );

    for (page, link) in [
        (QUICKSTART_PAGE, LOOP_PAGE.to_string()),
        (
            COMMANDS_PAGE,
            format!("{JOBS_PAGE}#the-jobs-and-their-commands"),
        ),
    ] {
        assert!(
            read(&docs().join(page)).contains(&link),
            "{page} does not link {link}"
        );
    }
}

// ---- the first three parts ---------------------------------------------------------------------

/// The heading of `SUMMARY.md` that starts the part after the first three: the introduction,
/// Getting started, and Commands. A new reader reads those three parts first.
const FIRST_PARTS_END: &str = "# Use cases";

/// The most sentences at the start of a page of the first three parts.
const MOST_START_SENTENCES: usize = 3;

/// The pages of the first three parts, in the order of `SUMMARY.md`.
fn first_parts() -> Vec<String> {
    let summary = read(&docs().join(SUMMARY_PAGE));
    let (head, _) = summary
        .split_once(&format!("\n{FIRST_PARTS_END}\n"))
        .unwrap_or_else(|| panic!("{SUMMARY_PAGE} has no part {FIRST_PARTS_END:?}"));
    let pages: Vec<String> = head
        .split("](./")
        .skip(1)
        .filter_map(|rest| rest.split_once(')'))
        .map(|(page, _)| page.to_string())
        .collect();
    assert!(
        pages.len() > 30,
        "the parse of {SUMMARY_PAGE} broke: {pages:?}"
    );
    pages
}

/// What a reader meets on a page, in order, for the rules of the first three parts.
#[derive(Debug, PartialEq)]
enum Piece {
    /// A heading, with its level and its line.
    Heading(usize, String),
    /// A table row, a diagram, or the line of an HTML tag, such as a callout: no prose.
    Frame,
    /// A paragraph on one line, and whether it is in the callout of a playground demo.
    Prose { text: String, callout: bool },
    /// A list item or a quote, on one line.
    List(String),
    /// A run of fenced blocks with only blank lines between them, such as a command and its
    /// output.
    Example,
}

/// The pieces of the markdown `page`, in order.
fn pieces(page: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    // the text of the paragraph or of the list item that the next line can continue
    let mut open: Option<(String, bool)> = None;
    let mut callout = false;
    let end = |open: &mut Option<(String, bool)>, out: &mut Vec<Piece>, callout: bool| {
        out.extend(open.take().map(|(text, list)| match list {
            true => Piece::List(text),
            false => Piece::Prose { text, callout },
        }));
    };
    for part in parts(page) {
        let line = match part {
            Part::Block(info) => {
                end(&mut open, &mut out, callout);
                if info == "mermaid" {
                    out.push(Piece::Frame);
                } else if out.last() != Some(&Piece::Example) {
                    out.push(Piece::Example);
                }
                continue;
            }
            Part::Text(line) => line.trim(),
        };
        let marks = line.len() - line.trim_start_matches('#').len();
        if line.is_empty() {
            end(&mut open, &mut out, callout);
        } else if marks > 0 && line[marks..].starts_with(' ') {
            end(&mut open, &mut out, callout);
            out.push(Piece::Heading(marks, line.to_string()));
        } else if line.starts_with('|') || line.starts_with('<') {
            end(&mut open, &mut out, callout);
            callout = match line {
                "</div>" => false,
                _ => callout || line.starts_with("<div class=\"playground-demo\""),
            };
            out.push(Piece::Frame);
        } else if list_marker(line) > 0 || line.starts_with('>') {
            end(&mut open, &mut out, callout);
            open = Some((line.to_string(), true));
        } else if let Some((text, _)) = open.as_mut() {
            text.push(' ');
            text.push_str(line);
        } else {
            open = Some((line.to_string(), false));
        }
    }
    end(&mut open, &mut out, callout);
    out
}

/// The sentences of a piece of prose, or none.
fn prose_sentences(piece: &Piece) -> usize {
    match piece {
        Piece::Prose { text, .. } | Piece::List(text) => sentences(text).len(),
        _ => 0,
    }
}

/// The faults of the page `page`, which `name` names, against the rules of the first three parts.
/// The start is the prose after the title, up to the first heading or example, without a callout.
fn first_part_faults(name: &str, page: &str) -> Vec<String> {
    let pieces = pieces(page);
    let mut bad = Vec::new();
    let start: usize = pieces
        .iter()
        .skip_while(|p| !matches!(p, Piece::Heading(1, _)))
        .skip(1)
        .take_while(|p| !matches!(p, Piece::Heading(..) | Piece::Example))
        .filter(|p| !matches!(p, Piece::Prose { callout: true, .. }))
        .map(prose_sentences)
        .sum();
    if start > MOST_START_SENTENCES {
        bad.push(format!(
            "{name}: the start has {start} sentences, and {MOST_START_SENTENCES} at most"
        ));
    }
    let mut heading = "the start";
    let mut count = 0;
    let mut last: Option<usize> = None;
    for (at, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Heading(_, line) => {
                heading = line;
                count = 0;
            }
            Piece::Example => {
                count += 1;
                let place = format!("{name}, {heading}, example {count}");
                let lead = at.checked_sub(1).map(|i| &pieces[i]);
                if !matches!(lead, Some(p @ Piece::Prose { .. }) if prose_sentences(p) == 1) {
                    bad.push(format!("{place}: no one sentence before it: {lead:?}"));
                }
                let between = last.map_or(0, |from| {
                    pieces[from + 1..at]
                        .iter()
                        .filter(|p| matches!(p, Piece::Prose { .. } | Piece::List(_)))
                        .count()
                });
                if between > 1 {
                    bad.push(format!(
                        "{place}: {} paragraphs stand between it and the output before it",
                        between - 1
                    ));
                }
                last = Some(at);
            }
            _ => {}
        }
    }
    bad
}

#[test]
fn the_rules_of_the_first_three_parts_find_a_long_start_a_long_lead_and_a_paragraph_between_two_outputs()
 {
    let good = "# T\n\nIt does one thing.\n\n<div class=\"playground-demo\">\n\nServe it.\nIt costs \
                nothing.\n\n</div>\n\n## A\n\nLook at the line:\n\n```bash\nstrata x\n```\n\n\
                ```text\nout\n```\n\n| a | b |\n| --- | --- |\n\n```mermaid\nflowchart LR\n```\n\n\
                The next one, with `a. b` in it:\n\n```text\nout\n```\n";
    assert_eq!(first_part_faults("good", good), Vec::<String>::new());

    let bad = "# T\n\nOne. Two.\nThree. Four.\n\n```text\nout\n```\n\nIt shows this. Then \
               this.\n\n```text\nout\n```\n\n## B\n\nA paragraph.\n\n- a list\n\nThe last \
               one:\n\n```text\nout\n```\n";
    let faults = first_part_faults("bad", bad);
    assert_eq!(faults.len(), 4, "{faults:#?}");
    assert!(
        faults[0].starts_with("bad: the start has 4 sentences"),
        "{faults:#?}"
    );
    assert!(
        faults[1].starts_with("bad, # T, example 1: no one sentence"),
        "{faults:#?}"
    );
    assert!(
        faults[2].starts_with("bad, # T, example 2: no one sentence"),
        "{faults:#?}"
    );
    assert!(
        faults[3].starts_with("bad, ## B, example 1: 2 paragraphs stand between"),
        "{faults:#?}"
    );
}

/// A new reader reads the first three parts first (#1157). Each page of them starts with what it
/// gives in three sentences or fewer. One sentence comes before each example, and no other
/// paragraph stands between two outputs. "A page of the first three parts" of `documentation.md`
/// gives the rules.
#[test]
fn each_page_of_the_first_three_parts_starts_short_and_gives_one_sentence_before_each_example() {
    let faults: Vec<String> = first_parts()
        .iter()
        .flat_map(|page| first_part_faults(page, &read(&docs().join(page))))
        .collect();
    assert_no_faults(&faults);
}

/// A page that explains a flow, a set of steps, or parts that connect shows a diagram (#1157).
#[test]
fn the_loop_the_walkthrough_the_boundary_and_the_impact_levels_each_have_a_diagram() {
    for page in [LOOP_PAGE, WALKTHROUGH_PAGE, BOUNDARY_PAGE, IMPACT_PAGE] {
        assert!(
            !common::code_blocks(&read(&docs().join(page)), "mermaid").is_empty(),
            "{page} has no diagram"
        );
    }
}

// ---- the text review at the end of Wave 12 -----------------------------------------------------

/// The blocks of the book that the review at the end of Wave 12 found over the limits. A sentence
/// has the limit of its entry, and a block has six sentences at most.
#[test]
fn the_blocks_that_the_review_at_the_end_of_wave_12_named_keep_to_the_limits() {
    let blocks = [
        (
            PREFLIGHT_CASES_PAGE,
            "A file with a program that cannot run",
            MOST_WORDS,
        ),
        (
            PREFLIGHT_WATCH_PAGE,
            "`--watch cluster:UID` reads",
            MOST_WORDS,
        ),
        (
            PREFLIGHT_CASES_PAGE,
            "At each reading, `--verbose` prints",
            MOST_WORDS,
        ),
        (
            PREFLIGHT_WATCH_PAGE,
            "To see a watch on a real build",
            MOST_WORDS,
        ),
        (
            PREFLIGHT_INTERNALS_PAGE,
            "A run sends each request one time",
            MOST_WORDS,
        ),
        (
            PREFLIGHT_INTERNALS_PAGE,
            "So `palette-validate`",
            MOST_WORDS,
        ),
        (HASHES_PAGE, "The JSON is also YAML", MOST_WORDS),
        (HASHES_PAGE, "These are DEL", MOST_WORDS),
        (
            DOCUMENTATION_PAGE,
            "Find the chapter of the page",
            MOST_WORDS_IN_A_PROCEDURE,
        ),
        (
            REFS_PAGE,
            "`snapshot --raw-dir` takes a profile or a cluster",
            MOST_WORDS,
        ),
    ];
    for (page, anchor, limit) in blocks {
        let found = sentences(&block(&read(&docs().join(page)), anchor));
        assert!(
            found.len() <= MOST_SENTENCES,
            "{page}: {} sentences in the block of {anchor:?}",
            found.len()
        );
        assert_no_faults(&word_faults(page, &found, limit));
    }
}

/// The phrasal verbs that the review at the end of Wave 12 named in the book. Each file below held
/// one, and a line break can fall inside the phrase.
#[test]
fn the_phrasal_verbs_of_the_review_at_the_end_of_wave_12_are_gone_from_the_book() {
    for (page, phrase) in [
        (PREFLIGHT_WATCH_PAGE, "turns them off"),
        (REFS_PAGE, "read back"),
    ] {
        assert!(
            !one_line(&read(&docs().join(page))).contains(phrase),
            "{page} still holds {phrase:?}"
        );
    }
}

/// A user copies the drop-ins of the CI systems, so their comments are user text. The review at the
/// end of Wave 12 named three comments that are over the limit. The comment about the access to a
/// private repository is gone (#65). Each sentence of the other two has 25 words at most.
#[test]
fn the_comments_of_the_ci_drop_ins_that_the_review_named_keep_to_25_words() {
    let comments = [
        (GITHUB_DROP_IN, "needed to read Palette"),
        (GITLAB_DROP_IN, "needed to read Palette"),
    ];
    assert_comments_keep_to_the_limit(&comments);
}

/// Each place that says which version `@latest` picks says that a pre-release is not the pick.
#[test]
fn each_place_that_says_what_latest_picks_says_that_a_pre_release_is_not_the_pick() {
    for (page, phrase) in [
        (PACK_VERSIONS_PAGE, "`pack:<name>@latest` takes"),
        (PACK_VERSIONS_PAGE, "For `@latest`, strata takes"),
        (COMMANDS_PAGE, "| The highest version of a name"),
        (REFS_PAGE, "| `<name>@latest` |"),
        (REFS_PAGE, "| `pack:<name>@latest` |"),
    ] {
        let found = block(&read(&docs().join(page)), phrase);
        assert!(
            found.contains("not a pre-release"),
            "{page}: the block of {phrase:?} does not say that a pre-release is not the pick: {found}"
        );
    }
}

/// A gate that fails does not wait, and the last cell of a row names a place, not a command.
#[test]
fn the_merge_step_of_a_day_of_work_says_that_the_gate_fails_and_each_step_names_a_place() {
    let text = the_loop();
    let part = section(&text, "## Each step at a glance");
    let names = command_words();
    for row in table_rows(part, "|") {
        let place = &row[2];
        assert!(
            !names.contains(place) && place != "preflight",
            "the place {place:?} is the name of a command"
        );
        if row[0] == "You merge" {
            assert!(
                row[1].contains("the gate fails") && !row[1].contains("waits"),
                "the merge step does not say that the gate fails: {}",
                row[1]
            );
        }
    }
}

/// The packages of the rustdoc builds of `just lint`, in the order of the recipe. They are the
/// list that a sentence gives: "`a`, `b`, and `c`".
fn rustdoc_packages() -> String {
    let mut packages: Vec<String> = Vec::new();
    for line in recipe("lint").iter().filter(|l| l.contains("cargo doc")) {
        let words: Vec<&str> = line.split_whitespace().collect();
        for pair in words.windows(2).filter(|pair| pair[0] == "-p") {
            if !packages.iter().any(|package| package == pair[1]) {
                packages.push(pair[1].to_string());
            }
        }
    }
    let (last, first) = packages.split_last().expect("the recipe builds a rustdoc");
    let first: Vec<String> = first.iter().map(|p| format!("`{p}`")).collect();
    format!("{}, and `{last}`", first.join(", "))
}

/// The book states what the code does. It states the rustdoc of `just lint`, the property of the
/// version order, and the save of the group values of a cluster.
#[test]
fn build_test_states_the_rustdoc_packages_the_version_order_and_the_save_of_a_cluster() {
    let page = one_line(&read(&docs().join(BUILD_TEST_PAGE)));
    let want = format!(
        "`just lint` builds the rustdoc of {} two times",
        rustdoc_packages()
    );
    assert!(page.contains(&want), "build-test.md lacks {want:?}");
    assert!(
        page.contains("| The version order is a total preorder. |")
            && page.contains("`properties::the_version_order_is_a_total_preorder`")
            && !page.contains("a total order"),
        "build-test.md does not call the version order a total preorder"
    );
    assert!(
        page.contains(
            "`RawCluster::save_dir` masks each password in the values of a cluster group"
        ) && !page.contains("The save of a cluster with `--raw-dir`"),
        "build-test.md does not name the function that masks the group values"
    );
}

/// The files of `tests/common/` that a package other than the root package includes with
/// `#[path]`. The path goes up to the root with one `../` for each level of the file.
fn files_of_tests_common_that_another_package_includes() -> BTreeSet<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    ["benches", "crates", "examples", "fuzz", "xtask"]
        .iter()
        .flat_map(|tree| walk(&root.join(tree)))
        .filter(|f| f.extension().is_some_and(|e| e == "rs"))
        .filter(|f| !f.components().any(|c| c.as_os_str() == "target"))
        .flat_map(|f| {
            read(&f)
                .lines()
                .filter_map(|line| {
                    let path = line
                        .trim()
                        .strip_prefix("#[path = \"")?
                        .strip_suffix("\"]")?;
                    let path = path.trim_start_matches("../");
                    Some(path.strip_prefix("tests/common/")?.to_string())
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The page of the rules of the Rust code and of the Go code.
const CODE_PAGE: &str = "development/code.md";

/// The page of the command `same-release`.
const SAME_RELEASE_PAGE: &str = "commands/same-release.md";

/// The page of the more cases of `strata same-release`.
const SAME_RELEASE_CASES_PAGE: &str = "reference/cases/same-release.md";

/// The page of the version rules of strata and of the changes of each release.
const COMPATIBILITY_PAGE: &str = "reference/compatibility.md";

/// The page of what Palette does with a cluster, a key, and a search.
const PALETTE_CLUSTERS_PAGE: &str = "internals/palette/clusters.md";

/// The page of what Palette does with a registry and a pack.
const PALETTE_PACKS_PAGE: &str = "internals/palette/packs.md";

/// The page of what no live run covers.
const PALETTE_LIMITS_PAGE: &str = "internals/palette/limits.md";

/// The page of what Palette does with a profile, its versions, and its variables.
const PALETTE_PROFILES_PAGE: &str = "internals/palette/profiles.md";

/// The command page of `strata list`.
const LIST_PAGE: &str = "commands/list.md";

/// The edge cases of `strata list`.
const LIST_CASES_PAGE: &str = "reference/cases/list.md";

/// The command page of `strata behind`.
const BEHIND_PAGE: &str = "commands/behind.md";

/// The edge cases of `strata behind`.
const BEHIND_CASES_PAGE: &str = "reference/cases/behind.md";

/// The use case of `strata behind`.
const BEHIND_USE_CASE_PAGE: &str = "use-cases/behind.md";

/// The page of the scope of strata and of its rules.
const BOUNDARY_PAGE: &str = "boundary.md";

/// The page of the observer of a set of clusters.
const OBSERVER_CLUSTERS_PAGE: &str = "automation/observer-clusters.md";

/// The command page of `strata report`.
const REPORT_PAGE: &str = "commands/report.md";

/// The page of the other cases of `strata report`, such as a line of the log that is not valid.
const REPORT_CASES_PAGE: &str = "reference/cases/report.md";

/// The page of the rule format of `strata-preflight`.
const PREFLIGHT_RULES_PAGE: &str = "reference/preflight-rules.md";

/// The page of the merge gate.
const MERGE_GATE_PAGE: &str = "automation/merge-gate.md";

/// The command page of `strata verify`.
const VERIFY_PAGE: &str = "commands/verify.md";

/// The page of the more cases of `strata verify`.
const VERIFY_CASES_PAGE: &str = "reference/cases/verify.md";

/// The use case of a publish that fans out to what pins it.
const PUBLISH_FAN_OUT_PAGE: &str = "use-cases/publish-fan-out.md";

/// The page of the JSON documents of strata.
const DOCUMENTS_PAGE: &str = "reference/documents.md";

/// The navigation of the book: each page, in the order of a reader.
const SUMMARY_PAGE: &str = "SUMMARY.md";

/// The page of the watch of `strata preflight`.
const PREFLIGHT_WATCH_PAGE: &str = "commands/preflight/watch.md";

/// The command page of `strata packs`.
const PACKS_PAGE: &str = "commands/packs.md";

/// The edge cases of `strata packs`.
const PACKS_CASES_PAGE: &str = "reference/cases/packs.md";

/// The page of the forms of a ref.
const REFS_PAGE: &str = "reference/refs.md";

/// The page of `strata preflight` in a pipeline.
const PREFLIGHT_PIPELINE_PAGE: &str = "automation/preflight.md";

/// The page of how `strata preflight` works.
const PREFLIGHT_INTERNALS_PAGE: &str = "internals/preflight.md";

/// The page of what Palette does with a question to a validate route.
const VALIDATE_ROUTES_PAGE: &str = "internals/palette/validate-routes.md";

/// The page of the static tier and the live tier of `strata preflight`.
const PREFLIGHT_TIERS_PAGE: &str = "commands/preflight/tiers.md";

/// The page of the other cases of `strata preflight`, such as the other ends of a watch.
const PREFLIGHT_CASES_PAGE: &str = "reference/cases/preflight.md";

/// The use case of a cluster that Palette cannot build.
const STOP_A_BUILD_PAGE: &str = "use-cases/stop-a-build.md";

/// The use case of a pack with no digest.
const NO_DIGEST_PAGE: &str = "use-cases/no-digest.md";

/// The page of the rules of the book.
const DOCUMENTATION_PAGE: &str = "development/documentation.md";

/// The page of the comments of strata on a pull request.
const PR_COMMENTS_PAGE: &str = "automation/pr-comments.md";

/// The use case of a value of Palette that strata does not know.
const UNKNOWN_VALUE_PAGE: &str = "use-cases/unknown-value.md";

/// The use case of a release that gets new version numbers.
const RENUMBER_PAGE: &str = "use-cases/renumber.md";

/// The use case of the changes between two pack versions.
const PACK_VERSIONS_PAGE: &str = "use-cases/pack-versions.md";

/// The list of the use cases, in the order that teaches the tool.
const USE_CASES_PAGE: &str = "use-cases/index.md";

/// The use case of a published version that a person edits in place.
const EDITED_IN_PLACE_PAGE: &str = "use-cases/edited-in-place.md";

/// The page of the formats of a report.
const FORMATS_PAGE: &str = "reference/formats.md";

/// The page of the quick start.
const QUICKSTART_PAGE: &str = "quickstart.md";

/// The page of the hashes and the root, the one page that names the tree behind the root.
const HASHES_PAGE: &str = "internals/hashes.md";

/// The page of a snapshot of a profile version or of a pack version.
const SNAPSHOT_PROFILE_VERSION_PAGE: &str = "commands/snapshot/profile-version.md";

/// The list of the commands.
const COMMANDS_PAGE: &str = "commands/index.md";

/// The page of the Rust library.
const LIBRARY_PAGE: &str = "automation/library.md";

/// The page of one change, from start to end.
const WALKTHROUGH_PAGE: &str = "walkthrough.md";

/// The page of the jobs of the loop. It holds the table of the jobs that the walkthrough held
/// before #1157.
const JOBS_PAGE: &str = "automation/jobs.md";

/// The use case of a team that pins each environment.
const FAN_OUT_PAGE: &str = "use-cases/fan-out.md";

/// The page of the settings of strata.
const SETTINGS_PAGE: &str = "reference/settings.md";

/// The page of the change flags and the impact table.
const IMPACT_PAGE: &str = "reference/impact.md";

/// The page of the candidate file.
const CANDIDATE_FILE_PAGE: &str = "reference/candidate-file.md";

/// The page of what Palette does with an edge host, a cluster group, and an app profile.
const PALETTE_OTHER_OBJECTS_PAGE: &str = "internals/palette/other-objects.md";

/// The page of `strata preflight` on one cluster, from start to end.
const PREFLIGHT_WALKTHROUGH_PAGE: &str = "development/preflight-walkthrough.md";

/// The page of a snapshot of a cluster.
const SNAPSHOT_CLUSTER_PAGE: &str = "commands/snapshot/cluster.md";

/// The command page of `strata snapshot`.
const SNAPSHOT_PAGE: &str = "commands/snapshot.md";

/// The page of the more cases of `strata snapshot`.
const SNAPSHOT_CASES_PAGE: &str = "reference/cases/snapshot.md";

/// The command page of `strata schema`.
const SCHEMA_PAGE: &str = "commands/schema.md";

/// The command page of `strata consumers`.
const CONSUMERS_PAGE: &str = "commands/consumers.md";

/// The page of the more cases of `strata consumers`.
const CONSUMERS_CASES_PAGE: &str = "reference/cases/consumers.md";

/// The page of a compare of two versions.
const COMPARE_VERSIONS_PAGE: &str = "commands/compare/versions.md";

/// The page of the question to Palette whether a change repaves.
const COMPARE_REPAVE_PAGE: &str = "commands/compare/repave.md";

/// The page of the other cases of `strata compare` and of its pages.
const COMPARE_CASES_PAGE: &str = "reference/cases/compare.md";

/// The page of the other cases of `strata candidate`.
const CANDIDATE_CASES_PAGE: &str = "reference/cases/candidate.md";

/// The page of the issues of the upstream versions.
const UPSTREAM_ISSUES_PAGE: &str = "automation/upstream-issues.md";

/// The page of the scripts and the exit codes.
const SCRIPTS_PAGE: &str = "automation/scripts.md";

/// The page of the promotion gate and the retire gate.
const GATES_PAGE: &str = "automation/gates.md";

/// The page of the drift issues.
const DRIFT_ISSUES_PAGE: &str = "automation/drift-issues.md";

/// A test names a page of the book with a const, from [`BOOK_FOLDER`], as "Tests" of `code.md`
/// says (#1120). So the move of a page changes one line of the tests. Each text in quotes of a file
/// of `tests/` that is the path of a page is on the line of a `const`.
#[test]
fn each_page_of_the_book_that_a_test_names_is_a_const() {
    let book = docs();
    let pages: BTreeSet<String> = walk(&book)
        .iter()
        .filter(|path| path.extension().is_some_and(|e| e == "md"))
        .map(|path| {
            path.strip_prefix(&book)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    assert!(pages.contains(CODE_PAGE), "{pages:?}");
    let mut found = Vec::new();
    for file in walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")) {
        if file.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        for (n, line) in read(&file).lines().enumerate() {
            let declares = line
                .trim_start()
                .trim_start_matches("pub ")
                .starts_with("const ");
            let named = line
                .split('"')
                .skip(1)
                .step_by(2)
                .any(|t| pages.contains(t));
            if named && !declares {
                found.push(format!("{}:{}: {line}", file.display(), n + 1));
            }
        }
    }
    assert!(found.is_empty(), "a page of the book as text: {found:#?}");
}

/// A helper of `tests/common/` that another package includes is in a file of its own. The rule of
/// "Tests" in `code.md` names each such file, and no other. The table "Where the code goes" of
/// `build-test.md` has a row for each. The verify of #711 and of #721 found a file that each page
/// left out.
#[test]
fn the_book_names_each_file_of_tests_common_that_another_package_includes() {
    let included = files_of_tests_common_that_another_package_includes();
    assert!(
        included.contains("git.rs") && included.contains("palette.rs"),
        "the scan finds the includes: {included:?}"
    );
    let code = one_line(&read(&docs().join(CODE_PAGE)));
    let rule = code
        .split(". ")
        .find(|s| s.ends_with(" have such users"))
        .expect("code.md names the files that other packages include");
    let named: BTreeSet<String> = code_spans(rule).into_iter().map(String::from).collect();
    assert_eq!(named, included, "the rule of Tests in code.md: {rule}");

    let page = read(&docs().join(BUILD_TEST_PAGE));
    let table = section(&page, "## Where the code goes");
    let rows = table_rows(table, "|");
    for file in &included {
        let cell = format!("`tests/common/{file}`");
        assert!(
            rows.iter().any(|row| row[0].contains(&cell)),
            "the table Where the code goes of build-test.md has no row of {cell}"
        );
    }
}

/// The names of the functions of `src/json.rs`, from the code before its tests.
fn functions_of_src_json() -> BTreeSet<String> {
    let source = repo_file("src/json.rs");
    let code = source.split("#[cfg(test)]").next().unwrap_or(&source);
    functions_at_top_level(code)
        .unwrap_or_else(|line| panic!("src/json.rs: the scan cannot read the line {line:?}"))
}

/// The names of the functions at the top level of the Rust code `code`. The error is the first
/// line with the word `fn` that the scan cannot read.
///
/// The scan reads each line that has no indent and is no comment. A head of a function can start
/// with a visibility, such as `pub(super)`, and the qualifiers `const`, `async`, `unsafe`, and
/// `extern` with its ABI.
fn functions_at_top_level(code: &str) -> Result<BTreeSet<String>, &str> {
    code.lines()
        .filter(|line| !line.starts_with(char::is_whitespace) && !line.starts_with("//"))
        .filter(|line| line.split(|c| !name_char(c)).any(|word| word == "fn"))
        .map(|line| function_name(line).map(String::from).ok_or(line))
        .collect()
}

/// The name of the function whose head is `line`, or `None` when `line` is no such head.
fn function_name(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace().skip_while(|word| before_fn(word));
    if words.next()? != "fn" {
        return None;
    }
    let name = words.next()?.split(|c| !name_char(c)).next()?;
    (!name.is_empty()).then_some(name)
}

/// True for a word before `fn` in the head of a function: a visibility, a qualifier, or the ABI
/// of `extern`, such as `"C"`.
fn before_fn(word: &str) -> bool {
    word == "pub"
        || (word.starts_with("pub(") && word.ends_with(')'))
        || ["const", "async", "unsafe", "extern"].contains(&word)
        || (word.len() > 1 && word.starts_with('"') && word.ends_with('"'))
}

/// The scan of the functions of `src/json.rs` finds a head with each visibility and with each
/// qualifier. It skips a comment and a method.
#[test]
fn the_scan_of_the_functions_of_src_json_finds_a_head_with_each_visibility_and_qualifier() {
    let code = "\
pub fn a() {}
pub(crate) fn b<'a>(v: &'a str) {}
pub(super) fn c() {}
const fn d() {}
pub(crate) const unsafe fn e() {}
async fn f() {}
pub extern \"C\" fn g() {}
fn h() {}
/// The comment of fn i.
impl X {
    fn method() {}
}
";
    let found = functions_at_top_level(code).expect("the scan reads each head");
    let names: Vec<&str> = found.iter().map(String::as_str).collect();
    assert_eq!(names, ["a", "b", "c", "d", "e", "f", "g", "h"]);
}

/// The scan of the functions of `src/json.rs` gives the first line with the word `fn` that it
/// cannot read. Two such lines are a head after an attribute and a const of a function type.
#[test]
fn the_scan_of_the_functions_of_src_json_gives_the_first_line_with_fn_that_it_cannot_read() {
    for line in ["#[inline] pub fn a() {}", "pub const A: fn() = a;"] {
        let code = format!("pub fn b() {{}}\n{line}\nfn c() {{}}\n");
        assert_eq!(functions_at_top_level(&code), Err(line));
    }
}

/// The rule of "Types and data" in `code.md` names each function of `src/json.rs`. Each name of
/// its list of the reads is a function of that file.
#[test]
fn the_rule_of_the_reads_in_code_md_names_each_function_of_src_json() {
    let functions = functions_of_src_json();
    assert!(
        functions.contains("take_array") && functions.contains("opt_set"),
        "the scan finds the functions: {functions:?}"
    );
    let page = read(&docs().join(CODE_PAGE));
    let rule = block(
        section(&page, "## Types and data"),
        "Read them with the helpers of `src/json.rs`.",
    );
    let named: BTreeSet<&str> = code_spans(&rule).into_iter().collect();
    let left_out: Vec<&String> = functions
        .iter()
        .filter(|f| !named.contains(f.as_str()))
        .collect();
    assert!(
        left_out.is_empty(),
        "code.md does not name {left_out:?}: {rule}"
    );
    let reads = rule
        .split(". ")
        .find(|s| s.starts_with("They are "))
        .expect("the rule lists the reads");
    let unknown: Vec<&str> = code_spans(reads)
        .into_iter()
        .filter(|s| !functions.contains(*s))
        .collect();
    assert!(
        unknown.is_empty(),
        "src/json.rs has no function {unknown:?}"
    );
}

/// The public items show their comments to each user of the library. So each sentence of the
/// comments that the review at the end of Wave 12 named has 25 words at most. None has a
/// phrasal verb that the review named.
#[test]
fn the_public_rustdoc_that_the_review_at_the_end_of_wave_12_named_keeps_to_25_words() {
    let comments = [
        (
            "src/reference/version.rs",
            "Palette orders by semantic version.",
        ),
        (
            "src/reference/version.rs",
            "Two strings with no version keep",
        ),
        ("src/reference/version.rs", "Five forms are a pre-release:"),
        ("src/candidate/resolve.rs", "The documents are those that"),
        (
            "src/candidate/resolve.rs",
            "When the listing does not have the version",
        ),
        (
            "src/candidate/resolve.rs",
            "4. When the listing has no such version",
        ),
        (
            "src/content/canon.rs",
            "The rule: an object writes its keys",
        ),
        ("src/content/canon.rs", "2. Write the value with"),
        (
            "src/snapshot/mod.rs",
            "Give each pack the images and the charts",
        ),
        ("src/term/color.rs", "Each stream has its own color"),
        (
            "src/error/mod.rs",
            "The record of the update that waits for a cluster holds",
        ),
        ("src/diff/mod.rs", "The document describes itself"),
        (
            "crates/strata-preflight/src/html.rs",
            "The page shows the readiness",
        ),
        (
            "src/api/raw.rs",
            "The raw API responses that a profile snapshot",
        ),
        (
            "src/api/raw.rs",
            "The raw API responses that a cluster snapshot",
        ),
    ];
    for (file, anchor) in comments {
        let text = comment(file, anchor);
        assert_no_faults(&sentence_faults(file, &text));
        for phrase in ["read back", "them back", "spelled out"] {
            assert!(
                !text.contains(phrase),
                "{file}: the comment of {anchor:?} holds {phrase:?}"
            );
        }
    }
}

/// A block is one item of a list, whatever the mark of the item is, and a quote has no mark.
/// Before Wave 12 ended, `block` knew only the mark `- `, so it joined the items of a numbered
/// list into one block.
#[test]
fn a_block_is_one_item_of_a_numbered_list_a_star_list_or_a_quote_and_one_paragraph() {
    let text = "Intro.\n\n1. First item.\n   Same item.\n2. Second item.\n\n* Star one.\n* Star two.\n\n> Quoted\n> text.\n\n```text\nA fence.\n```\n\n| Row | Cell |\n";
    assert_eq!(block(text, "First"), "First item. Same item.");
    assert_eq!(block(text, "Second"), "Second item.");
    assert_eq!(block(text, "Star two"), "Star two.");
    assert_eq!(block(text, "Quoted"), "Quoted text.");
    assert_eq!(block(text, "Row"), "| Row | Cell |");
}

/// The book has numbered items that the old reader joined into one block. The first step of the
/// reusable workflows has its own block, and it holds the sentence of the step alone.
#[test]
fn the_block_of_a_numbered_step_does_not_hold_the_next_step() {
    let page = read(&docs().join(common::INSTALL_CASES_PAGE));
    let step = block(&page, "into `.strata`");
    assert!(
        step.starts_with("It checks out this repository at the tag"),
        "{step}"
    );
    assert!(!step.contains("cosign-installer"), "{step}");
}

// ---- the release notes and the live results at the end of Wave 12 -------------------------------

/// The changes of Wave 12 were in paragraphs that start "After 0.25.0", and most gave no action.
/// The section sits above the one of release 0.25.0, and the section of the Rust library links
/// to all three sections.
#[test]
fn compatibility_has_a_section_for_release_0_26_0_above_release_0_25_0_and_links_to_all_three() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    assert_release_above(&page, "0.26.0", "0.25.0");

    let rust_library = section(&page, "## The Rust library");
    for anchor in [
        "(#release-0260-changes-that-need-action)",
        "(#release-0250-changes-that-need-action)",
        "(#release-0240-changes-that-need-action)",
    ] {
        assert!(
            rust_library.contains(anchor),
            "the section of the Rust library lacks {anchor}"
        );
    }

    let release = section(&page, "## Release 0.26.0: changes that need action");
    for heading in [
        "### First: a saved directory of a cluster group can hold a password in clear\n",
        "### For a user of the command line or of a document\n",
        "### For a user of the CI drop-ins\n",
        "### For a user of the library of strata\n",
        "### For a user of the library of strata-preflight\n",
    ] {
        assert!(release.contains(heading), "the section lacks {heading:?}");
    }
    let first = release.find("### First:").unwrap();
    for heading in [
        "### For a user of the command line or of a document\n",
        "### For a user of the CI drop-ins\n",
    ] {
        assert!(
            first < release.find(heading).unwrap(),
            "the first part comes after {heading:?}"
        );
    }
}

/// The review of the end of Wave 12 found four changes that the page stated with no action, or
/// did not state. Two are the directory of a cluster group and the root of a canonical text. Two
/// are the verdict of the merge gate and the artifact of the GitLab job. Each one has its action in
/// the section.
#[test]
fn the_section_of_release_0_26_0_gives_the_action_for_the_directory_the_root_the_gate_and_the_job()
{
    let release = release_section(&read(&docs().join(COMPATIBILITY_PAGE)), "0.26.0");
    for needle in [
        // A2: who has such a directory, and what to do
        "**Save each directory of a cluster group again, and search each repository that holds one.**",
        "`strata snapshot --raw-dir` refuses a cluster group in each release.",
        "Releases 0.20.0 to 0.25.0 did not mask a password in values with no canonical form.",
        "Releases 0.11.0 to 0.19.x masked no password of the group values.",
        "If the directory left the host, change each password that it held.",
        "git grep -c clustersConfig $(git rev-list --all -- '*cluster.json') -- '*cluster.json'",
        "**`save_dir` can give `serialize` now.**",
        "Release 0.25.0 saved such values with the password in clear.",
        // A3: the commands and the gates that show the root change, and the action
        "`compare` of an older record and a new record of one release shows `AUTHORED`",
        "`same-release` of the two gives `NOT THE SAME RELEASE` and exit `1`.",
        "Take each such record again with 0.26.0. Take the two records of a pair with one release.",
        "**A gate can fail for records of two releases.** The gates are `comment.yml`, `merge-gate.yml`, and `promote-gate.yml`.",
        // A4: the other verdict of the merge gate
        "now fails the gate with `BEHIND`",
        "A move from a pre-release to its final version, such as `1.21.1-rc.1` to `1.21.1`, passes now.",
        "A move from a version that does not parse to one that parses, such as `1.2.3.4` to `1.3.0`, fails the gate now.",
        "**Run `merge-gate.sh` with the strata of the same release.**",
        // A5: the artifact of the upstream report
        "**The GitLab job `strata-upstream-save` keeps the report as an artifact.**",
        "must name `strata-upstream-save`",
    ] {
        assert!(
            release.contains(needle),
            "the section of release 0.26.0 lacks {needle:?}"
        );
    }
}

/// The section lists the characters that the canonical text escapes, and the search command covers
/// the same characters. A change of the set must change the section too.
#[test]
fn the_section_of_release_0_26_0_names_the_characters_that_the_canonical_text_escapes() {
    let release = release_section(&read(&docs().join(COMPATIBILITY_PAGE)), "0.26.0");
    assert!(
        release.contains(
            "The characters are DEL, U+0080 to U+009F, U+2028, U+2029, U+FFFE, and U+FFFF."
        ),
        "the section does not list the characters of the canonical text"
    );
    assert!(
        release.contains("'[\\x{7f}-\\x{9f}\\x{2028}\\x{2029}\\x{fffe}\\x{ffff}]'"),
        "the search command does not cover the same characters"
    );
    // the book lists the characters that the canonical text escapes, and no others
    let canon = |c: char| canonical_json(&serde_json::Value::String(c.to_string()));
    for c in [
        '\u{7f}', '\u{80}', '\u{85}', '\u{9f}', '\u{2028}', '\u{2029}', '\u{fffe}', '\u{ffff}',
    ] {
        assert_eq!(canon(c), format!("\"\\u{:04x}\"", c as u32), "{c:?}");
    }
    for c in ['\u{7e}', '\u{a0}', '\u{2027}', '\u{202a}', '\u{fffd}'] {
        assert_eq!(canon(c), format!("\"{c}\""), "{c:?} is escaped");
    }
}

/// The GitLab job that keeps the artifact is the job that the section names, and the job
/// `strata-upstream` keeps none.
#[test]
fn the_gitlab_job_that_the_section_names_keeps_the_artifact_and_strata_upstream_keeps_none() {
    let drop_in = gitlab_drop_in();
    let upstream = drop_in["strata-upstream"]
        .as_mapping()
        .expect("the drop-in has the job strata-upstream");
    assert!(
        !upstream.contains_key("artifacts"),
        "strata-upstream keeps an artifact"
    );
    assert_eq!(
        strings(&drop_in["strata-upstream-save"]["artifacts"]["paths"]),
        ["$STRATA_SAVE"],
        "strata-upstream-save keeps no artifact"
    );
}

/// The page said that release 0.25.0 panicked for a world whose metadata is not an object, and it
/// did not. The library gave a value and ran the checks. Only a base or a `_patch` that is not an
/// object, in a file with a key beside it, panicked. The two places that state it agree: the list
/// of the library of `strata-preflight`, and the section of release 0.26.0.
#[test]
fn compatibility_says_what_release_0_25_0_did_for_a_world_and_a_fixture_that_are_not_objects() {
    let page = one_line(&read(&docs().join(COMPATIBILITY_PAGE)));
    for phrase in ["Before, it panicked.", "Before, each case panicked."] {
        assert!(!page.contains(phrase), "the page still says {phrase:?}");
    }
    for needle in [
        "Release 0.25.0 gave the value. `run::run` and `run::watch` give the same error. Release 0.25.0 ran the checks.",
        "Release 0.25.0 gave a value in these cases. One case panicked: a base or a `_patch` that is not an object, in a file with a key such as `_note`.",
    ] {
        assert_eq!(
            page.matches(needle).count(),
            2,
            "the list of the changes and the section of release 0.26.0 must each state {needle:?}"
        );
    }
}

/// The live window of Wave 12 ran `packs-palette-latest`. Its row states the result as a fact, with
/// no "no result yet": the marked version of each pack, and the count of versions.
#[test]
fn the_row_of_packs_palette_latest_states_the_result_of_the_live_window_of_wave_12() {
    let page = read(&docs().join(LIVE_RUNS_PAGE));
    let row = rows_with_a_result(&page, &["| `packs-palette-latest`"])[0];
    for fact in [
        "`1.37.0` of `kubernetes`, which has 137 versions",
        "`1.21.2` of `cert-manager`, which has 9",
        "the rebuilds `1.19.3-rev1` and `1.19.1-rev1` below their base",
    ] {
        assert!(row.contains(fact), "the row lacks {fact:?}: {row}");
    }
}

/// The pages of `behind` that depend on the order of versions of Palette link the section that
/// shows it live. They are the More cases page of the command at "A pre-release", and step 5 of
/// the use case.
#[test]
fn the_behind_pages_link_the_version_that_palette_calls_the_latest_from_the_pre_release() {
    let target = format!("{PALETTE_PACKS_PAGE}#the-version-that-palette-calls-the-latest)");
    for (page, up) in [(BEHIND_CASES_PAGE, "../../"), (BEHIND_USE_CASE_PAGE, "../")] {
        let anchor = "A pipeline can publish a pre-release";
        let link = format!("({up}{target}");
        let found = block(&read(&docs().join(page)), anchor);
        assert!(
            found.contains(&link),
            "{page}: the block of {anchor:?} does not link {link}: {found}"
        );
    }
    let packs = read(&docs().join(PALETTE_PACKS_PAGE));
    assert!(
        packs.contains("\n## The version that Palette calls the latest\n"),
        "packs.md has no section for the link"
    );
    let latest = one_line(section(
        &packs,
        "## The version that Palette calls the latest",
    ));
    assert!(
        latest.contains(
            "`kubernetes` and `cert-manager` in `Public Repo` each have one marked version"
        ) && latest.contains("The marked version is the newest version for strata."),
        "the section does not state the live result: {latest}"
    );
}

/// The lead read the cloud config of the AWS cluster of the live example, which sets no override of
/// a machine pool. The page of the clusters states what Palette gave.
#[test]
fn the_page_of_the_clusters_states_that_a_pool_with_no_override_has_no_override_field() {
    let page = one_line(&read(&docs().join(PALETTE_CLUSTERS_PAGE)));
    for needle in [
        "Palette omits a field that has no value.",
        "no pool of its cloud config holds `overrideClusterAPIConfig`, `overrideHealthCheckConfiguration`, or `overrideKubeadmConfiguration`.",
        "Its `spec.clusterConfig` holds `hybridConfig`, `region`, and `sshKeyName`.",
    ] {
        assert!(page.contains(needle), "clusters.md lacks {needle:?}");
    }
}

/// A session of riff reads the code of Palette at `$HOME/palette`. `riff.toml` mounts the volume
/// with a comment that says what it holds. The book states where the copy is and how old it can
/// be. A session that finds no mount cannot read the code that rule 7 tells it to read. The
/// repository is public, so the book names no path of the host: the notes of the lead give the
/// clones and their refresh (#65).
#[test]
fn riff_mounts_the_code_of_palette_and_the_book_says_where_a_session_finds_it() {
    let riff = repo_file("riff.toml");
    let volumes = toml_table(&riff, "[session.volumes]");
    let mount = volumes
        .iter()
        .position(|line| *line == "strata-palette = \"$HOME/palette\"")
        .expect("[session.volumes] of riff.toml does not mount strata-palette at $HOME/palette");
    assert!(
        volumes[..mount]
            .iter()
            .rev()
            .take_while(|line| line.starts_with('#'))
            .any(|line| line.contains("code of Palette")),
        "the mount has no comment that says what the volume holds"
    );

    let changes = read(&docs().join(CHANGES_PAGE));
    let page = one_line(&changes);
    for needle in [
        "A session reads the code of Palette at `$HOME/palette`.",
        "On another host, the volume is empty.",
        "so it can be some hours old.",
        "it asks the lead with `riff tell lead`.",
        "A session on the host itself, not in a container, has no `$HOME/palette`.",
        "The notes of the lead give the place of the clones on the host, and the command that refreshes them.",
        "A session on the host runs that command first, then reads the clones.",
    ] {
        assert!(page.contains(needle), "changes.md lacks {needle:?}");
    }
    let code = section(&changes, "## The code of Palette");
    assert!(
        !code.contains("`~/"),
        "the section names a path of the host:\n{code}"
    );
}

/// The value of `key` in the table `table`, such as `[session.env]`, of `riff`: the text of
/// `riff.toml` without its comment lines.
fn riff_value<'a>(riff: &'a str, table: &str, key: &str) -> &'a str {
    toml_value(toml_table(riff, table), key)
        .unwrap_or_else(|| panic!("{table} of riff.toml sets no {key}"))
}

/// The mount of the clone of a session. riff makes it, and `riff.toml` does not name it.
const RIFF_CLONE: &str = "$HOME/.local/share/riff/sessions/<session>/clone";

/// The container runtime makes each absent folder above a mount, and root owns it. It makes
/// `$HOME/.cache` for the mount of sccache, and `$HOME/.local` for the mount of the clone. Go and
/// `gh` keep their caches in `XDG_CACHE_HOME`, and strata keeps its state in `XDG_STATE_HOME`.
/// When one is in such a folder, `go vet`, `gh run view --log-failed`, or `strata report --sent`
/// fails in each session. The book states where each cache and the state go.
#[test]
fn each_cache_and_the_state_of_a_session_are_in_a_folder_that_the_session_can_write() {
    let riff = code_of("riff.toml");
    let (env, volumes) = ("[session.env]", "[session.volumes]");
    let cargo = riff_value(&riff, env, "CARGO_HOME");
    let sccache = riff_value(&riff, env, "SCCACHE_DIR");
    let bases = ["XDG_CACHE_HOME", "XDG_STATE_HOME"].map(|key| (key, riff_value(&riff, env, key)));
    let [(_, cache), (_, state)] = bases;
    assert_eq!(cargo, riff_value(&riff, volumes, "strata-cargo"));
    assert_eq!(sccache, riff_value(&riff, volumes, "strata-sccache"));

    let home = Path::new("$HOME");
    let mut mounts = toml_entries(toml_table(&riff, volumes));
    mounts.push(("the clone", RIFF_CLONE));
    for (name, mount) in mounts {
        for folder in Path::new(mount).ancestors().skip(1) {
            let made = folder.starts_with(home) && folder != home;
            for (key, value) in bases {
                assert!(
                    !(made && Path::new(value).starts_with(folder)),
                    "{key} is in {}, which root owns for the mount of {name}",
                    folder.display()
                );
            }
        }
    }

    let page = read(&docs().join(CHANGES_PAGE));
    let heading = "### Where the caches and the state go";
    let page = one_line(section(&page, heading));
    for needle in [
        format!("`{cargo}`, the volume `strata-cargo`"),
        format!("`{sccache}`, the volume `strata-sccache`"),
        format!("The build cache of Go | `{cache}/go-build`"),
        format!("The cache of `gh`, with the logs of `gh run view` | `{cache}/gh`"),
        format!("The state of strata, with the log of the unknown values | `{state}/{TOOL_NAME}`"),
        format!("So `riff.toml` sets `XDG_CACHE_HOME` to `{cache}`"),
        format!("It sets `XDG_STATE_HOME` to `{state}`"),
        "A session sets no `GOCACHE`, no `GOPATH`, and no `XDG_STATE_HOME`.".to_string(),
    ] {
        assert!(page.contains(&needle), "changes.md lacks {needle:?}");
    }
}

/// The value of the build argument `name` of `dockerfile`: the text after `ARG name=`.
fn build_arg<'a>(dockerfile: &'a str, name: &str) -> &'a str {
    let line = format!("ARG {name}=");
    dockerfile
        .lines()
        .find_map(|l| l.strip_prefix(line.as_str()))
        .unwrap_or_else(|| panic!("the Dockerfile sets no {name}"))
}

/// The session image sets `GOTOOLCHAIN=local`, so its Go stops at a module whose `go` line names a
/// newer Go (#945). The test compares `GO_VERSION` with the `go` line of each `go.mod` that Git
/// tracks. It also reads the step of the book that changes the two together.
#[test]
fn the_go_of_the_session_image_is_not_older_than_the_go_line_of_each_module() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let image = code_of("deploy/session/Dockerfile");
    let go = build_arg(&image, "GO_VERSION");
    assert!(
        image.contains("GOTOOLCHAIN=local"),
        "the session image downloads the Go that a module needs"
    );

    // the observer and the counter of the live example
    let modules = tracked_files(root, &[":(glob)**/go.mod"]);
    assert!(modules.len() >= 2, "{modules:?}");
    let mut newer = Vec::new();
    for module in &modules {
        let path = module.strip_prefix(root).unwrap().display();
        let text = read(module);
        let needs = go_line(&text).unwrap_or_else(|| panic!("{path} has no go line"));
        if compare(go, needs).is_lt() {
            newer.push(format!("{path} needs go >= {needs}"));
        }
    }
    assert!(
        newer.is_empty(),
        "the session image has Go {go}, and {newer:?}: change GO_VERSION and GO_SHA256 of its \
         Dockerfile"
    );

    let changes = read(&docs().join(CHANGES_PAGE));
    let page = one_line(section(&changes, "## The session image"));
    for needle in [
        "When a pull request changes the `go` line of a `go.mod`, change `GO_VERSION` and `GO_SHA256` in the same pull request.",
        "The test fails when `GO_VERSION` is older than the `go` line of a module that Git tracks.",
    ] {
        assert!(page.contains(needle), "changes.md lacks {needle:?}");
    }
}

/// Rule 7 tells the author to read the code of Palette first, and still bars a citation of it. The
/// rule is in the book and in `CLAUDE.md`, and the two must agree.
#[test]
fn rule_7_says_to_read_the_code_of_palette_first_and_still_bars_a_citation() {
    let book = one_line(&read(&docs().join(DOCUMENTATION_PAGE)));
    let guide = one_line(&repo_file("CLAUDE.md"));
    for (name, text) in [(DOCUMENTATION_PAGE, &book), ("CLAUDE.md", &guide)] {
        for needle in [
            "7. **Read the code of Palette first.**",
            "where to find the latest code.",
            "no path, line number, or function name",
        ] {
            let found = text.to_lowercase().contains(&needle.to_lowercase());
            assert!(found, "{name}: rule 7 lacks {needle:?}");
        }
    }
}

// ---- the report of the unknown values ---------------------------------------------------------

/// The pages that describe `strata report`. They include the page of the endpoint that takes the
/// report. The page of the facts holds the contract report.
const REPORT_PAGES: [&str; 6] = [
    REPORT_REFERENCE_PAGE,
    REPORT_PAGE,
    REPORT_CASES_PAGE,
    UNKNOWN_VALUE_PAGE,
    REPORT_ENDPOINT_PAGE,
    FACTS_PAGE,
];

/// True when `text` holds `phrase` as whole words. A letter or a digit before or after the phrase
/// makes it part of another word, such as "input back" for "put back".
fn has_phrase(text: &str, phrase: &str) -> bool {
    let text = one_line(text);
    text.match_indices(phrase).any(|(at, found)| {
        let before = text[..at].chars().next_back();
        let after = text[at + found.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// The page of the report states the address that the release names, so a person can read where
/// a send goes. The page and the constant agree.
#[test]
fn the_page_of_the_report_states_the_address_of_the_endpoint_that_the_release_names() {
    let address = strata::closed_set::unknown::send::ENDPOINT
        .expect("the release names the endpoint of the report");
    let page = read(&docs().join(REPORT_REFERENCE_PAGE));
    assert!(
        page.contains(&format!("`{address}`")),
        "reference/report.md does not state {address}"
    );
}

/// The words that "The style rules" refuse: the modal verbs, "ensure", the future "will", and the
/// contractions.
const REFUSED_WORDS: [&str; 14] = [
    "may", "might", "should", "would", "will", "ensure", "ensures", "isn't", "doesn't", "can't",
    "won't", "don't", "it's", "that's",
];

/// The phrasal verbs that the reviews named, in the forms that a sentence uses. Each one has a
/// plain verb: "omit" for "leave out", "send" for "go out", "continue" for "go on".
const PHRASAL_VERBS: [&str; 57] = [
    "set up",
    "look up",
    "carry out",
    "leave out",
    "leaves out",
    "left out",
    "turn on",
    "turn off",
    "turns on",
    "turns off",
    "turned on",
    "turned off",
    "go on",
    "goes on",
    "went on",
    "go out",
    "goes out",
    "went out",
    "go down",
    "goes down",
    "go up",
    "goes up",
    "stays out",
    "stay out",
    "read back",
    "filled in",
    "use up",
    "logged in",
    "goes through",
    "stay off",
    "put back",
    "write down",
    "writes down",
    "wrote down",
    "written down",
    "write out",
    "writes out",
    "written out",
    "hold back",
    "holds back",
    "held back",
    "stand in for",
    "stands in for",
    "stood in for",
    "pass over",
    "passes over",
    "give back",
    "gives back",
    "gave back",
    "find out",
    "finds out",
    "found out",
    "carries out",
    "carried out",
    "looks up",
    "looked up",
    "sets up",
];

/// The idioms that the reviews named. "The style rules" refuse an idiom and a figure of speech.
const IDIOMS: [&str; 2] = ["went stale", "by design"];

/// The faults of the prose of `block`, which `place` holds: a word that "The style rules" refuse, a
/// phrasal verb, or an idiom. A code span is no prose.
fn wording_faults(place: &str, block: &str) -> Vec<String> {
    let prose = without_code(block).to_lowercase();
    let mut faults = Vec::new();
    for word in prose.split(|c: char| !(c.is_alphanumeric() || c == '\'')) {
        if REFUSED_WORDS.contains(&word) {
            faults.push(format!("{place}: the word {word:?} in: {block}"));
        }
    }
    for phrase in PHRASAL_VERBS.iter().chain(&IDIOMS) {
        if has_phrase(&prose, phrase) {
            faults.push(format!("{place}: the phrase {phrase:?} in: {block}"));
        }
    }
    faults
}

/// A sentence has 25 words at most, and a paragraph, a list item, or a table row has six
/// sentences at most. The pages use none of the words that "The style rules" refuse, no phrasal
/// verb, and no idiom that the reviews named.
#[test]
fn the_pages_of_the_report_keep_to_the_style_rules() {
    let mut faults = Vec::new();
    for page in REPORT_PAGES {
        let text = read(&docs().join(page));
        for block in blocks_of(&text) {
            faults.extend(block_faults(page, &block));
            faults.extend(wording_faults(page, &block));
        }
    }
    assert_no_faults(&faults);
}

// ---- the observer ------------------------------------------------------------------------------

/// The words and the phrases that the review of the observer pages named (#699). They add to the
/// lists of [`wording_faults`]: "verify" in prose, phrasal verbs, and figures of speech. They also
/// hold the passive and perfect forms that the second read found. Each one has a plain form, such
/// as "make sure" for "verify", "is the one check" for "is the gate", and "immediately" for "at
/// once".
const OBSERVER_REFUSED: [&str; 45] = [
    "verify",
    "verifies",
    "verified",
    "go back",
    "goes back",
    "come back",
    "comes back",
    "fill in",
    "fills in",
    "starts again",
    "turn it on",
    "turn them on",
    "moves on",
    "slips off",
    "passes through",
    "stopgap",
    "is the gate",
    "one message too many",
    "have some fun",
    "on its way",
    "on purpose",
    "made-up",
    "throwaway",
    "cannot be read",
    "cannot be written",
    "cannot be used",
    "is not set",
    "is not allowed",
    "is not kept",
    "is not served",
    "is not cached",
    "is stored",
    "are named",
    "is published",
    "separated by",
    "sorted by",
    "at once",
    "all day",
    "again and again",
    "dead observer",
    "built-in",
    "wins over",
    "takes the place",
    "plays no part",
    "has ended",
];

/// The pages of the observer keep to the limits of "The style rules" like the pages of the report.
/// The prose of the six pages also has no word or phrase of `OBSERVER_REFUSED`. A code span and the
/// target of a link are no prose, so `strata verify` and `../commands/verify.md` stay.
#[test]
fn the_pages_of_the_observer_keep_to_the_style_rules() {
    let mut faults = Vec::new();
    for page in observer_style_pages() {
        let text = read(&docs().join(page));
        for block in blocks_of(&text) {
            faults.extend(block_faults(page, &block));
            faults.extend(wording_faults(page, &block));
            let prose = without_link_targets(&without_code(&block)).to_lowercase();
            for phrase in OBSERVER_REFUSED {
                if has_phrase(&prose, phrase) {
                    faults.push(format!("{page}: the phrase {phrase:?} in: {block}"));
                }
            }
        }
    }
    assert_no_faults(&faults);
}

/// The service page states the four limits and the five costs of the issue, and each as a numbered
/// item. A page that loses one fails here, and a reader who comes for the cost of the key finds it.
#[test]
fn the_page_of_the_service_states_four_limits_and_five_costs() {
    let page = read(&docs().join(OBSERVER_PAGE));
    let limits = section(&page, "## What the observer does not see");
    let costs = section(&page, "## What you give the observer");
    let items = |text: &str| {
        text.lines()
            .filter(|l| l.starts_with(|c: char| c.is_ascii_digit()))
            .count()
    };
    assert_eq!(items(limits), 4, "{limits}");
    assert_eq!(items(costs), 5, "{costs}");
    for fact in [
        "A tag that moves at its source",
        "A change on the cluster with `kubectl edit`",
        "What the workload runs",
        "The value of a cluster variable",
    ] {
        assert!(limits.contains(fact), "the limit '{fact}'");
    }
    for fact in [
        "An API key in the cluster",
        "Never a profile variable for the key",
        "Egress to Palette",
        "Requests",
        "The page holds pack values",
        "`create` on `pods/portforward`",
    ] {
        assert!(costs.contains(fact), "the cost '{fact}'");
    }
    assert!(page.contains("## First-seen records"));
    assert!(page.contains("## `re-baseline needed`"));
}

/// The README gains one line for the observer, and the book names the page in its summary.
#[test]
fn the_readme_has_one_line_for_the_observer_and_the_summary_lists_the_three_pages() {
    let readme = repo_file("README.md");
    let lines = readme.lines().filter(|l| l.contains("observer")).count();
    assert_eq!(lines, 1, "one line only");
    let summary = read(&docs().join(SUMMARY_PAGE));
    for page in OBSERVER_PAGES {
        assert!(
            summary.contains(&format!("./{page}")),
            "{page} in SUMMARY.md"
        );
    }
}

/// A cell of the book can hold `\|`, as the flag `--host github\|gitlab` does. The read of a row
/// keeps such a cell whole. It also reads a row with no `|` at its end, and an empty last cell.
#[test]
fn the_read_of_a_table_row_keeps_the_mark_of_a_column_in_its_cell() {
    assert_eq!(
        cells(r"| `--host github\|gitlab` | The code host. |"),
        [r"`--host github\|gitlab`", "The code host."]
    );
    assert_eq!(cells("| a | b"), ["a", "b"]);
    assert_eq!(cells("| a | |"), ["a", ""]);
}

/// A code span is the text between two runs of backticks of one length, as GitHub reads it. The two
/// reads of a text give its code spans and the text outside them, from one rule. A run of
/// backticks that no run of the same length closes is text.
#[test]
fn the_read_of_a_text_gives_its_code_spans_and_the_text_outside_them() {
    let text = "Use `strata diff` with ``a`b`` and `` `--full` ``, and read `the rest";
    assert_eq!(code_spans(text), ["strata diff", "a`b", "`--full`"]);
    assert_eq!(without_code(text), "Use   with   and  , and read `the rest");
    assert!(code_spans("no span").is_empty());
    assert_eq!(without_code("no span"), "no span");
}

/// The cells of a table that start with the target of a link, such as `(./page.md)`. The text of the
/// link is lost, and the page shows the raw target. A row in a fenced code block is no row of a
/// table, so the read skips each block as GitHub reads it.
fn link_targets_alone_in_a_cell(text: &str) -> Vec<String> {
    common::outside_code_blocks(text)
        .lines()
        .filter(|line| line.starts_with('|'))
        .flat_map(|line| {
            cells(line)
                .into_iter()
                .filter(|cell| {
                    ["(./", "(../", "(http://", "(https://"]
                        .iter()
                        .any(|start| cell.starts_with(start))
                })
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The row "A service in one cluster" of `boundary.md` lost the text of its link, and no check saw
/// it (#645). A cell that starts with `(./` is such a loss. The test shows the fault on the broken
/// row and none on the fixed row, then reads each page of the book.
#[test]
fn no_cell_of_a_table_in_the_book_starts_with_the_target_of_a_link() {
    let broken = "| A service in one cluster |(./automation/observer.md). It asks | Why |";
    let fixed = "| A service in one cluster | [`strata-observer`](./automation/observer.md). It asks | Why |";
    assert_eq!(
        link_targets_alone_in_a_cell(broken),
        ["(./automation/observer.md). It asks"]
    );
    assert!(link_targets_alone_in_a_cell(fixed).is_empty());
    let fenced = "```text\n| (./a.md) | b |\n```\n";
    assert!(link_targets_alone_in_a_cell(fenced).is_empty());
    // a line of three backticks does not end a block of four, so the row stays in the block
    let nested = "````markdown\n```\n| (./a.md) | b |\n```\n````\n";
    assert!(link_targets_alone_in_a_cell(nested).is_empty());

    let mut faults = Vec::new();
    for file in walk(&docs()) {
        if file.extension().is_none_or(|e| e != "md") {
            continue;
        }
        let name = file
            .strip_prefix(docs())
            .unwrap_or(&file)
            .display()
            .to_string();
        for cell in link_targets_alone_in_a_cell(&read(&file)) {
            faults.push(format!("{name}: {cell}"));
        }
    }
    assert!(
        faults.is_empty(),
        "a cell lost the text of its link:\n{}",
        faults.join("\n")
    );
}

/// The lead ran `image-digest.sh`, `observer-kind.sh`, `observer.sh`, `observer-images.sh`,
/// `observer-role.sh`, and stage 3 of `who.sh` in the live windows of Wave 15. Their sections state
/// the results. The page of the checks states the request counts of cluster A, and the service
/// page states the answer of each role. `limits.md` no longer says that no run covers a layer taken
/// off, a digest in the image list, or a role.
#[test]
fn the_results_of_the_wave_15_live_window_are_in_the_book() {
    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    for script in [
        "image-digest.sh",
        "observer-kind.sh",
        "observer.sh",
        "observer-images.sh",
        "observer-role.sh",
        "who.sh",
    ] {
        // the rows of #647, #648, and #732 wait for the next live window, so they are not in this
        // test. The window of Wave 17 ran the rows of #619.
        let part = section(&runs, &format!("## {script}"))
            .lines()
            .filter(|line| {
                !["#647", "#648", "#732"]
                    .iter()
                    .any(|item| line.contains(item))
            })
            .collect::<Vec<_>>()
            .join("\n")
            .to_lowercase();
        for pending in [
            NO_RESULT_YET,
            "has a result yet",
            "wait for the live window",
        ] {
            assert!(
                !part.contains(pending),
                "the section of {script} says {pending:?}"
            );
        }
    }
    let part = section(&runs, "## observer.sh");
    let rows = [
        "| A content cycle | 12 | 13 |",
        "| `behind`, the first command of a versions cycle | 13 | 13 |",
        "| The moves of the first versions cycle after a start | 28 | 28 |",
    ];
    for row in rows {
        assert!(part.contains(row), "live-runs.md lacks {row:?}");
    }
    // The service page keeps what a team gives the observer. The counts and the read of the pods
    // are on the page of the checks (#699).
    let pages = [
        (OBSERVER_PAGE, [
            "A pod on a cluster that Palette built reaches the API",
            "## Install with a profile in Palette",
            "Palette replaces no node when it applies the layer.",
            "With that role, the verdict and the finding stay, and `who` is empty.",
            "**A live run used both roles.**",
            "The audit log then answers HTTP 403 with the code `AccessDenied`.",
        ]
        .as_slice()),
        (OBSERVER_CHECKS_PAGE, [
            "| A content cycle | 12 | 13 |",
            "| `strata behind`, the first command of a versions cycle | 13 | 13 |",
            "| The moves of the first versions cycle after a start | 28 | 28 |",
            "on a cluster with two profiles and five packs. The counts grow with the number of profiles and packs.",
            "A mirror at the level of the node keeps the name of the pack in `spec.image` and in `imageID`, so the match by text works.",
        ]
        .as_slice()),
    ];
    for (page, needles) in pages {
        let text = one_line(&read(&docs().join(page)));
        for needle in needles {
            assert!(text.contains(needle), "{page} lacks {needle:?}");
        }
        for old in [
            "No live run has used this role yet",
            "No run shows yet which way a mirror works",
        ] {
            assert!(!text.contains(old), "{page} still says {old:?}");
        }
    }
    let role = section(&runs, "## observer-role.sh");
    assert!(
        role.contains("`role-audits`") && role.contains("HTTP 403 with the code `AccessDenied`")
    );

    let limits = one_line(&read(&docs().join(PALETTE_LIMITS_PAGE)));
    for old in [
        "and no run uses it",
        "No run shows what a node pulls in this case",
        "A key with a role smaller than the role of the example",
        "No run has used a key with Project Viewer, Cluster Viewer, or a custom role",
    ] {
        assert!(!limits.contains(old), "limits.md still says {old:?}");
    }
    let clusters = one_line(&read(&docs().join(PALETTE_CLUSTERS_PAGE)));
    assert!(
        clusters.contains("A live run did this, and Palette deleted the Deployment of the layer."),
        "clusters.md lacks the result of the removal of a layer"
    );
    for needle in [
        "A live run used a user with that role in the project and no tenant role.",
        "| An image string that a rule rewrites to the name of the mirror | `spec.image` and `imageID` name the mirror. So the image matches no pack by name and tag. |",
    ] {
        assert!(clusters.contains(needle), "clusters.md lacks {needle:?}");
    }
    assert!(!clusters.contains("No run has used a key with a smaller"));
}

/// The live windows of Wave 17 ran the checks of #619, #620, #621, #623, #634, #635, #665, #829,
/// #844, #853, #864, and #892. The row of each check of the second window gives its result. Each
/// page that states one of their facts gives the result in place of "no live run shows it yet". A
/// fact whose check has no result keeps its words (#920).
#[test]
fn the_pages_of_palette_state_the_results_of_the_live_window_of_wave_17() {
    rows_say(
        &[
            "| `list-registries` |",
            "| `validate-accepts-says` |",
            "| `validate-version-says` |",
            "| `variables-record`, ",
            "| `variables-accepts`, ",
            "| `variables-update`, ",
            "| `cidr-variable-reports`, ",
            "| `slash-several`, ",
            "| `behind-says` | 0 | #79, #634:",
        ],
        LIVE_RUN_PASSED,
    );
    // each page, the words of a result or of a fact with no result, and the words that are gone
    let pages: [(&str, &[&str], &[&str]); 8] = [
        (
            PALETTE_CLUSTERS_PAGE,
            &[
                "reads the three routes with such a key, and gets this answer from each one.",
                "sends a key that no tenant has. The output and the errors of `strata list projects` hold no copy of it.",
                "The code of Palette shows this table. A live run shows its first row for Project Viewer",
                "The cluster listing answers HTTP 500 with `ResourceAccessDenied`, and the profile listing gives the profiles.",
                "The stage also shows that an added profile goes to the end when the `PUT` gives it first.",
                "show that Palette answers the search of each project of the tenant listing.",
            ],
            &[
                "a message that names `cluster.get`. The code of Palette shows it; no live run shows it yet.",
                "The code of Palette shows this table; no live run shows it yet.",
                "The code of Palette shows these answers; no live run shows them yet.",
                "keeps its stored order. The code of Palette shows it;",
                "search each project with a key that reads each one.",
            ],
        ),
        (
            PALETTE_LIMITS_PAGE,
            &["A run shows that answer only for the cluster listing:"],
            &[
                "reads the three routes with such a key, and has no result yet.",
                "runs `strata list` with such a key, and has no result yet.",
            ],
        ),
        (
            PALETTE_PROFILES_PAGE,
            &[
                "| 1.0.0 to 1.0.2: the tag `24.04` to `LTS__24.04` | No repave. | No repave. |",
                "`tenant.sh repave` sends this body. | No repave. |",
            ],
            &[
                "| No live run shows it yet. |",
                "the live window of wave 16",
            ],
        ),
        (
            PALETTE_OTHER_OBJECTS_PAGE,
            &[
                "shows the scope `project` and the project of an app profile of a project.",
                "show that Palette answers the listing of its project.",
                "The code of Palette shows the refusal. No live run shows it yet.",
            ],
            &["list the app deployments of the project of the run."],
        ),
        (
            VALIDATE_ROUTES_PAGE,
            &[
                "A live run shows `K8SCidrOverlap`, and no live run shows the other three yet.",
                "In that run, the message names only the scope `project`.",
                "A live run shows that the route refuses the body with `K8SCidrOverlap`.",
                "A live run shows the mark in each report.",
                "A live run shows the refusal, and its message names the variable: see",
            ],
            &[
                "No live run of the example shows it yet",
                "and not its value. No live run shows it yet.",
                "No live run shows the mark yet.",
                "The code of Palette shows each rule; no live run shows it yet.",
                "The code of Palette shows the refusal and each rule of a default; no live run shows them yet.",
            ],
        ),
        (
            PALETTE_PACKS_PAGE,
            &["Palette takes it, and the registry listing names it."],
            &[
                "`ResourceNameAlreadyExists`. The code of Palette shows it; no live run shows it yet.",
            ],
        ),
        (
            ERRORS_PAGE,
            &[
                "A live run shows `ClusterProfilesNotSupported`, `RequiredParam`, and `K8SCidrOverlap`.",
                "| `InvalidVariable` | A live run saw it with HTTP `500`, and the message named the variable.",
            ],
            &[
                "The code of Palette shows the two refusals, and no live run shows them yet.",
                "| `InvalidVariable` | No live run saw it yet.",
            ],
        ),
        (LIVE_RUNS_PAGE, &[], &["No live window ran stage 4."]),
    ];
    pages_say(&pages);
}

/// Each page of `pages` holds each of its texts `now`, and no text `gone`. A page is a path under
/// `docs/src/`, and the test reads it as one line.
fn pages_say(pages: &[(&str, &[&str], &[&str])]) {
    for (name, now, gone) in pages {
        let text = one_line(&read(&docs().join(name)));
        for needle in *now {
            assert!(text.contains(needle), "{name} lacks {needle:?}");
        }
        for old in *gone {
            assert!(!text.contains(old), "{name} still says {old:?}");
        }
    }
}

/// Each row of `live-runs.md` that starts with one of `starts` holds `result`, and does not say
/// "no result yet".
fn rows_say(starts: &[impl AsRef<str>], result: &str) {
    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    for (start, row) in starts.iter().zip(rows_with_a_result(&runs, starts)) {
        assert!(
            row.contains(result),
            "the row {:?} does not give the result {result:?}: {row}",
            start.as_ref()
        );
    }
}

/// The first live window of Wave 18 ran the checks of #702, #703, #919, #928, and #940. The row
/// of each check that passed says so. Each page of their facts gives the result in place of "no
/// live run shows it yet". A part that no check shows keeps its words (#1005).
#[test]
fn the_pages_state_the_results_of_the_first_live_window_of_wave_18() {
    rows_say(
        &[
            "| `bitnami-no-status`, ",
            "| `ref-same-release`, ",
            "| `ref-compare` |",
            "| `ref-record`, ",
            "| `ref-consumers` |",
            "| `ref-no-project`, ",
            "| `bump-text-says` |",
            "| `bump-text-skip` |",
            "| `slash-several`, ",
            "| `record`, `label`, `filter-create` |",
            "| `filters-control`, ",
            "| `filters-role`, ",
            "| `filter-role`, ",
            "| `search-control`, ",
            "| `search-role-tenant`, ",
            "| `search-role-project`, ",
            "| `list-role-project`, ",
            "| `list-role-tenant` |",
            "| `list-role-filter` |",
        ],
        LIVE_RUN_PASSED,
    );
    // each page, the words of a result or of a part with no result, and the words that are gone
    let pages: [(&str, &[&str], &[&str]); 7] = [
        (
            LIVE_RUNS_PAGE,
            &[
                "Each check of stage 6 passes on cluster A, built on Kubernetes",
                "In later live runs, `bitnami-sync` got no `status` for Bitnami, and the last one got `isSyncSupported` `false`",
            ],
            &[
                "Each check of stage 6 but `bump-text-says` and `bump-text-skip` passes",
                "No live window ran the form of `snapshot` yet.",
                "In the last live run, `bitnami-sync` got no `status`",
            ],
        ),
        (
            PALETTE_PACKS_PAGE,
            &[
                "A live run shows it for the Bitnami registry of the tenant: the Helm summary listing gives it `isSyncSupported` `false` and no `status`.",
            ],
            &["sync the registry. The code of Palette shows it; no live run shows it yet."],
        ),
        (
            PALETTE_CLUSTERS_PAGE,
            &[
                "A live run shows the status and the code for a key with Project Viewer alone",
                "The code of Palette shows the message; no live run shows it yet.",
                "A live run shows this refusal of the cluster search, in the next list. No live run shows the refusal of the edge host search yet.",
                "`Project 'staging' access denied`. No live run shows this refusal yet.",
                "A live run shows the status and the code. No live run shows the message yet.",
                "A live run shows the clusters of the project, and the project in `specSummary.projectMeta`.",
                "A live run shows both answers.",
            ],
            &[
                "The code of Palette shows this answer; no live run shows it yet.",
                "The code of Palette shows these facts; no live run shows the refusal yet:",
                "one project; no live run shows them yet:",
            ],
        ),
        (
            PALETTE_LIMITS_PAGE,
            &[
                "Two refusals of a search: the edge host search at tenant scope, and the search of one project.",
                "A live run shows only the refusal of the cluster search at tenant scope.",
            ],
            &["A run shows only the searches of a key that reads each project."],
        ),
        (
            LIST_CASES_PAGE,
            &["A live run shows these refusals to a key with Project Viewer alone."],
            &["The code of Palette shows these refusals; no live run shows them yet."],
        ),
        (
            LIST_PAGE,
            &[],
            &["The code of Palette shows these refusals; no live run shows them yet."],
        ),
        (
            OBSERVER_CLUSTERS_PAGE,
            &[
                "A live run shows that Palette refuses both routes to a key with Project Viewer alone.",
                "cannot search the tenant, as a live run shows:",
            ],
            &["The code of Palette shows it; no live run shows it yet."],
        ),
    ];
    pages_say(&pages);
}

/// The second live window of Wave 18 ran `hand-edit.sh` (#691) and `masked-default.sh` (#997).
/// The row of each check gives its result. Each page of their facts gives the result in place of
/// "no live run shows it yet". A part that no check shows keeps its words.
#[test]
fn the_pages_state_the_results_of_the_second_live_window_of_wave_18() {
    rows_say(
        &[
            "| `profile`, `record` |",
            "| `attach`, `deployed` |",
            "| `edit` | 0 | #691:",
            "| `edit-compare` |",
            "| `delete-uid`, ",
            "| `detach`, `deployment-gone` |",
            "| `profile-delete`, ",
            "| `masked-version` |",
            "| `masked-route`, ",
            "| `masked-validate`, ",
            "| `masked-says` |",
            "| `masked-update`, ",
            "| `masked-runs` |",
            "| `masked-cluster`, ",
            "| `masked-inside` |",
            "| `masked-back`, ",
            "| `masked-delete`, ",
        ],
        LIVE_RUN_PASSED,
    );
    // the result of each check with `?`
    for (start, result) in [
        (
            "| `edit-reads` |",
            "A live run gave `0`: the field was 1 again at the read of minute 5.",
        ),
        (
            "| `edit-pack-status`, ",
            "A live run gave `Ready` after each stage, with the reason `PackServicesReady`",
        ),
        (
            "| `delete-reads` |",
            "A live run gave `1`: Palette did not make the Deployment again in the 70 minutes",
        ),
        (
            "| `events` |",
            "A live run gave no event about the change or about the missing Deployment.",
        ),
        (
            "| `masked-validate`, ",
            "`masked-validate` gave `1`: the two sides differ.",
        ),
    ] {
        rows_say(&[start], result);
    }
    // each page, the words of a result or of a part with no result, and the words that are gone
    let pages: [(&str, &[&str], &[&str]); 5] = [
        (
            LIVE_RUNS_PAGE,
            &["states what Palette does with a change and a delete with `kubectl`."],
            &[
                "no live window ran hand-edit.sh",
                "no live window ran the stage",
                "The code of Palette shows `0`",
            ],
        ),
        (
            PALETTE_CLUSTERS_PAGE,
            &[
                "| A person changes a field that the content names, with `kubectl` | Palette gives the field the value of the content again. A live run shows it",
                "| A person deletes an object that the content still names, with `kubectl` | Palette does not make the object again. A live run shows it for a Deployment: it stayed gone for the 70 minutes of the reads. No run shows what Palette does with it at the next update of the layer. |",
                "the condition of the pack of the layer stays `Ready`, with the reason `PackServicesReady`. The cluster gets no event about it.",
                "A live run shows it for a value that comes from the default value of the profile: see the check `masked-cluster-value`",
                "gives it as it is. The code of Palette shows it; no live run shows it yet.",
            ],
            &[
                "The code of Palette makes the object again at the next reconcile.",
                "At each reconcile, Palette applies the objects",
            ],
        ),
        (
            PALETTE_LIMITS_PAGE,
            &[
                "A live run shows that Palette does not make a deleted Deployment again in 70 minutes. No run shows what Palette does after that time, or at the next update of the layer.",
                "has no route and no field that compares the objects of the cluster with the profile.",
            ],
            &[
                "makes both, and has no result yet.",
                "So it creates an object again after a delete",
                "no run shows that Palette reports it.",
            ],
        ),
        (
            PALETTE_PROFILES_PAGE,
            &[
                "The run moves cluster A to such a version with no value for the variable. Palette takes the update with HTTP 204,",
                "The ConfigMap inside the cluster then holds the default value of the profile, and not the mask.",
                "A live run shows the first row: see the check `masked-route-mask`",
                "The code of Palette shows the other rows; no live run shows them yet.",
            ],
            &[
                "does not name the variable. The code of Palette shows it; no live run shows it yet.",
            ],
        ),
        (
            OBSERVER_PAGE,
            &["A live run shows that Palette gives no condition and no event for it: see"],
            &["No run shows what Palette does with it: see"],
        ),
    ];
    pages_say(&pages);
}

/// The third live window of Wave 18 ran `platform-boundary.sh` (#701). Each row of the script gives
/// its result, and so does the row of `pebbles` of `platform.sh`. A row of case 2 also gives the
/// result of the earlier form of the case (#970). The pages state what
/// the run shows, and the teardown of both clusters. The blocks of the results, and the two
/// sentences that the verify of PR #1015 found over 25 words, keep to the limits.
#[test]
fn the_pages_state_the_results_of_platform_boundary_sh_in_the_third_live_window_of_wave_18() {
    // the result of each check with `?`, of the apply of case 2, and of the form of the refusal
    let others = [
        (
            "| `consumers-role-key` |",
            "A live run gave 1: a consumer decides the exit, also when a project is not checked.",
        ),
        (
            "| `set-requests` |",
            "A live run gave 0: the two cycles of the set take 272 requests.",
        ),
        (
            "| `set-refused` |",
            "A live run gave 0: Palette refused the key at the first cycle, and the row of `wilma` is `ok`, with no error.",
        ),
    ];
    for (start, result) in others {
        rows_say(&[start], result);
    }
    // the result of each check of case 2 in its earlier form. The live window of Wave 19 ran its new
    // form, and the check that is new (#970). The live window of Wave 20 ran the new form of the
    // check of the refusal (#1022)
    let earlier = [
        (
            "| `set-refused-rows` |",
            "In the earlier form, a live run found no row in the second project.",
        ),
        (
            "| `vault-move` |",
            "In the earlier form, a live run passed, and the apply changed `wilma-security` in place, with the same uid.",
        ),
        (
            "| `vault-ready` |",
            "In the earlier form, a live run gave 0: each pack is ready, and vault has the reason `PackServicesReady`. `wilma` still ran the pin of vault.",
        ),
        (
            "| `vault-wilma`, ",
            "In the earlier form, vault did not move. A live run gave 0 for each: the roots are equal, with 9 profiles on each side for `wilma` and 5 for `pebbles`.",
        ),
        (
            "| `vault-workload-verify` |",
            "In the earlier form, a live run gave 0: the record of `pebbles` verifies.",
        ),
        (
            "| `vault-back` |",
            "In the earlier form, a live run passed.",
        ),
    ];
    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    for (start, result) in earlier {
        rows_say(&[start], result);
    }
    let new = "| `vault-runs` |";
    // each other row of the script passed, and so did the row of pebbles of platform.sh
    let section = section(&runs, "## platform-boundary.sh");
    let rows: Vec<&str> = section.lines().filter(|l| l.starts_with("| `")).collect();
    let passed: Vec<String> = rows
        .iter()
        .map(|row| format!("| {} |", cells(row)[0]))
        .filter(|cell| {
            !others
                .iter()
                .chain(&earlier)
                .any(|(start, _)| cell.starts_with(start))
                && !cell.starts_with(new)
        })
        .chain(["| `workload-packs-ready` |".to_string()])
        .collect();
    rows_say(&passed, LIVE_RUN_PASSED);
    assert_eq!(
        rows.len() + 1,
        passed.len() + others.len() + earlier.len() + 1
    );
    let mut faults = Vec::new();
    for row in &rows {
        faults.extend(block_faults(LIVE_RUNS_PAGE, row));
    }
    // each page, the words of the result, and the words that are gone
    let pages: [(&str, &[&str], &[&str]); 5] = [
        (
            LIVE_RUNS_PAGE,
            &[
                "So the case moved no Vault on `wilma`, and the two sides of each `compare` had the same root (#970).",
                "A live run shows the teardown of `wilma` and `pebbles`.",
                "and its destroy removes 17 resources. The second project stays.",
                "EC2 finds no instance, no volume, and no network interface with the tag of either cluster.",
                "After the cases, one `just live-platform-down` removes both clusters and the profiles of `pebbles`",
            ],
            &["The code of Palette shows that it refuses a deleted key; no live run shows it yet."],
        ),
        (
            PALETTE_CLUSTERS_PAGE,
            &[
                "Palette refuses a deleted key with HTTP 401 at the next request.",
                "A live run shows the 401 at the first cycle of the observer after the delete.",
                "A live run shows it for a key with Project Viewer in one project",
                "the listing holds that project alone.",
                "The record of `wilma` from before the edit compares `IDENTICAL` with",
            ],
            &[],
        ),
        (
            OBSERVER_CLUSTERS_PAGE,
            &[
                "So a refused key at the first cycle of the new process keeps the clusters of its project, with their findings.",
                "its project has the status 401, and the other project stays checked.",
            ],
            &[
                "leaves the clusters of its project `not-checked`, with the status. The checks of the other projects continue.",
                "so after a restart, and in a cycle of `strata-observer once`, those clusters have no row (#1022).",
            ],
        ),
        (
            LIVE_EXAMPLE_PAGE,
            &[
                "A live run shows the build of `pebbles` in the second project",
                "Argo CD on `wilma` does not deploy to `pebbles`.",
                "So that run moved no Vault, and the two sides of each `compare` had the same root (#970).",
                "In a live run, a content cycle and a versions cycle of the set take 272 requests.",
                "A live run shows the teardown of both clusters: the destroy removes 17 resources, and the second project stays.",
            ],
            &[],
        ),
        (
            BOUNDARY_PAGE,
            &["Strata answers each question for each cluster alone. It models no dependency"],
            &[],
        ),
    ];
    pages_say(&pages);
    for (page, anchors) in [
        (
            PALETTE_CLUSTERS_PAGE,
            &[
                "Palette refuses a deleted key",
                "shows that a cluster keeps its old copy",
            ][..],
        ),
        (OBSERVER_CLUSTERS_PAGE, &["**A refused key**"][..]),
        (
            LIVE_EXAMPLE_PAGE,
            &[
                "| `platform-lib.sh` |",
                "The example builds two links",
                "**One profile in two projects.**",
                "**A change on `wilma` that `pebbles` needs.**",
                "**The observer of the set.**",
                "**The request counts.**",
                "A live run shows the teardown of both clusters",
            ][..],
        ),
        (BOUNDARY_PAGE, &["A dependency between two clusters"][..]),
        (
            LIVE_RUNS_PAGE,
            &[
                "In an earlier form of case 2, the apply",
                "Now the case makes `wilma-security` 1.1.0 beside 1.0.0",
                "A live run shows the teardown of `wilma`",
                "After the cases, one",
            ][..],
        ),
    ] {
        let text = read(&docs().join(page));
        for anchor in anchors {
            faults.extend(block_faults(page, &block(&text, anchor)));
        }
    }
    assert_no_faults(&faults);
}

/// The live window of Wave 19 ran `undeclared-variable.sh` and case 2 of `platform-boundary.sh` in
/// its new form (#970). It also ran the step of the labels of `loop.sh` (#968), and the teardown.
/// The row of each check gives its result, and the pages state what the run shows. A later run of
/// the inventory gives its new count. The blocks of the results keep to the limits.
#[test]
fn the_pages_state_the_results_of_the_live_window_of_wave_19() {
    let undeclared = [
        (
            "| `create-second`, ",
            "It gave 1 for `create-first`: the create answers HTTP 404 with the code `PackManifestVariablesUndefined`, and Palette makes no profile.",
        ),
        (
            "| `attach-second`, ",
            "A live run gave 0 for `attach-second`: cluster A runs the profile.",
        ),
        (
            "| `gets-second`, ",
            "The ConfigMap of the second document holds the text `{{.spectro.var.strata_undeclared}}` as it is",
        ),
        ("| `detach-second`, ", LIVE_RUN_PASSED),
        ("| `detach-second`, ", "`detach-first` did not run."),
        ("| `configs-delete`, ", LIVE_RUN_PASSED),
        (
            "| `profile-delete`, `clean`, `baseline` | 0 | Palette deletes each profile of the run",
            LIVE_RUN_PASSED,
        ),
    ];
    let case_2 = [
        ("| `vault-move` |", LIVE_RUN_PASSED),
        (
            "| `vault-ready` |",
            "A live run gave 0: each of the 22 packs of `wilma` is ready, with `PackServicesReady`.",
        ),
        ("| `vault-runs` |", LIVE_RUN_PASSED),
        (
            "| `vault-runs` |",
            "the copy of `wilma` names vault 0.34.1 alone, on `wilma-security` 1.1.0.",
        ),
        (
            "| `vault-wilma`, ",
            "A live run gave 1 for `vault-wilma`: the root changed",
        ),
        (
            "| `vault-wilma`, ",
            "It gave 0 for `vault-workload`: `IDENTICAL`, and no pack of 13 changed.",
        ),
        (
            "| `vault-workload-verify` |",
            "A live run gave 0: `OK`, the record of `pebbles` is unchanged.",
        ),
        ("| `vault-back` |", LIVE_RUN_PASSED),
    ];
    let labels = [
        (
            "| `nightly-labels` |",
            "A live run gave 0 and no label: no label of the projects of the key names two or more versions.",
        ),
        ("| `nightly-labels-says` |", LIVE_RUN_PASSED),
    ];
    for (start, result) in undeclared.iter().chain(&case_2).chain(&labels) {
        rows_say(&[start], result);
    }
    let pages: [(&str, &[&str], &[&str]); 3] = [
        (
            PALETTE_PROFILES_PAGE,
            &[
                "| The first document | HTTP `404` with the code `PackManifestVariablesUndefined`. Palette makes no profile. |",
                "The ConfigMap of the second document holds the text `{{.spectro.var.strata_undeclared}}` as it is.",
            ],
            &[],
        ),
        (
            LIVE_RUNS_PAGE,
            &[
                "In a live run, `wilma` runs vault 0.34.1 before the compares, and the root of `wilma` changes.",
                "Vault moved from 0.34.0 to 0.34.1, and `wilma-security-glue` has the identity of version 1.1.0.",
                "In a later teardown, it gave 8 for `wilma`: 4 volumes and 4 network interfaces.",
                "Now the line asks `describe-volumes` and `describe-network-interfaces` for these two types (#970).",
                "The new form gives 0 for each cluster, and the earlier form gives 7 for `wilma` and 1 for `pebbles`.",
            ],
            &[
                "No result yet: no live window ran the script.",
                "No live run shows the new count yet.",
                "no run has read the labels of the lab tenant",
            ],
        ),
        (
            LIVE_EXAMPLE_PAGE,
            &[
                "In a live run, `wilma` runs Vault 0.34.1 before the compares, and its root changes.",
                "So strata answers each cluster alone.",
                "`describe-network-interfaces`, and a live run shows that it counts no deleted one.",
            ],
            &[],
        ),
    ];
    pages_say(&pages);
    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    let mut faults = Vec::new();
    for (start, _) in undeclared.iter().chain(&case_2).chain(&labels) {
        let row = rows_with_a_result(&runs, &[start])[0];
        faults.extend(block_faults(LIVE_RUNS_PAGE, row));
    }
    for (page, anchors) in [
        (
            PALETTE_PROFILES_PAGE,
            &[
                "A manifest can name a profile variable",
                "So the create can take a manifest",
            ][..],
        ),
        (
            LIVE_RUNS_PAGE,
            &[
                "Then the line counted each object of EC2",
                "A live run reads the tags that the teardown left",
                "In that run, `compare` finds 2 changed packs",
                "A live run shows what Palette does with each profile",
            ][..],
        ),
        (
            LIVE_EXAMPLE_PAGE,
            &["`describe-tags` still lists the tags of a deleted volume"][..],
        ),
    ] {
        let text = read(&docs().join(page));
        for anchor in anchors {
            faults.extend(block_faults(page, &block(&text, anchor)));
        }
    }
    assert_no_faults(&faults);
}

/// The live window of Wave 20 ran case 3 of `platform-boundary.sh` with `packs_from_oci` (#1022).
/// The row of `set-refused-rows` gives the result of its new form. The section of the script states
/// the run, and no longer says that no live run used the variable. The blocks keep to the limits.
#[test]
fn the_pages_state_the_results_of_the_live_window_of_wave_20() {
    let refused_rows = "| `set-refused-rows` |";
    for result in [
        LIVE_RUN_PASSED,
        "the row of `pebbles` stays in the second project as `not-checked`, with the error 401, and `wilma` stays checked.",
    ] {
        rows_say(&[refused_rows], result);
    }
    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    let said = one_line(section(&runs, "## platform-boundary.sh"));
    for needle in [
        "A live run of case 3 took the packs from an OCI registry with the variable, and `fluentbit` and `crossplane` left the platform.",
        "That run passed 9 checks and failed none, and `set-refused` gave 0.",
    ] {
        assert!(
            said.contains(needle),
            "the section platform-boundary.sh lacks {needle:?}"
        );
    }
    assert!(
        !said.contains("No live run used the variable yet."),
        "{said}"
    );
    let row = rows_with_a_result(&runs, &[refused_rows])[0];
    let mut faults = block_faults(LIVE_RUNS_PAGE, row);
    faults.extend(block_faults(
        LIVE_RUNS_PAGE,
        &block(&runs, "A live run of case 3 took the packs"),
    ));
    assert_no_faults(&faults);
}

/// The third live window of Wave 18 ran stage 10 of `tiers.sh` (#915). The row of each check of
/// the stage gives its result. `clusters.md` states what the run shows, and `limits.md` no longer
/// lists it.
#[test]
fn the_pages_state_the_results_of_the_third_live_window_of_wave_18() {
    let passed = [
        "| `second-first`, ",
        "| `second-system` |",
        "| `second-own-subject` |",
        "| `second-system-differs` |",
        "| `second-others-same` |",
        "| `second-record-first`, ",
        "| `second-policy-same` |",
        "| `second-system-recorded` |",
    ];
    rows_say(&passed, LIVE_RUN_PASSED);
    // the result of each check with `?`
    let others = [
        (
            "| `second-system-first`, ",
            "Its role is `cluster-admin` for the key of the example, and `view` for the second key.",
        ),
        (
            "| `second-compare`, ",
            "In a live run, `second-policy` gave `same`.",
        ),
    ];
    for (start, result) in others {
        rows_say(&[start], result);
    }
    // the rows above are each row of the stage
    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    let rows = runs.lines().filter(|l| l.starts_with("| `second-")).count();
    assert_eq!(rows, passed.len() + others.len());
    // each page, the words of the result, and the words that are gone
    let pages: [(&str, &[&str], &[&str]); 2] = [
        (
            PALETTE_CLUSTERS_PAGE,
            &[
                "So the keys of two users get different bindings for one",
                "see [Two keys and a role binding of the system](#two-keys-and-a-role-binding-of-the-system).",
                "that item holds one binding with one subject, the user of the key.",
                "The role of the binding is `cluster-admin` for the key of the example, and `view` for the second key.",
                "The other bindings are the same in the two answers.",
                "So the policy tier of the two records is the same",
            ],
            &["Palette shows it; no live run shows it yet. Stage 10 of"],
        ),
        (
            PALETTE_LIMITS_PAGE,
            &[],
            &["The answer of `config/rbacs` to the keys of two users"],
        ),
    ];
    pages_say(&pages);
}

/// The third live window of Wave 18 ran each case of `platform.sh` on `wilma` (#700). Each row of
/// the script gives its result, apart from the row of #701. The pages of Palette and the page of
/// the live example state what the run shows.
#[test]
fn the_pages_state_the_results_of_platform_sh_in_the_third_live_window_of_wave_18() {
    // the result of each check with `?`
    let others = [
        (
            "| `verify-cluster` |",
            "A live run gave 0: the record of `wilma` verifies while the edit waits",
        ),
        (
            "| `validate-move` |",
            "A live run gave 1: the two sides differ.",
        ),
        (
            "| `behind-network` |",
            "A live run gave 1: of the 2 pins of the record, 1 is behind and 1 is current",
        ),
        (
            "| `move-ready` |",
            "A live run gave 0: after the move, each pack",
        ),
        (
            "| `move-roots` |",
            "A live run gave 0: the check read the root of each of the five records.",
        ),
        (
            "| `move-same-release` |",
            "A live run gave 1: `same-release` says `DIFFERENT`",
        ),
        (
            "| `move-compare-cluster`, ",
            "A live run gave 1 for each: the record before the move has 9 profiles, and the other side has 10.",
        ),
        (
            "| `domain-compare`, ",
            "The roots of the two records are equal (`IDENTICAL`), with 9 profiles on each side.",
        ),
        (
            "| `domain-observer` |",
            "is `wilma-gitops`, with the status `newer` and the cluster copy `same`.",
        ),
        (
            "| `behind-scale` |",
            "`behind` exits 1 after 81 seconds, with 112 requests.",
        ),
        (
            "| `data-crd` |",
            "right after the apply, `kubectl` still reads the CRD.",
        ),
        (
            "| `data-compare` |",
            "the record before has 9 profiles, and the record after has 8.",
        ),
        (
            "| `data-pack-status` |",
            "first the layer `wilma-identity-glue`.",
        ),
        (
            "| `observer-requests` |",
            "a content cycle on `wilma` takes 31 requests.",
        ),
        (
            "| `observer-images` |",
            "The pods of `wilma` run 14 images of `docker.io`, and 9 of them match no pack.",
        ),
        (
            "| `text-limit` |",
            "`textTooLarge` is `false`. The unified diff of the values has 322 characters",
        ),
        (
            "| `observer-memory` |",
            "the working set of the observer is 12050432 bytes",
        ),
        (
            "| `bitnami-images` |",
            "`packs-ready` shows that each of these packs is ready.",
        ),
    ];
    for (start, result) in others {
        rows_say(&[start], result);
    }
    // each other row of the script passed, apart from the row of #701
    let workload = "| `workload-packs-ready` |";
    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    let rows: Vec<&str> = section(&runs, "## platform.sh")
        .lines()
        .filter(|l| l.starts_with("| `"))
        .collect();
    let passed: Vec<String> = rows
        .iter()
        .map(|row| format!("| {} |", cells(row)[0]))
        .filter(|cell| cell != workload && !others.iter().any(|(start, _)| cell.starts_with(start)))
        .collect();
    rows_say(&passed, LIVE_RUN_PASSED);
    assert_eq!(rows.len(), passed.len() + others.len() + 1);
    // each page, the words of the result, and the words that are gone
    let pages: [(&str, &[&str], &[&str]); 3] = [
        (
            PALETTE_CLUSTERS_PAGE,
            &[
                "shows each error code of the table, and that the version keeps its content. It shows the HTTP status of the move alone.",
                "shows the `verify` of the second row on a cluster with nine profiles.",
                "The record of `wilma` verifies while the edit in place of `wilma-security` waits.",
                "The variables endpoint gives each profile the new value, and `compare` of the records exits `0`.",
            ],
            &["asks each route.", "shows the second row on a cluster"],
        ),
        (
            LIVE_EXAMPLE_PAGE,
            &[
                "A live run shows it: a plan right after `just live-platform-up` finds no change.",
                "So the images of `bitnamilegacy` work for each pack of the registry Bitnami.",
                "the job of keycloak-config-cli failed once",
                "replace-status`: the uid of `wilma`, then the uid of the profile two times.",
            ],
            &[
                "It also tests that a plan after the apply gives the same values and the same variable.",
            ],
        ),
        (
            LIVE_RUNS_PAGE,
            &["A live run of case 2 shows the refusals of"],
            &["The judged checks of case 2 state what the code of Palette shows"],
        ),
    ];
    pages_say(&pages);
}

/// The second live window of Wave 22 ran the scripts of the facts on provider 0.30.9, on AWS,
/// EKS, and GKE (#1132, #1136). The test reads the result of each row of "The release of the
/// provider" in `live-runs.md`. It also reads the pages that named a result of 0.30.1 or 0.30.7,
/// and give the code of 0.30.9 where it does the same.
#[test]
fn each_row_of_the_release_of_the_provider_gives_its_result_on_0_30_9() {
    let passed = [
        "| The build and the baseline |",
        "| `version-bump-flag`, `version-bump-clone` |",
        "| `version-bump-skip-destroy` |",
        "| `version-own-state`, `version-string-as-given` |",
        "| `tags-are-labels` |",
        "| `template-lock-cluster-create`, ",
        "| `tag-stored-as-authored` |",
        "| The rule `provider-timeout-success` |",
        "| `cluster-variable-change`, `delete-in-progress` |",
        "| `cluster-group-config`, `cluster-group-limit-units` |",
        "| The rule `provider-eks-azs` |",
        "| The platform cluster |",
    ];
    rows_say(&passed, LIVE_RUN_PASSED);
    // the result of each other row, and the part of a row that has no live run
    let others = [
        (
            "| `cluster-variable-change`, `delete-in-progress` |",
            "After the update, the audit log of cluster A has the entry of the change of the variables.",
        ),
        (
            "| The rule `provider-timeout-success` |",
            "`gke.sh` passed 15 checks, and failed 0. No pack went into the state `Error`.",
        ),
        (
            "| The rule `provider-timeout-success` |",
            "The code of the provider shows it; no live run shows it yet.",
        ),
        (
            "| The standing profiles of the contract |",
            "A live run gave a plan that adds and destroys nothing.",
        ),
    ];
    for (start, result) in others {
        rows_say(&[start], result);
    }
    // the rows above are each row of the table
    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    let release = section(&runs, "## The release of the provider");
    let named: BTreeSet<&str> = passed
        .into_iter()
        .chain(others.map(|(start, _)| start))
        .collect();
    assert_eq!(
        table_rows(release, "| Fact or rule |").len(),
        named.len(),
        "{release}"
    );
    // each page, the words of a result or of a part with no result, and the words that are gone
    let pages: [(&str, &[&str], &[&str]); 5] = [
        (
            LIVE_RUNS_PAGE,
            &[
                "The last window ran the example on 0.30.9, on AWS, EKS, and GKE. It ran `baseline.sh`, `in-place.sh`, `version-states.sh`, `cluster.sh`, `fleet.sh`, `cluster-group.sh`, `template.sh`, `tag-only.sh`, `platform.sh`, `preflight-plan.sh aws`, `eks.sh`, and `gke.sh`. It also ran the plan of `contract-profiles.sh up`. No fact of Palette changed on 0.30.9.",
                "The code of 0.30.9 does not read it either. A live run of `eks.sh` on 0.30.9 passed: see [The release of the provider](#the-release-of-the-provider).",
                "| Fact or rule | Live script | Result on 0.30.9 |",
            ],
            &[
                "No live window has run the example on 0.30.9 yet.",
                "`eks.sh` has no result on 0.30.7",
                "lists what the next window runs.",
                "The code of 0.30.7 does not read",
                "the facts below have no result yet",
                "the example and the scripts of the facts below on 0.30.7",
                "Provider 0.30.1 does not read `cloud_config.azs` of an EKS cluster back",
            ],
        ),
        (
            PALETTE_PROFILES_PAGE,
            &["A live run of provider 0.30.1 shows it, and the code of 0.30.9 does the same."],
            &[
                "not the new value (provider 0.30.1).",
                "the code of 0.30.7 does the same.",
            ],
        ),
        (
            PALETTE_CLUSTERS_PAGE,
            &[
                "Provider 0.30.1 and 0.30.7 send a new version of a profile in that form, and the code of 0.30.9 does the same.",
                "After the change of a field, `compare` of the cluster copy finds no change",
                "No check runs `compare` after the delete.",
            ],
            &[
                "Provider 0.30.1 sends a new version",
                "does not change, so `compare` of the cluster copy finds no change.",
            ],
        ),
        (
            PALETTE_LIMITS_PAGE,
            &[
                "When an item names a live run, the run shows a fact beside the rule, and not the rule itself.",
            ],
            &["No live run checks them, so strata makes no claim that depends on them."],
        ),
        (
            LIVE_EXAMPLE_PAGE,
            &[
                "Live runs of provider 0.29.7 and 0.30.1 show it, and the code of 0.30.9 does the same.",
                "during the create also ends the apply in this way. The code of the provider shows it; no live run shows it yet.",
            ],
            &[
                "(provider 0.29.7 and 0.30.1)",
                "the code of 0.30.7 does the same.",
            ],
        ),
    ];
    pages_say(&pages);
}

/// "The release of the provider" in `live-runs.md` lists each change of a release after the last
/// live window (#1136). Each change names the live script that shows it on the release. Each script
/// that a row names is a script of the live example, and each recipe is a recipe of the justfile.
#[test]
fn each_change_of_a_release_of_the_provider_names_a_live_script_that_exists() {
    let runs = read(&docs().join(LIVE_RUNS_PAGE));
    let release = section(&runs, "## The release of the provider");
    let changes = table_rows(release, "| Release |");
    assert!(!changes.is_empty(), "{release}");
    for row in &changes {
        let named = code_spans(&row[3]);
        assert!(
            !named.is_empty(),
            "the change {:?} names no live script",
            row[1]
        );
        for name in named {
            match name.strip_prefix("just ") {
                Some(name) => assert!(!recipe(name).is_empty(), "no recipe {name:?}"),
                None => {
                    let file = name.split_whitespace().next().unwrap_or_default();
                    assert!(live_script(file).is_file(), "no live script {file:?}");
                }
            }
        }
    }
}

/// Each page of the observer has a title of its own, and the page and `SUMMARY.md` give it the same.
/// Two pages had the title "The API of the observer". A link in the book names a page by its title.
#[test]
fn each_page_of_the_observer_has_its_own_title_and_the_summary_gives_the_same() {
    let summary = read(&docs().join(SUMMARY_PAGE));
    let mut titles = BTreeSet::new();
    for page in observer_book_pages() {
        let line = summary
            .lines()
            .find(|l| l.contains(&format!("(./{page})")))
            .unwrap_or_else(|| panic!("SUMMARY.md lacks {page}"));
        let listed = line
            .split_once('[')
            .and_then(|(_, rest)| rest.split_once(']'))
            .map(|(title, _)| title)
            .unwrap();
        let heading = read(&docs().join(page));
        let heading = heading.lines().next().unwrap().trim_start_matches("# ");
        assert_eq!(listed, heading, "{page}");
        assert!(
            titles.insert(listed.to_string()),
            "two pages are '{listed}'"
        );
    }
}

/// A reader of the observer runs it. The pages for that reader name no person and no plan of the
/// project. The pages of the observer name no maintainer.
#[test]
fn the_pages_for_a_reader_name_no_person_and_no_plan_of_the_project() {
    for dir in ["automation", "use-cases", "reference"] {
        for file in walk(&docs().join(dir)) {
            if file.extension().is_none_or(|e| e != "md") {
                continue;
            }
            let text = read(&file);
            for refused in ["brett", "Wave 15", "#637", "the lead"] {
                assert!(
                    !text.contains(refused),
                    "{} names {refused:?}",
                    file.display()
                );
            }
        }
    }
    for page in &OBSERVER_PAGES {
        let text = read(&docs().join(page));
        assert!(
            !text.to_lowercase().contains("maintainer"),
            "{page} names a maintainer"
        );
    }
}

/// The book names Palette as the owner of the event that the alerts stand in for. It states the
/// condition that removes the alerts: a component of Palette for a published version that changed.
#[test]
fn the_book_names_palette_as_the_owner_of_the_event_and_the_condition_that_removes_the_alerts() {
    let gaps = one_line(&read(&docs().join(PALETTE_PROFILES_PAGE)));
    for fact in [
        "### An event when a published version changes",
        "Palette has no component for a published version that changed, for a moved image, or for a newer version.",
        "| `drift`, for `published-changed`, `overwritten`, `renamed`, and `gone` | Palette | Palette adds a component for a published version that changed.",
        "| `drift`, for `cluster-differs` and `image-id-changed` | Palette | Palette adds an event for a cluster that differs from its release.",
        "| `image` | Palette | A route or an event of Palette gives the digest that a pod runs.",
        "| `newer` | Palette | Palette adds a component for a newer version of a pack.",
        "| `lost` | The observer | Nothing removes it.",
    ] {
        assert!(gaps.contains(fact), "the list of the gaps lacks {fact:?}");
    }
    let boundary = one_line(&read(&docs().join(BOUNDARY_PAGE)));
    for fact in [
        "[An event when a published version changes](./internals/palette/profiles.md#an-event-when-a-published-version-changes)",
        "Palette owns the event, and strata removes the news `drift` of the published kinds when Palette adds it.",
        "The observer sends nothing about health: Palette owns that.",
        "When a route of Palette gives the digest that a pod runs, strata removes the read and the news `image`.",
    ] {
        assert!(
            boundary.contains(fact),
            "the page of the scope lacks {fact:?}"
        );
    }
    let service = one_line(&read(&docs().join(OBSERVER_PAGE)));
    assert!(
        service.contains(
            "Palette is the owner of that event. When Palette adds it, strata removes the news `drift` of the published kinds from the alerts."
        ),
        "the page of the service names no condition"
    );
}

/// The step of the records shows the names of the files and no byte of them. The first bytes of a
/// compressed record change with the compressor. A run of the check of the book failed on them once.
#[test]
fn the_step_of_the_records_shows_the_names_of_the_files_and_no_byte_of_a_record() {
    let shown = repo_file(&output_file("observer-records"));
    // "H4sI" is the start of a gzip file in base64, and "eyJ" is the start of a JSON object.
    for bytes in ["H4sI", "eyJ"] {
        assert!(!shown.contains(bytes), "the output shows bytes: {shown}");
    }
    for name in [
        "  meta.json",
        "  aws-stack_1.0.0.json.gz",
        "  platform-addons_1.0.0.json.gz",
    ] {
        assert!(
            shown.lines().any(|line| line == name),
            "no line {name:?} in {shown}"
        );
    }
}

/// A test tag of the image holds the binary of the last release, and the page of the image says so.
#[test]
fn the_page_of_the_image_says_that_a_test_tag_cannot_run_a_new_flag_of_strata() {
    let page = one_line(&read(&docs().join(OBSERVER_DEPLOY_PAGE)));
    for fact in [
        "A test tag holds the `strata` binary of the last release, and never the binary of the commit.",
        "So a test tag cannot run a change that adds a flag of `strata` in the same pull request",
        "A maintainer runs such a check on the image of the release.",
    ] {
        assert!(page.contains(fact), "the page of the image lacks {fact:?}");
    }
}

/// The recipe and the script of the role name no person, and the page for a maintainer says "a
/// maintainer".
#[test]
fn the_recipe_and_the_script_of_the_role_name_no_person() {
    for file in ["justfile", "examples/live/observer-role.sh"] {
        let text = repo_file(file);
        assert!(
            !text.to_lowercase().contains("brett"),
            "{file} names a person"
        );
    }
    assert!(repo_file("justfile").contains("with the role under test is for a maintainer."));
    assert!(repo_file("examples/live/observer-role.sh").contains("tenant is for a maintainer."));
}

/// The review of slice 1 named statements that the code or a live run does not back. The
/// pages no longer hold them, and they hold what the code and the runs show.
#[test]
fn the_pages_of_the_observer_no_longer_hold_the_statements_that_nothing_backs() {
    let mut text = String::new();
    for page in observer_book_pages() {
        text.push_str(&read(&docs().join(page)));
        text.push('\n');
    }
    text.push_str(&read(&docs().join(LOOP_PAGE)));
    text.push_str(&read(&docs().join(PALETTE_CLUSTERS_PAGE)));
    text.push_str(&read(&docs().join(LIVE_RUNS_PAGE)));
    text.push_str(&read(&docs().join(LIVE_EXAMPLE_PAGE)));
    let text = one_line(&text);
    for old in [
        "A removal is clean",
        "a few minutes old",
        "as `strata behind` gives it",
        "counts the values that Palette masks",
        "never enter the process",
        "never enters the process",
        "gets `Connection refused`",
        "ServiceUnavailable",
        "Palette does not report such an edit",
        "a person changed its copy on the cluster",
        "still runs the content that the record holds",
        "reads the cluster and each profile that it runs",
        "This bends the rule",
        "the reach of its user",
        "hit one profile",
        "with no field to spare",
        "brings it back",
        "comes off",
        "the finding goes in the next",
        "Making the user is for brett",
        "replaces the figures on #637",
        "It keeps no list of what it applied",
        "Palette has no request for it",
        "at each merge that changes a record",
        "The code of Palette shows that **Project Viewer**",
        "`<name>.json.gz` file for each profile",
        "`scope` is `tenant` when `source.projectUid` is empty, and `project` otherwise. `upstream`",
        "reach for strata",
    ] {
        assert!(!text.contains(old), "the book still says {old:?}");
    }
    for new in [
        "Palette deletes the Deployment. No run shows what happens to the namespace.",
        "Delete the namespace with `kubectl delete namespace strata-observer`, so that the cluster no longer holds the key.",
        "the copy that Palette holds for the cluster",
        "the next content cycle clears the finding",
        "`<name>_<version>.json.gz` file for each profile version",
        "The profile row holds `scope`",
        "Palette applies the objects that the content names. An object that the content no longer names stays.",
        "The check `no-repave` of [observer.sh](../development/live-runs.md#observersh) shows it.",
        "The example shows only the lines of the cycles",
        "The bytes can reach memory, but they reach no type of the observer. So no answer and no log carries them.",
        "The cluster runs at least one record, and each side or `compare` fails.",
    ] {
        assert!(text.contains(new), "the book lacks {new:?}");
    }
}

/// The deploy steps say where the records script comes from and name three settings. The page of
/// the live runs and the page of the facts of Palette agree on the cases that no run shows.
#[test]
fn the_install_steps_say_where_the_script_comes_from_and_the_two_pages_of_palette_agree() {
    let steps = one_line(&read(&docs().join(OBSERVER_PAGE)));
    for needle in [
        "Get `deploy/observer/` and `scripts/ci/observer-records.sh` from the repository of strata, at the tag of your release.",
        "a ConfigMap with three settings",
        "bind it to a group of your team",
    ] {
        assert!(
            steps.to_lowercase().contains(&needle.to_lowercase()),
            "the install lacks {needle:?}"
        );
    }
    assert!(!steps.contains("two settings"));

    let clusters = one_line(&read(&docs().join(PALETTE_CLUSTERS_PAGE)));
    let limits = one_line(&read(&docs().join(PALETTE_LIMITS_PAGE)));
    assert!(
        clusters.contains("No run shows what Palette does with a namespace that the layer owns.")
    );
    assert!(
        clusters.contains(
            "| The same, for an object that an earlier edit dropped | No run shows this."
        )
    );
    assert!(limits.contains(
        "No run shows what Palette does with an object that an earlier edit dropped from the manifest, or with a namespace that the layer owns."
    ));
}

/// Step 6 of the deploy states the three points of Cloud Run as results. A live run gave two of
/// them. The lab machine has no IPv6 route. So a failed `curl -6` shows a fault of the route of the
/// machine, and the page says so.
#[test]
fn step_6_of_the_deploy_states_the_three_results_of_cloud_run() {
    let page = one_line(&read(&docs().join(REPORT_ENDPOINT_PAGE)));
    let from = page
        .find("6. Know three points of Cloud Run")
        .expect("step 6");
    let step = &page[from..from + page[from..].find("7. Name the address").expect("step 7")];
    for needle in [
        "**The last entry of `X-Forwarded-For` is the address of the client.** Valid reports with another forged first entry each count as one sender.",
        "The service refuses them at the limit with 429. A control with no forged header also gets 429.",
        "A bad body spends no limit, so the check needs valid reports.",
        "**IPv6.** The service publishes IPv6 addresses, so a sender can reach it on IPv6. The rule of the /64 network has an effect.",
        "The lab machine has no IPv6 route, and `curl -6` exits 7. So no live request shows the rule, and the tests of `network_of` show it.",
        "A failed `curl -6` shows a fault of the route of the machine, not a fault of the service.",
        "**A slow body.** 12 connections, above the 8 requests that the service takes at a time, each sent a body one byte in a second. A quick request beside them took 0.20 s.",
        "So a slow body holds up nothing that a sender sees. No run shows where the front end buffers.",
    ] {
        assert!(step.contains(needle), "step 6 lacks {needle:?}: {step}");
    }
    for old in [
        "If the connection fails",
        "has no effect",
        "Cloud Run buffers a slow body",
    ] {
        assert!(!step.contains(old), "step 6 still says {old:?}");
    }
    // the page names the 8 requests at a time that the deploy sets
    assert!(repo_file("deploy/report/deploy.sh").contains("--concurrency 8"));
}

/// `strata report` adds two changes that break code outside the crate. One is a required method of
/// the public trait `Renderer`. The other is a variant of `Error`, which is not
/// `#[non_exhaustive]`. The section of release 0.27.0 sits above the one of release 0.26.0. The
/// section of the Rust library links to each section of a release, and the section gives the action for
/// each change.
#[test]
fn the_section_of_release_0_27_0_gives_the_action_for_the_two_breaking_changes_of_the_report() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    assert_release_above(&page, "0.27.0", "0.26.0");

    let rust_library = section(&page, "## The Rust library");
    assert!(
        one_line(rust_library).contains("Sixteen sections list the changes that need action"),
        "the section of the Rust library does not name sixteen sections"
    );
    for anchor in [
        "(#release-0430-changes-that-need-action)",
        "(#release-0420-changes-that-need-action)",
        "(#release-0410-changes-that-need-action)",
        "(#release-0400-changes-that-need-action)",
        "(#release-0390-changes-that-need-action)",
        "(#release-0380-changes-that-need-action)",
        "(#release-0370-changes-that-need-action)",
        "(#release-0360-changes-that-need-action)",
        "(#release-0350-changes-that-need-action)",
        "(#release-0340-changes-that-need-action)",
        "(#release-0330-changes-that-need-action)",
        "(#release-0280-changes-that-need-action)",
        "(#release-0270-changes-that-need-action)",
        "(#release-0260-changes-that-need-action)",
        "(#release-0250-changes-that-need-action)",
        "(#release-0240-changes-that-need-action)",
    ] {
        assert!(
            rust_library.contains(anchor),
            "the section of the Rust library lacks {anchor}"
        );
    }

    let release = section(&page, "## Release 0.27.0: changes that need action");
    let library = section(release, "### For a user of the library of strata");
    let renderer = block(library, "`render::Renderer`");
    for needed in ["`render_report`", "required", "Add `fn render_report"] {
        assert!(renderer.contains(needed), "the item lacks {needed:?}");
    }
    let error = block(library, "`error::Error`");
    for needed in [
        "`LogInvalid`",
        "`#[non_exhaustive]`",
        "wildcard arm",
        "Add a `_` arm",
    ] {
        assert!(error.contains(needed), "the item lacks {needed:?}");
    }
}

/// Release 0.35.0 removes the old names `--packs` and `--applied` of `strata list` (#862). So no
/// file that `git grep` of the criterion reads names them, except the compatibility page. On that
/// page, only two lines name them. One is the line of release 0.35.0 on the removal. The other is
/// the line of release 0.34.0, which links to the section of release 0.35.0 above it.
#[test]
fn only_the_compatibility_page_names_the_old_names_packs_and_applied_of_list() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let names_old = |text: &str| text.contains("--packs") || text.contains("--applied");
    let named = tracked_files_whose_text(
        root,
        &["src", "examples", "scripts", BOOK_FOLDER],
        names_old,
    );
    assert_eq!(named, [book_file(COMPATIBILITY_PAGE)]);

    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let mut rest = one_line(&page);
    for (release, anchor) in [
        (
            "0.35.0",
            "**`strata list` refuses the old names `--packs` and `--applied`.**",
        ),
        (
            "0.34.0",
            "**`list --detail` replaces `--packs` and `--applied`.**",
        ),
    ] {
        let line = block(&page, anchor);
        assert!(
            release_section(&page, release).contains(&line),
            "the line {anchor} is not in the section of release {release}"
        );
        rest = rest.replacen(&line, "", 1);
    }
    let left: Vec<String> = sentences(&rest)
        .into_iter()
        .filter(|sentence| names_old(sentence))
        .collect();
    assert!(
        left.is_empty(),
        "the page names an old name outside the two lines on the removal: {left:?}"
    );

    assert_release_above(&page, "0.35.0", "0.34.0");
    let release = release_section(&page, "0.35.0");
    for needed in [
        "`--packs`",
        "`--applied`",
        "unexpected argument",
        "exit code `2`",
        "`--detail`",
    ] {
        assert!(release.contains(needed), "the section lacks {needed:?}");
    }
    assert!(
        release_section(&page, "0.34.0")
            .contains("[Release 0.35.0](#release-0350-changes-that-need-action) removes them"),
        "the line of release 0.34.0 on the old names does not link to release 0.35.0"
    );
}

/// The criteria of #894 change the markdown form, the CI drop-ins, and the library of strata. The
/// section of release 0.36.0 sits above the one of release 0.35.0, and it names each change.
#[test]
fn the_section_of_release_0_36_0_names_each_change_of_the_markdown_of_a_quoted_text() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    assert_release_above(&page, "0.36.0", "0.35.0");
    let release = release_section(&page, "0.36.0");
    for needed in [
        "`#&#8203;12`",
        "`GH-12`",
        "`<summary>`",
        "`\\|`",
        "carriage return",
        "`verify-report.sh`",
        "`text::markdown_line`",
        "`text::LINE_ENDS`",
    ] {
        assert!(release.contains(needed), "the section lacks {needed:?}");
    }
}

/// Release 0.27.0 removed the old paths of the modules that moved to `model/`, and the deprecated
/// constants of a cluster state. The section of the release gives the new path for each, and the
/// page no longer says that the old paths stay.
#[test]
fn the_section_of_release_0_27_0_gives_the_new_path_for_each_removed_old_path() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let release = section(&page, "## Release 0.27.0: changes that need action");
    let library = section(release, "### For a user of the library of strata");
    let paths = block(library, "The old paths of the types of Palette are gone");
    for needed in [
        "`strata::cloud`",
        "`strata::content::layer`",
        "`strata::model::<module>`",
        "(#the-rust-library)",
    ] {
        assert!(paths.contains(needed), "the item lacks {needed:?}");
    }
    let constants = block(library, "`ops::RUNNING_STATE`");
    for needed in [
        "`ops::ERROR_STATE`",
        "`ops::DELETED_STATE`",
        "`model::cluster_state`",
        "`ClusterState::Running.is(text)`",
    ] {
        assert!(constants.contains(needed), "the item lacks {needed:?}");
    }

    let rust_library = one_line(section(&page, "## The Rust library"));
    assert!(
        rust_library.contains("release 0.27.0 removed the old paths"),
        "the page does not say that release 0.27.0 removed the old paths"
    );
    assert!(
        !rust_library.contains("They stay for one minor release"),
        "the page says that the constants of a state stay"
    );
}

// ---- the release notes and the text at the end of Wave 13 --------------------------------------

/// One part of the section of release 0.27.0 in compatibility.md, as one line. The part starts at
/// the heading `heading` and ends at the next heading of its level.
fn release_0_27_0_part(heading: &str) -> String {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let release = section(&page, "## Release 0.27.0: changes that need action");
    one_line(section(release, heading))
}

/// The section of release 0.27.0 said nothing of the rule `eks-ami-type` and of five changes of
/// `strata-preflight` that can break a script or a pipeline. Each one has its action.
#[test]
fn the_section_of_release_0_27_0_names_each_change_of_strata_preflight_that_can_break_a_script() {
    let part = release_0_27_0_part("### For a user of the command line or of a document");
    for needle in [
        // the rule that left the catalog
        "**`strata-preflight`: the rule `eks-ami-type` is gone.**",
        "`--rule eks-ami-type` is a `usage` error with exit `2`, because the id is not in the catalog.",
        "With `--strict`, such a pool gave exit `1`, and now it gives exit `0`.",
        "A run of your ledger that names `eks-ami-type` counts for no rule.",
        "A run of your ledger that names `iam-ten-policies` counts for no rule. Rename it in `rule:`.",
        // the five changes
        "**`strata-preflight --promotion --release` counts only the runs of that release.**",
        "`gke-no-release-channel` is `demote` for each release below 4.11.",
        "`--promotion --release 4.10` gave exit `0` in 0.26.0, and it gives exit `1` now.",
        "A rule with older runs alone shows `no runs, older runs <n>`.",
        "`static-subnets` and `sg-name-collision` are in the `palette` tier.** `--tier cloud` does not run them.",
        "`aws-quotas`, `gcp-quotas`, and `azure-vcpu-quota` need the key and `spec.cloudAccountUid`.**",
        "A run with no key shows `NOT RUN` for them, and the readiness falls.",
        "A pool whose type the route does not list fails the rule.",
        "`instance-offering` sends `cpuGtEq=0&memoryGtEq=0`.** A small type, such as `t3.small`, no longer fails the rule.",
        // the command and the message that the draft of the review marked
        "**`strata report` is a new command.**",
        "Write `strata compare report <B>` for such a ref.",
        "**`api`: the message for a 403 with `ProjectUidIsNotEmpty` changed.**",
    ] {
        assert!(
            part.contains(needle),
            "the part of the command line lacks {needle:?}"
        );
    }
}

/// The item whose `id` is `id` in the list `list` of the YAML document `doc`, such as a rule of
/// `strata-preflight`.
fn item_with_id<'a>(doc: &'a serde_yaml::Value, list: &str, id: &str) -> &'a serde_yaml::Value {
    doc[list]
        .as_sequence()
        .and_then(|items| items.iter().find(|item| item["id"] == id))
        .unwrap_or_else(|| panic!("the document has no item {id} in {list}"))
}

/// The rule `gke-no-release-channel` has the range `<4.11`, so the section says "below 4.11", and
/// the example of the page uses a release in that range.
#[test]
fn compatibility_says_that_gke_no_release_channel_is_demoted_below_4_11_only() {
    let rules = repo_yaml("crates/strata-preflight/rules/kubernetes.yaml");
    let rule = item_with_id(&rules, "rules", "gke-no-release-channel");
    assert_eq!(rule["releases"], "<4.11", "{rule:?}");

    let page = one_line(&read(&docs().join(COMPATIBILITY_PAGE)));
    assert!(
        page.contains("`gke-no-release-channel` is `demote` for each release below 4.11, the range of the rule."),
        "the page does not give the range of the rule"
    );
    for old in [
        "is `demote` for each release until the ledger holds a run of the lab with a release",
        "`strata-preflight --promotion --release 4.11` counts the runs of `4.11` alone.",
    ] {
        assert!(!page.contains(old), "the page still says {old:?}");
    }
}

/// The section lacked six changes of the library `strata-preflight` that do not build. The text of
/// the 5xx said that each 5xx other than a named code is an error.
#[test]
fn the_section_of_release_0_27_0_names_each_change_of_the_library_of_strata_preflight() {
    let part = release_0_27_0_part("### For a user of the library of strata-preflight");
    for needle in [
        "The list [After 0.26.0](#the-rust-library) gives the details.",
        "`confidence::promotion` has a third argument, `release: Option<&str>`.",
        "Give `None` for the result of 0.26.0.",
        "`confidence::Ledger::counts_for` counts a run with no release for no release.",
        "`confidence::Counts` has the new field `older: Vec<String>`",
        "`confidence::Confidence` has the new field `older_runs: u32`",
        "`confidence::PromotionReport` has the new field `release: Option<String>`.",
        "`confidence::Confidence::text` gives `no runs` for no run. It ends with `older runs <n>` when `older_runs` is not `0`.",
        "`rule::Check::Exec` holds a `rule::ExecCheck`.",
        "`Check::Exec(ExecCheck { argv, needs, timeout, palette: None, also: Vec::new(), expr })`",
        "`probe::Ran::Exec` has the new fields `also: Option<String>` and `request: Option<probe::Call>`.",
        "The catalog has no `eks-ami-type`, and `iam-ten-policies` is `iam-role-policy-quota`.",
        "`Catalog::rule(\"iam-ten-policies\")` gives `None`.",
    ] {
        assert!(
            part.contains(needle),
            "the part of the library of strata-preflight lacks {needle:?}"
        );
    }
}

/// A refusal of a validate route with HTTP 500 is an answer with no code in the list, for both
/// backends. The text said that `&[]` gives the result of 0.26.0, and that each 5xx other than a
/// named code is an error. Both are false for the refusal of a validate route.
#[test]
fn compatibility_says_that_a_refusal_of_a_validate_route_is_an_answer_with_no_code_in_the_list() {
    let page = one_line(&read(&docs().join(COMPATIBILITY_PAGE)));
    let want = "So is a refusal of a validate route, such as `POST /v1/spectroclusters/{cloud}/validate`, as in 0.26.0.";
    assert_eq!(
        page.matches(want).count(),
        2,
        "the Rust library and the section of release 0.27.0 must each state {want:?}"
    );
    for needle in [
        "For `LiveBackend`, `&[]` gives the result of 0.26.0.",
        "For `FixtureBackend`, an entry with another 5xx is now an error, where 0.26.0 gave a `Response`",
        "is still `ERROR`, except a refusal of a validate route such as `POST /v1/spectroclusters/{cloud}/validate`.",
        "or for a refusal of a validate route.",
    ] {
        assert!(page.contains(needle), "the page lacks {needle:?}");
    }
    for old in [
        "Give `&[]` to get the result of 0.26.0.",
        "and an error for each other 5xx.",
        "Give `&[]` for the result of 0.26.0. A 5xx whose `code` is in the list is a `Response` with `ok: false`. Each other 5xx is an error.",
        "A 5xx with a code that the check does not name is still `ERROR`. The loader",
        "the check would read the refusal",
    ] {
        assert!(!page.contains(old), "the page still says {old:?}");
    }
}

/// Each row of `live-runs.md` that has no result gives its reason. A reason follows `no result yet`
/// after a colon, or after the words `for this form of the check`.
#[test]
fn each_row_of_live_runs_with_no_result_gives_its_reason() {
    let page = one_line(&read(&docs().join(LIVE_RUNS_PAGE)));
    let lower = page.to_lowercase();
    let mut found = 0;
    for (at, _) in lower.match_indices(NO_RESULT_YET) {
        found += 1;
        let rest = &page[at + NO_RESULT_YET.len()..];
        assert!(
            rest.starts_with(": ") || rest.starts_with(" for this form of the check: "),
            "a place with no result gives no reason: {}",
            &page[at.saturating_sub(120)..(at + 60).min(page.len())]
        );
    }
    assert!(found > 0, "the page has no row without a result");
}

/// The rows that the end-of-wave review named for #390, #391, #530, #393, #539, #543, #540, #531,
/// #515, #554, and #567 have their results. So have the rows of the send of the report, the
/// listing of the filters, and the log of the unknown values. The rows of the other engines of the
/// plan say what they wait for.
#[test]
fn the_rows_that_the_review_named_have_their_results_or_say_what_they_wait_for() {
    let page = read(&docs().join(LIVE_RUNS_PAGE));
    // An item of contract.sh, #531, and the pools each have many rows, and the review named each
    // row. `rows_with_a_result` finds only the first row of a start. So a filter finds each row, and
    // `has_a_result` reads it.
    let contract = section(&page, "## contract.sh");
    for item in [
        "#390", "#393", "#530", "#539", "#540", "#543", "#554", "#567", "#576",
    ] {
        let rows: Vec<&str> = contract
            .lines()
            .filter(|l| l.starts_with("| `contract.json` | ") && l.contains(item))
            .collect();
        assert!(!rows.is_empty(), "contract.sh has no row for {item}");
        assert!(rows.iter().all(|r| has_a_result(r)), "{item}: {rows:?}");
    }
    let profiles = section(&page, "## contract-profiles.sh");
    for row in profiles.lines().filter(|l| l.contains("#531")) {
        assert!(has_a_result(row), "{row}");
    }
    let tiers = section(&page, "## tiers.sh");
    let pool: Vec<&str> = tiers
        .lines()
        .filter(|l| l.starts_with("| `pool-"))
        .collect();
    assert_eq!(pool.len(), 9, "{pool:?}");
    assert!(pool.iter().all(|r| has_a_result(r)), "{pool:?}");
    let plan = section(&page, "## preflight-plan.sh");
    rows_with_a_result(
        plan,
        &[
            "| `instancetypes-cpu` |",
            "| `instancetypes-default-filter` |",
            "| `vpcs-route-keys` |",
            "| `zones-route-keys` |",
            "| `sgs-route-keys` |",
        ],
    );

    let send = section(&page, "## report-send.sh");
    rows_with_a_result(
        send,
        &["| `send-1`", "| `send-2`", "| `repeat-1`", "| `repeat-2`"],
    );
    // #574 gave the endpoint a label of its own, and a live run found the issue under it
    let issue = rows_with_a_result(send, &["| `issue`"])[0];
    assert!(issue.contains("`unknown-value`"), "{issue}");
    rows_with_a_result(section(&page, "## fleet.sh"), &["| `filters-project`"]);
    rows_with_a_result(section(&page, "## loop.sh"), &["| `report-log`"]);
    assert!(
        one_line(plan).contains(
            "The other engines have no result yet: the live window ran the plan on AWS alone."
        ),
        "the section of the plan does not say why the other engines have no result"
    );
}

/// The default filter of the GCP and Azure instance type routes, and the annotation `freeCredit`
/// of an AWS account, come from the code of Palette. No run shows them, so `limits.md` states them
/// and `validate-routes.md` links there. A fact of `limits.yaml` holds each one.
#[test]
fn the_rules_of_the_instance_type_routes_that_only_the_code_of_palette_gives_are_in_limits() {
    let limits = one_line(&read(&docs().join(PALETTE_LIMITS_PAGE)));
    for needle in [
        "**The default filter of the GCP and Azure instance type routes.** They list only the types with 2 vCPUs or more and 4 GiB of memory or more, when the query does not say. Strata sends `cpuGtEq=0&memoryGtEq=0` to each route.",
        "**An AWS account with the annotation `freeCredit` set to `true`.** The AWS instance type route lists only the types with up to 4 vCPUs and 8 GiB of memory for such an account.",
    ] {
        assert!(limits.contains(needle), "limits.md lacks {needle:?}");
    }

    let routes = one_line(&read(&docs().join(VALIDATE_ROUTES_PAGE)));
    for old in [
        "The code of Palette gives the same default to the GCP and Azure routes",
        "freeCredit",
        "A run shows that `m3.large` is absent.",
        "This comes from the code of Palette, and no run shows it.",
    ] {
        assert!(
            !routes.contains(old),
            "validate-routes.md still says {old:?}"
        );
    }
    for needle in [
        "A call by hand shows that `m3.large` is absent.",
        "No run shows this default on GCP and Azure: see [What the source of Palette says](limits.md#what-the-source-of-palette-says).",
    ] {
        assert!(
            routes.contains(needle),
            "validate-routes.md lacks {needle:?}"
        );
    }

    let facts = repo_yaml("xtask/facts/limits.yaml");
    for id in [
        "limit-instance-type-default-filter",
        "limit-instance-type-free-credit",
    ] {
        let fact = item_with_id(&facts, "facts", id);
        assert_eq!(
            fact["unchecked"],
            "The page states the rule from the source of Palette, and no run shows it.",
            "{id}"
        );
    }
}

/// The sentences of the book that the review at the end of Wave 13 found over the limits. A
/// sentence has the limit of its entry, and a block has six sentences at most.
#[test]
fn the_sentences_that_the_review_at_the_end_of_wave_13_named_keep_to_the_limits() {
    let blocks = [
        (
            QUICKSTART_PAGE,
            "[Palette gives a value that strata does not know]",
            MOST_WORDS,
        ),
        (
            USE_CASES_PAGE,
            "[Palette gives a value that strata does not know]",
            MOST_WORDS,
        ),
        (SETTINGS_PAGE, "| `XDG_STATE_HOME` |", MOST_WORDS),
        (
            PREFLIGHT_TIERS_PAGE,
            "Palette lists some facts of a cloud account",
            MOST_WORDS,
        ),
        (
            PREFLIGHT_INTERNALS_PAGE,
            "When a report names a release",
            MOST_WORDS,
        ),
        (
            PREFLIGHT_INTERNALS_PAGE,
            "A rule that no run proved on the release",
            MOST_WORDS,
        ),
        (PREFLIGHT_RULES_PAGE, "| `palette` | `method`,", MOST_WORDS),
        (PREFLIGHT_RULES_PAGE, "| `exec` | `argv`,", MOST_WORDS),
        (LIVE_EXAMPLE_PAGE, "| `aws_profile` |", MOST_WORDS),
        (
            FACTS_PAGE,
            "Strata depends on facts about Palette.",
            MOST_WORDS,
        ),
        (FACTS_PAGE, "| `table` | Only a fact", MOST_WORDS),
        (FACTS_PAGE, "| `palette` | Only a fact", MOST_WORDS),
        (
            FACTS_PAGE,
            "Name the live checks that prove the fact.",
            MOST_WORDS_IN_A_PROCEDURE,
        ),
        (
            FACTS_PAGE,
            "`just docs-check` and `just docs-examples` run each chapter",
            MOST_WORDS,
        ),
        (
            FACTS_PAGE,
            "The stand-in puts the query in the name",
            MOST_WORDS,
        ),
        (
            FACTS_PAGE,
            "An answer with no value at the field",
            MOST_WORDS,
        ),
        (
            FACTS_PAGE,
            "A fact can name the values of a closed set",
            MOST_WORDS,
        ),
        (
            FACTS_PAGE,
            "Prove the fact again with its live checks.",
            MOST_WORDS_IN_A_PROCEDURE,
        ),
        (
            FACTS_PAGE,
            "Prove the value again.",
            MOST_WORDS_IN_A_PROCEDURE,
        ),
        (
            REPORT_REFERENCE_PAGE,
            "The note of an unknown value can end with",
            MOST_WORDS,
        ),
    ];
    for (page, anchor, limit) in blocks {
        let text = read(&docs().join(page));
        let block = block(&text, anchor);
        let found = block_sentences(&block);
        assert!(
            block.starts_with('|') || found.len() <= MOST_SENTENCES,
            "{page}: {} sentences in the block of {anchor:?}",
            found.len()
        );
        assert_no_faults(&word_faults(page, &found, limit));
    }
}

/// The paragraphs that the review at the end of Wave 13 found over six sentences.
#[test]
fn the_paragraphs_that_the_review_at_the_end_of_wave_13_named_have_six_sentences_or_fewer() {
    let blocks = [
        (
            PREFLIGHT_CASES_PAGE,
            "Some rules need a fact that Palette lists",
        ),
        (PREFLIGHT_CASES_PAGE, "The request has the query"),
        (FACTS_PAGE, "The stand-in puts the query in the name"),
        (FACTS_PAGE, "The run takes the value from a listing"),
        (FACTS_PAGE, "A request names a project with the header"),
        (FACTS_PAGE, "A route of the tenant is not an operation"),
        (FACTS_PAGE, "Each account sees its own values"),
        (FACTS_PAGE, "When the answer lists some values"),
        (
            PALETTE_CLUSTERS_PAGE,
            "**Saved tag filters** belong to the tenant",
        ),
        (
            PALETTE_CLUSTERS_PAGE,
            "The query takes `tag`, `meta`, or `resource`.",
        ),
        (
            VALIDATE_ROUTES_PAGE,
            "A run on AWS also shows the key pair route.",
        ),
        (VALIDATE_ROUTES_PAGE, "No run shows the GCP answer"),
        (
            PREFLIGHT_INTERNALS_PAGE,
            "A new Palette release sets the counts",
        ),
        (PREFLIGHT_INTERNALS_PAGE, "When a report names a release"),
        (
            PREFLIGHT_RULES_PAGE,
            "The binary carries the ledger of the lab.",
        ),
        (PREFLIGHT_RULES_PAGE, "`4.10.3` and `4.10` are one release"),
    ];
    for (page, anchor) in blocks {
        let found = sentences(&block(&read(&docs().join(page)), anchor)).len();
        assert!(
            found <= MOST_SENTENCES,
            "{page}: {found} sentences in the block of {anchor:?}"
        );
    }
}

/// The phrasal verbs that the review at the end of Wave 13 named. Each file below held one, and a
/// line break can fall inside the phrase. `just --list` prints the comments of the justfile.
#[test]
fn the_phrasal_verbs_of_the_review_at_the_end_of_wave_13_are_gone() {
    let report = book_file(REPORT_PAGE);
    let report_reference = book_file(REPORT_REFERENCE_PAGE);
    let preflight_rules = book_file(PREFLIGHT_RULES_PAGE);
    let report_endpoint = book_file(REPORT_ENDPOINT_PAGE);
    let facts = book_file(FACTS_PAGE);
    let live_runs = book_file(LIVE_RUNS_PAGE);
    for (file, phrase) in [
        ("src/cli/args.rs", "filled in"),
        (report.as_str(), "filled in"),
        (report_reference.as_str(), "filled in"),
        (report_reference.as_str(), "use up"),
        (preflight_rules.as_str(), "no request goes out"),
        (preflight_rules.as_str(), "The request goes out"),
        (report_endpoint.as_str(), "goes through"),
        (report_endpoint.as_str(), "move them out"),
        (report_endpoint.as_str(), "logged in"),
        (facts.as_str(), "turns the result into"),
        (facts.as_str(), "stay off"),
        (facts.as_str(), "no one is logged in"),
        (facts.as_str(), "write the decision down"),
        (live_runs.as_str(), "logged in to the repository"),
        (live_runs.as_str(), "puts the pool back"),
        (live_runs.as_str(), "puts them back"),
        ("justfile", "logged in"),
        ("justfile", "puts the pool back"),
    ] {
        assert!(
            !one_line(&repo_file(file)).contains(phrase),
            "{file} still holds {phrase:?}"
        );
    }
}

/// The public rustdoc that the review at the end of Wave 13 named. Each sentence has 25 words at
/// most. None has a word or a phrasal verb that the review refused.
#[test]
fn the_public_rustdoc_that_the_review_at_the_end_of_wave_13_named_keeps_to_25_words() {
    let comments = [
        (
            "crates/strata-preflight/src/probe/backend.rs",
            "The answer of Palette to one request.",
        ),
        (
            "crates/strata-preflight/src/probe/backend.rs",
            "True when the 4xx `status` is the answer of a route",
        ),
        (
            "crates/strata-preflight/src/probe/backend.rs",
            "A 401 is the key and a 429 is the rate for each reader.",
        ),
        ("src/closed_set/unknown.rs", "After the first note of a day"),
        (
            "src/closed_set/unknown.rs",
            "A watch with no log shows no hint",
        ),
        ("src/closed_set/unknown/hint.rs", "When and where the hint"),
        ("src/ops/report.rs", "This function only reads."),
        ("src/ops/report.rs", "The address of a new issue of strata."),
        ("src/snapshot/pack.rs", "Build one pack from its ref"),
        ("src/term/ask.rs", "Write `question` to `out`"),
        (
            "src/error/mod.rs",
            "Palette answered with a non-2xx status.",
        ),
    ];
    for (file, anchor) in comments {
        let text = comment(file, anchor);
        assert_no_faults(&sentence_faults(file, &text));
        for phrase in [" would ", " may ", "went out", "filled in", "use up"] {
            assert!(
                !text.contains(phrase),
                "{file}: the comment of {anchor:?} holds {phrase:?}"
            );
        }
    }
}

/// The review found four lines with the word "would" in the diff of #553. The word is gone from
/// each one.
#[test]
fn the_four_lines_with_would_that_the_review_of_553_named_are_gone() {
    let compatibility = book_file(COMPATIBILITY_PAGE);
    for (file, anchor) in [
        (
            compatibility.as_str(),
            "The loader refuses a code in `refusal_codes`",
        ),
        (
            "crates/strata-preflight/src/probe/backend.rs",
            "An entry of `_responses` with a status that is not 2xx",
        ),
        (
            "crates/strata-preflight/src/rule/tests.rs",
            "the library sends a 5xx with another code again",
        ),
        (
            "crates/strata-preflight/tests/catalog.rs",
            "The check reads a refusal at a 5xx one time.",
        ),
    ] {
        let text = repo_file(file);
        let at = text
            .find(anchor)
            .unwrap_or_else(|| panic!("{file} lacks {anchor:?}"));
        let near = &text[at..(at + 700).min(text.len())];
        assert!(!near.contains(" would "), "{file}: {near}");
    }
}

/// The everyday loop shows the report in its two tables, its seed, and its live run. It says that
/// a yes to the question also starts the send.
#[test]
fn the_everyday_loop_shows_the_report_in_its_tables_its_seed_and_its_live_run() {
    let text = the_loop();
    assert!(
        one_line(&text).contains(
            "unless a person chooses the send, with `STRATA_REPORT=1` or a yes to its one question."
        ),
        "loop.md does not say how a person chooses the send"
    );
    assert!(
        !text.contains("unless a person sets `STRATA_REPORT=1`"),
        "loop.md still says that only the setting starts the send"
    );

    let day = section(&text, "## Each step at a glance");
    assert!(
        table_rows(day, "|").iter().any(|row| row[0]
            == "A job writes a note about a value that strata does not know"
            && row[1].contains("Strata sends nothing unless you choose the send.")),
        "the day of work has no row for the note"
    );
    let jobs_page = read(&docs().join(JOBS_PAGE));
    let jobs = section(&jobs_page, "## The jobs and their commands");
    let row = table_rows(jobs, "|")
        .into_iter()
        .find(|row| row[0] == "A note of an unknown value")
        .expect("the table of the jobs has no row for the note");
    assert!(
        row[3].contains("`report --link`") && row[3].contains("`STRATA_REPORT=1`"),
        "{row:?}"
    );
    assert!(
        row[4].contains(&format!("(../{UNKNOWN_VALUE_PAGE})")),
        "{row:?}"
    );

    let unknown = section(&text, "## A value that strata does not know");
    assert!(
        unknown.contains("`just playground unknown-value` serves a tenant with such a value."),
        "the section of the note has no seed"
    );
    assert!(
        one_line(&text).contains("a read of the log of the unknown values"),
        "the live run of the loop does not read the log"
    );
}

/// `loop.sh` reads the log of the unknown values with `strata report`. The log is in the run
/// directory, and the book has a row for the check with the item #396.
#[test]
fn loop_sh_has_the_check_report_log_and_the_book_has_its_row() {
    let script = repo_file("examples/live/loop.sh");
    let state = script
        .find("export XDG_STATE_HOME=$PWD/state")
        .expect("loop.sh sets XDG_STATE_HOME to a folder of the run");
    let first = script.find("  check ").expect("loop.sh has a check");
    assert!(state < first, "the folder is set after the first check");
    assert!(
        script.contains("check report-log 0 \"#396: strata report reads the log of the unknown values that this run wrote\" -- \"$strata\" report"),
        "loop.sh has no check report-log"
    );

    let page = read(&docs().join(LIVE_RUNS_PAGE));
    let row = rows_with_a_result(section(&page, "## loop.sh"), &["| `report-log` |"])[0];
    assert!(row.contains("| 0 | #396:"), "{row}");
}

// ---- the cleanup of Wave 12, in Wave 14 ---------------------------------------------------------

/// One part of the section of release 0.28.0 in compatibility.md, as one line. The part starts at
/// the heading `heading` and ends at the next heading of its level.
fn release_0_28_0_part(heading: &str) -> String {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let release = section(&page, "## Release 0.28.0: changes that need action");
    one_line(section(release, heading))
}

/// The section of release 0.28.0 sits above the one of release 0.27.0. It gives the action for
/// each change of the cleanup that can break a script, a document reader, or a program that uses a
/// library. The changes are the mark `latest`, the path of `snapshot-schema`, and the field
/// `cluster` of `stale-record`. They also include the hash of the values of a group, and the items
/// of the two libraries.
#[test]
fn the_section_of_release_0_28_0_gives_the_action_for_each_change_of_the_cleanup() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    assert_release_above(&page, "0.28.0", "0.27.0");

    let release = section(&page, "## Release 0.28.0: changes that need action");
    let part = |heading: &str| one_line(section(release, heading));
    let command_line = part("### For a user of the command line or of a document");
    for needle in [
        "**`strata packs`: `latest` marks the version that `<name>@latest` records.**",
        "`latest` marks `1.29.0` now.",
        "**The message of `snapshot-schema` names the field inside the cluster of a record.**",
        "`source.cluster.profiles[0].version`",
        "The error document has the new key `field`",
        "**`stale-record`: `cluster` holds the uid of the cluster.**",
        "A script that read the name from `error.cluster` must read `error.name`.",
        "**The policy `valuesHash` of a group with a password in values of no canonical form changes.**",
        "A record of 0.27.0 or before of a group with a password differs in the `policy` tier from a new record of the same group.",
        "**`strata-preflight`: seven rules read a version as `strata` does.**",
    ] {
        assert!(
            command_line.contains(needle),
            "the part of the command line lacks {needle:?}"
        );
    }
    let strata = part("### For a user of the library of strata");
    for needle in [
        "`snapshot::cluster_tiers` gives a `Result`.",
        "`error::Error::StaleRecord` has the new field `name: String`.",
        "`ops::PackBuild::latest` is true for the version that `pack:<name>@latest` records, of the versions that the listing keeps.",
    ] {
        assert!(strata.contains(needle), "the library part lacks {needle:?}");
    }
    let preflight = part("### For a user of the library of strata-preflight");
    for needle in [
        "`world::Engine`, `world::ENGINES`, and `run::RULES_SCHEMA` are not public.",
        "`semver_numbers`",
    ] {
        assert!(
            preflight.contains(needle),
            "the strata-preflight part lacks {needle:?}"
        );
    }
    // the additions are in the first section of the page
    let library = one_line(section(&page, "## The Rust library"));
    for needle in [
        "After 0.27.0, `timestamp` is a public module of `strata`.",
        "After 0.27.0, `render::Format` has `ALL`, `as_str`, and `from_text`",
    ] {
        assert!(
            library.contains(needle),
            "the library part lacks {needle:?}"
        );
    }
}

/// Review of Wave 14, D4, C2, and A7. `latest` of `strata packs` is the version that
/// `pack:<name>@latest` records, of the versions that the listing keeps. The listing and the ref
/// pick from the versions that the registry serves, so only `--cloud` gives two versions. The
/// mark of Palette is on the highest version, and strata marks the same one unless it is a
/// pre-release.
#[test]
fn the_book_states_the_cases_where_latest_is_not_the_version_that_the_ref_records() {
    let command_line = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        "The two differ when the highest version is a pre-release and the registry has a version that is not a pre-release.",
        "`latest` marks one of the versions that the listing keeps.",
        "With `--cloud`, the listing keeps the versions that support that cloud.",
        "`strata packs <name> --cloud gcp` marks `1.0.0`, and `pack:<name>@latest` records `2.0.0`.",
        "**`pack:<name>@latest` picks from the versions that the registry serves.**",
        "If `1.30.0` has no tag and `1.29.0` has one, the ref records `1.29.0`. Release 0.27.0 recorded `1.30.0`.",
        "An exact version, such as `pack:<name>@1.30.0`, reads the whole listing as before.",
    ] {
        assert!(
            command_line.contains(needle),
            "the section of release 0.28.0 lacks {needle:?}"
        );
    }
    assert!(
        !command_line.contains("the registry has another version"),
        "two pre-releases are another version, and the marks are on one version"
    );
    let library = release_0_28_0_part("### For a user of the library of strata");
    assert!(
        library.contains("`ops::PackBuild::latest` is true for the version that `pack:<name>@latest` records, of the versions that the listing keeps."),
        "the library item lacks the versions that the listing keeps"
    );

    let packs = one_line(&read(&docs().join(PACKS_PAGE)));
    for needle in [
        "the highest version that is not a pre-release, of the versions that the listing keeps.",
        "A registry that has no version that is not a pre-release gives its highest pre-release.",
        "With `--cloud`, the listing keeps the versions of that cloud.",
        "If `aws` has `2.0.0` and `gcp` has `1.0.0`, `--cloud gcp` marks `1.0.0`, and the ref records `2.0.0`.",
        "The listing and the ref pick from one list: the versions that the registry serves.",
        "If `1.30.0` has no tag and `1.29.0` has one, the mark and the ref give `1.29.0`.",
    ] {
        assert!(packs.contains(needle), "packs.md lacks {needle:?}");
    }
    let cases = one_line(&read(&docs().join(PACKS_CASES_PAGE)));
    assert!(
        cases.contains("So the highest version is the version that Palette marks. Strata marks the same version, unless that version is a pre-release:"),
        "the cases of packs lack the mark of Palette"
    );
    for page in [&packs, &cases] {
        assert!(
            !page.contains("So the version that strata marks is the version that Palette marks"),
            "a page of packs says that the two marks are one version"
        );
    }
    let palette = one_line(&read(&docs().join(PALETTE_PACKS_PAGE)));
    assert!(
        palette
            .contains("`@latest` is the highest version of that copy that is not a pre-release."),
        "internals/palette/packs.md lacks the rule of `@latest`"
    );
    assert!(
        !palette.contains("`@latest` is the newest version of that copy"),
        "internals/palette/packs.md says that `@latest` is the newest version"
    );

    let description = schema("packs")
        .pointer("/$defs/PackBuild/properties/latest/description")
        .and_then(serde_json::Value::as_str)
        .map(one_line)
        .expect("the schema of packs describes latest");
    for needle in [
        "of the versions that the listing keeps.",
        "when the registry's copy has no version that is not a pre-release.",
        "So it can record another version when `--cloud` cuts the list.",
    ] {
        assert!(
            description.contains(needle),
            "the description of latest lacks {needle:?}: {description}"
        );
    }
}

/// Review of Wave 14, A13. The paragraph of `strata packs` in "The order of versions" states release
/// 0.25.0. It points at release 0.28.0, which changes `latest`.
#[test]
fn the_older_paragraph_of_strata_packs_points_at_the_change_of_latest_in_release_0_28_0() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let item = block(
        section(&page, "### The order of versions"),
        "**`strata packs` lists a pre-release below its version.**",
    );
    assert!(
        item.contains(
            "Release 0.28.0 changes `latest`: see [the section of release 0.28.0](#release-0280-changes-that-need-action)."
        ),
        "the older paragraph lacks the pointer: {item}"
    );
    assert!(
        page.contains("\n## Release 0.28.0: changes that need action\n"),
        "the pointer needs the heading of the section"
    );
}

/// Review of Wave 14, A11. A value that is not text in an older read error names the older key, as
/// the file holds it. The book says so where it gives the older fields.
#[test]
fn the_book_says_that_an_older_read_error_that_is_not_text_names_the_older_key() {
    let documents = one_line(&read(&docs().join(DOCUMENTS_PAGE)));
    assert!(
        documents.contains("Strata reads them into `errors`, and a value that is not text gives `snapshot-schema` with the older key in `field`, such as `source.cluster.pendingRepaveError`."),
        "documents.md lacks the older key"
    );
}

/// Review of Wave 14, D3 and A8. Only a group with a password in values of no canonical form gets
/// a new `valuesHash`. A snapshot, `verify`, and `compare` of such a group give `serialize` when
/// strata cannot mask the password. Taking the record again gives the same error.
#[test]
fn the_book_states_which_groups_get_a_new_values_hash_and_what_a_password_that_strata_cannot_mask_does()
 {
    let command_line = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        "Other values keep their hash. That includes values of no canonical form that hold no password.",
        "A record of 0.27.0 of a group with such values has the same `policy` tier as a new record.",
        "A snapshot, `verify`, and `compare` of such a group give the error `serialize` and exit `2` when strata cannot mask a password in the values.",
        "In 0.27.0, `verify` and `compare` gave exit `0` for such a group.",
        "Taking the record again gives the same error. Quote the template, or change the block scalar in the values of the group.",
    ] {
        assert!(
            command_line.contains(needle),
            "the section of release 0.28.0 lacks {needle:?}"
        );
    }
    let page = one_line(&read(&docs().join(SNAPSHOT_CASES_PAGE)));
    for needle in [
        "Such values with no password keep the hash that strata 0.27.0 gave.",
        "If strata cannot mask a password in such values, a snapshot, `verify`, and `compare` give the error `serialize` and exit `2`.",
        "A record taken again gives the same error. Quote the template, or change the block scalar in the values of the group.",
        "A record of strata 0.27.0 or before of a group with a password has the hash of the text with each password in clear",
    ] {
        assert!(
            page.contains(needle),
            "{SNAPSHOT_CASES_PAGE} lacks {needle:?}"
        );
    }
}

/// Review of Wave 14, A10. Four changes keep their old id. "The documents" says so, and gives the
/// reason, as it does for the changes of earlier releases.
#[test]
fn the_page_of_the_versions_names_the_four_values_that_change_after_0_27_0_with_no_new_id() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let documents = one_line(section(&page, "## The documents"));
    for needle in [
        "Four values change after 0.27.0 with no new id.",
        "[Release 0.28.0](#release-0280-changes-that-need-action) gives the action for each one.",
        "In `strata-packs/1`, `latest` marks the version that `pack:<name>@latest` records.",
        "In `strata-preflight/1`, `answer` of the check `iam-role-policy-quota` has the exit code of each command",
        "In `strata-snapshot/1`, `valuesHash` of a cluster group with a password in values of no canonical form covers the masked text.",
        "In `strata-unknown/1` and `strata-report/1`, the fields `palette`, `status`, and `errorCode` are gone.",
    ] {
        assert!(documents.contains(needle), "the rules lack {needle:?}");
    }
    // the paragraph stands before the three new fields of release 0.26.0
    let four = documents.find("Four values change after 0.27.0").unwrap();
    let after = documents
        .find("After 0.26.0, three documents have new fields")
        .unwrap();
    assert!(four < after);
    assert!(
        page.contains("\n## Release 0.28.0: changes that need action\n"),
        "the link of the paragraph has no section"
    );
}

/// Review of Wave 13, A12. The rule of the ids says that a new field keeps the id. The two
/// documents of the unknown values are the exception. The page of the versions says so.
#[test]
fn the_page_of_the_versions_says_that_the_two_documents_of_the_unknown_values_refuse_a_new_field() {
    let page = one_line(&read(&docs().join(COMPATIBILITY_PAGE)));
    for needle in [
        "`strata-unknown/1` and `strata-report/1` refuse each field that they do not list",
        "A new field of either takes a new id.",
    ] {
        assert!(page.contains(needle), "the page lacks {needle:?}");
    }
    let documents = one_line(&read(&docs().join(DOCUMENTS_PAGE)));
    assert!(
        documents.contains(
            "A new field takes a new id: see [The documents](./compatibility.md#the-documents)."
        ),
        "documents.md does not send the reader to the rule"
    );
}

/// Review of Wave 13, A13: a `match` outside the library breaks on each public type of the send
/// that is `#[non_exhaustive]`. The section of release 0.28.0 names every one of them.
#[test]
fn the_section_of_release_0_28_0_names_each_non_exhaustive_type_of_the_send() {
    let source =
        read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/closed_set/unknown/send.rs"));
    let marked: Vec<&str> = source
        .lines()
        .zip(source.lines().skip(1))
        .filter(|(attribute, _)| attribute.trim() == "#[non_exhaustive]")
        .filter_map(|(_, item)| item.strip_prefix("pub enum ")?.split_whitespace().next())
        .collect();
    assert!(marked.len() >= 2, "the send has marked types: {marked:?}");
    let library = release_0_28_0_part("### For a user of the library of strata");
    for name in marked {
        assert!(
            library.contains(&format!("`closed_set::unknown::send::{name}`")),
            "the section of release 0.28.0 does not name {name}"
        );
    }
}

// ---- the text findings of the review at the end of Wave 12, in Wave 14 ---------------------------

/// The review at the end of Wave 12 named passive sentences and "-ing" forms in the book and in
/// the legend of a status. Each row has the words that went, and the words that came.
#[test]
fn the_passive_sentences_and_the_ing_forms_that_the_review_at_the_end_of_wave_12_named_are_gone() {
    let code = book_file(CODE_PAGE);
    let compatibility = book_file(COMPATIBILITY_PAGE);
    let merge_gate = book_file(MERGE_GATE_PAGE);
    let verify = book_file(VERIFY_PAGE);
    let build_test = book_file(BUILD_TEST_PAGE);
    let palette_packs = book_file(PALETTE_PACKS_PAGE);
    let palette_profiles = book_file(PALETTE_PROFILES_PAGE);
    let publish_fan_out = book_file(PUBLISH_FAN_OUT_PAGE);
    let live_runs = book_file(LIVE_RUNS_PAGE);
    let sentences = [
        (
            merge_gate.as_str(),
            "was edited in place after the record was written",
            "A person edited the profile that the record names in place, after strata wrote the record.",
        ),
        (
            verify.as_str(),
            "since the record was taken",
            "since strata took the record",
        ),
        (
            code.as_str(),
            "A record file is read first",
            "Strata reads a record file first",
        ),
        (
            build_test.as_str(),
            "The document reads or is refused",
            "Strata reads the document or refuses it with a kind, and writes the same document again.",
        ),
        (
            build_test.as_str(),
            "a rule of another tier than `static` is not run",
            "so the benchmark runs only the rules of the tier `static`",
        ),
        (
            build_test.as_str(),
            "called a workflow asking for it",
            "called a workflow that asked for it",
        ),
        (
            palette_packs.as_str(),
            "is refused at creation",
            "Palette refuses the create of a profile that holds the requiring pack",
        ),
        (
            palette_packs.as_str(),
            "is pushed beside",
            "When a person pushes `1.0.1` beside `1.0.0`",
        ),
        (
            palette_profiles.as_str(),
            "in the other order is accepted",
            "Palette accepts a `PUT` of a published version",
        ),
        (
            compatibility.as_str(),
            "A field that is false, empty, or zero is omitted",
            "Strata omits a field that is false, empty, or zero",
        ),
        (
            compatibility.as_str(),
            "A 5xx that is not a refusal is not kept",
            "The backend keeps no 5xx that is not a refusal",
        ),
        (
            publish_fan_out.as_str(),
            "written against a level below that keeps moving",
            "A job wrote each one against the level below",
        ),
        (
            live_runs.as_str(),
            "running for 37 minutes",
            "its EC2 instances ran for 37 minutes",
        ),
        (
            live_runs.as_str(),
            "This read as Palette refusing the cluster",
            "This looked like a refusal from Palette, but it was not one.",
        ),
        (
            "src/ops/same_release.rs",
            "pinned to another registry",
            "a pack moved to another registry",
        ),
    ];
    for (file, old, new) in sentences {
        let text = one_line(&repo_file(file));
        assert!(!text.contains(old), "{file} still holds {old:?}");
        assert!(text.contains(new), "{file} lacks {new:?}");
    }
}

/// A table cell is a paragraph for the reader, so it has six sentences at most. The test of Wave 8
/// skips the rows of a table, and the module map of `build-test.md` held cells of 14 sentences.
#[test]
fn no_table_cell_of_the_book_holds_more_than_six_sentences() {
    let mut faults = Vec::new();
    for path in walk(&docs())
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
    {
        for block in blocks_of(&read(path)).iter().filter(|b| b.starts_with('|')) {
            for cell in cells(block) {
                let count = sentences(cell).len();
                if count > MOST_SENTENCES {
                    faults.push(format!(
                        "{}: {count} sentences: {}",
                        path.display(),
                        cell.trim()
                    ));
                }
            }
        }
    }
    assert_no_faults(&faults);
}

/// The top of the everyday loop said "one step of a day" for rows that are not steps of each day.
/// It said "replaces the nodes" in two senses, and "makes the version" where the intro says
/// "publishes". It said "Nobody works". The chart said that it puts each step in its lane, and it
/// holds one change.
#[test]
fn the_top_of_the_everyday_loop_says_what_a_row_is_and_uses_one_word_for_each_thing() {
    let text = the_loop();
    for (old, new) in [
        (
            "Each row is one step of a day.",
            "Each row is one thing that you do, and what strata tells you then.",
        ),
        (
            "and if the change replaces the nodes. Palette says if it accepts the packs.",
            "and its impact level, such as a repave. Palette says if it accepts the packs.",
        ),
        (
            "| The pipeline makes the version in Palette |",
            "| The pipeline publishes the version |",
        ),
        ("| Nobody works |", "| Each night, with no person at work |"),
        (
            "The chart puts each step in its lane.",
            "The chart shows the steps of one change.",
        ),
        (
            "Palette says if the nodes change",
            "Palette says if the move replaces the nodes",
        ),
        (
            "Write a new cluster:<br/>",
            "Write a new cluster on the release:<br/>",
        ),
    ] {
        let page = one_line(&text);
        assert!(!page.contains(old), "loop.md still holds {old:?}");
        assert!(page.contains(new), "loop.md lacks {new:?}");
    }
}

/// The canonical text of a string moves more hashes than the item of release 0.26.0 names. The
/// section of the documents names each one, and the section of release 0.28.0 corrects the item.
#[test]
fn compatibility_names_each_hash_that_the_canonical_text_moves_and_what_same_release_says() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let documents = one_line(section(&page, "## The documents"));
    for needle in [
        "Each hash that covers such a character changes. These are `valuesHash`, `contentHash`, `variablesHash`, `hash.authored` and `hash.node` of a pack, `contentDigest`, and the `hash` of a tier. So the `root` changes.",
        "The policy tier of a cluster sorts its role bindings, their subjects, and its namespaces by the same text",
        "`same-release` of such a pair gives `different` and exit `1`.",
    ] {
        assert!(
            documents.contains(needle),
            "the section of the documents lacks {needle:?}"
        );
    }
    let command_line = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        "**The root item of release 0.26.0 names four hashes. Four more hashes change with it.**",
        "They are `contentDigest`, `hash.authored` and `hash.node` of a pack, and the `hash` of a tier.",
        "gives `different` and exit `1`.",
    ] {
        assert!(
            command_line.contains(needle),
            "the section of release 0.28.0 lacks {needle:?}"
        );
    }
}

/// The list of "The order of versions" omitted three cases that follow from the rule. Two
/// versions can be one. A version that does not parse is above each version that parses.
/// `strata list` uses the same order. The section also says that no live run shows how Palette
/// orders a version with four numbers, so the reader knows whose order it is.
#[test]
fn the_order_of_versions_names_the_equal_versions_and_the_version_that_does_not_parse() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let order = one_line(section(&page, "### The order of versions"));
    for needle in [
        "Two versions that differ only by a `v`, a missing `.0`, or build data are one version.",
        "`1.2` equals `1.2.0`, and `v1.2.3` equals `1.2.3`.",
        "`<name>@latest` gives `profile-name-ambiguous`",
        "A version that does not parse is above each version that parses.",
        "`behind` names no three-number version as newer than the pin `1.2.3.4`.",
        "`strata list` orders the profiles by the same order.",
        "Release 0.33.0 reads such a version by its first three numbers: see [the section of release 0.33.0](#release-0330-changes-that-need-action).",
        "Release 0.33.0 follows the order of Palette for a version that does not parse. The code of Palette gives that order, and no live run shows it:",
    ] {
        assert!(order.contains(needle), "the section lacks {needle:?}");
    }
    assert!(
        !order.contains("The order of a version that does not parse is the order of strata."),
        "the section says that the order of such a version is the order of strata alone"
    );
}

/// Issue #616. The book stated that a version that does not parse is above each version that
/// parses. Release 0.33.0 reads it by its first three numbers, as Palette does. The section of the
/// release states each change, and the pages of `@latest` and of `packs` state the new order.
#[test]
fn the_book_states_that_a_version_that_does_not_parse_reads_as_its_first_three_numbers() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let release = release_section(&page, "0.33.0");
    for needle in [
        "**A version that does not parse reads as its first three numbers.** Palette reads it so too.",
        "So `<name>@latest` gives `1.1.10` over `1.1.8.develop`.",
        "So `@latest` gives `10.5.0`. Before, it kept `10.4.0.1`.",
        "`behind` names `10.5.0` as newer than the pin `10.4.0.1`.",
        "A move from `1.2.3.4` to `1.3.0` passes the gate now.",
        "`reference::version::is_pre_release` is true for a text with a tail of text",
    ] {
        assert!(
            release.contains(needle),
            "the section of 0.33.0 lacks {needle:?}"
        );
    }
    assert_release_above(&page, "0.33.0", "0.28.0");

    let refs = one_line(&read(&docs().join(REFS_PAGE)));
    for needle in [
        "So `1.1.8.develop` is below `1.1.8`, and `@latest` gives `1.1.10` over `1.2.0.develop`.",
        "`10.4.0.1` is above `10.4.0` and below `10.5.0`.",
    ] {
        assert!(refs.contains(needle), "refs.md lacks {needle:?}");
    }
    assert!(
        !refs.contains("For a text that does not parse, digit runs compare as numbers"),
        "refs.md gives the natural order to each text that does not parse"
    );
    let packs = one_line(&read(&docs().join(PACKS_CASES_PAGE)));
    assert!(
        packs.contains("Or Palette reads two versions as one, such as `1.30.0.1` and `1.30.0`, and marks one of them: see"),
        "the cases of packs lack the case of two versions that Palette reads as one"
    );
    for page in [PACKS_PAGE, PACKS_CASES_PAGE] {
        assert!(
            !one_line(&read(&docs().join(page))).contains(
                "a version does not parse as a semantic version, such as a version with four numbers"
            ),
            "{page} still states the old order"
        );
    }
    let snapshot = read(&docs().join(SNAPSHOT_CASES_PAGE));
    for include in [
        "{{#include ../../output/latest-develop-list.txt}}",
        "{{#include ../../output/latest-develop.txt}}",
    ] {
        assert!(
            snapshot.contains(include),
            "{SNAPSHOT_CASES_PAGE} lacks {include}"
        );
    }
    let picked = repo_file(&output_file("latest-develop-version"));
    assert!(
        picked.ends_with("\naws-stack@1.1.10\n"),
        "the playground records another version: {picked}"
    );
}

/// Issue #714. The book stated that a text with no three numbers, such as `1.2.develop`, is above
/// each version. brett changed the answer: where Palette gives no order or reads no version, strata
/// follows the crate `versions`, and the rules of Palette stay. The rule of `@latest`, the pages of
/// Palette and of `behind`, the rules of the code, and the section of the release state it. They
/// also state text right after a number, as in `1.2rc1`, `1.2.3rc1b`, and `1.2.3.4rc1`, and the
/// rest after one text before the numbers.
#[test]
fn the_book_states_the_order_of_the_crate_versions_where_palette_gives_none() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let release = release_section(&page, "0.33.0");
    for needle in [
        "**One or two numbers and a tail of text make a pre-release of the version of the numbers.**",
        "`<name>@latest` on `1.2.develop`, `1.10.0`, and `1.9.0` gives `1.10.0`.",
        "So `behind --pre-release` names `1.2.develop` as newer than `1.1.10`.",
        "**A text with no number at its start and no three numbers is below each version.**",
        "`1.1.8.develop` is below `1.1.8-alpha` and `1.1.8`.",
        "`1.2.3.4` is below `1.2.3.4-rc1`, and `1.2.3.4-rc1` is below `1.2.4`.",
        "`chart-1.2.3` is above `1.2.2` and below `1.2.3-alpha`, and it is a pre-release.",
        "**A `v` in front of the three numbers does not count in a tie.**",
        "A move from `1.2.develop` to `1.10.0` passes the gate now.",
        "Where Palette gives no order or reads no version, `compare` follows the order of the crate `versions` 8.0.1.",
        "It is true for one or two numbers and a tail of text, such as `1.2.develop` and `1.2rc1`.",
        "`1.2.3.4rc1` is above `1.2.3` and below `1.2.3.4`.",
        "So `1.2rc1` is below `1.2.develop`, and `1rc1` is below `1.develop`.",
        "the rest decides: `chart-1.2.3.develop` is below `chart-1.2.3-alpha`",
        "So `1.2.3rc1b` is below `1.2.3.develop`.",
        "`1.2.3rc1b` below `1.2.3.develop`,",
        "So `1.2.0rc1b` is above `1.2rc1` and below `1.2.develop`.",
        "It puts `1.2rc1` below `1.2.0rc1b`, and `1.2.0rc1b` below `1.2.develop`.",
    ] {
        assert!(
            release.contains(needle),
            "the section of 0.33.0 lacks {needle:?}"
        );
    }
    for old in [
        "A text with no three numbers, such as `LTS__24.x`, keeps its order.",
        "**A text with no three numbers is below each version.**",
    ] {
        assert!(
            !release.contains(old),
            "the section of 0.33.0 still states {old:?}"
        );
    }

    let refs = one_line(&read(&docs().join(REFS_PAGE)));
    for needle in [
        "There, strata follows the order of the Rust crate `versions` 8.0.1.",
        "2. One or two numbers and a tail of text, as in `1.2rc1` and `1.2.develop`.",
        "Text right after the fourth number puts the version below it: `1.2.0.1rc1` is below `1.2.0.1`.",
        "So `1.2rc1` holds two numbers, and `1.2a1b` holds one number and the tail `2a1b`.",
        "Palette also ignores the text before the numbers.",
        "The crate gives no total order to digits and text in a part that is not the last",
        "Strata puts letters with no number after them below the same letters with a number",
        "6. A fourth number, as in `1.2.0.1`.",
        "`@latest` on `1.2.develop`, `1.10.0`, and `1.9.0` gives `1.10.0`.",
        "Strata puts it below `1.1.8-alpha`, as the crate does.",
        "A `v` in front does not count, so `v1.1.8.1` equals `1.1.8.1`.",
        "Palette finds the numbers at any place, so `chart-1.2.3` is above `1.2.2`.",
        "The crate gives no total order to `1.2.3rc1` and `1.0.0-a_b`: it puts `1.2.3rc1` equal to `1.2.3` and to `1.2.3-rc.1`.",
        "For each count of numbers, text right after the last number is below a tail after a dot.",
        "`1.2rc1` is below `1.2.develop`, and `1.2.3rc1b` is below `1.2.3.develop`.",
        "So `1.2rc1` is below `1.2.0rc1b`, and `1.2.0rc1b` is below `1.2.develop`.",
        "3. A tail of text after a dot after the three numbers, as in `1.2.0.develop`.",
    ] {
        assert!(refs.contains(needle), "refs.md lacks {needle:?}");
    }
    for old in [
        "Such a text is above each version.",
        "It is below each version, also below a pre-release.",
        "The crate gives no total order to text right after the numbers",
        "3. A tail of text after the three numbers, as in `1.2.0rc1b`",
    ] {
        assert!(!refs.contains(old), "refs.md still states {old:?}");
    }
    for (path, needle) in [
        (
            PALETTE_PROFILES_PAGE,
            "strata follows the order of the Rust crate `versions` 8.0.1: see",
        ),
        (
            PALETTE_LIMITS_PAGE,
            "strata follows the order of the Rust crate `versions` 8.0.1: see",
        ),
        (
            BEHIND_CASES_PAGE,
            "So `--pre-release` names it as newer than `1.65.0`.",
        ),
        (
            CODE_PAGE,
            "`tests/version_order.rs` compares the order with the crate, row by row.",
        ),
        (
            CODE_PAGE,
            "Each difference needs a rule that names it, and the test holds the count of differences for each rule.",
        ),
    ] {
        let text = one_line(&read(&docs().join(path)));
        assert!(text.contains(needle), "{path} lacks {needle:?}");
    }
    let listed = repo_file(&output_file("latest-develop-list"));
    assert!(
        listed.contains("\n  aws-stack@1.1.10 ") && listed.ends_with(" aws\n"),
        "the playground does not list the profiles: {listed}"
    );
    let last = listed.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("  aws-stack@1.2.develop "),
        "the playground does not list 1.2.develop last: {listed}"
    );
}

/// The fuzz package is the newest code, and the review at the end of Wave 12 found 42 comment
/// sentences in it over the limit. Each sentence of each comment in `fuzz/` has 25 words at most,
/// so the next wave cannot add one.
#[test]
fn each_comment_sentence_in_the_fuzz_package_has_25_words_at_most() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut faults = Vec::new();
    for path in walk(&root.join("fuzz"))
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
    {
        for block in comment_blocks(&read(path), "//") {
            faults.extend(sentence_faults(&path.display().to_string(), &block));
        }
    }
    assert_no_faults(&faults);
}

/// The review at the end of Wave 12 named comments of internal code with a sentence over
/// 25 words. Each sentence of each comment has 25 words at most now.
#[test]
fn the_internal_comments_that_the_review_at_the_end_of_wave_12_named_keep_to_25_words() {
    assert_comments_keep_to_the_limit(&[
        ("tests/ci_scripts.rs", "A `curl` for the GitLab REST API"),
        (
            "tests/common/mod.rs",
            "Assemble a cluster that runs the profile fixtures",
        ),
        (
            "tests/workflows.rs",
            "The build of the public items does not read",
        ),
        (".github/workflows/fuzz.yml", "A crash fails that job"),
        (
            "crates/strata-preflight/src/main.rs",
            "The color of one stream, by the rule of",
        ),
        ("src/api/palette/mod.rs", "The walk ends at a page"),
        (
            "src/reference/version.rs",
            "The identifiers of two pre-releases decide",
        ),
        (
            "scripts/ci/merge-gate.sh",
            "backwards DIFF: the pins that the merge result moves back",
        ),
        ("Cargo.toml", "It is the profile that the tool"),
    ]);
}

/// The review at the end of Wave 12 named modal and phrasal verbs in internal comments. The
/// phrases are gone, and the echo of the fuzz workflow gives one instruction in each sentence.
#[test]
fn the_modal_and_phrasal_verbs_that_the_review_at_the_end_of_wave_12_named_are_gone() {
    for (file, old) in [
        ("Cargo.toml", "would also build"),
        ("tests/verify.rs", "a request would give missing-credential"),
        (
            "crates/strata-preflight/tests/cli.rs",
            "where the directory should be",
        ),
        ("tests/common/process.rs", "a file that it will run"),
        ("src/reference/mod.rs", "falls through"),
        ("src/config.rs", "fall through"),
        ("crates/strata-preflight/src/main.rs", "goes out one time"),
        ("tests/ci_scripts.rs", "steps aside"),
        (
            "xtask/src/tenant/clusters.rs",
            "take it out of the consumers",
        ),
        ("src/content/canon.rs", "read back as itself"),
    ] {
        let comments = comments_of(file).join(" ");
        assert!(!comments.contains(old), "{file} still holds {old:?}");
    }
    let fuzz = repo_file(".github/workflows/fuzz.yml");
    assert!(
        fuzz.contains("directory of the target. Run \\`cargo test -p strata-fuzz\\`."),
        "the echo of fuzz.yml does not give two sentences"
    );
}

/// The gate prints some of its text to a user, as the message of `die`. So its comments and its
/// messages keep to the rule of the style: no modal verb.
#[test]
fn the_merge_gate_script_holds_no_modal_verb() {
    let script = repo_file("scripts/ci/merge-gate.sh");
    for modal in ["may", "might", "should", "would"] {
        assert!(
            !script
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| word.eq_ignore_ascii_case(modal)),
            "scripts/ci/merge-gate.sh holds {modal:?}"
        );
    }
}

/// The gate stops with exit 2 for a strata that is older than the script, and the legend of the
/// status `registry-move` has new words. The page of the gate and the section of release 0.28.0
/// say both.
#[test]
fn the_book_says_that_the_gate_stops_for_an_older_strata_and_the_legend_of_registry_move_changed() {
    let gate = one_line(&read(&docs().join(MERGE_GATE_PAGE)));
    assert!(
        gate.contains(
            "It stops when strata is older than the script, because that strata writes no `versionMove`."
        ),
        "the page of the gate does not say it"
    );
    let command_line = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        "**`merge-gate.sh` stops with exit `2` when strata is older than the script.**",
        "A local run or a custom job must use the strata of the same release.",
        "**The legend text of the status `registry-move` of `same-release` changes.**",
        "says \"moved to another registry\" in place of \"pinned to another registry\"",
    ] {
        assert!(
            command_line.contains(needle),
            "the section of release 0.28.0 lacks {needle:?}"
        );
    }
    let legend = strata::closed_set::legend::legend::<strata::ops::PairStatus>();
    assert!(
        legend["registry-move"].contains("a pack moved to another registry"),
        "{}",
        legend["registry-move"]
    );
}

/// The doc comments of public items feed the `description` of `strata schema` and of
/// `strata-preflight --schema`. The split of long sentences gave some of them new words. The
/// section of release 0.28.0 names each one, and the schema holds the new words. The test of
/// `crates/strata-preflight/tests/cli.rs` holds the words of `strata-preflight`.
#[test]
fn the_section_of_release_0_28_0_names_each_schema_description_that_has_new_words() {
    for (kind, pointer, new_words) in [
        (
            "behind",
            "/$defs/Pin/properties/newer/description",
            "A version for none of the clouds of the pinned version is not one to move to either.",
        ),
        (
            "consumers",
            "/$defs/ClustersRead/description",
            "It gives an empty list on an error too.",
        ),
        (
            "diff",
            "/$defs/PackDiff/properties/tagRenamed/description",
            "because the tag name differs. The same name, layer, type, version,",
        ),
        (
            "verify-summary",
            "/$defs/PackDiff/properties/tagRenamed/description",
            "because the tag name differs. The same name, layer, type, version,",
        ),
        (
            "packs",
            "/$defs/PackBuild/properties/latest/description",
            "True for the version that `pack:<name>@latest` records, of the versions that the listing keeps.",
        ),
        (
            "packs",
            "/$defs/PackBuild/properties/paletteLatest/description",
            "Palette marks the highest version by the order of semantic versions",
        ),
    ] {
        let document = schema(kind);
        let description = document
            .pointer(pointer)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_else(|| panic!("{kind} has no description at {pointer}"));
        assert!(
            one_line(description).contains(new_words),
            "{kind} {pointer}: {description}"
        );
    }
    let command_line = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        "**Some descriptions in `strata schema` and in `strata-preflight --schema` have new words.**",
        "No key or id changes. One type changes: see the item for `fix.owner` below.",
        "`strata schema behind`: the description of `newer` in a pin.",
        "`strata schema consumers`: the description of the definition `ClustersRead`.",
        "`strata schema diff` and `strata schema verify-summary`: the description of `tagRenamed` in a pack.",
        "`strata-preflight --schema report`: the descriptions of the verdicts `not-run` and `skipped`, and of `answer` and `requests` in a check.",
        "`strata schema packs`: the descriptions of `latest` and `paletteLatest` in a pack build.",
        "`strata-preflight --schema report` and `--schema rules`: the description of `owner` in a fix.",
        "`strata-preflight --schema rules`: the descriptions of the checks `palette`, `exec`, and `watch`, and of `check` and `when` in a rule.",
    ] {
        assert!(
            command_line.contains(needle),
            "the section of release 0.28.0 lacks {needle:?}"
        );
    }
}

// ---- the comments that Wave 13 wrote, in Wave 14 ------------------------------------------------

/// A table, a usage text, a list, a fenced block, and a shebang are not sentences. The sweep of
/// the sentence length must not join them with the prose around them.
#[test]
fn a_literal_line_a_list_item_a_fence_and_a_shebang_are_not_joined_into_a_sentence() {
    let script = "#!/usr/bin/env bash\n# The first line of the text.\n# It has two lines.\n#\n\
                  #   script start   do the first thing\n#   script stop    do the second thing\n\
                  # 1. The first step\n# 2. The second step\n# ```\n# a command in a fence\n# ```\n\
                  # The last line.\n";
    assert_eq!(
        comment_blocks(script, "#"),
        [
            "The first line of the text. It has two lines.",
            "script start   do the first thing",
            "script stop    do the second thing",
            "1. The first step",
            "2. The second step",
            "The last line.",
        ]
    );
    let rust = "/// Item one.\n/// - a\n/// - b\n//! Inner.\ncode(); // a trailing remark\n";
    assert_eq!(
        comment_blocks(rust, "//"),
        ["Item one.", "- a", "- b Inner."]
    );
}

/// `xtask comment-words` names the line of a long sentence. So each line of a comment block keeps
/// its number in the file, also after a shebang, a fence, and a line of code.
#[test]
fn each_line_of_a_comment_block_keeps_its_number_in_the_file() {
    let script = "#!/usr/bin/env bash\n# One.\n# ```\n# a command\n# ```\necho\n# Two,\n# three.\n";
    let numbers: Vec<Vec<(usize, &str)>> = comment_lines(script, "#")
        .iter()
        .map(|block| block.iter().map(|l| (l.number, l.words)).collect())
        .collect();
    assert_eq!(
        numbers,
        [vec![(2, "One.")], vec![(7, "Two,"), (8, "three.")]]
    );
}

/// The tests of the comments and `xtask comment-words` read the comments of a file by its kind.
/// Each kind has the mark of its line comments, and the block comments when it has them.
#[test]
fn each_kind_of_file_has_the_marks_of_its_comments() {
    let the_loop = book_file(LOOP_PAGE);
    for (path, marks) in [
        ("src/main.rs", Some((Some("//"), true))),
        ("codeql/rust/CleartextLogging.ql", Some((Some("//"), true))),
        ("observer/internal/web/assets/app.css", Some((None, true))),
        ("examples/live/lib.sh", Some((Some("#"), false))),
        (".github/workflows/ci.yml", Some((Some("#"), false))),
        ("deploy/observer/Dockerfile", Some((Some("#"), false))),
        ("justfile", Some((Some("#"), false))),
        (the_loop.as_str(), None),
        ("examples/registries.json", None),
    ] {
        let found = marks_of(path).map(|m| (m.line, m.block));
        assert_eq!(found, marks, "{path}");
    }
}

/// The directories that Wave 13 wrote. Each file in them is new since release 0.26.0.
const SWEPT_DIRECTORIES: [&str; 7] = [
    "crates/strata-report-endpoint",
    "deploy/contract",
    "deploy/report",
    "src/closed_set/unknown",
    "xtask/facts",
    "xtask/src/contract",
    "xtask/src/facts",
];

/// The files that Wave 13 wrote or changed, outside the directories above.
const SWEPT_FILES: [&str; 49] = [
    "examples/live/contract-report.sh",
    "examples/live/contract.sh",
    "examples/live/github.sh",
    "examples/live/preflight-plan.sh",
    "examples/live/report-send.sh",
    "examples/live/tiers.sh",
    "crates/strata-preflight/src/catalog.rs",
    "crates/strata-preflight/src/probe/backend.rs",
    "crates/strata-preflight/src/probe/tests.rs",
    "crates/strata-preflight/src/report/reproduce.rs",
    "crates/strata-preflight/src/rule/mod.rs",
    "crates/strata-preflight/src/rule/validate.rs",
    "crates/strata-preflight/src/run/tests.rs",
    "crates/strata-preflight/src/world/packs.rs",
    "crates/strata-preflight/src/world/tests.rs",
    "crates/strata-preflight/tests/catalog.rs",
    "crates/strata-preflight/tests/cli.rs",
    "scripts/dev/set-version.sh",
    "src/api/codes.rs",
    "src/cli/mod.rs",
    "src/cli/report.rs",
    "src/closed_set/unknown.rs",
    "src/error/class.rs",
    "src/error/mod.rs",
    "src/model/cluster_state.rs",
    "src/ops/report.rs",
    "src/render/report.rs",
    "src/term/ask.rs",
    "src/text.rs",
    "tests/ci_scripts.rs",
    "tests/cli.rs",
    "tests/common/answer.rs",
    "tests/common/closed_set.rs",
    "tests/common/mod.rs",
    "tests/common/stand_in.rs",
    "tests/contract.rs",
    "tests/dev_scripts.rs",
    "tests/docs.rs",
    "tests/live_scripts.rs",
    "tests/report.rs",
    "tests/report_deploy.rs",
    "tests/routes.rs",
    "tests/send.rs",
    "xtask/Cargo.toml",
    "xtask/src/book.rs",
    "xtask/src/chapters/fields.rs",
    "xtask/src/files.rs",
    "xtask/src/palette.rs",
    "xtask/src/tenant/mod.rs",
];

/// The files that the review of #598 named for a comment that Wave 14 wrote. The sweep of the
/// words reads them beside the files above. `src/ops/compare.rs`, `holder.rs`, and `snapshot.rs`
/// hold code that `src/ops/mod.rs` held, so the sweep reads them too.
const NAMED_FILES: [&str; 23] = [
    "examples/live/api.sh",
    "fuzz/src/palette.rs",
    "fuzz/src/record.rs",
    "scripts/ci/merge-gate.sh",
    "src/api/raw.rs",
    "src/candidate/pack.rs",
    "src/candidate/pack/served.rs",
    "src/candidate/resolve.rs",
    "src/diff/pack.rs",
    "src/ops/consumers/mod.rs",
    "src/ops/compare.rs",
    "src/ops/holder.rs",
    "src/ops/mod.rs",
    "src/ops/snapshot.rs",
    "src/render/terminal/mod.rs",
    "src/snapshot/cluster/tests.rs",
    "src/snapshot/policy.rs",
    "src/term/ask.rs",
    "tests/workflows.rs",
    "xtask/Cargo.toml",
    "xtask/src/tenant/registries.rs",
    "crates/strata-preflight/src/jq/comment.rs",
    "crates/strata-preflight/src/confidence.rs",
];

/// A file of the tree with line comments, by the kind that [`line_mark`] reads.
fn has_comments(path: &Path) -> bool {
    let path = path.to_string_lossy();
    !path.contains("/target/") && line_mark(&path).is_some()
}

/// The files that Wave 13 wrote or changed: each file of `SWEPT_DIRECTORIES` that has comments,
/// and each file of `SWEPT_FILES`.
fn swept_files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<PathBuf> = SWEPT_DIRECTORIES
        .iter()
        .flat_map(|dir| walk(&root.join(dir)))
        .filter(|p| has_comments(p))
        .collect();
    files.extend(SWEPT_FILES.iter().map(|file| root.join(file)));
    assert!(files.len() > 100, "the sweep found {} files", files.len());
    files
}

/// The comment blocks of a file of the tree, with the mark that [`line_mark`] gives.
fn comment_blocks_of_path(path: &Path) -> Vec<String> {
    let name = path.to_string_lossy();
    let mark = line_mark(&name).unwrap_or_else(|| panic!("{name} has no line comments"));
    comment_blocks(&read(path), mark)
}

/// The review at the end of Wave 13 found 112 comment sentences of 26 words or more in the code
/// that Wave 13 wrote. Each sentence of each comment in those files has 25 words at most now, and
/// each block has six sentences at most. The next wave cannot add one without a failure here.
#[test]
fn each_comment_sentence_in_the_files_that_wave_13_wrote_has_25_words_at_most() {
    let mut faults = Vec::new();
    for path in swept_files() {
        for block in comment_blocks_of_path(&path) {
            faults.extend(block_faults(&path.display().to_string(), &block));
        }
    }
    assert_no_faults(&faults);
}

// ---- the text findings of the review at the end of Wave 13, in Wave 14 ---------------------------

/// True when `file` holds `phrase` in its text, or in its comments. A comment that wraps holds its
/// phrase on two lines with a mark between them, so the comments are joined without the marks.
fn holds_phrase(file: &str, phrase: &str) -> bool {
    one_line(&repo_file(file)).contains(phrase) || comments_of(file).join(" ").contains(phrase)
}

/// The review named refused words and phrasal verbs in the comments of internal code. Each row has
/// the words that went, and the words that came.
#[test]
fn the_refused_words_and_the_phrasal_verbs_that_the_review_named_in_internal_comments_are_gone() {
    for (file, old, new) in [
        (
            "crates/strata-report-endpoint/src/merge.rs",
            "What a merge will do",
            "What a merge does, found with the reads alone.",
        ),
        (
            "crates/strata-report-endpoint/src/merge.rs",
            "How many issues the merge will open.",
            "How many issues the merge opens.",
        ),
        (
            "src/closed_set/unknown/hint.rs",
            "Else it would show on every run",
            "Else the hint shows on each run.",
        ),
        (
            "src/closed_set/unknown/hint.rs",
            "would show the hint on every run",
            "because the hint then shows on each run",
        ),
        (
            "xtask/src/contract/tests.rs",
            "there would make the next contract run",
            "there makes the next contract run report a false `type` difference.",
        ),
        (
            "src/closed_set/unknown/tests.rs",
            "use up the day",
            "must not record the time",
        ),
        (
            "crates/strata-preflight/src/probe/tests.rs",
            "a request that goes out is an error",
            "a request that the check sends is an error",
        ),
        (
            "xtask/src/contract/subject.rs",
            "no request goes out for a path",
            "the run sends no request for a path",
        ),
        (
            "src/file.rs",
            "A log goes through here",
            "A log uses this function.",
        ),
        (
            "tests/report.rs",
            "when the lines went out",
            "when the user sent the lines",
        ),
        (
            "src/closed_set/unknown/send/tests.rs",
            "parses back to the same document",
            "parses to the same document",
        ),
        (
            "tests/doc_lints.rs",
            "the lints stay on for each package",
            "the lints stay active for each package, and that no file disables one",
        ),
        (
            "tests/live_scripts.rs",
            "turns the switch off",
            "sets the switch to `false`",
        ),
        (
            "tests/live_scripts.rs",
            "stands in for the send",
            "A stand-in `strata` for the send",
        ),
        (
            "tests/live_scripts.rs",
            "writes down the settings",
            "It records the settings that it got.",
        ),
        (
            "tests/report_deploy.rs",
            "stands in, and writes down each call",
            "a stand-in `gcloud` on the `PATH` records each call",
        ),
        (
            "xtask/src/palette.rs",
            "It stands in for the endpoint",
            "It is a stand-in for the endpoint",
        ),
        (
            "xtask/src/contract/mod.rs",
            "finds out whether",
            "tells whether",
        ),
        (
            "deploy/contract/weekly.sh",
            "turns the result into issues",
            "writes the result as issues",
        ),
        (
            "examples/live/contract.sh",
            "turns the result into issues",
            "writes the result as issues",
        ),
        (
            "deploy/contract/timer.sh",
            "is logged in",
            "the timer runs only while the user has a session",
        ),
        (
            "deploy/contract/timer.sh",
            "no one is logged in",
            "when the user has no session",
        ),
        (
            "deploy/report/deploy.sh",
            "gcloud logged in",
            "a gcloud login",
        ),
        (
            "examples/live/contract-report.sh",
            "gh logged in",
            "a gh login for the repository",
        ),
        (
            "examples/live/report-send.sh",
            "gh logged in",
            "a gh login to read the issue",
        ),
        (
            "examples/live/contract-profiles.sh",
            "kinds stay off",
            "It makes no cluster group, no cluster template, and no registry kind",
        ),
    ] {
        assert!(!holds_phrase(file, old), "{file} still holds {old:?}");
        assert!(holds_phrase(file, new), "{file} lacks {new:?}");
    }
}

/// The review named passive sentences and "-ing" forms in the new sentences of the book. Each row
/// has the words that went, and the words that came.
#[test]
fn the_passive_sentences_and_the_ing_forms_that_the_review_named_in_the_new_book_text_are_gone() {
    for (file, old, new) in [
        (
            book_file(REPORT_REFERENCE_PAGE),
            "## How a report is made",
            "## How strata makes a report",
        ),
        (
            book_file(REPORT_REFERENCE_PAGE),
            "Delete the file to be asked again.",
            "To get the question again, delete the file.",
        ),
        (
            book_file(REPORT_REFERENCE_PAGE),
            "Or the run has `--quiet` or `STRATA_QUIET`.",
            "- The run has `--quiet` or `STRATA_QUIET`.",
        ),
        (
            book_file(REPORT_REFERENCE_PAGE),
            "a new log is reported whole",
            "so the report of a new log holds each line",
        ),
        (
            book_file(FACTS_PAGE),
            "can stop agreeing with each other",
            "can then disagree with each other, or with Palette",
        ),
        (
            book_file(FACTS_PAGE),
            "No one knows how the fact is proved.",
            "No one knows how to prove the fact.",
        ),
        (
            book_file(FACTS_PAGE),
            "The code has a typing fault",
            "The fact spells the code wrong, or the page lost it.",
        ),
        (
            book_file(FACTS_PAGE),
            "An id is used twice",
            "Two facts have one id, or one request.",
        ),
        (
            book_file(FACTS_PAGE),
            "The label is created when the repository has none.",
            "The script creates the label when the repository has none.",
        ),
        (
            book_file(FACTS_PAGE),
            "when a fact or a release could not be checked",
            "when the run could not check a fact or a release",
        ),
        (
            book_file(FACTS_PAGE),
            "The contract script is not shipped",
            "No release ships the contract script",
        ),
        (
            book_file(REPORT_ENDPOINT_PAGE),
            "the send and the endpoint are tested together",
            "so one test covers the send and the endpoint",
        ),
        (
            book_file(DOCUMENTS_PAGE),
            "when `--release` is given",
            "`release`, when the run names `--release`",
        ),
    ] {
        let text = one_line(&repo_file(&file));
        assert!(!text.contains(old), "{file} still holds {old:?}");
        assert!(text.contains(new), "{file} lacks {new:?}");
    }
}

/// The paragraph of a `what` in a rule file has six sentences or fewer. A user reads the message
/// of a rule and not its `what`, so only a rule author feels the length. The review named eleven
/// rules whose `what` had one long paragraph. A blank line divides it now.
#[test]
fn the_what_of_each_rule_that_the_review_named_has_six_sentences_or_fewer_in_a_paragraph() {
    let named = [
        ("quotas", "aws-quotas"),
        ("quotas", "gcp-quotas"),
        ("quotas", "azure-vcpu-quota"),
        ("identity", "iam-role-policy-quota"),
        ("identity", "iaas-pod-identity"),
        ("compute", "instance-offering"),
        ("compute", "eks-fargate-private"),
        ("networking", "eks-unsupported-zone"),
        ("networking", "subnet-ips"),
        ("networking", "private-egress"),
        ("networking", "static-subnets"),
        ("kubernetes", "pack-cloud-support"),
    ];
    for (section, id) in named {
        let file = repo_yaml(&format!("crates/strata-preflight/rules/{section}.yaml"));
        let what = item_with_id(&file, "rules", id)["what"]
            .as_str()
            .unwrap_or_else(|| panic!("{section}.yaml: the rule {id} has no `what`"));
        let paragraphs: Vec<&str> = what.split("\n\n").collect();
        assert!(paragraphs.len() > 1, "{id}: one paragraph");
        for paragraph in paragraphs {
            let found = sentences(&one_line(paragraph)).len();
            assert!(
                found <= MOST_SENTENCES,
                "{id}: {found} sentences in: {paragraph}"
            );
        }
    }
}

/// The review found gaps between the report of the unknown values and the pages that a team reads
/// to run a pipeline. A job sends the report with one variable, and a script needs the schema.
#[test]
fn the_pages_of_a_pipeline_name_the_setting_of_the_report_the_log_and_the_schema() {
    let setting = "`STRATA_REPORT=1` in a job sends the report at the end of a run that wrote a line \
                   to the log. The log is in the state folder of the runner, so save the folder when \
                   the runner does not stay.";
    let scripts = one_line(&read(&docs().join(SCRIPTS_PAGE)));
    assert!(scripts.contains(setting), "scripts.md lacks the setting");
    let use_case = one_line(&read(&docs().join(UNKNOWN_VALUE_PAGE)));
    assert!(
        use_case.contains(
            "The log is in the state folder of the runner, so save the folder when the runner does \
             not stay."
        ),
        "the use case lacks the log of the runner"
    );
    assert!(
        !use_case.contains("copy the log from its state folder"),
        "a hosted runner is gone after the job"
    );
    for drop_in in [GITHUB_DROP_IN, GITLAB_DROP_IN] {
        let comments = comments_of(drop_in).join(" ");
        assert!(comments.contains("STRATA_REPORT"), "{drop_in}: no setting");
        assert!(
            comments.contains("state folder of the runner"),
            "{drop_in}: no log of the runner"
        );
    }
    for page in [REPORT_REFERENCE_PAGE, REPORT_PAGE] {
        let text = one_line(&read(&docs().join(page)));
        assert!(
            text.contains("`strata schema report` prints its JSON Schema."),
            "{page} lacks the schema of the report"
        );
    }
    let documents = one_line(&read(&docs().join(DOCUMENTS_PAGE)));
    assert!(
        documents.contains(
            "`strata schema report` and `strata preflight --schema report` print two different \
             schemas."
        ),
        "documents.md lacks the sentence on the two schemas"
    );
}

/// The table of files of the live example names each script that a recipe runs, and the list of
/// recipes holds `just live-report-send`.
#[test]
fn the_live_example_lists_the_contract_scripts_the_send_script_and_the_recipe_of_the_send() {
    let page = read(&docs().join(LIVE_EXAMPLE_PAGE));
    for script in ["contract.sh", "contract-report.sh", "report-send.sh"] {
        assert!(
            page.contains(&format!("| `{script}` |")),
            "the table of files lacks {script}"
        );
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("examples/live")
                .join(script)
                .exists(),
            "{script} is not a live script"
        );
    }
    assert!(
        page.contains(
            "just live-report-send URL                                                      # #397, \
             needs the address of the endpoint and a `gh` login; reads no tenant"
        ),
        "the list of recipes lacks just live-report-send"
    );
}

/// The section of "The command line" says that the message of `api` for a 403 with the code
/// `ProjectUidIsNotEmpty` changed after 0.26.0. Release 0.26.0 listed its own message change in
/// the same way. The library of `strata` has a paragraph "After 0.26.0". Each statement compares
/// with 0.26.0. The section of release 0.27.0 is published, so the section of 0.28.0 holds the
/// correction.
#[test]
fn compatibility_compares_each_change_of_the_wave_with_release_0_26_0() {
    let page = one_line(&read(&docs().join(COMPATIBILITY_PAGE)));
    for needle in [
        "After 0.26.0, the message of `api` for a 403 with the code `ProjectUidIsNotEmpty` says that \
         the route is of the tenant scope. The kind `api` and the exit code `2` stay.",
        "After 0.26.0, the library of `strata` changes in these ways.",
        "`closed_set::unknown` is new.",
        "Its `Report` and `report::Entry` refuse a field that they do not list.",
        "`ExecCheck` is new. It has the field `palette: Option<rule::PaletteRead>`",
        "`rule::ExecCheck` has the field `also: Vec<String>`",
        "After 0.26.0, three documents have new fields, and each keeps its id.",
        "`strata-preflight-rules/1` has the new keys `refusal_codes` in a check of kind `palette`, and \
         `palette` and `also` in a check of kind `exec`.",
    ] {
        assert!(page.contains(needle), "compatibility.md lacks {needle:?}");
    }
    for old in [
        "`ExecCheck` has the new field `palette",
        "`rule::ExecCheck` has the new field `also",
        "After 0.26.0, two documents have new fields",
    ] {
        assert!(!page.contains(old), "compatibility.md still holds {old:?}");
    }
    let library = release_0_28_0_part("### For a user of the library of strata");
    for needle in [
        "**A correction to the section of release 0.27.0.**",
        "The module `closed_set::unknown` is new in 0.27.0",
        "Release 0.26.0 has none of them.",
        "That section says that `Report` and `report::Entry` \"now implement `Deserialize`\".",
    ] {
        assert!(
            library.contains(needle),
            "the section of 0.28.0 lacks {needle:?}"
        );
    }
}

/// The live window of Wave 14 gave results for rows that said "no result yet". The book states
/// each one as a fact, with no run id and no date.
#[test]
fn the_rows_of_the_live_window_of_wave_14_state_their_results() {
    let page = one_line(&read(&docs().join(LIVE_RUNS_PAGE)));
    for needle in [
        "#576: with a cluster up, `just live-contract --with-cluster` exits 0. The run finds 120 \
         facts: 63 `same`, none `differs`, 57 skipped, none that the run cannot check, and 0 \
         unknown values.",
        "No fact of the floor is an `error`.",
        "its reason names `ResourceNotFound` with HTTP 404.",
        "`just contract-report --dry-run runs/contract.json` exits 0 and opens no issue.",
        "#576: the fact `validate-security-groups` is `same`, and it was `same` before #576.",
        "so no live run shows the search past the first region. The tests show the search. No live \
         run shows a first region with no VPC.",
        "the choices `gcp` and `azure` have no way to find a value for `{region}`.",
        "The check `issue` passes. The service found the issue of the value under the label \
         `unknown-value`",
        "it did not run, because the issue of the value was open.",
    ] {
        assert!(page.contains(needle), "live-runs.md lacks {needle:?}");
    }
    for old in [
        "#576, no result yet",
        "No result yet: the endpoint had the label `palette-drift` until #574.",
    ] {
        assert!(!page.contains(old), "live-runs.md still holds {old:?}");
    }
}

// ---- the review of Wave 14: the end-of-wave findings of #589 --------------------------------------

/// A1, A2, A3, A4, A6, and S4: the section of release 0.28.0 names each change of
/// `strata-preflight` that the review found. Each item gives its action.
#[test]
fn the_section_of_release_0_28_0_names_each_change_of_strata_preflight_that_the_review_found() {
    let command_line = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        // A6: a text that is no version reads as it did in 0.27.0
        "A text that is no version reads as it did in 0.27.0 in the five rules that cut it. Examples are `1.26.x` and `4.10.x`.",
        // A2 and S4: the owner is a closed set, and the description list holds the five items
        "**`strata-preflight`: the `owner` of a fix is one of six values.**",
        "A rule file of `--probes` with another owner stops the run with the error `catalog` and exit `2`.",
        "Use `operator`, and name the team in the text of the fix.",
        "`fix.owner` in `strata-preflight/1` and in `strata-preflight-rules/1` is a list of six values in the schema",
        "`report::Report` refuses a report of 0.27.0 with another owner.",
        "No key or id changes. One type changes",
        "`strata schema packs`: the descriptions of `latest` and `paletteLatest` in a pack build.",
        "the descriptions of the verdicts `not-run` and `skipped`, and of `answer` and `requests` in a check.",
        // A3: the exit code of a deleted cluster
        "**`strata-preflight --watch`: a deleted cluster ends the watch.**",
        "the exit code was `2`",
        "The exit code is `0` when no counted rule failed, as it was for the state `Deleted`.",
        // A4: the words of a count and of the messages of the rules
        "**`strata-preflight`: the words of a count and of the messages of the rules change.**",
        "`summary.verdict`, `subject.source` of a watch, and the last line of `--promotion`",
        "The messages of `aws-quotas`, `gcp-quotas`, and `azure-vcpu-quota` have new words.",
    ] {
        assert!(
            command_line.contains(needle),
            "the part of the command line lacks {needle:?}"
        );
    }
    let preflight = release_0_28_0_part("### For a user of the library of strata-preflight");
    for needle in [
        "Change `is_answer(status)` to `is_answer(status, Reader::Check)`.",
        "Change `unreadable(status)` to `is_answer(status, Reader::World)`.",
        "`strata::model::validation::PaletteRefusal::from_error_body` in its place.",
        "Call `catalog::builtin_ledger()`",
        "`Ledger::parse(catalog::LEDGER, ...)`",
        "`rule::Fix::owner` is a `rule::Owner`",
        "`Owner::as_str` gives the text.",
        "with a definition of the filter in front. So the line runs in the `jq` tool.",
    ] {
        assert!(
            preflight.contains(needle),
            "the strata-preflight part lacks {needle:?}"
        );
    }
}

/// S1: the sentence about the nouns names the whole text of the tool, and the rules write no
/// `(s)`. The page states the new words of the messages (#594).
#[test]
fn compatibility_says_that_the_whole_text_of_the_tool_agrees_each_noun_with_its_count() {
    let page = one_line(&read(&docs().join(COMPATIBILITY_PAGE)));
    for needle in [
        "After 0.27.0, the text of `strata-preflight` agrees each noun with its count.",
        "It holds for the events of `--verbose` and for the message of each rule too.",
        "A message that wrote `2 key pair(s)` now writes `2 key pairs`.",
        "The messages of 17 rules wrote `(s)` after a noun.",
        "A count of zero reads `no`, as the summary does.",
        "`eks-fargate-private` says `the route table of 2 subnets (a, b) sends 0.0.0.0/0 to igw-1`.",
        "`pvc-lb-leftover` says `1 EBS volume ... is available` or `2 EBS volumes ... are available`.",
        "`leftovers-before-build` says `1 instance ... is still in` and `left it`",
        "`edge-host-duplicate` says `is in the pools a, b`.",
        "`2 | count_of(\"key pair\")` gives `2 key pairs`",
    ] {
        assert!(page.contains(needle), "the page lacks {needle:?}");
    }
    for old in [
        "After 0.27.0, the counts of the summary of `strata-preflight` agree each noun with the count.",
        "The message of a rule is outside this change: it can still write `2 key pair(s)`.",
    ] {
        assert!(!page.contains(old), "the page still holds {old:?}");
    }
}

/// S1: each rule that the page of the compatibility names for the new nouns exists in the
/// catalog.
#[test]
fn the_rules_that_compatibility_names_for_the_new_nouns_are_rules_of_the_catalog() {
    let page = read(&docs().join(COMPATIBILITY_PAGE));
    let item = block(&page, "The rules are `aws-region-not-enabled`");
    let ids: Vec<&str> = code_spans(&item)
        .into_iter()
        .filter(|word| word.contains('-'))
        .collect();
    assert_eq!(ids.len(), 17, "{ids:?}");
    let catalog: String = [
        "cloud-services",
        "compute",
        "identity",
        "lifecycle",
        "networking",
        "profiles",
        "quotas",
        "storage",
        "teardown",
    ]
    .map(|name| repo_file(&format!("crates/strata-preflight/rules/{name}.yaml")))
    .concat();
    for id in ids {
        assert!(
            catalog.contains(&format!("  - id: {id}\n")),
            "the rule {id} is not in the catalog"
        );
    }
}

/// A3: the page of the watch gives the exit code of a deleted cluster, and the words of its
/// verdict. The output of the page comes from the stand-in (#594).
#[test]
fn the_page_of_the_watch_gives_the_exit_code_and_the_verdict_of_a_deleted_cluster() {
    let page = one_line(&read(&docs().join(PREFLIGHT_WATCH_PAGE)));
    for needle in [
        "A deleted cluster gives exit `0` when no counted rule failed.",
        "The last line of the report says that the cluster is gone:",
        "{{#include ../../output/preflight-watch-gone.txt}}",
        "A failed rule or an error keeps its own words, also for a deleted cluster.",
        "A cluster that is not gone gives `OK: each counted check passed` when a counted rule ran.",
    ] {
        assert!(page.contains(needle), "{page}");
    }
    let output = repo_file(&output_file("preflight-watch-gone"));
    assert_eq!(
        output.lines().last(),
        Some("NOT COUNTED: the cluster is gone; no check counted on aws")
    );
    let compat = one_line(&read(&docs().join(COMPATIBILITY_PAGE)));
    for needle in [
        "It was `OK: each counted check passed`, and it is `OK: the cluster is gone; no counted check failed` now.",
        "A watch with no check that ran says `OK: the cluster is gone; no check ran`.",
        "`report::Assembly` has the new field `cluster_gone: bool`.",
    ] {
        assert!(compat.contains(needle), "the page lacks {needle:?}");
    }
}

/// C4: the page of the compatibility names the seven rules that read a version as `strata` does.
/// It says what the four new ones change (#594).
#[test]
fn compatibility_names_the_four_rules_that_cut_a_version_at_the_dots_and_what_changes() {
    let command_line = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        "`gke-version-not-offered`, `eks-version-not-offered`, `eks-addon-version`, and `maas-os-image`.",
        "The text `v1.32.1` gave the line `v1.32`, and `1.32+build.5` gave `1.32+build`.",
        "Both texts give the line `1.32`, as `1.32.1` did.",
        "`maas-os-image` reads the numbers 22 and 4 as Ubuntu 22.04, so the text `22.4` passes now.",
        "These rules read the first two parts between the dots.",
    ] {
        assert!(
            command_line.contains(needle),
            "the part of the command line lacks {needle:?}"
        );
    }
}

/// S4: the page of the custom probes names the fault of an owner that is not one of the six. The
/// text is on the page of the other cases of `strata preflight` (#1157).
#[test]
fn the_page_of_the_custom_probes_names_the_fault_of_an_owner_that_is_not_one_of_six() {
    let page = one_line(&read(&docs().join(PREFLIGHT_CASES_PAGE)));
    for needle in [
        "A file with a `fix.owner` that is not one of six values fails in the same way.",
        "Use `operator`, and name the team in the text of the fix.",
    ] {
        assert!(page.contains(needle), "the page lacks {needle:?}");
    }
}

// ---- the review of Wave 14: the end-of-wave findings of #590 --------------------------------------

/// S3: the pages of the log do not count the faults of a line. Each page names a field that is
/// missing, a field of the wrong type, and a word that is not a word. The tests of `tests/report.rs`
/// show that each fault gives `log-invalid`.
#[test]
fn the_pages_of_the_log_list_each_fault_of_a_line_and_count_none() {
    let pages = [
        (
            REPORT_CASES_PAGE,
            "These faults make a line not valid:",
            "A field that is missing, or that has the wrong type.",
        ),
        (
            REPORT_REFERENCE_PAGE,
            "A line is not valid in these cases:",
            "A field is missing, or it has the wrong type.",
        ),
    ];
    for (page, lead, item) in pages {
        let text = one_line(&read(&docs().join(page)));
        for needle in [lead, item, "`strata-unknown/1`, or", "is not a short word."] {
            assert!(text.contains(needle), "{page} lacks {needle:?}");
        }
        for old in [
            "Three faults make a line",
            "A line is not valid in three cases",
        ] {
            assert!(!text.contains(old), "{page} still holds {old:?}");
        }
    }
    let errors = one_line(&read(&docs().join(ERRORS_PAGE)));
    assert!(
        errors.contains("a field outside the list, a missing field, or a field of the wrong type."),
        "errors.md lacks the missing field"
    );
}

/// A5: the item of the value says what a report of a client of 0.27.0 gets. It also says what the
/// send of a run does after the update: it skips the line, and `strata report` still stops. The page
/// of the report states the rule of the endpoint.
#[test]
fn compatibility_says_what_a_client_of_0_27_0_gets_for_a_value_that_is_not_one_word() {
    let command_line = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        "The endpoint of 0.27.0 took a report with such a value. The endpoint of 0.28.0 answers 422 \
         for the whole report.",
        "A client of 0.27.0 then marks no line, so it sends the same report at each run.",
        "No other value of that log reaches the endpoint.",
        "After the update, the send of a run skips such a line. It sends the other lines of the log.",
        "The run writes a warning that gives the count of the skipped lines and the number of the first one.",
        "`--quiet` hides the warning, and the exit code stays `0`.",
        "`strata report` still stops with the error `log-invalid` on such a line.",
    ] {
        assert!(
            command_line.contains(needle),
            "the part of the command line lacks {needle:?}"
        );
    }
    let reference = one_line(&read(&docs().join(REPORT_REFERENCE_PAGE)));
    assert!(
        reference.contains(
            "It refuses a value that is not one word of 64 printable ASCII characters or fewer, \
             with no space."
        ),
        "report.md lacks the rule of the value for the endpoint"
    );
}

/// A9: a program that called `Watch::palette_release` wrote the field `palette`. So the item does not
/// say that only a person edited such a log.
#[test]
fn compatibility_says_that_a_program_of_the_library_can_have_written_the_field_palette() {
    let command_line = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        "A log or a report of a command of 0.27.0 never held them.",
        "Only a log that a person edited, or the log of a program that called \
         `Watch::palette_release`, has one.",
    ] {
        assert!(
            command_line.contains(needle),
            "the part of the command line lacks {needle:?}"
        );
    }
    for old in [
        "A log or a report of 0.27.0 never held them.",
        "Only a log that a person edited has one.",
    ] {
        assert!(
            !command_line.contains(old),
            "the part of the command line still holds {old:?}"
        );
    }
}

/// D2: the pages of the endpoint state the sweep as the code does it. It drops the hash of a sender
/// and the hash of a report, and a request that a check refuses also runs it. The tests of
/// `crates/strata-report-endpoint/src/server/tests.rs` show the code.
#[test]
fn the_pages_of_the_endpoint_say_that_the_sweep_drops_both_hashes_also_for_a_refused_request() {
    let service = one_line(&read(&docs().join(REPORT_ENDPOINT_PAGE)));
    for needle in [
        "The service also drops each sender whose hour is over, and each hash of a report whose day \
         is over. It does this when a request comes, one time in a minute at most. A request that \
         a check refuses also does it.",
        "The service drops an old hash of either kind when a request comes, one time in a minute at \
         most. A request that a check refuses also drops it.",
    ] {
        assert!(
            service.contains(needle),
            "report-endpoint.md lacks {needle:?}"
        );
    }
    let reference = one_line(&read(&docs().join(REPORT_REFERENCE_PAGE)));
    assert!(
        reference.contains("The service drops it soon after the day."),
        "report.md lacks the end of the hash of a report"
    );
}

// ---- the review of Wave 14: the send, the endpoint, and report-send.sh keep one text (#593) ------

/// A5: the send skips a line that is not valid, and `strata report` still stops on it. The tests of
/// `tests/send.rs` show the code.
#[test]
fn the_pages_of_the_report_say_that_the_send_skips_a_line_that_is_not_valid() {
    let reference = one_line(&read(&docs().join(REPORT_REFERENCE_PAGE)));
    for needle in [
        "The send of a run does not stop on such a line: see [What a run sends](#what-a-run-sends).",
        "A line of the log that is not valid does not stop the send. Strata skips the line and sends \
         the valid lines. The mark counts each line that is not blank, valid or not, as it did in \
         release 0.27.0.",
        "A line that you delete before the mark moves the mark. The next line moves up, and the mark \
         covers it, so the send skips it. For each line that you delete before the mark, lower the \
         number in the file `strata-unknown.sent` by 1.",
        "`strata report` still stops on such a line. Delete the line to stop the warning. `--quiet` \
         hides the warning.",
    ] {
        assert!(reference.contains(needle), "report.md lacks {needle:?}");
    }
    let cases = one_line(&read(&docs().join(REPORT_CASES_PAGE)));
    assert!(
        cases.contains(
            "The send of a run skips such a line: see \
             [What a run sends](../report.md#what-a-run-sends)."
        ),
        "the page of the other cases lacks the skip of the send"
    );
    let compatibility = release_0_28_0_part("### For a user of the command line or of a document");
    for old in [
        "reads the same log and stops with `log-invalid`",
        "sends no value from then on, and shows no sign",
    ] {
        assert!(
            !compatibility.contains(old),
            "compatibility.md still holds {old:?}"
        );
    }
    // the mark keeps its meaning of release 0.27.0 (#608)
    for needle in [
        "so a mark of 0.27.0 and a mark of this release mean the same",
        "A line that you delete before the mark moves the mark.",
    ] {
        assert!(
            compatibility.contains(needle),
            "compatibility.md lacks {needle:?}"
        );
    }
    let page = one_line(&read(&docs().join(COMPATIBILITY_PAGE)));
    for old in [
        "counts the valid lines only",
        "the number of valid lines before it",
    ] {
        assert!(!page.contains(old), "compatibility.md still holds {old:?}");
        assert!(!reference.contains(old), "report.md still holds {old:?}");
    }
}

/// D5: the pages state that the endpoint can hold back some values, and what strata marks.
#[test]
fn the_pages_say_what_the_send_marks_when_the_endpoint_holds_back_a_value() {
    let reference = one_line(&read(&docs().join(REPORT_REFERENCE_PAGE)));
    for needle in [
        "When the hour has no room for any value of a report, the endpoint answers 429 with the time \
         to wait.",
        "When the hour has room for some values, the endpoint answers 202 and lists the entries that \
         wait. Strata marks the lines before the first line of a value that waits, and it stops.",
        "So a value that the endpoint took after that line counts one more time.",
    ] {
        assert!(reference.contains(needle), "report.md lacks {needle:?}");
    }
    let service = one_line(&read(&docs().join(REPORT_ENDPOINT_PAGE)));
    for needle in [
        "Strata reads `waiting`. It marks the lines before the first line of a value that waits, and \
         it stops. So a value that waits comes back with the next send.",
        "the service counts a line that it took one more time.",
    ] {
        assert!(
            service.contains(needle),
            "report-endpoint.md lacks {needle:?}"
        );
    }
    let library = release_0_28_0_part("### For a user of the library of strata");
    for needle in [
        "`closed_set::unknown::send::post` gives `Result<Vec<usize>>`.",
        "`ops::send_unknown_report` gives `Result<ops::Sent>`.",
        "The new type has the fields `marked`, `waiting`, and `skipped`.",
        "it never gives `Error::LogInvalid`.",
        "the function marks the lines before the first line of such a value, and stops.",
    ] {
        assert!(
            library.contains(needle),
            "the library part lacks {needle:?}"
        );
    }
}

/// D8: `code_span` writes no escape, and `code_cell` writes the span for a cell.
#[test]
fn compatibility_names_code_cell_beside_code_span() {
    let library = release_0_28_0_part("### For a user of the library of strata");
    assert!(
        library.contains("`text::code_span` and `text::code_cell` are new."),
        "the library part lacks code_cell"
    );
    assert!(
        library.contains("It escapes nothing, for a title and a sentence."),
        "the library part lacks the rule of code_span"
    );
}

/// D9: the page of the endpoint states what the way under the limit of 1000 issues costs.
#[test]
fn the_page_of_the_endpoint_states_that_removing_the_label_opens_a_second_issue() {
    let service = one_line(&read(&docs().join(REPORT_ENDPOINT_PAGE)));
    for needle in [
        "To make room, remove the label from the issue of a value only when no user runs a release \
         that does not know the value.",
        "The service lists its label alone, so it does not find an issue with no label. The next \
         report of that value opens a second issue",
        "So a set and a value have one issue only while the issue has the label.",
    ] {
        assert!(
            service.contains(needle),
            "report-endpoint.md lacks {needle:?}"
        );
    }
    assert!(
        !service
            .contains("Remove the label from the issues of values that a release of strata names."),
        "report-endpoint.md still advises the removal with no condition"
    );
}

/// A12: the page of the move names the values that get a new issue after the update.
#[test]
fn the_page_of_the_move_says_that_a_value_in_another_form_gets_a_new_issue() {
    let page = read(&docs().join(REPORT_ENDPOINT_PAGE));
    let service = one_line(&page);
    for needle in [
        "An issue of a value that this release writes in another form stays as it is.",
        "This release sends a `?` for each such character, and it ends a long value with `...`.",
        "The next report of such a value opens a new issue, and the first issue gets no more counts.",
    ] {
        assert!(
            service.contains(needle),
            "report-endpoint.md lacks {needle:?}"
        );
    }
    let moved = one_line(section(
        &page,
        "### Move the issues to the label of the service",
    ));
    assert!(
        moved.contains("An issue of a value that this release writes in another form"),
        "the note is not in the section of the move"
    );
}

/// C5: the page names the manifest that holds the repository.
#[test]
fn the_page_of_the_endpoint_names_the_root_manifest_for_the_repository() {
    let service = one_line(&read(&docs().join(REPORT_ENDPOINT_PAGE)));
    assert!(
        service.contains("| `GITHUB_REPOSITORY` | the repository of the root `Cargo.toml` |"),
        "report-endpoint.md names another manifest"
    );
    assert!(!service.contains("crates/strata-report-endpoint/Cargo.toml"));
}

// ---- the review of Wave 14: the end-of-wave findings of #598 -----------------------------------

/// Two comments that are descriptions in the JSON Schema of a document, with words that the scan
/// refuses. A new word in one changes the schema, and `compatibility.md` names such a change. So
/// the scan skips a block that holds one of these phrases.
const SCHEMA_DESCRIPTIONS: [(&str, &str); 2] = [
    (
        "crates/strata-preflight/src/rule/mod.rs",
        "so that it can go up",
    ),
    (
        "crates/strata-preflight/src/rule/mod.rs",
        "is filled in the report",
    ),
];

/// S6: the comments of the swept files and of the named files use no refused word, no phrasal
/// verb, and no idiom. This file holds those words in its own data, so the scan skips it.
#[test]
fn the_comments_of_the_swept_files_use_no_refused_word_no_phrasal_verb_and_no_idiom() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let own = root.join("tests/docs.rs");
    let mut files = swept_files();
    files.extend(NAMED_FILES.iter().map(|file| root.join(file)));
    let mut faults = Vec::new();
    for path in files.into_iter().filter(|p| *p != own) {
        let place = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .display()
            .to_string();
        for block in comment_blocks_of_path(&path) {
            let schema = SCHEMA_DESCRIPTIONS
                .iter()
                .any(|(file, phrase)| *file == place && block.contains(phrase));
            if !schema {
                faults.extend(wording_faults(&place, &block));
            }
        }
    }
    assert_no_faults(&faults);
}

/// S5: the sentences and the blocks that the review named in the book keep to the limits of "The
/// style rules". A sentence has 25 words at most, and 20 in a step of a procedure. A paragraph,
/// a list item, or a table row has six sentences at most. The fix also removes a passive clause.
#[test]
fn the_text_of_the_book_that_the_review_of_wave_14_named_keeps_to_the_limits() {
    let blocks = [
        (SNAPSHOT_CASES_PAGE, "A record of strata 0.27.0 or before"),
        (
            SNAPSHOT_CASES_PAGE,
            "The hash covers the mask, so a new password",
        ),
        (LIVE_EXAMPLE_PAGE, "| `github.sh` |"),
        (LIVE_EXAMPLE_PAGE, "| `lib.sh` |"),
        (
            PALETTE_LIMITS_PAGE,
            "A region that AWS refuses for the VPC route",
        ),
        (
            PREFLIGHT_INTERNALS_PAGE,
            "A rule file has no shared jq definition",
        ),
        (PREFLIGHT_RULES_PAGE, "`count_of` writes the input count"),
        (PREFLIGHT_RULES_PAGE, "Write the noun in the singular."),
        (PREFLIGHT_RULES_PAGE, "`packFacts` holds four fields"),
        (
            PREFLIGHT_RULES_PAGE,
            "`state` is the `system_state` of the pack",
        ),
    ];
    let mut faults = Vec::new();
    for (page, anchor) in blocks {
        let text = read(&docs().join(page));
        faults.extend(block_faults(page, &block(&text, anchor)));
    }

    // a step of the procedure has 20 words at most in a sentence
    let page = REPORT_ENDPOINT_PAGE;
    let step = block(
        &read(&docs().join(page)),
        "Move the issues of an older service",
    );
    faults.extend(word_faults(
        page,
        &sentences(&step),
        MOST_WORDS_IN_A_PROCEDURE,
    ));

    // the paragraph of the watch has long text before the sentence, so only the sentence counts
    let page = STOP_A_BUILD_PAGE;
    let text = read(&docs().join(page));
    let paragraph = block(&text, "If Palette deletes the cluster");
    let found = sentences(&paragraph);
    let sentence = found
        .iter()
        .find(|s| s.contains("If Palette deletes the cluster"))
        .expect("the sentence of the deleted cluster");
    faults.extend(word_faults(
        page,
        std::slice::from_ref(sentence),
        MOST_WORDS,
    ));
    assert_no_faults(&faults);

    let build_test = one_line(&read(&docs().join(BUILD_TEST_PAGE)));
    assert!(!build_test.contains("the record that was read"));
    assert!(build_test.contains("the record that strata read"));
}

/// S6 and S7: the words that the review named in the comments are gone, and the words that came in
/// their place are there. A row has the file, the old words, and the new words. The scan above
/// keeps the old words out of the swept files. This test names the places that the review found.
#[test]
fn the_comments_that_the_review_of_wave_14_named_say_what_the_code_does_in_plain_words() {
    let rows = [
        (
            "crates/strata-report-endpoint/src/merge.rs",
            "How many issues the merge will change.",
            "How many issues the merge changes.",
        ),
        (
            "src/snapshot/cluster.rs",
            "so the error would name the parent",
            "so the error names the parent",
        ),
        (
            "tests/common/mod.rs",
            "so a run that sends would post there",
            "so a run that sends posts there",
        ),
        (
            "tests/common/mod.rs",
            "gives the input back",
            "returns the input",
        ),
        ("tests/send.rs", "would have sent it", "has a line to send"),
        (
            "tests/send.rs",
            "request that would go to another address",
            "request for another address",
        ),
        (
            "tests/workflows.rs",
            "would name a number",
            "names a number",
        ),
        (
            "src/ops/report.rs",
            "after the report went out",
            "after strata sent the report",
        ),
        (
            "xtask/src/contract/mod.rs",
            "goes out once for each choice",
            "once for each choice",
        ),
        (
            "xtask/src/contract/subject.rs",
            "goes out, and so does the `?`",
            "drops the `?` when no pair stays",
        ),
        (
            "xtask/src/contract/tests.rs",
            "the request of the choice `aws` went out",
            "the run sent the request of the choice `aws`",
        ),
        (
            "crates/strata-report-endpoint/src/lib.rs",
            "The values that the limits hold back wait.",
            "The limits make some values wait.",
        ),
        (
            "crates/strata-report-endpoint/src/server.rs",
            "whose values the limits hold back",
            "whose values the limits make wait",
        ),
        (
            "tests/dev_scripts.rs",
            "A `just` that stands in for the recipe",
            "A stand-in `just` for the recipe",
        ),
        (
            "tests/dev_scripts.rs",
            "writes down the setting",
            "records the setting",
        ),
        (
            "xtask/src/facts/cloud/tests.rs",
            "no fact states is written out",
            "no fact states uses the field `route`",
        ),
        (
            "xtask/src/facts/model.rs",
            "states is written out",
            "has its method and path in the field `route`",
        ),
        (
            "crates/strata-preflight/tests/catalog.rs",
            "goes down as the catalog grows. It never goes up.",
            "falls as the catalog grows. It never rises.",
        ),
        ("tests/live_scripts.rs", "passes over", "skips"),
        (
            "xtask/src/facts/subjects.rs",
            "or goes on from it",
            "or continues from it",
        ),
        (
            "xtask/src/facts/subjects/tests.rs",
            "a text that goes on in the middle of a segment",
            "a path that extends the route inside a segment",
        ),
        // S7: the passive clauses that the review named
        (
            "fuzz/src/record.rs",
            "A record that is compared with itself",
            "A record that strata compares with itself",
        ),
        (
            "fuzz/src/record.rs",
            "no pack is added, removed, or changed",
            "both records hold the same packs",
        ),
        (
            "fuzz/src/record.rs",
            "the record that it was read as",
            "the record that the read gives",
        ),
        (
            "fuzz/src/palette.rs",
            "is read by every route that fits it",
            "Every route that fits it reads a document",
        ),
        (
            "src/api/raw.rs",
            "Variable values are omitted.",
            "The result omits variable values.",
        ),
        (
            "src/error/mod.rs",
            "was given something else",
            "got something else",
        ),
        (
            "src/ops/consumers/mod.rs",
            "(whose uid and project are used;",
            "(strata uses its uid",
        ),
        (
            "src/ops/consumers/mod.rs",
            "Each one is read in its own project",
            "Strata reads each one in its own project",
        ),
        (
            "src/term/ask.rs",
            "an answer that cannot be read is a no",
            "an answer that strata cannot read is a no",
        ),
        (
            "tests/ci_scripts.rs",
            "The two lists are written in two files",
            "Two files hold the two lists",
        ),
        (
            "tests/ci_scripts.rs",
            "any comment body it is handed",
            "any comment body that the script gives it",
        ),
        (
            "xtask/src/book.rs",
            "that this run's output was written into",
            "that this run's output goes into",
        ),
        (
            "xtask/src/contract/tests.rs",
            "is skipped before the run needs a subject",
            "The run skips a fact with no document of the stand-in",
        ),
        (
            "xtask/src/facts/cloud.rs",
            "fixture that cannot be read",
            "fixture that the function cannot read",
        ),
        // S7: the "-ing" forms that the review named
        (
            "crates/strata-report-endpoint/tests/book.rs",
            "closing an issue",
            "a closed issue",
        ),
        ("tests/dev_scripts.rs", "Serving it", "A serve of it"),
        (
            "xtask/src/book.rs",
            "Nothing matching is an error",
            "A pattern that matches no line is an error",
        ),
        (
            "xtask/src/book.rs",
            "stops being printed",
            "no longer prints",
        ),
        // S7: the messages of more than 25 words
        (
            "xtask/src/facts/sets.rs",
            "has no such value: add it",
            "has no such value. Add it to the type, or take it from the list.",
        ),
        (
            "xtask/src/facts/sets.rs",
            "lacks it: add it",
            "lacks it. Add it to the list",
        ),
        (
            "crates/strata-preflight/tests/catalog.rs",
            "does not: with a fifth copy",
            "does not. With a fifth copy",
        ),
    ];
    for (file, old, new) in rows {
        assert!(!holds_phrase(file, old), "{file} still holds {old:?}");
        assert!(holds_phrase(file, new), "{file} lacks {new:?}");
    }
}

/// True when `text` starts a numbered item of a help comment: `1. text`, or `1  text`.
fn starts_help_item(text: &str) -> bool {
    let number = text.chars().take_while(char::is_ascii_digit).count();
    list_marker(text) > 0 || (number > 0 && text[number..].starts_with("  "))
}

/// The paragraphs of the comment at the top of a script, from its second line to the line `set -`.
/// The help of the script prints that comment. A blank comment line ends a paragraph, and so does
/// the start of a numbered item.
fn help_paragraphs(script: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    for line in repo_file(script).lines().skip(1) {
        let Some(text) = line.strip_prefix('#') else {
            break;
        };
        let text = text.trim();
        if (text.is_empty() || starts_help_item(text)) && !current.is_empty() {
            paragraphs.push(std::mem::take(&mut current));
        }
        if !text.is_empty() {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(text);
        }
    }
    paragraphs.push(current);
    paragraphs
}

/// S7: a paragraph of the comment at the top of a script has six sentences at most. The scripts
/// below print that comment as their help, so a user reads each paragraph.
#[test]
fn each_paragraph_of_the_help_comment_of_the_scripts_that_the_review_named_has_six_sentences_or_fewer()
 {
    let mut faults = Vec::new();
    for script in [
        "deploy/contract/weekly.sh",
        "examples/live/contract-report.sh",
        "examples/live/contract.sh",
        "examples/live/preflight-plan.sh",
        "examples/live/report-send.sh",
        "scripts/ci/merge-gate.sh",
    ] {
        for paragraph in help_paragraphs(script) {
            let found = sentences(&paragraph).len();
            if found > MOST_SENTENCES {
                faults.push(format!("{script}: {found} sentences: {paragraph}"));
            }
        }
    }
    assert_no_faults(&faults);
}

/// S8: the walkthrough of the preflight quotes no line of the output of strata that `just
/// docs-check` does not read. The last line of the output names the two failed checks, and the
/// page says so with no quote.
#[test]
fn the_walkthrough_of_the_preflight_quotes_no_line_of_the_report_that_the_book_does_not_include() {
    let output = repo_file(&output_file("preflight-strict"));
    assert_eq!(
        output.lines().last(),
        Some("FAIL: 2 checks failed: worker-cpu-floor, palette-validate")
    );
    let page = one_line(&read(&docs().join(PREFLIGHT_WALKTHROUGH_PAGE)));
    for old in [
        "`FAIL: 2 checks failed`",
        "`ran: POST /v1/spectroclusters/aws/validate -> HTTP 200`",
    ] {
        assert!(!page.contains(old), "the walkthrough still quotes {old}");
    }
    assert!(page.contains("The last line names the two failed checks"));
}

/// The outputs of the book do not name the folder of the run that wrote them: the runner writes
/// `~` for its home folder. A name with the number of a process changes at each run.
#[test]
fn no_output_of_the_book_names_the_folder_of_the_runner() {
    let mut found = Vec::new();
    for file in walk(&output_folder()) {
        if read(&file).contains("strata-book-") {
            found.push(file.display().to_string());
        }
    }
    assert!(found.is_empty(), "the folder of the runner is in {found:?}");
    let report = repo_file(&output_file("unknown-value-report-invalid"));
    assert!(report.contains(&common::error_text(
        "~/.local/state/strata/strata-unknown.jsonl: line 1 is not"
    )));
}

/// S9: a page includes the output of each step that the wave added to what a user sees. A row has
/// the page, the output, and the words that the output must hold. Each output is a step of a
/// chapter of the runner.
#[test]
fn each_step_that_the_wave_added_to_what_a_user_sees_has_an_output_in_the_book() {
    let rows = [
        // a pre-release above a release: the two marks are on two versions
        (PACKS_CASES_PAGE, "packs-pre-release", "latest in Palette"),
        (
            PACKS_CASES_PAGE,
            "packs-pre-release-json",
            "\"version\":\"1.22.0-rc.1\",\"latest\":false,\"paletteLatest\":true",
        ),
        (
            PACKS_CASES_PAGE,
            "packs-pre-release-json",
            "\"version\":\"1.21.1\",\"latest\":true,\"paletteLatest\":null",
        ),
        // the values of a group with no canonical form
        (
            SNAPSHOT_CASES_PAGE,
            "group-template-values",
            "{\"values\":null,\"valuesHash\":\"",
        ),
        (
            SNAPSHOT_CASES_PAGE,
            "group-template-verify",
            "is unchanged since",
        ),
        // the error of a field inside the cluster of a record
        (
            ERRORS_PAGE,
            "tiers-edited-verify",
            "source.cluster.profiles[0].version: invalid type: null, expected a string",
        ),
        // the error of a line of the log that a person edited
        (
            REPORT_CASES_PAGE,
            "unknown-value-report-invalid",
            "line 1 is not a line of strata-unknown/1",
        ),
        // a rule that runs two commands, and the second one fails
        (
            PREFLIGHT_RULES_PAGE,
            "preflight-second-command",
            "-> exit 0; exit 254",
        ),
        // the three ends of a watch
        (
            PREFLIGHT_CASES_PAGE,
            "preflight-watch-error",
            "NOT COUNTED: no check counted on aws",
        ),
        (
            PREFLIGHT_CASES_PAGE,
            "preflight-watch-is-deleted",
            "NOT COUNTED: the cluster is gone; no check counted on aws",
        ),
        (
            PREFLIGHT_WATCH_PAGE,
            "preflight-watch-gone",
            "NOT COUNTED: the cluster is gone; no check counted on aws",
        ),
        // the gate with a strata that is older than the script
        (
            MERGE_GATE_PAGE,
            "merge-gate-older-strata",
            "merge-gate: strata is older than this script: it writes no versionMove",
        ),
    ];
    for (page, output, words) in rows {
        let text = repo_file(&output_file(output));
        assert!(text.contains(words), "{output}.txt lacks {words:?}: {text}");
        let include = format!("{{{{#include ../output/{output}.txt}}}}");
        let nested = include.replace("../output", "../../output");
        let source = read(&docs().join(page));
        assert!(
            source.contains(&include) || source.contains(&nested),
            "{page} does not include {output}.txt"
        );
    }
}

/// S9: the hash of the values of a group with no canonical form is the hash of the masked text,
/// as the page says. The page shows the record that the runner took of such a group.
#[test]
fn the_hash_that_the_book_shows_for_values_with_no_canonical_form_covers_the_masked_text() {
    use sha2::{Digest, Sha256};
    let text = repo_file(&output_file("group-template-values"));
    let masked = "database:\n  password: '********'\nhost: {{ .spectro.var.host }}";
    let hash = hex::encode(Sha256::digest(masked.as_bytes()));
    assert!(
        text.contains(&format!("\"valuesHash\":\"{hash}\"")),
        "{text}"
    );
    assert!(!text.contains("s3cr3t"));
}

/// S9: the mark of Palette follows the highest version of a pack in the stand-in, as the cases of
/// the packs say. The version `1.22.0-rc.1` is above `1.21.1`, so the output marks `1.22.0-rc.1`
/// as the latest of Palette, and `1.21.1` as the latest of strata.
#[test]
fn the_page_of_the_packs_gives_the_pre_release_above_the_release_as_the_case() {
    let page = one_line(&read(&docs().join(PACKS_CASES_PAGE)));
    for needle in [
        "The highest version is a pre-release, such as `1.22.0-rc.1` above `1.21.1`: `@latest` skips it, and Palette marks the highest version.",
        "The JSON gives `latest` on the version that strata picks, and `paletteLatest` on the version that Palette marks.",
    ] {
        assert!(page.contains(needle), "the cases of packs lack {needle:?}");
    }
    let example = repo_file(&output_file("packs-pre-release"));
    let lines: Vec<&str> = example.lines().collect();
    assert!(
        lines[2].trim_start().starts_with("1.22.0-rc.1 ")
            && lines[2].ends_with("latest in Palette")
    );
    assert!(lines[3].trim_start().starts_with("1.21.1 ") && !lines[3].contains("Palette"));
    let live = repo_file("examples/live/packs.sh");
    assert!(
        !live.contains("so the newest version of a pack is"),
        "packs.sh says what the output refutes"
    );
}

/// S9: the table of the colors gives the color of each cluster state, as `paint_state` paints it.
#[test]
fn the_table_of_colors_gives_the_color_of_each_cluster_state() {
    use strata::closed_set::ClosedSet;
    use strata::model::cluster_state::ClusterState;
    use strata::term::color::{ColorMode, Paint, Stream};
    let on = Paint::resolve(ColorMode::Always, Stream::Stdout);
    let page = read(&docs().join(FORMATS_PAGE));
    let table = section(&page, "### Colors");
    let row_of = |color: &str| {
        table
            .lines()
            .find(|l| l.starts_with(&format!("| {color} |")))
            .unwrap_or_else(|| panic!("the table has no row for {color}"))
    };
    let states = ClusterState::ALL
        .iter()
        .map(|s| s.as_str())
        .chain([strata::ops::UNKNOWN_STATE]);
    for state in states {
        let painted = strata::render::paint_state(&on, state);
        let color = [
            ("green", on.green(state)),
            ("yellow", on.yellow(state)),
            ("red", on.red(state)),
        ]
        .into_iter()
        .find(|(_, text)| *text == painted)
        .map(|(name, _)| name)
        .unwrap_or_else(|| panic!("{state} has no color"));
        assert!(
            row_of(color).contains(&format!("`{state}`")),
            "the row {color} lacks the state {state}"
        );
    }
    assert!(
        one_line(table).contains("A state that strata does not know has no color."),
        "the table lacks the state with no color"
    );
}

/// S9: the comment of the recipe `live-contract` names each option of the contract run that the
/// help of the run lists. `just --list` prints the last comment line before a recipe.
#[test]
fn the_comment_of_the_recipe_live_contract_names_each_option_of_the_run() {
    let justfile = repo_file("justfile");
    // The `[group(...)]` line of the recipe is between its comment and the recipe.
    let comment = justfile
        .lines()
        .take_while(|line| !line.starts_with("live-contract "))
        .filter(|line| line.starts_with('#'))
        .last()
        .expect("the recipe live-contract has a comment");
    for option in ["--no-cloud", "--with-cluster", "--state"] {
        assert!(
            comment.contains(option),
            "the comment lacks {option}: {comment}"
        );
    }
    assert!(
        comment.contains("--with-cluster holds the floor"),
        "{comment}"
    );
}

/// S10: `CONTRIBUTING.md` states the rule of the commit messages that the repository keeps: one
/// line, no prefix, and the release commit as the one exception. `just version` writes that commit.
#[test]
fn contributing_asks_for_a_commit_message_with_no_prefix_and_names_the_release_commit() {
    let page = one_line(&repo_file("CONTRIBUTING.md"));
    for needle in [
        "One line in Simplified Technical English (ASD-STE100), with no prefix such as `feat:` or `fix:`.",
        "The squash merge takes the title of the pull request as the subject, so the title follows the same rule.",
        "The release commit `chore: release X.Y.Z`, which `just version` writes, is the one exception.",
    ] {
        assert!(page.contains(needle), "CONTRIBUTING.md lacks {needle:?}");
    }
    assert!(!page.contains("Conventional Commits"));
    assert!(
        repo_file("scripts/dev/set-version.sh")
            .contains("git commit -q -m \"chore: release $new\"")
    );
}

// ---- the review of Wave 14: the last results state what the code does (#608) --------------------

/// R4 to R6: three sentences of the book say what the code does. The tests of the rules and of the
/// commands show the code: `crates/strata-preflight/tests/catalog.rs` and `src/ops/packs/tests.rs`.
#[test]
fn the_pages_state_what_the_rules_the_packs_option_and_the_watch_do() {
    let compatibility = release_0_28_0_part("### For a user of the command line or of a document");
    for needle in [
        "A text that is no version reads as it did in 0.27.0 in the five rules that cut it.",
        "`maas-os-image` reads the first two parts of such a text as numbers. So `22.4.x` and \
         `22.4.1.1` pass now, and they failed before.",
        "`capa-stack-release-behind` compared a tag with four numbers, such as `1.26.15.1`. It stops \
         with an error now, and the message names the tag.",
        "A `--release` that is no version is still an error, and the message names it.",
    ] {
        assert!(
            compatibility.contains(needle),
            "compatibility.md lacks {needle:?}"
        );
    }
    for old in [
        "Examples are `1.26.x`, `1.26.15.1`, and `4.10.x`.",
        "A `--release` or a tag that is no version is still an error",
    ] {
        assert!(
            !compatibility.contains(old),
            "compatibility.md still holds {old:?}"
        );
    }

    let packs = one_line(&read(&docs().join(PACKS_PAGE)));
    assert!(
        packs.contains("`latest` marks the highest of them that is not a pre-release."),
        "packs.md lacks the pre-release in the mark of `--cloud`"
    );

    let use_case = one_line(&read(&docs().join(STOP_A_BUILD_PAGE)));
    assert!(
        use_case.contains(
            "If Palette deletes the cluster, the watch ends at once. The exit code is `0` when no \
             counted rule failed, and the last line then says that the cluster is gone"
        ),
        "stop-a-build.md lacks the condition of exit 0"
    );
}

/// A reader copies the commands of a page, of an output of the book, and of a rule of
/// strata-preflight. A key in an argument of `curl` shows in the list of processes of the machine.
/// So no page, no output, and no rule file gives the header `ApiKey` to `-H` or to `--header`.
/// The test also reads a quote with a backslash, as JSON and YAML write it.
///
/// A page sends the header to `curl` as a config on standard input, as
/// `examples/live/palette-curl.sh` does. A line of a report sends it as a config that `printf`
/// writes into `<( )` (#694), after the escape of the key (#717).
#[test]
fn no_page_teaches_the_key_of_palette_in_an_argument_of_curl() {
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/strata-preflight/rules");
    let mut shown = 0;
    let mut outputs = 0;
    for file in walk(&docs()).into_iter().chain(walk(&rules)) {
        let kind = file
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        if !["md", "txt", "yaml"].contains(&kind) {
            continue;
        }
        let text = read(&file);
        for (n, line) in text.lines().enumerate() {
            let in_argument = ["-H", "--header"].iter().any(|flag| {
                ["\"", "'", "\\\""]
                    .iter()
                    .any(|quote| line.contains(&format!("{flag} {quote}ApiKey")))
            });
            assert!(
                !in_argument,
                "{}:{}: the key of Palette is in an argument of curl: send it in a config with `curl --config`",
                file.display(),
                n + 1
            );
        }
        if file.starts_with(output_folder()) && text.contains("&& curl -s --config <(k=") {
            outputs += 1;
        }
        for block in crate::common::code_blocks(&text, "bash") {
            if block.contains("ApiKey: %s") {
                shown += 1;
                assert!(block.contains("--config -"), "{}: {block}", file.display());
            }
        }
    }
    assert_eq!(
        shown, 3,
        "stop-a-build.md shows two commands and live-example.md shows one"
    );
    assert!(
        outputs > 0,
        "the test reads the outputs of strata-preflight, which show the lines that read Palette"
    );
}

/// A report of strata-preflight printed a line that deletes each version of a profile (#613). The
/// rule format states what a reproduce line can hold, and the section of release 0.33.0 names the
/// lines that are gone. The document of the report links to the rule format.
#[test]
fn the_book_states_that_a_reproduce_line_reads_and_names_no_path_of_the_lab() {
    let rules = read(&docs().join(PREFLIGHT_RULES_PAGE));
    let lines = one_line(section(&rules, "## The reproduce lines"));
    for needle in [
        "each line reads, and changes nothing",
        // a `POST` to `validate/repave` can save a record of Palette (#717)
        "A `POST` goes to a validate route of Palette, which checks the body",
        "The test of the catalog names each such route that saves nothing",
        "One route can save a record, `validate/repave`",
        "A line makes no login to a registry or a cloud",
        "A line names no path of the live example, `examples/live`",
        "A rule that only the lab can reproduce says so in such a line",
    ] {
        assert!(
            lines.contains(needle),
            "preflight-rules.md lacks {needle:?}"
        );
    }
    let release = release_section(&read(&docs().join(COMPATIBILITY_PAGE)), "0.33.0");
    for needle in [
        "the `api.sh delete-named` of `versions-outside-state`",
        "the `--delete` of `eks-delete-waits`",
        "the `crane auth login` of `ecr-token`",
        "(./preflight-rules.md#the-reproduce-lines)",
    ] {
        assert!(
            release.contains(needle),
            "the section of release 0.33.0 lacks {needle:?}"
        );
    }
    let documents = one_line(&read(&docs().join(DOCUMENTS_PAGE)));
    assert!(
        documents.contains("(./preflight-rules.md#the-reproduce-lines)"),
        "documents.md does not link the reproduce lines"
    );
}

/// At `validate/repave`, Palette can save the address that the console of a pack of virtual
/// machines forwards to (#717). A block that says a request or a reproduce line changes nothing
/// also says what Palette can save there.
#[test]
fn each_page_that_says_a_request_changes_nothing_says_what_validate_repave_can_save() {
    let pages = walk(&docs())
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e == "md"));
    for page in pages {
        let text = one_line(&read(&page));
        assert!(
            !text.contains("none of them changes anything"),
            "{}",
            page.display()
        );
    }
    for (page, phrase) in [
        (
            PALETTE_API_PAGE,
            "Eight of the ten `POST` requests change nothing",
        ),
        // the sentence above the table of the checks of strata-preflight, and the row of the
        // three checks that send `validate/repave` (#756)
        (
            PALETTE_API_PAGE,
            "Each request below changes nothing, except `validate/repave`",
        ),
        (
            PALETTE_API_PAGE,
            "`engine-repave-rules`, `eks-repave-answers`, `gke-repave-answers`",
        ),
        (DOCUMENTS_PAGE, "Each line reads, and changes nothing"),
        (STOP_A_BUILD_PAGE, "Each line reads, and changes nothing"),
        (LIVE_EXAMPLE_PAGE, "| `tenant.sh` | Lookups"),
        (
            VALIDATE_ROUTES_PAGE,
            "The request changes no setting of the cluster",
        ),
        (
            PR_COMMENTS_PAGE,
            "The question changes no setting in Palette",
        ),
        (COMPARE_REPAVE_PAGE, "The `POST` asks a question"),
    ] {
        let text = block(&read(&docs().join(page)), phrase);
        assert!(
            ["Palette can save", "Palette can also save"]
                .iter()
                .any(|says| text.contains(says)),
            "{page}: {text}"
        );
    }
}

// ---- the page of the pipeline of a team (#492) ---------------------------------------------------

/// The page for a team that brings its own pipeline, with the sample pipeline as one example.
const PIPELINE_PAGE: &str = "internals/sample-pipeline.md";

/// The page of the pipeline keeps to the limits and the words of "The style rules".
#[test]
fn the_page_of_your_own_pipeline_keeps_to_the_style_rules() {
    let text = read(&docs().join(PIPELINE_PAGE));
    let mut faults = Vec::new();
    for block in blocks_of(&text) {
        faults.extend(block_faults(PIPELINE_PAGE, &block));
        faults.extend(wording_faults(PIPELINE_PAGE, &block));
    }
    assert_no_faults(&faults);
}

/// The navigation lists the page under How it works, and the everyday loop and the boundary link
/// to it.
#[test]
fn the_loop_and_the_boundary_link_to_the_page_of_your_own_pipeline() {
    let summary = read(&docs().join(SUMMARY_PAGE));
    let how_it_works = section(&summary, "# How it works");
    assert!(
        how_it_works.contains("(./internals/sample-pipeline.md)"),
        "How it works does not list the page of your own pipeline"
    );
    for page in [LOOP_PAGE, BOUNDARY_PAGE] {
        assert!(
            read(&docs().join(page)).contains("(./internals/sample-pipeline.md"),
            "{page} does not link the page of your own pipeline"
        );
    }
}

/// The section for a pipeline of the team comes before the sample pipeline. Its table gives a
/// command for each event, its list gives each idea to add, and the page calls the sample one
/// opinionated example.
#[test]
fn the_page_gives_a_command_for_each_event_before_the_sample_pipeline() {
    let text = read(&docs().join(PIPELINE_PAGE));
    let at = |heading: &str| {
        text.find(&format!("\n{heading}\n"))
            .unwrap_or_else(|| panic!("the page has no {heading:?}"))
    };
    let fits = at("## Where strata fits");
    let ideas = at("## Add the ideas of strata to your pipeline");
    let sample = at("## A sample pipeline and its versions");
    assert!(
        fits < ideas && ideas < sample,
        "the section for your own pipeline does not come before the sample pipeline"
    );
    let rows = table_rows(section(&text, "## Where strata fits"), "|");
    for (event, command) in [
        ("A publish", "strata snapshot"),
        ("A promotion", "strata same-release"),
        ("A renumber", "strata same-release"),
        ("A bump", "strata behind"),
        ("A delete", "strata consumers"),
        ("Drift", "strata verify"),
        ("Drift", "the observer"),
    ] {
        assert!(
            rows.iter()
                .any(|row| row[0] == event && row[1].contains(command)),
            "the row {event:?} does not give {command:?}"
        );
    }
    let ideas = one_line(section(
        &text,
        "## Add the ideas of strata to your pipeline",
    ));
    for idea in [
        "**A record.**",
        "**A root.**",
        "**First-seen records, then approved records.**",
    ] {
        assert!(
            ideas.contains(idea),
            "the page does not add the idea {idea:?}"
        );
    }
    let sample = one_line(section(&text, "## A sample pipeline and its versions"));
    assert!(
        sample.contains("It is one opinionated example, and not a rule."),
        "the page does not name the sample pipeline as one opinionated example"
    );
    // The repository is public, so the page names no decision record of the team (#65).
    assert!(
        !sample.contains("ADR-"),
        "the page names a decision record of the team"
    );
}

/// The page names `--allow renumber` and its item as open while `same-release` does not take the
/// value. The item that adds the value changes the page in the same pull request, or this test
/// fails.
#[test]
fn the_page_names_the_renumber_as_open_while_same_release_does_not_take_it() {
    let text = one_line(&read(&docs().join(PIPELINE_PAGE)));
    let open = !possible_values("same-release", "--allow ")
        .iter()
        .any(|v| v == "renumber");
    for needle in [
        "`same-release --allow renumber` is an open item",
        "**A pre-release and its final version.** Open:",
    ] {
        assert_eq!(
            text.contains(needle),
            open,
            "the page and the help of same-release disagree on {needle:?}"
        );
    }
    if open {
        assert!(
            text.contains("[#730](https://github.com/como-technologies/strata/issues/730)"),
            "the page does not name the item of the renumber"
        );
    }
}

/// The heading of the text of a renumber on the page of `same-release` and on its more cases.
const RENUMBER_HEADING: &str = "## A release under new version numbers";

/// The text of a renumber: the use case, and its section in each page that says what a renumber
/// is. Each one is a page and the heading of its text.
const RENUMBER_TEXT: [(&str, &str); 4] = [
    (RENUMBER_PAGE, "# A release gets new version numbers"),
    (SAME_RELEASE_PAGE, RENUMBER_HEADING),
    (
        COMPARE_VERSIONS_PAGE,
        "## A version that only changes its numbers",
    ),
    (IMPACT_PAGE, "## A renumber"),
];

/// The text of a renumber that moved from the page of `same-release` to its more cases (#1157).
/// Each one is a page and the heading of its text.
const RENUMBER_MORE_TEXT: [(&str, &str); 2] = [
    (SAME_RELEASE_CASES_PAGE, RENUMBER_HEADING),
    (SAME_RELEASE_CASES_PAGE, "## The archives of the two builds"),
];

/// The text of a renumber, also the text that moved to the more cases, keeps to the limits and
/// the words of "The style rules".
#[test]
fn the_text_of_a_renumber_keeps_to_the_style_rules() {
    let mut faults = Vec::new();
    for (page, heading) in RENUMBER_TEXT.into_iter().chain(RENUMBER_MORE_TEXT) {
        let text = read(&docs().join(page));
        for block in blocks_of(section(&text, heading)) {
            faults.extend(block_faults(page, &block));
            faults.extend(wording_faults(page, &block));
        }
    }
    assert_no_faults(&faults);
}

/// The book shows a renumber with the outputs of the chapter `renumber` of the runner. They are in
/// the pages of `same-release`, of `compare`, and of the impact, and in a use case with its
/// playground. Each one names the archive that strata does not compare.
#[test]
fn the_book_shows_a_renumber_with_the_outputs_of_the_runner() {
    assert!(
        possible_values("same-release", "--allow ")
            .iter()
            .any(|v| v == "renumber"),
        "the help of same-release does not name renumber"
    );
    for (page, heading) in RENUMBER_TEXT {
        let text = read(&docs().join(page));
        let part = one_line(section(&text, heading));
        assert!(
            part.contains("{{#include ../") && part.contains("output/renumber-"),
            "{page}: the text includes no output of the chapter renumber"
        );
        assert!(
            part.contains("renumber only") || part.contains("archive: same files"),
            "{page}: the text does not say what strata compares of a renumber"
        );
        assert!(
            part.contains("archive"),
            "{page}: the text does not name the archive"
        );
    }
    let use_case = read(&docs().join(RENUMBER_PAGE));
    assert!(
        use_case.contains("`just playground renumber`"),
        "the use case has no playground"
    );
    let allow = repo_file(&output_file("renumber-allow"));
    assert!(
        allow.contains("\nRENUMBER ")
            && allow.contains("(pre-release to final; archive: same files)"),
        "{allow}"
    );
    // a new build with another file fails, and the reason names the file
    let archive = repo_file(&output_file("renumber-archive"));
    assert!(
        archive.contains("\nDIFFERENT ")
            && archive.contains("(archive: other files)")
            && archive.contains("pack csi/csi-aws-ebs archive: values.yaml differs"),
        "{archive}"
    );
    let compare = repo_file(&output_file("renumber-compare"));
    assert_eq!(
        compare.matches("impact: none (renumber only)").count(),
        2,
        "{compare}"
    );
}

/// The page states that the gap of the order of versions is closed, and its outputs show it.
/// `@latest` takes no pre-release, and a pre-release is below its version.
#[test]
fn the_page_states_the_order_of_versions_that_its_outputs_show() {
    let text = one_line(&read(&docs().join(PIPELINE_PAGE)));
    assert!(
        text.contains("**The order of versions.** No gap now."),
        "the page does not state the gap of the order of versions as closed"
    );
    let latest = repo_file(&output_file("pipeline-latest"));
    assert_eq!(latest.lines().last(), Some("aws-stack@1.1.1"));
    let versions = repo_file(&output_file("pipeline-versions"));
    let order: Vec<&str> = versions
        .lines()
        .filter_map(|line| line.trim().strip_prefix("aws-stack@"))
        .filter_map(|rest| rest.split_whitespace().next())
        .collect();
    assert_eq!(
        order,
        [
            "1.1.1",
            "1.1.2-g0123456789ab",
            "1.1.2-mr12.345",
            "1.1.2",
            "1.1.3-g8e2d1c0b9a7f",
            "1.1.3"
        ]
    );
}

/// The page gives no internal host and no ticket: each link out of the book goes to the
/// repository of strata.
#[test]
fn the_page_of_your_own_pipeline_links_out_only_to_the_repository_of_strata() {
    let text = read(&docs().join(PIPELINE_PAGE));
    for (at, _) in text.match_indices("://") {
        let start = text[..at].rfind(['(', ' ', '<']).map_or(0, |i| i + 1);
        assert!(
            text[start..].starts_with("https://github.com/como-technologies/strata/"),
            "the page links out of the book to {}",
            &text[start..text.len().min(at + 40)]
        );
    }
}

// ---- the findings of a real pipeline (#483) ----------------------------------------------------

/// The issue template for a finding from a real pipeline, from the root of the repository.
const REAL_PIPELINE_TEMPLATE: &str = ".github/ISSUE_TEMPLATE/real-pipeline.yml";

/// The page of the rule of the names.
const REAL_PIPELINE_PAGE: &str = "development/real-pipelines.md";

/// The page of the review at the end of a wave, which reads the reports.
const WAVE_REVIEW_PAGE: &str = "development/wave-review.md";

/// The fields of the template, by their ids. The plan of #483 names the first four. The box is
/// the rule of the names.
const REAL_PIPELINE_FIELDS: [&str; 5] = ["job", "output", "expected", "version", "names"];

/// The template [`REAL_PIPELINE_TEMPLATE`], parsed.
fn real_pipeline_template() -> serde_yaml::Value {
    repo_yaml(REAL_PIPELINE_TEMPLATE)
}

/// The entries of the body of the template that a person fills: each entry that is not text.
fn template_fields(template: &serde_yaml::Value) -> Vec<&serde_yaml::Value> {
    template["body"]
        .as_sequence()
        .expect("the template has a body")
        .iter()
        .filter(|entry| entry["type"].as_str() != Some("markdown"))
        .collect()
}

/// The template asks for the job or the command, the output with each name replaced, what the
/// person expected, and the version of strata. Each field is required, and so is the box of the
/// rule of the names. The template links the section of the book that states the rule, and the
/// table of that page names each field.
#[test]
fn the_template_of_a_real_pipeline_asks_for_each_field_and_links_the_rule_of_the_names() {
    let template = real_pipeline_template();
    assert_eq!(
        template["name"].as_str(),
        Some("A finding from a real pipeline")
    );
    let fields = template_fields(&template);
    let ids: Vec<&str> = fields.iter().map(|f| f["id"].as_str().unwrap()).collect();
    assert_eq!(ids, REAL_PIPELINE_FIELDS);
    for field in &fields {
        let required = field["validations"]["required"].as_bool() == Some(true)
            || field["attributes"]["options"]
                .as_sequence()
                .is_some_and(|options| {
                    options
                        .iter()
                        .all(|o| o["required"].as_bool() == Some(true))
                });
        assert!(required, "the field {:?} is not required", field["id"]);
    }

    let page = read(&docs().join(REAL_PIPELINE_PAGE));
    let labels: Vec<&str> = fields
        .iter()
        .map(|f| f["attributes"]["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        first_cells(&page, "| Field |"),
        labels,
        "the table of {REAL_PIPELINE_PAGE} and the fields of the template"
    );

    assert!(page.contains("\n## The rule of the names\n"));
    let link = format!(
        "({}{}#the-rule-of-the-names)",
        strata::BOOK_URL,
        REAL_PIPELINE_PAGE.replace(".md", ".html")
    );
    let text = template["body"][0]["attributes"]["value"].as_str().unwrap();
    assert!(
        text.contains(&link),
        "the template does not link {link}: {text}"
    );

    // the page names the file of the template, and links the form of a new issue with it
    let file = REAL_PIPELINE_TEMPLATE.rsplit('/').next().unwrap();
    for says in [
        format!("`{REAL_PIPELINE_TEMPLATE}`"),
        format!(
            "({}/issues/new?template={file})",
            env!("CARGO_PKG_REPOSITORY")
        ),
    ] {
        assert!(page.contains(&says), "{REAL_PIPELINE_PAGE} lacks {says}");
    }
}

/// The page states the rule of the names: each name is made up, such as `barney` or `fred`. A
/// report holds no data of a client, no host, no account, and no key. The box of the template says
/// the same.
#[test]
fn the_page_of_a_real_pipeline_states_the_rule_of_made_up_names_and_no_client_data() {
    let page = read(&docs().join(REAL_PIPELINE_PAGE));
    let rule = one_line(section(&page, "## The rule of the names"));
    for says in [
        "with a made-up name",
        "`barney` and `fred`",
        "a report holds no data of a client",
        "Give no host, no address, no account, and no key.",
        "Give no name of a person.",
    ] {
        assert!(rule.contains(says), "the rule does not say {says:?}");
    }
    let template = real_pipeline_template();
    let names = template_fields(&template)
        .into_iter()
        .find(|f| f["id"].as_str() == Some("names"))
        .expect("the template has the box of the rule of the names");
    let tick = names["attributes"]["options"][0]["label"].as_str().unwrap();
    for says in [
        "Each name in this report is made up.",
        "no data of a client, no host, no account, and no key",
    ] {
        assert!(tick.contains(says), "the box does not say {says:?}: {tick}");
    }
}

/// The review at the end of a wave lists the reports with the label of the template, and makes the
/// label. The two pages link each other, and the navigation lists both under Development.
#[test]
fn the_review_at_the_end_of_a_wave_reads_the_issues_of_the_template() {
    let template = real_pipeline_template();
    let label = template["labels"][0]
        .as_str()
        .expect("the template gives a label");
    let repo = env!("CARGO_PKG_REPOSITORY")
        .strip_prefix("https://github.com/")
        .expect("the repository is on GitHub");
    let review = read(&docs().join(WAVE_REVIEW_PAGE));
    let reads = section(&review, "## Read the reports of real pipelines");
    let commands = one_line(
        &common::code_blocks(reads, "bash")
            .join("\n")
            .replace("\\\n", " "),
    );
    for command in [
        format!("gh issue list --repo {repo} --label {label} --state all"),
        format!("gh label create {label} --repo {repo}"),
    ] {
        assert!(
            commands.contains(&command),
            "{WAVE_REVIEW_PAGE} does not run {command:?}: {commands}"
        );
    }
    assert!(reads.contains("(./real-pipelines.md)"));

    let page = read(&docs().join(REAL_PIPELINE_PAGE));
    assert!(page.contains(&format!("the label `{label}`")));
    assert!(page.contains("(./wave-review.md)"));

    let summary = read(&docs().join(SUMMARY_PAGE));
    let development = section(&summary, "# Development");
    for listed in [REAL_PIPELINE_PAGE, WAVE_REVIEW_PAGE] {
        assert!(
            development.contains(&format!("(./{listed})")),
            "Development does not list {listed}"
        );
    }
}

/// The two pages and the text of the template keep to the limits and the words of "The style
/// rules".
#[test]
fn the_pages_and_the_template_of_a_real_pipeline_keep_to_the_style_rules() {
    let mut faults = Vec::new();
    for page in [REAL_PIPELINE_PAGE, WAVE_REVIEW_PAGE] {
        for block in blocks_of(&read(&docs().join(page))) {
            faults.extend(block_faults(page, &block));
            faults.extend(wording_faults(page, &block));
        }
    }
    let template = real_pipeline_template();
    let mut texts: Vec<&str> = ["name", "description"]
        .iter()
        .filter_map(|key| template[*key].as_str())
        .collect();
    for entry in template["body"].as_sequence().unwrap() {
        let attributes = &entry["attributes"];
        texts.extend(
            ["label", "description", "value"]
                .iter()
                .filter_map(|key| attributes[*key].as_str()),
        );
        for option in attributes["options"].as_sequence().into_iter().flatten() {
            texts.extend(option["label"].as_str());
        }
    }
    for text in texts {
        faults.extend(sentence_faults(REAL_PIPELINE_TEMPLATE, text));
        faults.extend(wording_faults(REAL_PIPELINE_TEMPLATE, text));
    }
    assert_no_faults(&faults);
}

// ---- the style of the comments and the book (#879) ----------------------------------------------

/// The area of the style named two sentences of the book over the limit of 25 words. They are the
/// next patch of `upstream-issues.md` (the verify of #881), and the row of `api.sh` (#822).
#[test]
fn the_sentences_that_the_area_of_the_style_named_keep_to_25_words() {
    for (page, anchor) in [
        (
            UPSTREAM_ISSUES_PAGE,
            "The patch is the newest patch of the minor version",
        ),
        (LIVE_EXAMPLE_PAGE, "| `api.sh` |"),
    ] {
        let block = block(&read(&docs().join(page)), anchor);
        assert_no_faults(&word_faults(page, &block_sentences(&block), MOST_WORDS));
    }
}

/// The help of `verify-report.sh` said "what would happen" for `--dry-run`. The help of each
/// report script now names the change to each issue, with no refused word (#881).
#[test]
fn the_help_of_each_report_script_names_the_change_to_each_issue_for_a_dry_run() {
    for file in [
        "scripts/ci/verify-report.sh",
        "scripts/ci/upstream-report.sh",
    ] {
        let help = comment(file, "--dry-run prints");
        assert!(
            one_line(&help).contains(
                "--dry-run prints each issue body and the change to each issue, and calls no host."
            ),
            "{file}: {help}"
        );
        assert_no_faults(&wording_faults(file, &help));
    }
}

// ---- the kind of each thing, and the answer of each check (#634) ---------------------------------

/// One run of `strata` in an output of the book, with no pipe and no other command. It holds the
/// file, the arguments after `strata`, and each line that the run printed.
struct StrataRun {
    file: String,
    args: Vec<String>,
    lines: Vec<String>,
}

impl StrataRun {
    fn has(&self, flag: &str) -> bool {
        self.args.iter().any(|a| a == flag)
    }

    /// True for a run of `verify` that prints one row for each record: `--summary`, a pattern, or
    /// two records or more.
    fn many_records(&self) -> bool {
        let pattern = self.args.iter().any(|a| a.contains('*'));
        let records = self.args.iter().filter(|a| a.ends_with(".json")).count();
        self.has("--summary") || pattern || records > 1
    }

    /// True for a run that prints the terminal report: no `--json`, no `--format`, and no help.
    fn terminal(&self) -> bool {
        let flags = ["--json", "--help", "-h"];
        !flags.iter().any(|f| self.has(f)) && !self.args.iter().any(|a| a.starts_with("--format"))
    }

    /// The last line that is not empty, or `None` when the output is an excerpt that cuts its end.
    fn last(&self) -> Option<&str> {
        let last = self.lines.iter().rev().find(|l| !l.is_empty())?;
        (last != "...").then_some(last.as_str())
    }
}

/// Each run of `strata` in the outputs of the book. A command line of a pipe, a loop, or a redirect
/// is not one: another program printed some of its lines.
fn strata_runs() -> Vec<StrataRun> {
    let mut runs = Vec::new();
    for file in walk(&output_folder()) {
        let mut run: Option<StrataRun> = None;
        for line in read(&file).lines() {
            if let Some(command) = line.strip_prefix("$ ") {
                runs.extend(run.take());
                let plain = !["|", ";", ">", "&&", "$("]
                    .iter()
                    .any(|mark| command.contains(mark));
                let mut words = command.split_whitespace().skip_while(|w| w.contains('='));
                run = (plain && words.next() == Some("strata")).then(|| StrataRun {
                    file: file.display().to_string(),
                    args: words.map(str::to_string).collect(),
                    lines: Vec::new(),
                });
            } else if let Some(r) = run.as_mut() {
                r.lines.push(line.to_string());
            }
        }
        runs.extend(run);
    }
    runs
}

/// The prefix of each ref of an object: a pack, a cluster, an edge host, a cluster group, and an
/// app profile.
const REF_PREFIXES: [&str; 5] = [
    PACK_PREFIX,
    CLUSTER_PREFIX,
    EDGE_HOST_PREFIX,
    CLUSTER_GROUP_PREFIX,
    APP_PROFILE_PREFIX,
];

/// Each ref that `line` prints as a word, as it prints it: in single quotes when it holds a space.
/// A ref inside another word, such as a value of JSON, and a ref with a placeholder, such as
/// `cluster:<uid>`, are no such word.
fn printed_refs(line: &str) -> Vec<String> {
    let starts_word = |at: usize| at == 0 || line[..at].ends_with([' ', '(']);
    let mut refs = Vec::new();
    for prefix in REF_PREFIXES {
        for (at, _) in line.match_indices(prefix) {
            let word = if at > 0 && line[..at].ends_with('\'') && starts_word(at - 1) {
                match line[at..].find('\'') {
                    Some(end) => &line[at - 1..=at + end],
                    None => continue,
                }
            } else if starts_word(at) {
                let end = line[at..].find(' ').map_or(line.len(), |e| at + e);
                line[at..end].trim_end_matches([',', ';', '.', ')', ':'])
            } else {
                continue;
            };
            // a word that ends at the prefix, such as the count `1 pack:`, names no object
            let named = word.trim_matches('\'').len() > prefix.len();
            if named && !word.contains('<') {
                refs.push(word.to_string());
            }
        }
    }
    refs
}

/// The text that a shell gives strata for `word`: without its single quotes, with each `'\''`
/// as a quote.
fn shell_unquoted(word: &str) -> String {
    match word.strip_prefix('\'').and_then(|w| w.strip_suffix('\'')) {
        Some(inner) => inner.replace("'\\''", "'"),
        None => word.to_string(),
    }
}

#[test]
fn each_ref_that_strata_prints_in_an_output_of_the_book_pastes_back_as_written() {
    use strata::reference::Ref;
    let mut kinds = BTreeSet::new();
    for run in strata_runs() {
        // a line of a JSON document, such as a record on standard output, prints no ref as a word
        let report = |l: &&String| !l.trim_start().starts_with(['"', '{', '}', '[', ']']);
        for line in run.lines.iter().filter(report) {
            for word in printed_refs(line) {
                let parsed = Ref::parse_with(&shell_unquoted(&word), |_| false);
                let kind = match &parsed {
                    Ref::Pack { .. } => "pack",
                    Ref::Cluster { .. } => "cluster",
                    Ref::EdgeHost { .. } => "edge host",
                    Ref::ClusterGroup { .. } => "cluster group",
                    Ref::AppProfile { .. } => "app profile",
                    other => panic!("{}: {word} reads as {other:?}: {line}", run.file),
                };
                // the shell gives the word to strata, and strata reads the ref that it printed
                assert_eq!(parsed.shell_word(), word, "{}: {line}", run.file);
                kinds.insert(kind);
            }
        }
    }
    for kind in ["pack", "cluster", "edge host"] {
        assert!(kinds.contains(kind), "no output prints the ref of a {kind}");
    }
}

/// True for a row of `behind`: `~ [csi  ] <pack ref>  behind: ...` or `  [profile] ...`.
fn behind_row(line: &str) -> bool {
    line.starts_with("~ [") || line.starts_with("  [")
}

/// True for a row of a pack in `compare` and `verify`: its mark, and its layer in brackets.
fn pack_row(line: &str) -> bool {
    ["~ [", "  [", "+ [", "- ["]
        .iter()
        .any(|start| line.starts_with(start))
}

/// The faults of the rows of `run`: each row whose text does not name the kind of its thing.
fn kind_faults(run: &StrataRun) -> Vec<String> {
    let mut faults = Vec::new();
    let mut fault = |line: &str| faults.push(format!("{}: {line}", run.file));
    // a ref with a space starts with a quote, and the whitespace cuts the cell in two
    let is_pack_ref = |cell: &str| cell.trim_start_matches('\'').starts_with(PACK_PREFIX);
    match run.args.first().map(String::as_str) {
        Some("list") => {
            let mut profiles = false;
            for line in &run.lines {
                if !line.starts_with(' ') {
                    profiles = line.contains(" profile");
                } else if profiles && line.starts_with("    ") {
                    // the layer, and then the ref of the pack or the words of a pack with none
                    let cell = line.split_whitespace().nth(1).unwrap_or_default();
                    if !is_pack_ref(cell) && cell != "pack" {
                        fault(line);
                    }
                }
            }
        }
        Some("behind") => {
            for line in run.lines.iter().filter(|l| behind_row(l)) {
                let cell = line.split("] ").nth(1).unwrap_or_default();
                let profile = line.contains("[profile] ") && cell.contains('@');
                if !profile && !is_pack_ref(cell) {
                    fault(line);
                }
            }
        }
        Some("consumers") => {
            let rows = run.lines.iter().skip(1).take_while(|l| *l != "  searched:");
            for line in rows.filter(|l| l.starts_with("  ") && !l.starts_with("   ")) {
                let named = [CLUSTER_PREFIX, EDGE_HOST_PREFIX]
                    .iter()
                    .any(|r| line.trim_start().starts_with(r))
                    || [ConsumerKind::Template, ConsumerKind::App]
                        .iter()
                        .any(|kind| line.contains(&format!("  {}", kind.noun())));
                if !named {
                    fault(line);
                }
            }
        }
        Some("packs") => {
            // a line of standard error starts with the name of the tool
            let report = |l: &&String| {
                !l.is_empty() && !l.starts_with(' ') && !l.starts_with(&format!("{TOOL_NAME}: "))
            };
            for line in run.lines.iter().filter(report) {
                let heading = line.starts_with("registry ") && line.contains(", pack ");
                if !heading && !line.contains("no version of pack ") {
                    fault(line);
                }
            }
        }
        Some("compare" | "verify") if !run.has("--summary") => {
            if let Some(heading) = run.lines.iter().find(|l| l.contains("  ->  "))
                && (heading.starts_with("pack ") || heading.contains("  ->  pack "))
            {
                fault(heading);
            }
            // the rows of the packs come under a heading that names their kind
            let first_row = run.lines.iter().position(|l| pack_row(l));
            let heading = run.lines.iter().position(|l| {
                let l = l.trim_start();
                l.split_once(": ")
                    .is_some_and(|(count, _)| count.ends_with(" pack") || count.ends_with(" packs"))
            });
            if let Some(row) = first_row
                && !run.lines.contains(&"...".to_string())
                && heading.is_none_or(|h| h > row)
            {
                fault(&run.lines[row]);
            }
        }
        _ => {}
    }
    faults
}

/// The book is made with no color, as a pipe and a CI log show it. So each row of a report names
/// the kind of its thing in its text. A row gives the ref of its thing, or the words of a kind with
/// no ref. Or a heading above the rows names the kind.
#[test]
fn each_row_that_strata_prints_in_an_output_of_the_book_names_the_kind_of_its_thing() {
    let runs: Vec<StrataRun> = strata_runs()
        .into_iter()
        .filter(StrataRun::terminal)
        .collect();
    for command in ["list", "behind", "consumers", "packs", "compare", "verify"] {
        assert!(
            runs.iter()
                .any(|r| r.args.first().is_some_and(|a| a == command)),
            "no output runs strata {command}"
        );
    }
    let faults: Vec<String> = runs.iter().flat_map(kind_faults).collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The faults of the answer of the check of `run`: a check whose answer is not its last line.
fn answer_faults(run: &StrataRun) -> Option<String> {
    use strata::closed_set::ClosedSet;
    let last = run.last()?;
    // an error stops the check, and it is the last line
    if last.starts_with(&common::error_text("")) {
        return None;
    }
    let args: Vec<&str> = run.args.iter().map(String::as_str).collect();
    let (palette, accepts) = (palette_line(""), palette_line("accepts "));
    let (same, not_same) = (
        Verdict::SameRelease.line(""),
        Verdict::NotSameRelease.line(""),
    );
    // a record that strata could not check ends in an error, which the check above takes
    let records: Vec<String> = RecordStatus::ALL
        .iter()
        .filter(|s| **s != RecordStatus::Error)
        .map(|s| common::record_line(*s, ""))
        .collect();
    let answers: Vec<&str> = match args.as_slice() {
        ["verify", ..] if run.many_records() => vec![" record: ", " records: "],
        ["verify", ..] => records.iter().map(String::as_str).collect(),
        ["same-release", ..] => vec![&same, &not_same],
        ["compare", ..] if run.has("--validate") || run.has("--repave") => vec![&palette],
        ["snapshot", ..] if run.has("--validate") => vec![&accepts],
        _ => return None,
    };
    let answered = answers
        .iter()
        .any(|a| last.starts_with(a) || last.contains(a));
    (!answered).then(|| format!("{}: strata {}: {last}", run.file, args.join(" ")))
}

/// The answer of a check is the last line that strata prints, so a terminal and a CI log show it
/// at the end. In `behind`, the answer of Palette about the bump of a pin is the last line of the
/// lines of the pin.
#[test]
fn the_answer_of_each_check_is_the_last_line_that_strata_prints_in_an_output_of_the_book() {
    let runs: Vec<StrataRun> = strata_runs()
        .into_iter()
        .filter(StrataRun::terminal)
        .collect();
    let mut faults: Vec<String> = runs.iter().filter_map(answer_faults).collect();
    let mut answers = 0;
    for run in runs
        .iter()
        .filter(|r| r.args.first().is_some_and(|a| a == "behind"))
    {
        for (at, line) in run.lines.iter().enumerate() {
            if !line.starts_with("      palette ") {
                continue;
            }
            answers += 1;
            let next = run.lines.get(at + 1).map(String::as_str);
            let last_of_pin = next.is_none_or(|n| {
                n.is_empty() || n == "..." || behind_row(n) || n.starts_with("      palette ")
            });
            if !last_of_pin {
                faults.push(format!("{}: {line}", run.file));
            }
        }
    }
    assert!(answers > 0, "no output of behind asks Palette");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The page of the other cases of `candidate` includes an excerpt of `snapshot --validate` with the
/// record on standard output. The excerpt shows the end of the record, and then the answer of
/// Palette.
#[test]
fn the_excerpt_of_a_record_on_standard_output_shows_the_answer_after_the_record() {
    let page = read(&docs().join(CANDIDATE_CASES_PAGE));
    assert!(
        page.contains("{{#include ../../output/snapshot-validate-stdout-lines.txt}}"),
        "{CANDIDATE_CASES_PAGE} lacks the excerpt"
    );
    let excerpt = repo_file(&output_file("snapshot-validate-stdout-lines"));
    let lines: Vec<&str> = excerpt.lines().collect();
    let end = lines
        .iter()
        .rposition(|l| *l == "}")
        .expect("the excerpt shows the end of the record");
    let accepts = palette_line("accepts ");
    assert!(
        lines.get(end + 1).is_some_and(|l| l.starts_with(&accepts)),
        "{excerpt}"
    );
}

// ---- the comments of Wave 17 (#903) ------------------------------------------------------------

/// The criterion of #903 from the verify of #885. The comment on `common_palette` in
/// `xtask/src/main.rs` names each item of `tests/common/palette.rs` that xtask uses.
#[test]
fn the_comment_on_common_palette_names_each_item_of_it_that_xtask_uses() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut used = BTreeSet::new();
    for path in walk(&root.join("xtask/src"))
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
    {
        let text = read(path);
        for (at, path_start) in text.match_indices("common_palette::") {
            let rest = &text[at + path_start.len()..];
            let names = match rest.strip_prefix('{') {
                Some(list) => &list[..list.find('}').expect("a list of a use ends")],
                None => rest.split(|c| !name_char(c)).next().unwrap_or_default(),
            };
            used.extend(
                names
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_string),
            );
        }
    }
    assert!(used.contains("system_rbacs"), "{used:?}");

    let main = repo_file("xtask/src/main.rs");
    let lines: Vec<&str> = main.lines().collect();
    let at = lines
        .iter()
        .position(|line| *line == "mod common_palette;")
        .expect("main.rs declares common_palette");
    let comment: Vec<&str> = lines[..at]
        .iter()
        .rev()
        .skip_while(|line| line.starts_with("#["))
        .take_while(|line| line.starts_with("//"))
        .copied()
        .collect();
    let comment = comment.join(" ");
    for name in &used {
        assert!(
            comment.contains(&format!("`{name}`")),
            "the comment on common_palette does not name {name}"
        );
    }
}

/// The criterion of #903 from the verify of #900. The two use cases with a dry run of
/// `verify-report.sh` say what the dry run prints, with no "would".
#[test]
fn the_use_cases_say_what_the_dry_run_of_the_report_prints_with_no_would() {
    for page in [EDITED_IN_PLACE_PAGE, FAN_OUT_PAGE] {
        let intro = block(&read(&docs().join(page)), "The script then prints");
        assert_eq!(
            intro,
            "The script then prints the change that a run with no `--dry-run` makes to each issue, and the count of the records:",
            "{page}"
        );
        assert_no_faults(&wording_faults(page, &intro));
    }
}

/// The criterion of #903 from #900. Each block of the header comments of `route-bodies.sh` and
/// `upstream-report.sh` has six sentences or fewer, and each sentence has 25 words or fewer.
#[test]
fn the_headers_of_route_bodies_sh_and_upstream_report_sh_keep_to_the_limits() {
    for file in [
        "examples/live/route-bodies.sh",
        "scripts/ci/upstream-report.sh",
    ] {
        let text = repo_file(file);
        let header: Vec<&str> = text
            .lines()
            .take_while(|line| !line.starts_with("set -"))
            .collect();
        let blocks = comment_blocks(&header.join("\n"), "#");
        assert!(blocks.len() > 5, "{file}: {blocks:?}");
        let faults: Vec<String> = blocks
            .iter()
            .flat_map(|block| block_faults(file, block))
            .collect();
        assert_no_faults(&faults);
    }
}

// ---- one version label with two contents (#629) -------------------------------------------------

/// The use case of one version label with two contents.
const TWO_CONTENTS_PAGE: &str = "use-cases/two-contents.md";

/// The start of the name of each output of the chapter `two-contents` of the runner.
const TWO_CONTENTS_OUTPUTS: &str = "two-contents-";

/// The criterion of #629: the use case shows the problem, the commands, the output, and the fix.
/// It includes each output of the chapter `two-contents`, and its fix names the seed of the
/// state after the fix. It links the live run of the behavior of Palette that it shows.
#[test]
fn the_use_case_of_one_label_with_two_contents_shows_the_problem_the_commands_the_output_and_the_fix()
 {
    let page = read(&docs().join(TWO_CONTENTS_PAGE));
    for heading in ["## The problem", "## The fix", "## What to do"] {
        assert!(
            page.contains(&format!("\n{heading}\n")),
            "{TWO_CONTENTS_PAGE} has no heading {heading:?}"
        );
    }
    // the problem is two roots under one label, and the fix gives the cluster one root
    let text = repo_file(&output_file("two-contents-different"));
    assert!(text.contains("\nDIFFERENT "), "{text}");
    let fixed = repo_file(&output_file("two-contents-fixed"));
    assert!(fixed.contains(" IDENTICAL\n"), "{fixed}");
    let mut outputs: Vec<String> = std::fs::read_dir(output_folder())
        .expect("the outputs of the book")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with(TWO_CONTENTS_OUTPUTS))
        .collect();
    outputs.sort();
    assert!(outputs.len() > 5, "{outputs:?}");
    for output in &outputs {
        let include = format!("{{{{#include ../output/{output}}}}}");
        assert!(
            page.contains(&include),
            "{TWO_CONTENTS_PAGE} does not include {output}"
        );
    }
    let fix = section(&page, "## The fix");
    assert!(fix.contains("`just playground two-contents-2`"), "{fix}");
    assert!(
        page.contains("live-runs.md#scopesh)"),
        "{TWO_CONTENTS_PAGE} does not link the live run of the scope of a version"
    );
}

/// The use case of one version label with two contents keeps to the limits and the words of "The
/// style rules".
#[test]
fn the_use_case_of_one_label_with_two_contents_keeps_to_the_style_rules() {
    let page = read(&docs().join(TWO_CONTENTS_PAGE));
    let mut faults = Vec::new();
    for block in blocks_of(&page) {
        faults.extend(block_faults(TWO_CONTENTS_PAGE, &block));
        faults.extend(wording_faults(TWO_CONTENTS_PAGE, &block));
    }
    assert_no_faults(&faults);
}

/// The criterion of #968: `same-release --labels` on the tenant of the playground `two-contents`
/// finds `aws-stack@1.1.1` with two uids, and `DIFFERENT`. The two uids are the version of the
/// tenant and the copy of prod, as the listing of prod names them. A tenant with no copy gives no
/// label. The runner of the book makes sure of each exit: `1`, and `0` with no copy.
#[test]
fn same_release_labels_finds_the_label_with_two_contents_of_the_playground_and_none_with_no_copy() {
    let tenant_mark = format!(" {}", ProfileScope::Tenant);
    let listing = repo_file(&output_file("two-contents-list"));
    let uid_of = |tenant: bool| -> String {
        listing
            .lines()
            .filter(|l| l.starts_with("  aws-stack@1.1.1 "))
            .find(|l| l.ends_with(&tenant_mark) == tenant)
            .and_then(|l| l.split_whitespace().nth(1))
            .unwrap_or_else(|| panic!("{listing}"))
            .to_string()
    };
    let found = repo_file(&output_file("two-contents-labels"));
    let labels: Vec<&str> = found
        .lines()
        .filter(|l| l.starts_with("aws-stack@"))
        .collect();
    let [line] = labels[..] else {
        panic!("one label: {found}")
    };
    assert!(line.starts_with("aws-stack@1.1.1  "), "{line}");
    let versions = format!(
        "{} ({}), {} (project prod)",
        uid_of(true),
        ProfileScope::Tenant,
        uid_of(false)
    );
    assert!(line.contains(&versions), "{line}");
    assert!(
        line.contains(&format!(
            "  {}: pack csi/csi-aws-ebs {}: ",
            LabelWord::Different.as_str(),
            ChangeFlag::Authored
        )),
        "{line}"
    );
    let failed = Verdict::NotSameRelease.line("1 of 1 label failed");
    assert!(found.contains(&format!("\n{failed}")), "{found}");

    let none = repo_file(&output_file("labels-none"));
    assert!(
        none.lines().skip(1).all(|l| !l.contains('@')),
        "no label: {none}"
    );
    let passed = Verdict::SameRelease.line("no label names two versions");
    assert!(none.contains(&format!("\n{passed}")), "{none}");
}

/// The book of candidate 2 of #968: the section of the command page includes each output of
/// `--labels`. "What to do" of the use case and "Check each night" of the loop name the command.
#[test]
fn the_book_shows_same_release_labels_on_the_command_page_in_the_use_case_and_in_the_loop() {
    let page = read(&docs().join(SAME_RELEASE_PAGE));
    let labels = section(&page, "## Find each label with two contents");
    for output in [
        "two-contents-labels",
        "projects-labels",
        "labels-none",
        "labels-json",
    ] {
        let include = format!("{{{{#include ../output/{output}.txt}}}}");
        assert!(
            labels.contains(&include),
            "the section does not include {output}"
        );
    }
    let use_case = read(&docs().join(TWO_CONTENTS_PAGE));
    let what = section(&use_case, "## What to do");
    assert!(what.contains("`strata same-release --labels`"), "{what}");
    assert!(
        !use_case.contains("A script can find each label"),
        "{use_case}"
    );
    let loop_page = read(&docs().join(LOOP_PAGE));
    let night = section(&loop_page, "### 4. Check each night");
    assert!(night.contains("strata same-release --labels"), "{night}");
    assert!(night.contains("`version-labels: true`"), "{night}");
    // the walkthrough shows the output of the labels in the night, since #1157
    assert!(
        the_loop().contains("{{#include output/loop-labels.txt}}"),
        "the loop and the walkthrough do not show the labels"
    );
}

/// The page of candidate 4 of #968 has seven questions. Each question has a heading, one output
/// with one `jq` line, and one sentence about the answer. The sentence links the field that the
/// line reads. The output of the variables holds the name and the sensitive mark of each
/// variable, and no value. The navigation lists the page after "JSON documents".
#[test]
fn each_question_for_a_record_has_a_heading_one_jq_line_its_output_and_one_sentence_with_a_field() {
    let page = read(&docs().join(RECORD_QUESTIONS_PAGE));
    let questions = headings(&page, 2);
    assert_eq!(questions.len(), 7, "{page}");
    for heading in questions {
        let body = section(&page, heading).strip_prefix(heading).unwrap();
        assert!(heading.ends_with('?'), "{heading}");
        let includes: Vec<&str> = body
            .lines()
            .filter_map(|l| l.strip_prefix("{{#include ../")?.strip_suffix("}}"))
            .collect();
        let [include] = includes[..] else {
            panic!("{heading}: one output, not {includes:?}")
        };
        let output = read(&docs().join(include));
        let commands: Vec<&str> = output.lines().filter(|l| l.starts_with("$ ")).collect();
        assert!(
            matches!(commands[..], [command] if command.starts_with("$ jq ")),
            "{heading}: {commands:?}"
        );
        let prose = blocks_of(body);
        let [sentence] = &prose[..] else {
            panic!("{heading}: one block, not {prose:?}")
        };
        assert_eq!(block_sentences(sentence).len(), 1, "{sentence}");
        // a link whose text is a code span, the field, to a section of a page
        let field_link = sentence.split("`](").skip(1).any(|rest| {
            rest.split(')')
                .next()
                .is_some_and(|target| target.contains(".md#"))
        });
        assert!(field_link, "{heading}: no link to a field: {sentence}");
    }
    let variables = repo_file(&output_file("questions-variables"));
    for line in variables.lines().skip(1) {
        let variable: serde_json::Value = serde_json::from_str(line).unwrap();
        let fields: BTreeSet<&str> = variable
            .as_object()
            .unwrap_or_else(|| panic!("{line}"))
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(fields, BTreeSet::from(["isSensitive", "name"]), "{line}");
    }
    let summary = read(&docs().join(SUMMARY_PAGE));
    let lines: Vec<&str> = summary.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.contains(RECORD_QUESTIONS_PAGE))
        .unwrap_or_else(|| panic!("SUMMARY.md lacks {RECORD_QUESTIONS_PAGE}"));
    assert!(
        lines[at].starts_with("- [Questions for a record]("),
        "{}",
        lines[at]
    );
    assert!(
        lines[at - 1].starts_with("- [JSON documents]("),
        "{}",
        lines[at - 1]
    );
}

#[test]
fn the_page_of_the_questions_for_a_record_keeps_to_the_style_rules() {
    let page = read(&docs().join(RECORD_QUESTIONS_PAGE));
    let mut faults = Vec::new();
    for block in blocks_of(&page) {
        faults.extend(block_faults(RECORD_QUESTIONS_PAGE, &block));
        faults.extend(wording_faults(RECORD_QUESTIONS_PAGE, &block));
    }
    assert_no_faults(&faults);
}
