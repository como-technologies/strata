//! Development tooling for strata. It builds no part of the release: the `strata` crate ships
//! alone, and nothing here reaches a published binary.
//!
//! Run a command with `cargo xtask <command>`, which the alias in `.cargo/config.toml` gives, or
//! through the `just` recipe that wraps it.
//!
//! ```text
//! xtask docs-examples            write docs/src/output/
//! xtask docs-examples --check    exit 1 when docs/src/output/ is not current
//! xtask playground CHAPTER[-N]   build that chapter's tenant, serve it, and wait
//! xtask serve ROOT PORT_FILE     serve ROOT as the Palette API, and write the port to PORT_FILE
//! xtask serve ROOT PORT_FILE LOG the same, and add a line METHOD TARGET to LOG for each request
//! xtask facts                    print the list of the facts of Palette as JSON
//! xtask facts --check            exit 1 when the list does not agree with the book and the scripts
//! xtask contract [OPTIONS]       ask a real tenant the requests of the facts, and compare the answers
//!                                with the stand-in; `xtask contract --help` names the options
//! xtask harvest DIR              write the tenant of every chapter to DIR, for xtask contract --stand-in
//! xtask comment-words BASE       exit 1 when a comment sentence that the change since BASE adds has
//!                                more than 25 words
//! xtask copies BASE [HEAD]       exit 1 when a line that BASE...HEAD adds copies a value of a closed
//!                                set, a const, a route, or a helper
//! ```

mod book;
mod chapters;
mod checks;
// The read of the headings and of a section of a page of the book. The check of the facts and a test
// of a chapter read a section with it, and so do the tests. So the checks and the tests cut a section
// in one way, and a line in a code block is no heading. The checks use no other helper of it.
#[path = "../../tests/common/code_block.rs"]
#[allow(dead_code)]
mod code_block;
// The character of a name of code. The check of the copies reads a name of Go and a word of a value
// with it, and so do the tests. So the check and the tests read a name in one way.
#[path = "../../tests/common/code_name.rs"]
mod code_name;
mod comment_words;
// The read of the code spans of a text of the book. The check of the facts reads the code spans of
// a cell with it, and so do the tests. So the check and the tests read a code span in one way. The
// check uses no other helper of it.
#[path = "../../tests/common/code_span.rs"]
#[allow(dead_code)]
mod code_span;
// The routes and the answers of Palette that the tests of strata serve. xtask uses the items below
// of it, and no other item. So the tests, the stand-in, and the book read one text.
//
// The stand-in builds the body of each error with `error_body`. The tests of the contract use it
// too. The stand-in builds each denial with `access_denied_message`, `project_denied_message`,
// `operation_forbidden_message`, and `EACH_SCOPE`. The chapter `list-denied` uses the first two.
//
// The stand-in gives the role bindings of a cluster to the user of a key with `rbacs_answer`. The
// chapter `cluster-tiers` and the tests of `palette/rbacs.rs` use `system_rbacs`.
//
// The stand-in serves the variables of a cluster with the masks of Palette. It uses
// `cluster_route_variable` and `is_masked_variable`, as the cluster fixtures of the tests do. Its
// tests serve the variables of a profile with the masks and `profile_route_variable`. The chapters
// `cluster-secret` and `record-questions` give a profile its variables with `variable`.
//
// The tests of the contract and of the facts use `TAG_FILTER_LISTING`, the route of the saved tag
// filters. The tests of the contract also use `CLUSTER_LISTING`, the route of the cluster listing,
// and `CLUSTER_SEARCH_SCHEMA`, the schema of the cluster search. The stand-in, the test of its
// download route, and the chapter `fields` build the answer of the pack listing with
// `pack_listing_answer`. The test of the edits builds a record from `serve_profile`.
//
// The tenant names the file of each route below from its helper in this module, with `file_route`
// of `tenant/routes.rs`. That function calls `file_name` of `palette.rs`, which names the file of a
// request for the server. A const of the stand-in takes its path with `route_path` of `palette.rs`.
// So the tests and the stand-in write each such route one time, and name its file in one way.
//
// The profiles of a scope are at `PROFILES`. The routes of a profile version are `profile_route`,
// `manifests_route`, `variables_route`, `manifest_route`, `download_route`, and
// `resolved_values_route`. The routes that check a change of a profile are `validate_name_route`,
// `IMPORT_ROUTE`, `PROFILE_VALIDATE_PACKS`, and `update_validate_packs_route`. The audit log is
// `AUDIT_LOG`, and the log of a resource is `audits_route`. The tests of the server ask the log of
// a profile with `profile_audits_route`.
//
// The routes of a cluster are `cluster_route`, `cluster_variables_route`,
// `cluster_manifests_route`, `cluster_rbacs_route`, `cluster_namespaces_route`,
// `cluster_repave_route`, `cluster_notifications_route`, `cloud_config_route`, and
// `cluster_resolved_values_route`. The routes that check a change of a cluster are
// `cluster_validate_repave_route`, `cluster_validate_packs_route`, and
// `template_validate_repave_route`. The routes of the other objects are `group_route`,
// `group_resolved_values_route`, `group_members_route`, `app_profile_route`, `app_tiers_route`,
// `app_tier_manifest_route`, `app_deployment_route`, `edge_host_route`, `edge_host_manifest_route`,
// and `tag_filter_route`.
//
// The listings and the searches are `PROJECT_LISTING`, `PROFILE_LISTING`, `APP_PROFILE_LISTING`,
// `CLUSTER_LISTING`, `REGISTRY_LISTING`, `TAG_FILTER_LISTING`, `GROUP_LISTING`, `PROFILE_SEARCH`,
// `CLUSTER_SEARCH`, `EDGE_HOST_SEARCH`, and `APP_DEPLOYMENT_LISTING`. The routes of a pack are
// `pack_listing_route`, `pack_entity_route`, `pack_states_route`, `pack_route`, and
// `registry_summary_route`. The validate route of a create is `create_validate_route`, and the
// property route of a cloud is `cloud_properties_validate_route`. The chapter `preflight` serves
// the cloud account of a create at `cloud_account_route`.
//
// The test of the stand-in uses `aws_validate_route`. The chapter `loop` gives the answer of a
// body with no fault with `no_create_results`. The test of the repave route of the stand-in
// publishes its profiles with `PackFixture`.
//
// The tenant serves the user of the key at `USER_INFO`, with `user_info_answer`. It serves the
// roles of the user at `user_roles_route` and `user_projects_route`, with `user_roles_answer` and
// `user_projects_answer`. The chapter `tui` gives the roles as `UserRoles` and `ProjectRoles`.
#[path = "../../tests/common/palette.rs"]
#[allow(dead_code)]
mod common_palette;
mod contract;
mod copies;
mod facts;
mod files;
mod git_diff;
// The git settings of the tests of strata. The runner of the book gives them to each step, so the
// tests and the chapters keep one copy of the settings.
#[path = "../../tests/common/git.rs"]
mod git;
// The pages of the book that the tests of strata read. The check of the facts, the check of the
// release tags, and the runner of the book read some of them. So do the tests. So the two keep
// one path of each page. The other packages read the other pages.
#[path = "../../tests/common/pages.rs"]
#[allow(dead_code)]
mod pages;
mod palette;
// The lock of the tests of strata. The runner of the book takes it when it starts a process. A test
// takes it when it writes a script. So the lock covers each process of a test. The tool writes no
// script, so it does not call `executable`.
#[path = "../../tests/common/process.rs"]
#[allow(dead_code)]
mod process;
mod quoted;
// The match of a route of Palette with a pattern. The checks of the facts and of the stand-in use
// it, and so does the change test of the catalog of strata-preflight. So the two keep one match.
#[path = "../../tests/common/route.rs"]
mod route;
// The count of the sentences and the words of a text, as "The style rules" give it. The check of
// the comment sentences of a change counts with it, and so do the tests of the book. So the two
// count a word in one way. The check does not join the lines of a block with `comment_blocks`.
#[path = "../../tests/common/sentences.rs"]
#[allow(dead_code)]
mod sentences;
// The read of a request and the write of an answer of the tests of strata. The stand-in reads each
// request with `read_request` and writes each answer with `write_answer`. So the tests and the
// stand-in read the head of a request in one way. The stand-in does not use the server of the tests.
#[path = "../../tests/common/server.rs"]
#[allow(dead_code)]
mod server;
#[cfg(test)]
mod size;
// The git repository of a test of a check of a change. The tests of `comment-words` and of `copies`
// build their changes in it, so the two do each git step in one way.
#[cfg(test)]
mod test_repo;
// The read of a table of the book. The check of the facts reads a row with it, and so do the
// tests. So the check and the tests read a row in one way. The check uses no other helper of it.
#[path = "../../tests/common/table.rs"]
#[allow(dead_code)]
mod table;
mod tenant;
// The readers of a TOML file of the tests of strata. The checks read the version of `Cargo.toml`
// with them, so the tests and the checks keep one reader. The checks read no table.
#[path = "../../tests/common/toml.rs"]
#[allow(dead_code)]
mod toml;
// The macro that ties the list of a test to each variant of an enum. The test of each edit of the
// stand-in uses it. So do the tests of the errors of strata and the test of `Check` in
// `strata-preflight`. So the lists keep one rule.
#[cfg(test)]
#[path = "../../tests/common/variants.rs"]
mod variants;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let names: Vec<&str> = args.iter().map(String::as_str).collect();
    match names.as_slice() {
        ["serve", root, port_file] => serve(root, port_file, None),
        ["serve", root, port_file, log] => serve(root, port_file, Some(Path::new(log))),
        ["facts"] => print_facts(),
        ["facts", "--check"] => check_facts(),
        ["contract", rest @ ..] => contract::command(rest),
        ["harvest", dir] => contract::harvest_command(dir),
        ["comment-words", base] => comment_words(base),
        ["copies", base] => copies(base, "HEAD"),
        ["copies", base, head] => copies(base, head),
        ["docs-examples"] => examples(book::Mode::Write),
        ["docs-examples", "--check"] => examples(book::Mode::Check),
        ["playground", name] => {
            let (chapter, seed) = book::playground(name);
            examples(book::Mode::Serve {
                chapter: chapter.to_string(),
                seed,
            })
        }
        _ => fail(
            "usage: xtask [docs-examples [--check] | facts [--check] | contract [OPTIONS] | harvest DIR | comment-words BASE | copies BASE [HEAD] | playground CHAPTER[-N] | serve ROOT PORT_FILE [LOG]]",
        ),
    }
}

/// The root of the repository.
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits in the repository")
        .to_path_buf()
}

/// Print the list of the facts as JSON.
fn print_facts() -> ExitCode {
    match facts::print(&repository()) {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(bad) => fail(&bad.join("\nxtask: ")),
    }
}

/// Compare the list with the book and the scripts, without a run of the book.
fn check_facts() -> ExitCode {
    let bad = facts::check(&repository(), None);
    for message in &bad {
        eprintln!("xtask: {message}");
    }
    ExitCode::from(u8::from(!bad.is_empty()))
}

/// Name each comment sentence of more than 25 words that the change since `base` adds, and count
/// the sentences that it adds. Exit 1 when it names one.
fn comment_words(base: &str) -> ExitCode {
    let found = match comment_words::check(&repository(), base) {
        Ok(found) => found,
        Err(e) => return fail(&format!("comment-words: {e}")),
    };
    for fault in &found.faults {
        eprintln!("xtask: {fault}");
    }
    eprintln!(
        "xtask: comment-words: the change since {base} adds or changes {} comment sentences, and {} have more than {} words",
        found.sentences,
        found.faults.len(),
        sentences::MOST_WORDS
    );
    ExitCode::from(u8::from(!found.faults.is_empty()))
}

/// Print each copy that the lines of `base...head` add, then the places that are no copy, with
/// the class of each place. Exit 1 when the change adds a copy.
fn copies(base: &str, head: &str) -> ExitCode {
    let found = match copies::check(&repository(), base, head) {
        Ok(found) => found,
        Err(e) => return fail(&format!("copies: {e}")),
    };
    println!("The copies that the lines of {base}...{head} add:");
    for hit in &found.findings {
        println!("{hit}");
    }
    println!("The values on these lines in a place that is no copy:");
    for hit in &found.skipped {
        println!("{hit}");
    }
    eprintln!(
        "xtask: copies: {base}...{head} adds {} lines of Rust and Go in {} files: {} copies, and {} places that are no copy",
        found.lines,
        found.files,
        found.findings.len(),
        found.skipped.len()
    );
    ExitCode::from(found.exit_code())
}

/// Run every chapter, and write or check `docs/src/output/`.
fn examples(mode: book::Mode) -> ExitCode {
    let repo = repository();
    let strata = std::env::var("STRATA_BIN")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| repo.join("target/release/strata"));
    if !strata.is_file() {
        return fail(&format!(
            "no strata binary at {}. Run: just build",
            strata.display()
        ));
    }
    if let Err(message) = book::built_examples(&repo) {
        return fail(&message);
    }
    // a run that writes or checks the output runs the steps, and a step runs the observer
    if matches!(mode, book::Mode::Write | book::Mode::Check)
        && let Err(message) = book::built_observer(&repo)
    {
        return fail(&message);
    }
    let xtask = std::env::current_exe().expect("this binary has a path");
    let mut runner = match book::Runner::start(&repo, &strata, &xtask, mode) {
        Ok(r) => r,
        Err(e) => return fail(&format!("{e}")),
    };
    chapters::run(&mut runner);
    runner.finish()
}

fn fail(message: &str) -> ExitCode {
    eprintln!("xtask: {message}");
    ExitCode::from(2)
}

/// `xtask serve ROOT PORT_FILE [LOG]`: the stand-in for Palette, with the line of each request in
/// `LOG` when it is given.
fn serve(root: &str, port_file: &str, log: Option<&Path>) -> ExitCode {
    match palette::serve(Path::new(root), Path::new(port_file), log) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&format!("serve: {e}")),
    }
}
