//! The scripts under scripts/dev/, and examples/fetch-examples.sh, which only this repository runs.
//! No network: every host and every command outside this repository is a recording stand-in.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::*;

fn tag_release(dir: &Path) -> Output {
    let mut c = Command::new("bash");
    c.arg(script("dev/tag-release.sh")).current_dir(dir);
    isolate_git(&mut c).output_locked().unwrap()
}

#[test]
fn tag_release_tags_the_cargo_version_once_and_only_on_a_clean_tree() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    init_repo(d);
    std::fs::write(
        d.join("Cargo.toml"),
        "[package]\nname = \"x\"\nversion = \"0.9.9\"\n",
    )
    .unwrap();
    commit_all(d, "init");

    let o = tag_release(d);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout).trim(), "v0.9.9", "prints the tag it made");
    assert!(
        text(&o.stderr).contains("git push origin v0.9.9"),
        "tells the user how to push, and does not push itself: {}",
        text(&o.stderr)
    );
    let tags = git(d, &["tag", "--list"]);
    assert_eq!(text(&tags.stdout).trim(), "v0.9.9");
    let kind = git(d, &["cat-file", "-t", "v0.9.9"]);
    assert_eq!(text(&kind.stdout).trim(), "tag", "an annotated tag");

    let again = tag_release(d);
    assert_eq!(again.status.code(), Some(1));
    assert!(
        text(&again.stderr).contains("v0.9.9 already exists"),
        "{}",
        text(&again.stderr)
    );

    std::fs::write(
        d.join("Cargo.toml"),
        "[package]\nname = \"x\"\nversion = \"0.9.10\"\n",
    )
    .unwrap();
    let dirty = tag_release(d);
    assert_eq!(dirty.status.code(), Some(1));
    assert!(
        text(&dirty.stderr).contains("uncommitted changes"),
        "{}",
        text(&dirty.stderr)
    );
    let tags = git(d, &["tag", "--list"]);
    assert_eq!(
        text(&tags.stdout).trim(),
        "v0.9.9",
        "no tag on a dirty tree"
    );
}

// ---- set-version.sh ------------------------------------------------------------------------

/// A stand-in `just` for the recipe `docs-examples`. It writes the version of `Cargo.toml`
/// in the output of the book that names a version, as a build of that version does.
/// `FAKE_STALE` makes it change an output that names no version, and `FAKE_JUST_EXIT` makes it fail.
const FAKE_JUST_DOCS: &str = r#"#!/usr/bin/env bash
echo "just $*" >> "$FAKE_LOG"
[ "$1" = docs-examples ] || exit 2
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
sed -i "s/strata [0-9][0-9.]*$/strata $version/" docs/src/output/report.txt
[ -z "${FAKE_STALE:-}" ] || echo "changed" > docs/src/output/list.txt
exit "${FAKE_JUST_EXIT:-0}"
"#;

/// A repository at version `0.9.9` with `set-version.sh`, a lock file, and two outputs of the
/// book. `report.txt` prints `printed` as the version of strata. `list.txt` names no version of
/// strata. The commit has the subject `init`.
fn release_tree(printed: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    init_repo(d);
    std::fs::write(
        d.join("Cargo.toml"),
        "[package]\nname = \"x\"\nversion = \"0.9.9\"\n",
    )
    .unwrap();
    std::fs::write(d.join("Cargo.lock"), "# the lock\n").unwrap();
    copy_scripts(d, &["scripts/dev/set-version.sh"]);
    std::fs::create_dir_all(d.join(OUTPUT_FOLDER)).unwrap();
    std::fs::write(
        d.join(output_file("report")),
        format!("$ strata report\n  ProfileType  a-value  /v1/packs  2 times  strata {printed}\n"),
    )
    .unwrap();
    std::fs::write(
        d.join(output_file("list")),
        "$ strata list\naws-stack@1.1.1\n",
    )
    .unwrap();
    commit_all(d, "init");
    dir
}

/// Run `set-version.sh` in `dir` with the stand-ins `cargo` and `just`. Gives the output and the
/// calls that the stand-ins got.
fn set_version(dir: &Path, new: &str, env: &[(&str, &str)]) -> (Output, Vec<String>) {
    let bin = fake_bin(dir, &[("cargo", LOGGING_TOOL), ("just", FAKE_JUST_DOCS)]);
    let log = dir.join("calls.log");
    let mut c = Command::new("bash");
    c.arg(dir.join("scripts/dev/set-version.sh"))
        .arg(new)
        .current_dir(dir)
        .env("PATH", path_with(&bin))
        .env("FAKE_LOG", &log)
        .envs(env.iter().copied());
    let o = isolate_git(&mut c).output_locked().unwrap();
    (o, calls_in(&log))
}

/// The text of `file` in the last commit of `dir`.
fn committed(dir: &Path, file: &str) -> String {
    text(&git(dir, &["show", &format!("HEAD:{file}")]).stdout)
}

#[test]
fn set_version_writes_the_outputs_of_the_book_that_print_the_version_in_the_release_commit() {
    // the outputs of the book print the version of strata. `just docs-check` failed on the
    // release commit until a person wrote them again by hand
    let dir = release_tree("0.9.9");
    let (o, calls) = set_version(dir.path(), "0.9.10", &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(
        calls,
        ["cargo update --offline --workspace", "just docs-examples"]
    );
    let d = dir.path();
    assert_eq!(
        text(&git(d, &["log", "-1", "--format=%s"]).stdout).trim(),
        "chore: release 0.9.10"
    );
    let report = committed(d, &output_file("report"));
    assert!(report.ends_with("2 times  strata 0.9.10\n"));
    assert!(committed(d, "Cargo.toml").contains("version = \"0.9.10\""));
    assert_eq!(
        committed(d, &output_file("list")),
        "$ strata list\naws-stack@1.1.1\n"
    );
    assert_eq!(
        text(&git(d, &["status", "--porcelain", "--untracked-files=no"]).stdout),
        "",
        "the release commit holds each change"
    );
}

// The chart of the observer and its `helm install` command follow the version of strata. A release
// that missed them shipped a chart that named the release before it.
#[test]
fn set_version_rewrites_the_chart_of_the_observer_and_its_helm_install_command() {
    let dir = release_tree("0.9.9");
    let d = dir.path();
    std::fs::create_dir_all(d.join("deploy/helm/strata-observer")).unwrap();
    std::fs::write(
        d.join("deploy/helm/strata-observer/Chart.yaml"),
        "apiVersion: v2\nname: strata-observer\nversion: 0.9.9\nappVersion: \"0.9.9\"\n",
    )
    .unwrap();
    std::fs::write(
        d.join("helm.md"),
        "helm install strata-observer \\\n  --version 0.9.9 -n strata-observer \\\n",
    )
    .unwrap();
    commit_all(d, "the chart");
    let (o, _) = set_version(d, "0.9.10", &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let chart = committed(d, "deploy/helm/strata-observer/Chart.yaml");
    assert!(
        chart.contains("\nversion: 0.9.10\n") && chart.contains("\nappVersion: \"0.9.10\"\n"),
        "{chart}"
    );
    assert!(committed(d, "helm.md").contains("--version 0.9.10 -n strata-observer"));
}

/// Three messages give an example tag. In `verify.yml`, two lines of the check of `strata-version`
/// give one: the message for an empty value, and the message for `latest`. The GitLab drop-in
/// gives one for an empty `STRATA_VERSION`. These lines, with the tag at `0.9.9`, go in their file
/// of the tree. The command rewrites each tag to `0.9.10`, and says nothing of the files.
#[test]
fn set_version_rewrites_the_example_tag_of_each_message_for_an_empty_version() {
    let dir = release_tree("0.9.9");
    let d = dir.path();
    let tag = format!("v{}", version_of("Cargo.toml"));
    let messages = [
        (
            workflow_path(VERIFY_WORKFLOW),
            "The input strata-version ".to_string(),
            2,
        ),
        (
            GITLAB_DROP_IN.to_string(),
            format!("need {VERSION_VARIABLE} "),
            1,
        ),
    ];
    let mut files = Vec::new();
    for (file, message, count) in messages {
        let lines: Vec<String> = repo_file(&file)
            .lines()
            .filter(|line| line.contains(&message))
            .map(|line| format!("{line}\n"))
            .collect();
        assert_eq!(lines.len(), count, "{file}: {lines:?}");
        let lines = lines.concat();
        assert_eq!(lines.matches(&tag).count(), count, "{lines}");
        let at = d.join(&file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, lines.replace(&tag, "v0.9.9")).unwrap();
        files.push((file, lines));
    }
    commit_all(d, "the messages");
    let (o, _) = set_version(d, "0.9.10", &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    for (file, lines) in &files {
        assert_eq!(committed(d, file), lines.replace(&tag, "v0.9.10"));
        assert!(
            text(&o.stdout).contains(&format!("set-version: {file}\n"))
                && !text(&o.stderr).contains(file.as_str()),
            "{}{}",
            text(&o.stdout),
            text(&o.stderr)
        );
    }
}

// A seed of the fuzz corpus names a fixed version of strata. A rewrite of a seed makes it differ
// from the seed that `just fuzz-seed` writes, and `just docs-check` fails on the release commit.
#[test]
fn set_version_leaves_the_seed_corpus_of_the_fuzz_targets_alone() {
    let dir = release_tree("0.9.9");
    let d = dir.path();
    let seed = "fuzz/src/__fuzz__/module__a_target/corpus/0123456789abcdef";
    std::fs::create_dir_all(d.join(seed).parent().unwrap()).unwrap();
    std::fs::write(d.join(seed), "version: 0.9.9\n").unwrap();
    commit_all(d, "a seed");
    let (o, _) = set_version(d, "0.9.10", &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(committed(d, seed), "version: 0.9.9\n");
    assert!(
        !text(&o.stderr).contains("fuzz/src/__fuzz__"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn set_version_runs_the_book_only_when_an_output_names_the_old_version() {
    let dir = release_tree("1.0.0");
    let (o, calls) = set_version(dir.path(), "0.9.10", &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(
        calls,
        ["cargo update --offline --workspace"],
        "no output names 0.9.9"
    );
}

#[test]
fn set_version_commits_nothing_when_an_output_that_names_no_version_changes() {
    // the book was not current before the release: the commit must not hide that
    let dir = release_tree("0.9.9");
    let (o, _) = set_version(dir.path(), "0.9.10", &[("FAKE_STALE", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        text(&o.stderr).contains("they did not name 0.9.9:\n  docs/src/output/list.txt\n"),
        "{}",
        text(&o.stderr)
    );
    let d = dir.path();
    assert_eq!(
        text(&git(d, &["log", "-1", "--format=%s"]).stdout).trim(),
        "init"
    );
}

#[test]
fn set_version_commits_nothing_when_the_book_does_not_build() {
    let dir = release_tree("0.9.9");
    let (o, _) = set_version(dir.path(), "0.9.10", &[("FAKE_JUST_EXIT", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o.stderr).contains("just docs-examples failed; nothing is committed"));
    assert_eq!(
        text(&git(dir.path(), &["log", "-1", "--format=%s"]).stdout).trim(),
        "init"
    );
}

#[test]
fn set_version_refuses_an_output_of_the_book_that_holds_uncommitted_changes() {
    let dir = release_tree("0.9.9");
    std::fs::write(
        dir.path().join(output_file("report")),
        "edited by hand strata 0.9.9\n",
    )
    .unwrap();
    let (o, calls) = set_version(dir.path(), "0.9.10", &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        text(&o.stderr).contains(OUTPUT_FOLDER),
        "{}",
        text(&o.stderr)
    );
    assert!(calls.is_empty(), "{calls:?}");
}

// ---- the build of the book -----------------------------------------------------------------

/// Run `build-book.sh` with a stand-in `mdbook` that prints `log` and exits with `exit`. Gives the
/// output of the script, and the arguments that the stand-in got.
fn build_book(args: &[&str], log: &str, exit: &str) -> (Output, String) {
    let dir = tempfile::tempdir().unwrap();
    let bin = fake_bin(dir.path(), &[("mdbook", LOGGING_TOOL)]);
    let calls = dir.path().join("calls.log");
    let o = Command::new("bash")
        .arg(script("dev/build-book.sh"))
        .args(args)
        .env("PATH", path_with(&bin))
        .env("FAKE_LOG", &calls)
        .env("FAKE_OUT", log)
        .env("FAKE_EXIT", exit)
        .output_locked()
        .unwrap();
    (o, std::fs::read_to_string(calls).unwrap_or_default())
}

#[test]
fn build_book_fails_when_mdbook_prints_a_warning_and_exits_0() {
    let log = " INFO Book building has started\n WARN unclosed HTML tag `<name>` found in `a.md` while exiting TableCell\nHTML tags must be closed before exiting a markdown element.\n INFO HTML book written to `book`\n";
    let (o, calls) = build_book(&["docs"], log, "0");
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let stderr = text(&o.stderr);
    assert!(
        stderr.contains("unclosed HTML tag `<name>`"),
        "the script shows the warning of mdbook:\n{stderr}"
    );
    assert!(
        stderr.contains("build-book: mdbook printed a warning"),
        "{stderr}"
    );
    assert_eq!(
        calls, "mdbook build docs\n",
        "the script builds the book it was given"
    );
}

#[test]
fn build_book_fails_on_a_warning_that_mdbook_colors() {
    let log = " INFO Book building has started\n\x1b[33m WARN\x1b[0m a page is wrong\n";
    let (o, _) = build_book(&[], log, "0");
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
}

#[test]
fn build_book_passes_a_log_with_no_warning_of_mdbook_and_builds_docs_by_default() {
    // The note of mdbook-mermaid is not a log line of mdbook: a new mdbook-mermaid fixes it.
    let log = " INFO Book building has started\nWarning: The mdbook-mermaid preprocessor was built against version 0.5.0 of mdbook, but we're being called from version 0.5.4\n INFO Running the html backend\n INFO a WARN in the text of an INFO line\n INFO HTML book written to `book`\n";
    let (o, calls) = build_book(&[], log, "0");
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(calls, "mdbook build docs\n");
    assert!(
        text(&o.stderr).contains("HTML book written"),
        "the script shows the log of mdbook"
    );
}

#[test]
fn build_book_gives_the_exit_code_of_a_build_that_fails() {
    let (o, _) = build_book(&["docs"], "ERROR the book has no SUMMARY.md\n", "3");
    assert_eq!(o.status.code(), Some(3), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("ERROR the book has no SUMMARY.md"));
}

// ---- the fuzz targets -----------------------------------------------------------------------

/// The output of `cargo bolero list` for the targets `names`: a line of JSON for each one, with a
/// blank line after it.
fn bolero_list(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| format!("{{\"package\":\"strata-fuzz\",\"test\":\"{name}\"}}\n\n"))
        .collect()
}

/// Run `fuzz.sh` with a stand-in `cargo` that prints the list of `targets` and logs its calls.
/// Gives the output of the script, and the calls of the stand-in.
fn fuzz(args: &[&str], targets: &[&str], toolchain: Option<&str>) -> (Output, String) {
    let dir = tempfile::tempdir().unwrap();
    let bin = fake_bin(dir.path(), &[("cargo", LOGGING_TOOL)]);
    let calls = dir.path().join("calls.log");
    let mut c = Command::new("bash");
    c.arg(script("dev/fuzz.sh"))
        .args(args)
        .env("PATH", path_with(&bin))
        .env("FAKE_LOG", &calls)
        .env("FAKE_OUT", bolero_list(targets))
        .env_remove("FUZZ_TOOLCHAIN");
    if let Some(toolchain) = toolchain {
        c.env("FUZZ_TOOLCHAIN", toolchain);
    }
    let o = c.output_locked().unwrap();
    (o, std::fs::read_to_string(calls).unwrap_or_default())
}

const FUZZ_TARGETS: [&str; 4] = [
    "mask::a_draft_pack_keeps_no_secret",
    "mask::a_saved_cluster_keeps_no_password",
    "reference::a_ref",
    "reference::a_ref_prints_as_the_ref_it_is",
];

#[test]
fn fuzz_list_names_each_target_of_the_fuzz_package_in_order_and_nothing_else() {
    // cargo-bolero lists the targets in the order that the test threads finish
    let mut shuffled = FUZZ_TARGETS;
    shuffled.reverse();
    let (o, calls) = fuzz(&["list"], &shuffled, None);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), FUZZ_TARGETS.join("\n") + "\n");
    assert_eq!(calls, "cargo bolero list -p strata-fuzz\n");
}

#[test]
fn fuzz_runs_the_one_target_that_a_start_of_its_name_names_on_nightly_for_the_time_given() {
    let (o, calls) = fuzz(&["run", "mask::a_saved", "10m"], &FUZZ_TARGETS, None);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(
        calls,
        "cargo bolero list -p strata-fuzz\n\
         cargo bolero test mask::a_saved_cluster_keeps_no_password -p strata-fuzz \
         --toolchain nightly -T 10m -l 65536\n"
    );
}

#[test]
fn fuzz_runs_for_a_minute_by_default_and_on_the_toolchain_that_the_variable_names() {
    let (o, calls) = fuzz(
        &["run", "reference::a_ref_prints"],
        &FUZZ_TARGETS,
        Some("nightly-2026-09-01"),
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        calls.ends_with(
            "reference::a_ref_prints_as_the_ref_it_is -p strata-fuzz --toolchain nightly-2026-09-01 -T 60s -l 65536\n"
        ),
        "{calls}"
    );
}

#[test]
fn fuzz_runs_the_whole_name_that_is_also_the_start_of_another_name() {
    let (o, calls) = fuzz(&["run", "reference::a_ref"], &FUZZ_TARGETS, None);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        calls.contains("bolero test reference::a_ref -p strata-fuzz"),
        "{calls}"
    );
}

#[test]
fn fuzz_refuses_a_start_of_a_name_that_two_targets_have_and_runs_nothing() {
    let (o, calls) = fuzz(&["run", "mask::"], &FUZZ_TARGETS, None);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    let stderr = text(&o.stderr);
    assert!(
        stderr.contains("more than one target starts with 'mask::'"),
        "{stderr}"
    );
    assert!(
        stderr.contains("mask::a_saved_cluster_keeps_no_password"),
        "{stderr}"
    );
    assert!(!calls.contains("bolero test"), "{calls}");
}

#[test]
fn fuzz_refuses_a_name_that_no_target_has_and_a_call_with_no_name() {
    let (o, calls) = fuzz(&["run", "nothing::here"], &FUZZ_TARGETS, None);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("no target starts with 'nothing::here'"));
    assert!(!calls.contains("bolero test"), "{calls}");

    for args in [&["run"][..], &[][..], &["start"][..]] {
        let (o, calls) = fuzz(args, &FUZZ_TARGETS, None);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o.stderr));
        assert!(!calls.contains("bolero test"), "{args:?}: {calls}");
    }
}

// ---- the deny list -------------------------------------------------------------------------

/// The made-up list of the tests of the deny list, with the names of the rule of the names in
/// `docs/src/development/real-pipelines.md`. The second entry holds a slash.
const DENIED: &str = "barney-corp\nfred/notes\n";

/// The words that no output of the scan can hold. They are the two entries, a word of each line of
/// a hit, and a word of each path that holds an entry. Each tracked symlink and each target of the
/// tests also hold one. A word of a line shows that the script printed the text of that line. A
/// word of a path, of a symlink, or of a target shows that it printed that name.
const SECRET_WORDS: [&str; 10] = [
    "barney", "fred", "zebra", "yak", "gnu", "ibis", "walrus", "ocelot", "lynx", "heron",
];

/// The files of most trees of the tests. Two text files and a binary file hold an entry, with
/// another case than the list. No path holds an entry.
const TRACKED: [(&str, &[u8]); 4] = [
    ("notes/a.md", b"first\nThe Barney-Corp zebra\nlast\n"),
    ("src/b.rs", b"// one\n// two\n// see FRED/notes yak\n"),
    ("clean.txt", b"nothing to see\n"),
    ("data.bin", b"bin\0ary barney-CORP gnu\n"),
];

/// A git repository that tracks `files`. Two files that git does not track hold an entry:
/// `scratch.md` in its text, and `Barney-Corp.md` in its path.
fn deny_tree(files: &[(&str, &[u8])]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    init_repo(d);
    for (path, body) in files {
        let at = d.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, body).unwrap();
    }
    stage_all(d);
    std::fs::write(d.join("scratch.md"), "barney-corp\n").unwrap();
    std::fs::write(d.join("Barney-Corp.md"), "nothing\n").unwrap();
    dir
}

/// Make a symlink at `path` of the tree `dir` to `target`, and track it. The blob of the symlink
/// holds `target` as its text.
fn deny_link(dir: &Path, path: &str, target: &str) {
    std::os::unix::fs::symlink(target, dir.join(path)).unwrap();
    git(dir, &["add", "--", path]);
}

/// Run `deny-list.sh` in `dir` with `list` as `STEP14_DENY`, or with no such variable.
///
/// The run has a trace on, as `bash -x` gives, so each test also shows that a trace prints no
/// entry. Each run gets a `RUNNER_TEMP` of its own, where the script keeps the list. The function
/// gives the output, and the names of the files that stay in `RUNNER_TEMP` after the run.
fn deny_list(dir: &Path, list: Option<&str>) -> (Output, Vec<String>) {
    let temp = tempfile::tempdir().unwrap();
    let mut c = Command::new("bash");
    c.arg("-x")
        .arg(script("dev/deny-list.sh"))
        .current_dir(dir)
        .env("RUNNER_TEMP", temp.path())
        .env_remove("STEP14_DENY");
    if let Some(list) = list {
        c.env("STEP14_DENY", list);
    }
    let o = isolate_git(&mut c).output_locked().unwrap();
    let output = format!("{}{}", text(&o.stdout), text(&o.stderr)).to_lowercase();
    for word in SECRET_WORDS {
        assert!(
            !output.contains(word),
            "the scan printed {word:?}:\n{output}"
        );
    }
    let left = std::fs::read_dir(temp.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    (o, left)
}

/// The lines of the output of the scan that name a hit.
fn hits(o: &Output) -> Vec<String> {
    text(&o.stdout)
        .lines()
        .filter(|line| !line.starts_with("deny-list:") && !line.starts_with("::"))
        .map(str::to_string)
        .collect()
}

#[test]
fn deny_list_names_the_path_from_the_root_and_the_line_of_each_hit_and_never_the_entry_or_the_text()
{
    let tree = deny_tree(&TRACKED);
    let (o, left) = deny_list(&tree.path().join("src"), Some(DENIED));
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(
        hits(&o),
        ["data.bin", "notes/a.md:2", "src/b.rs:3"],
        "a binary file gives its path alone, and the untracked files give no hit"
    );
    let out = text(&o.stdout);
    assert!(
        out.starts_with("deny-list: scanned 4 tracked files\n"),
        "{out}"
    );
    assert!(
        out.ends_with(
            "::error title=deny list::An entry of the deny list is in 3 of the tracked files. \
             Remove it at each path and line above.\n"
        ),
        "{out}"
    );
    assert!(left.is_empty(), "the list stays in RUNNER_TEMP: {left:?}");
}

#[test]
fn deny_list_with_no_entry_gives_a_notice_scans_nothing_and_exits_0() {
    let tree = deny_tree(&TRACKED);
    for list in [None, Some(""), Some("\n  \n\t\r\n")] {
        let (o, left) = deny_list(tree.path(), list);
        assert_eq!(o.status.code(), Some(0), "{list:?}: {}", text(&o.stderr));
        assert_eq!(
            text(&o.stdout),
            "::notice title=deny list::STEP14_DENY holds no entry, so deny-list did not scan the \
             tree.\n",
            "{list:?}"
        );
        assert!(left.is_empty(), "{list:?}: {left:?}");
    }
}

#[test]
fn deny_list_drops_each_empty_line_and_the_spaces_and_the_carriage_return_at_the_ends_of_an_entry()
{
    let tree = deny_tree(&TRACKED);
    let (o, _) = deny_list(tree.path(), Some("\n  barney-corp \r\n\r\n\t\n"));
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(
        hits(&o),
        ["data.bin", "notes/a.md:2"],
        "an empty pattern makes each line a hit"
    );
}

#[test]
fn deny_list_passes_a_tree_with_no_hit_and_names_the_number_of_files_that_it_scanned() {
    let tree = deny_tree(&TRACKED);
    let (o, _) = deny_list(tree.path(), Some("wilma-corp\n"));
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        "deny-list: scanned 4 tracked files\ndeny-list: no hit\n"
    );
}

#[test]
fn deny_list_fails_on_a_tracked_path_that_holds_an_entry_and_prints_their_number_and_no_such_path()
{
    let tree = deny_tree(&[
        ("clean.txt", b"nothing to see\n"),
        ("FRED/Notes/walrus.txt", b"nothing\n"),
    ]);
    let (o, left) = deny_list(tree.path(), Some(DENIED));
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        "deny-list: scanned 2 tracked files\n\
         ::error title=deny list::An entry of the deny list is in 1 of the tracked paths. The \
         scan prints no such path. Change each one.\n",
        "the path that git does not track gives no hit"
    );
    assert!(left.is_empty(), "the list stays in RUNNER_TEMP: {left:?}");
}

#[test]
fn deny_list_prints_no_path_that_holds_an_entry_for_a_hit_in_its_text_and_puts_such_hits_last() {
    let mut files = TRACKED.to_vec();
    files.extend([
        // In the order of git, these two paths come first.
        ("Barney-Corp/walrus.md", &b"one\nThe FRED/notes ibis\n"[..]),
        ("Fred/notes/ocelot.bin", b"bin\0ary barney-corp\n"),
    ]);
    let tree = deny_tree(&files);
    let (o, _) = deny_list(tree.path(), Some(DENIED));
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(
        hits(&o),
        [
            "data.bin",
            "notes/a.md:2",
            "src/b.rs:3",
            "<a path that holds an entry>:2",
            "<a path that holds an entry>",
        ],
        "the place of a hit in the output does not show the start of a hidden path"
    );
    let out = text(&o.stdout);
    assert!(
        out.ends_with(
            "::error title=deny list::An entry of the deny list is in 5 of the tracked files. \
             Remove it at each path and line above.\n\
             ::error title=deny list::An entry of the deny list is in 2 of the tracked paths. The \
             scan prints no such path. Change each one.\n"
        ),
        "{out}"
    );
}

#[test]
fn deny_list_counts_a_symlink_with_an_entry_in_its_target_and_prints_no_symlink_or_target() {
    let tree = deny_tree(&[("clean.txt", b"nothing to see\n")]);
    let d = tree.path();
    // git grep does not read the target of a symlink. Neither target is a tracked path.
    deny_link(d, "lynx.md", "Fred/Notes/heron.txt");
    deny_link(d, "ocelot.md", "../BARNEY-CORP");
    // An entry in the path and in the target of one symlink counts one time.
    deny_link(d, "Barney-Corp-walrus.md", "fred/notes");
    deny_link(d, "clean-link.md", "clean.txt");
    let (o, left) = deny_list(d, Some(DENIED));
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        "deny-list: scanned 5 tracked files\n\
         ::error title=deny list::An entry of the deny list is in 3 of the tracked paths. The \
         scan prints no such path. Change each one.\n",
        "the symlink with a clean target gives no hit"
    );
    assert!(left.is_empty(), "the list stays in RUNNER_TEMP: {left:?}");
}

#[test]
fn deny_list_passes_a_symlink_with_a_clean_target_also_when_the_file_at_the_target_holds_an_entry()
{
    let tree = deny_tree(&[("clean.txt", b"nothing to see\n")]);
    let d = tree.path();
    deny_link(d, "clean-link.md", "clean.txt");
    // deny_tree writes an entry in the text of scratch.md, which git does not track. The scan
    // reads the target of the symlink, and not the file at the target.
    deny_link(d, "scratch-link.md", "scratch.md");
    // The end of the path and the start of the target do not join to an entry.
    deny_link(d, "zebra-barney-", "corp.md");
    let (o, _) = deny_list(d, Some(DENIED));
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        "deny-list: scanned 4 tracked files\ndeny-list: no hit\n"
    );
}

/// "The deny list" in `docs/src/development/build-test.md` gives a loop that finds each tracked
/// symlink whose target holds an entry. The test runs the loop of the page, with the list as `$1`.
#[test]
fn the_loop_of_the_page_of_the_deny_list_prints_each_symlink_whose_target_holds_an_entry() {
    let page = repo_file(&book_file(BUILD_TEST_PAGE));
    let looped =
        block_with(&page, "bash", "git cat-file blob").replace("<file of the list>", "\"$1\"");
    let lists = tempfile::tempdir().unwrap();
    let list = lists.path().join("list");
    std::fs::write(&list, DENIED).unwrap();
    // The text of notes/a.md holds an entry, but the loop reads only the target of a symlink.
    let tree = deny_tree(&TRACKED);
    let d = tree.path();
    std::fs::create_dir(d.join("sub dir")).unwrap();
    deny_link(d, "sub dir/a lynx", "Barney-Corp/notes.txt");
    // `git ls-files -s` puts quotes around this path, and `git ls-files -s -z` does not.
    deny_link(d, "sub dir/héron", "../fred/notes");
    deny_link(d, "sub dir/clean", "../clean.txt");
    for (dir, printed) in [
        (d.to_path_buf(), ["sub dir/a lynx", "sub dir/héron"]),
        (d.join("sub dir"), ["a lynx", "héron"]),
    ] {
        let mut c = Command::new("bash");
        c.arg("-c")
            .arg(&looped)
            .arg("bash")
            .arg(&list)
            .current_dir(&dir);
        let o = isolate_git(&mut c).output_locked().unwrap();
        assert!(o.status.success(), "in {dir:?}: {}", text(&o.stderr));
        assert_eq!(
            text(&o.stdout).lines().collect::<Vec<_>>(),
            printed,
            "in {dir:?}"
        );
    }
}

// ---- xtask playground ----------------------------------------------------------------------

/// The playground: `xtask playground CHAPTER` builds the tenant of one chapter, serves it, and
/// waits. The test needs the offline examples and the xtask binary, which `just examples` and
/// `just stand-in` build. Without them, it has nothing to serve and returns.
#[test]
fn the_playground_serves_the_tenant_of_one_chapter() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let built = repo.join("examples/profiles/raw/aws-stack@1.1.1/profile.json");
    let stand_in = repo.join("target/debug/xtask");
    if !built.exists() || !stand_in.exists() {
        return;
    }
    // The LAST chapter. A serve of it builds every chapter before it. A statement that changes the
    // tenant outside a guarded helper then runs with no tenant to change, and it kills the run.
    // A serve of an early chapter builds none of them. This is why an earlier form of this test
    // passed while `just playground packs` failed for eleven chapters.
    let last = "automation";
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("serve.log");
    let mut playground = Command::new(&stand_in);
    give_strata(&mut playground, "STRATA_BIN");
    let mut child = playground
        .args(["playground", last])
        .stdout(std::fs::File::create(&log).unwrap())
        .stderr(std::process::Stdio::null())
        .spawn_locked()
        .unwrap();

    // the settings it prints are its contract: the address, the key, and the project uid
    let mut printed = String::new();
    for _ in 0..600 {
        printed = std::fs::read_to_string(&log).unwrap_or_default();
        if printed.contains("PALETTE_PROJECT_UID=") && printed.contains("Ctrl-C") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let value = |key: &str| -> String {
        printed
            .split_whitespace()
            .find(|w| w.starts_with(key))
            .unwrap_or_else(|| panic!("no {key} in:\n{printed}"))
            .trim_start_matches(key)
            .to_string()
    };
    let api = value("PALETTE_API=");
    let uid = value("PALETTE_PROJECT_UID=");

    // the commands of the book run against it, by name, with no key of a real tenant
    let o = strata_command()
        .args([
            "compare",
            "aws-stack@1.0.0",
            "aws-stack@1.1.0",
            "--quiet",
            "--no-color",
        ])
        .env("PALETTE_API", &api)
        .env("PALETTE_API_KEY", "docs-example-key")
        .env("PALETTE_PROJECT_UID", &uid)
        .env("HOME", dir.path())
        .output_locked()
        .unwrap();
    let text = text(&o.stdout);
    // stop the script first, so a failed assertion leaves no server behind
    let _ = Command::new("kill")
        .arg(child.id().to_string())
        .output_locked();
    let _ = child.wait();

    assert_eq!(o.status.code(), Some(1), "the two versions differ: {text}");
    assert!(
        text.contains("aws-stack@1.0.0") && text.contains("aws-stack@1.1.0"),
        "the playground answered by name:\n{text}"
    );
    assert!(
        !printed.contains("api.spectrocloud.com"),
        "nothing points at a real tenant:\n{printed}"
    );
}

// ---- the fetch of the examples -------------------------------------------------------------

/// The versions that `oldest_first` of `examples/fetch-examples.sh` gives for `versions`. The test
/// reads the function from the script and runs it alone, so the script itself fetches nothing.
fn oldest_first(versions: &[&str]) -> Vec<String> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(repo.join("examples/fetch-examples.sh")).unwrap();
    let start = source.find("\noldest_first() {").expect("the function") + 1;
    let function = &source[start..start + source[start..].find("\n}\n").expect("its end") + 3];
    let o = Command::new("bash")
        .args([
            "-c",
            &format!("{function}\nprintf '%s\\n' \"$VERSIONS\" | oldest_first"),
        ])
        .env("VERSIONS", versions.join("\n"))
        .output_locked()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    text(&o.stdout).lines().map(str::to_string).collect()
}

#[test]
fn the_examples_fetch_orders_plain_versions_as_strata_does() {
    let plain = [
        "1.9.0", "1.10.0", "1.63.1", "1.30", "1.30.0", "22.04", "22.4", "1.2.10", "1.2.3", "10",
        "9", "0.1", "1.65.0",
    ];
    let got = oldest_first(&plain);
    assert_eq!(got.len(), plain.len(), "no plain version is lost: {got:?}");
    for pair in got.windows(2) {
        assert!(
            strata::reference::version::compare(&pair[0], &pair[1]).is_le(),
            "{} comes before {}: {got:?}",
            pair[0],
            pair[1]
        );
    }
    // the examples omit a version that is not plain numbers, as the comment of the function says
    let mixed = [
        "1.0.1-rc.1",
        "v1.20.0",
        "LTS__24.x",
        "1.2.3.4",
        "1.0.1",
        "1.0.0",
    ];
    assert_eq!(oldest_first(&mixed), ["1.0.0", "1.0.1"]);
}

/// Issue #707. The page of the observer sorts a column of versions with its own copy of the order,
/// because it cannot ask strata. A test of the page sorts the same file with that copy. So a change
/// of the order of strata fails this test or that one, until both agree on each case.
#[test]
fn the_cases_of_the_version_sort_of_the_observer_page_are_in_the_order_of_strata() {
    let cases: serde_json::Value =
        serde_json::from_str(&repo_file("observer/internal/web/testdata/versions.json")).unwrap();
    let ascending: Vec<&str> = cases["ascending"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(ascending.len() > 20, "{ascending:?}");
    for pair in ascending.windows(2) {
        assert!(
            strata::reference::version::compare(pair[0], pair[1]).is_lt(),
            "{:?} comes before {:?}",
            pair[0],
            pair[1]
        );
    }
    // the cases of #616: a tail of text is below the three numbers, and a tail of numbers above
    for case in ["1.1.8.develop", "10.4.0.1", "LTS__24.x"] {
        assert!(ascending.contains(&case), "{case}");
    }
    // the new forms of #714, such as text right after the last number, and a number above the
    // largest u64
    for case in [
        "1rc1",
        "1.2rc1",
        "1.2.0rc1b",
        "1.2.3rc1",
        "1.1.8.1rc1",
        "1.1.8.develop.4rc",
        "chart-1.2.0.develop",
        "1.1.8.develop-rc1",
        "1a1b",
        "18446744073709551616.0.0",
    ] {
        assert!(ascending.contains(&case), "{case}");
    }
}

#[test]
fn the_examples_fetch_stops_the_send_of_the_report_whatever_the_machine_says() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("send.log");
    // a strata that records the setting it got, and then runs the real one
    let wrapper = dir.path().join("strata");
    executable(
        &wrapper,
        "#!/usr/bin/env bash\necho \"$STRATA_REPORT\" >> \"$FAKE_LOG\"\nexec \"$REAL_STRATA\" \"$@\"\n",
    );
    let (_, o) = fetch_examples(
        Some(&wrapper),
        &[("STRATA_REPORT", "1"), ("FAKE_LOG", log.to_str().unwrap())],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let runs = lines_of(&log);
    assert!(!runs.is_empty(), "the script ran strata");
    assert!(runs.iter().all(|setting| setting == "0"), "{runs:?}");
}

/// The scripts of this repository that run the binary of strata. The list omits the drop-ins that
/// a pipeline of a user runs, because they obey the settings of the user. It also omits
/// `crates/strata-knurl/scripts/by-hand.sh`: it serves two chapters of the book, and their tenants hold no
/// unknown value.
fn scripts_that_run_strata() -> Vec<std::path::PathBuf> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let own = ["examples", "deploy", "scripts/dev"];
    // the binary by its path, by the variable of the script, or by the variable of lib.sh
    let runs = [
        "STRATA_BIN",
        "target/release/strata",
        "target/debug/strata",
        "\"$strata\"",
    ];
    own.iter()
        .flat_map(|dir| walk(&repo.join(dir)))
        .filter(|file| file.extension().is_some_and(|e| e == "sh"))
        .filter(|file| !file.starts_with(repo.join("examples/ci")))
        .filter(|file| {
            let text = std::fs::read_to_string(file).unwrap();
            runs.iter().any(|word| text.contains(word))
        })
        .collect()
}

#[test]
fn each_script_that_runs_strata_stops_the_send_of_the_report_or_sources_lib_sh_which_does() {
    let scripts = scripts_that_run_strata();
    assert!(scripts.len() > 20, "{scripts:?}");
    let lib = live_script("lib.sh");
    assert!(scripts.contains(&lib));
    let without: Vec<_> = scripts
        .iter()
        .filter(|file| {
            let text = std::fs::read_to_string(file).unwrap();
            !text.contains("/lib.sh") && !text.contains("STRATA_REPORT=0")
        })
        .collect();
    assert!(
        without.is_empty(),
        "a run of these scripts can send a report of the machine of the person: {without:?}"
    );
}

// ---- the test of the rule rust/cleartext-logging of CodeQL (#843) -------------------------------

/// Run `codeql-rule.sh` with `args`.
fn codeql_rule(args: &[&str]) -> Output {
    let mut c = Command::new("bash");
    c.arg(script("dev/codeql-rule.sh")).args(args);
    c.output_locked().unwrap()
}

/// Write the crate of the test of the rule to `dir`, and give the numbers of the lines of its
/// `src/main.rs` that end with `mark`.
fn codeql_crate(dir: &Path, mark: &str) -> Vec<usize> {
    let o = codeql_rule(&["crate", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    std::fs::read_to_string(dir.join("src/main.rs"))
        .unwrap()
        .lines()
        .enumerate()
        .filter(|(_, line)| line.ends_with(mark))
        .map(|(at, _)| at + 1)
        .collect()
}

/// The results of CodeQL as SARIF, in the form of an analysis. `rules` are the rules of the pack
/// of strata, each an id and its tags. The rule `rust/cleartext-logging` gives an alert on each
/// line of `lines` of `src/main.rs`.
fn codeql_results(rules: &[(&str, &[&str])], lines: &[usize]) -> String {
    let rules: Vec<serde_json::Value> = rules
        .iter()
        .map(|(id, tags)| serde_json::json!({"id": id, "properties": {"tags": tags}}))
        .collect();
    let results: Vec<serde_json::Value> = lines
        .iter()
        .map(|line| {
            serde_json::json!({"ruleId": "rust/cleartext-logging", "locations": [{
                "physicalLocation": {
                    "artifactLocation": {"uri": "src/main.rs", "uriBaseId": "%SRCROOT%"},
                    "region": {"startLine": line}}}]})
        })
        .collect();
    serde_json::json!({"runs": [{
        "tool": {"driver": {"name": "CodeQL", "rules": []},
            "extensions": [{"name": "como-technologies/strata-rust-queries", "rules": rules}]},
        "results": results}]})
    .to_string()
}

/// The crate sends a uid, the name of an account, a field `uid`, and the result of `name_or_uid`
/// to `println!`. Each of these lines has `// no alert`, and the line of the API key has
/// `// alert`. Of the asserts on the result of `mask_secret`, only the message that prints the
/// result has `// alert`. The message that names the sample and a key, and `assert_eq!` with the
/// result as a value, have `// no alert`. So does the assert on a refusal that holds the API key,
/// whose message names the field.
/// The crate is a workspace of its own, outside the workspace of strata.
#[test]
fn the_crate_of_the_test_of_the_rule_marks_the_lines_of_the_api_key_and_of_a_masked_text_for_an_alert()
 {
    let dir = tempfile::tempdir().unwrap();
    let alerts = codeql_crate(dir.path(), "// alert");
    let main = std::fs::read_to_string(dir.path().join("src/main.rs")).unwrap();
    let lines: Vec<&str> = main.lines().collect();
    let line = |at: &usize| lines[at - 1].trim();
    assert_eq!(
        alerts.iter().map(line).collect::<Vec<_>>(),
        [
            r#"println!("key {}", api_key); // alert"#,
            r#"assert!(masked.is_empty(), "{masked}"); // alert"#
        ]
    );
    let quiet = codeql_crate(dir.path(), "// no alert");
    let quiet: Vec<&str> = quiet.iter().map(line).collect();
    assert_eq!(quiet.len(), 7, "{quiet:?}");
    for name in [
        "project_uid",
        "account_name",
        "&cluster.uid",
        "name_or_uid(",
        "the mask of {values:?} keeps the key",
        "assert_eq!(masked, values,",
        "the refusal of the field {field} repeats",
    ] {
        assert!(quiet.iter().any(|l| l.contains(name)), "{name}: {quiet:?}");
    }
    let manifest = std::fs::read_to_string(dir.path().join("Cargo.toml")).unwrap();
    assert!(manifest.lines().any(|l| l == "[workspace]"), "{manifest}");
}

/// The check passes only when the results hold one rule `rust/cleartext-logging`, the rule of
/// strata with the tag `strata`. It must give an alert on each line with `// alert`, and on no
/// other line. A results file or a crate that is not there is a wrong use.
#[test]
fn the_check_of_the_rule_passes_only_the_rule_of_strata_with_an_alert_on_each_marked_line() {
    let dir = tempfile::tempdir().unwrap();
    let crate_dir = dir.path().join("crate");
    let key = codeql_crate(&crate_dir, "// alert");
    let uid = codeql_crate(&crate_dir, "// no alert")[0];
    let strata: (&str, &[&str]) = ("rust/cleartext-logging", &["security", "strata"]);
    let codeql: (&str, &[&str]) = ("rust/cleartext-logging", &["security"]);
    let other: (&str, &[&str]) = ("rust/sql-injection", &["security"]);
    let lines = |at: &[usize]| {
        at.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let cases = [
        (
            vec![strata, other],
            key.clone(),
            0,
            format!("on the lines '{}'", lines(&key)),
        ),
        (
            vec![strata],
            vec![uid, key[0]],
            1,
            format!("on the lines '{}'", lines(&[uid, key[0]])),
        ),
        (vec![strata], vec![], 1, "on the lines ''".to_string()),
        (
            vec![strata, codeql],
            key.clone(),
            1,
            "2 rules with the id rust/cleartext-logging, not 1".to_string(),
        ),
        (
            vec![codeql],
            key.clone(),
            1,
            "has no tag strata".to_string(),
        ),
    ];
    let sarif = dir.path().join("rust.sarif");
    for (rules, alerts, code, says) in cases {
        std::fs::write(&sarif, codeql_results(&rules, &alerts)).unwrap();
        let o = codeql_rule(&[
            "check",
            sarif.to_str().unwrap(),
            crate_dir.to_str().unwrap(),
        ]);
        let printed = format!("{}{}", text(&o.stdout), text(&o.stderr));
        assert_eq!(
            o.status.code(),
            Some(code),
            "{rules:?} {alerts:?}: {printed}"
        );
        assert!(printed.contains(&says), "{says}: {printed}");
    }

    let missing = dir.path().join("missing.sarif");
    for args in [
        vec!["check", sarif.to_str().unwrap()],
        vec![
            "check",
            missing.to_str().unwrap(),
            crate_dir.to_str().unwrap(),
        ],
        vec![
            "check",
            sarif.to_str().unwrap(),
            dir.path().to_str().unwrap(),
        ],
        vec!["run"],
    ] {
        assert_eq!(codeql_rule(&args).status.code(), Some(2), "{args:?}");
    }
}

// ---- the verify of a merge group -----------------------------------------------------------

/// A `gh` for `merge-group-verify.sh` in the repository `o/r`. It logs each call to `FAKE_LOG`. The
/// head commit of pull request 12 is `abc1234def`, and its combined status is `FAKE_STATUS`. As
/// `gh` does, the stand-in gives the status to `jq` with the filter of `--jq`, and prints the
/// result as text. It refuses each other call.
const FAKE_STATUS_GH: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_LOG"
case "$*" in
  "api repos/o/r/pulls/12 --jq .head.sha") echo abc1234def ;;
  "api repos/o/r/commits/abc1234def/status --jq "*) printf '%s' "$FAKE_STATUS" | jq -r "$4" ;;
  "api -X POST repos/o/r/statuses/9999aaa "*) ;;
  *) echo "unexpected gh call: $*" >&2; exit 3 ;;
esac
"#;

/// The branch of the merge group of pull request 12 in the queue of `main`.
const GROUP_BRANCH: &str = "refs/heads/gh-readonly-queue/main/pr-12-5e6f7a8";

/// The combined status of the head commit `abc1234def`, as the GitHub API gives it. `state` is the
/// state of the commit, and `statuses` is the list of the newest status of each context.
fn combined_status(state: &str, statuses: serde_json::Value) -> String {
    let count = statuses.as_array().map_or(0, Vec::len);
    serde_json::json!({
        "state": state, "sha": "abc1234def", "total_count": count, "statuses": statuses,
    })
    .to_string()
}

/// Run `merge-group-verify.sh` with `args`, the stand-in `gh`, and `status` as the combined status
/// of the head commit. `repo` is `GH_REPO`, or no such variable. Gives the output and the calls of
/// `gh`.
fn merge_group_verify(args: &[&str], status: &str, repo: Option<&str>) -> (Output, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let bin = fake_bin(dir.path(), &[("gh", FAKE_STATUS_GH)]);
    let log = dir.path().join("calls.log");
    let mut c = Command::new("bash");
    c.arg(script("dev/merge-group-verify.sh"))
        .args(args)
        .env("PATH", path_with(&bin))
        .env("FAKE_LOG", &log)
        .env("FAKE_STATUS", status)
        .env_remove("GH_REPO");
    if let Some(repo) = repo {
        c.env("GH_REPO", repo);
    }
    let o = c.output_locked().unwrap();
    (o, calls_in(&log))
}

#[test]
fn merge_group_verify_sets_success_with_the_link_when_the_head_of_the_pull_request_passed() {
    let link = "https://github.com/o/r/pull/12#issuecomment-1";
    let other_base = "refs/heads/gh-readonly-queue/release/1.0/pr-12-5e6f7a8";
    for branch in [GROUP_BRANCH, other_base] {
        let (o, calls) = merge_group_verify(
            &[branch, "9999aaa"],
            &combined_status(
                "success",
                serde_json::json!([
                    {"context": "riff/verify", "state": "success", "target_url": link}
                ]),
            ),
            Some("o/r"),
        );
        assert!(o.status.success(), "{branch}: {}", text(&o.stderr));
        assert_eq!(calls.len(), 3, "{calls:?}");
        assert_eq!(calls[0], "api repos/o/r/pulls/12 --jq .head.sha");
        assert!(
            calls[1].contains("select(.context == \"riff/verify\")"),
            "{calls:?}"
        );
        assert_eq!(
            calls[2],
            format!(
                "api -X POST repos/o/r/statuses/9999aaa -f state=success -f context=riff/verify \
                 -f description=The verify of pull request #12 passed at abc1234 -f target_url={link}"
            )
        );
    }
}

#[test]
fn merge_group_verify_sets_failure_and_exits_1_when_the_head_has_no_passed_verify() {
    for status in [
        combined_status("pending", serde_json::json!([])),
        combined_status(
            "failure",
            serde_json::json!([
                {"context": "riff/verify", "state": "failure", "target_url": "https://c"}
            ]),
        ),
        combined_status(
            "pending",
            serde_json::json!([
                {"context": "riff/verify", "state": "pending", "target_url": null}
            ]),
        ),
        combined_status(
            "failure",
            serde_json::json!([
                {"context": "riff/verify", "state": "error", "target_url": null}
            ]),
        ),
    ] {
        let (o, calls) = merge_group_verify(&[GROUP_BRANCH, "9999aaa"], &status, Some("o/r"));
        assert_eq!(o.status.code(), Some(1), "{status:?}: {}", text(&o.stderr));
        assert_eq!(calls.len(), 3, "{status:?}: {calls:?}");
        assert_eq!(
            calls[2],
            "api -X POST repos/o/r/statuses/9999aaa -f state=failure -f context=riff/verify \
             -f description=Pull request #12 has no passed verify at abc1234",
            "{status:?}"
        );
        assert!(
            text(&o.stderr).contains("pull request #12 has no passed riff/verify at abc1234def"),
            "{status:?}: {}",
            text(&o.stderr)
        );
    }
}

/// The filter of the script reads three combined statuses. The first holds a success of
/// `riff/verify` after a failed status of another context. The second holds a failure of
/// `riff/verify`, and the third holds no status of it.
#[test]
fn merge_group_verify_takes_the_state_of_riff_verify_and_not_the_state_of_the_commit() {
    let link = "https://github.com/o/r/pull/12#issuecomment-1";
    let cases = [
        (
            combined_status(
                "failure",
                serde_json::json!([
                    {"context": "ci/build", "state": "failure", "target_url": "https://c"},
                    {"context": "riff/verify", "state": "success", "target_url": link},
                ]),
            ),
            0,
            "-f state=success -f context=riff/verify",
            "riff/verify is success on 9999aaa",
        ),
        (
            combined_status(
                "failure",
                serde_json::json!([
                    {"context": "riff/verify", "state": "failure", "target_url": link}
                ]),
            ),
            1,
            "-f state=failure -f context=riff/verify",
            "(state: failure)",
        ),
        (
            combined_status(
                "success",
                serde_json::json!([
                    {"context": "ci/build", "state": "success", "target_url": "https://c"}
                ]),
            ),
            1,
            "-f state=failure -f context=riff/verify",
            "(state: none)",
        ),
    ];
    for (status, code, posted, says) in cases {
        let (o, calls) = merge_group_verify(&[GROUP_BRANCH, "9999aaa"], &status, Some("o/r"));
        let printed = format!("{}{}", text(&o.stdout), text(&o.stderr));
        assert_eq!(o.status.code(), Some(code), "{status}: {printed}");
        assert_eq!(calls.len(), 3, "{status}: {calls:?}");
        assert!(calls[2].contains(posted), "{status}: {calls:?}");
        assert!(printed.contains(says), "{status}: {printed}");
    }
}

#[test]
fn merge_group_verify_sets_no_status_and_exits_2_without_a_merge_group_or_a_repository() {
    let cases: [(&[&str], Option<&str>); 5] = [
        (&["refs/heads/main", "9999aaa"], Some("o/r")),
        (
            &["refs/heads/gh-readonly-queue/main/pr-x-5e6f7a8", "9999aaa"],
            Some("o/r"),
        ),
        (&[GROUP_BRANCH, ""], Some("o/r")),
        (&[], Some("o/r")),
        (&[GROUP_BRANCH, "9999aaa"], None),
    ];
    let passed = combined_status(
        "success",
        serde_json::json!([{"context": "riff/verify", "state": "success"}]),
    );
    for (args, repo) in cases {
        let (o, calls) = merge_group_verify(args, &passed, repo);
        assert_eq!(
            o.status.code(),
            Some(2),
            "{args:?} {repo:?}: {}",
            text(&o.stderr)
        );
        assert!(calls.is_empty(), "{args:?} {repo:?}: {calls:?}");
        assert!(
            text(&o.stderr).starts_with("merge-group-verify: "),
            "{}",
            text(&o.stderr)
        );
    }
}

/// Run `no-terminal.sh` on the binary `strata`, with no report.
fn no_terminal(strata: &Path) -> Output {
    let mut c = Command::new("bash");
    without_report(&mut c)
        .arg(script("dev/no-terminal.sh"))
        .arg(strata)
        .output_locked()
        .unwrap()
}

#[test]
fn no_terminal_passes_on_strata_and_fails_on_a_binary_that_exits_0_or_prints_no_usage() {
    let strata = PathBuf::from(strata_command().get_program());
    let o = no_terminal(&strata);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(text(&o.stdout).contains("printed the usage and exited with 2"));

    let dir = tempfile::tempdir().unwrap();
    for (name, body, fault) in [
        (
            "zero",
            "#!/bin/sh\necho 'Usage: strata <COMMAND>' >&2\n",
            "exited with 0, and not with 2",
        ),
        (
            "silent",
            "#!/bin/sh\nexit 2\n",
            "standard error holds no usage",
        ),
        (
            "loud",
            "#!/bin/sh\necho out\necho 'Usage: strata <COMMAND>' >&2\nexit 2\n",
            "standard output is not empty",
        ),
    ] {
        let fake = dir.path().join(name);
        executable(&fake, body);
        let o = no_terminal(&fake);
        assert_eq!(o.status.code(), Some(1), "{name}: {}", text(&o.stderr));
        assert!(
            text(&o.stderr).contains(fault),
            "{name}: {}",
            text(&o.stderr)
        );
    }
    let o = no_terminal(&dir.path().join("missing"));
    assert_eq!(o.status.code(), Some(2), "a wrong use: {}", text(&o.stderr));
}
