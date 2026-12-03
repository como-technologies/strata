//! The chapter `record-questions`: the records that the page "Questions for a record" reads, and
//! one `jq` line for each question of the page (#968).

use serde_json::json;

use super::edits::OCI_CSI;
use super::ids::{A110, A1121, DEV, LEDGER, PAYMENTS, PRODUCTION, SEARCH};
use super::{DEV_ENV, DEV_PROJECT};
use crate::book::Runner;
use crate::common_palette::variable;
use crate::tenant::variables_route;

/// The record of the version that the questions read.
const RELEASE_RECORD: &str = "releases/1.1.21/dev.json";

/// Build the tenant of the page, write its records, and ask each question of the page.
pub(super) fn run(r: &mut Runner) {
    r.chapter("record-questions", DEV_ENV);
    r.tenant(|t| t.projects(&[(DEV_PROJECT, DEV)]));
    r.tenant(|t| t.registries(DEV));
    r.profile(DEV, A110, "1.1.0", "aws-stack@1.1.0", &[]);
    r.profile(DEV, A1121, "1.1.21", "aws-stack@1.1.1", OCI_CSI);
    let variables = [
        variable("platform_owner", "Platform owner", "", false),
        variable("registry_token", "Registry token", "", true),
    ];
    r.answer(
        DEV,
        &variables_route(A1121),
        &json!({"variables": variables}),
    );
    // payments and search run 1.1.21, and ledger runs 1.1.0. Each one is in production
    for (uid, name, release) in [
        (PAYMENTS, "payments", A1121),
        (SEARCH, "search", A1121),
        (LEDGER, "ledger", A110),
    ] {
        r.tenant(|t| t.cluster(DEV, uid, name, &[release], &[]));
        r.tenant(|t| t.cluster_field(DEV, uid, "/metadata/labels", json!({"env": "prod"})));
    }
    r.tenant(|t| t.tag_filter("production", PRODUCTION, "env", "prod"));
    // a user and a service account of the team edit the namespace apps of payments. The binding of
    // the cluster and its group have no key namespace, and the subject of the user has an empty one
    r.tenant(|t| {
        t.cluster_field(
            DEV,
            PAYMENTS,
            "/rbacs/items/0/spec/bindings",
            json!([
                {"type": "ClusterRoleBinding",
                    "role": {"kind": "ClusterRole", "name": "view"},
                    "subjects": [{"type": "Group", "name": "platform"}]},
                {"type": "RoleBinding", "namespace": "apps",
                    "role": {"kind": "ClusterRole", "name": "edit"},
                    "subjects": [{"type": "User", "name": "fred@example.com", "namespace": ""},
                        {"type": "ServiceAccount", "name": "deployer", "namespace": "apps"}]}
            ]),
        )
    });
    r.step(
        "questions-records",
        0,
        true,
        &format!("strata snapshot aws-stack@1.1.21 -o {RELEASE_RECORD}"),
    );
    r.step(
        "questions-records",
        0,
        true,
        "strata snapshot filter:production --dir fleet",
    );
    questions(r);
}

/// Ask each question of the page, in the order of the page. The first four and the sixth read the
/// record of the version, and the others read the records of the clusters.
fn questions(r: &mut Runner) {
    r.step(
        "questions-packs",
        0,
        false,
        &format!(r#"jq -r '.packs[] | "\(.key)  \(.version)"' {RELEASE_RECORD}"#),
    );
    r.step(
        "questions-registries",
        0,
        false,
        &format!(r#"jq -r '.packs[] | "\(.name)  \(.registryName)"' {RELEASE_RECORD}"#),
    );
    r.step(
        "questions-values",
        0,
        false,
        &format!(
            r#"jq -r '.packs[] | .name as $pack | .valuesCanon | paths(scalars) as $path | select($path[-1] == "replicaCount") | "\($pack)  \($path | map(tostring) | join("."))  \(getpath($path))"' {RELEASE_RECORD}"#
        ),
    );
    r.step(
        "questions-images",
        0,
        false,
        &format!(
            r#"jq -r '.packs[] | .name as $pack | .images[]? | "\($pack)  \(.)"' {RELEASE_RECORD}"#
        ),
    );
    r.step(
        "questions-bindings",
        0,
        false,
        r#"jq -c '.source.cluster.tiers.policy.fields.rbacs[] | {type, namespace: (.namespace // ""), role: .role.name, subjects: [.subjects[] | "\(.type) \(.name)"]}' fleet/payments.json"#,
    );
    r.step(
        "questions-variables",
        0,
        false,
        &format!("jq -c '.variables[] | {{name, isSensitive}}' {RELEASE_RECORD}"),
    );
    r.step(
        "questions-fleet",
        0,
        false,
        r#"jq -r 'select(any(.source.cluster.profiles[]; .name == "aws-stack" and .version == "1.1.21")) | input_filename' fleet/*.json"#,
    );
}

#[cfg(test)]
mod tests {
    use regex::Regex;

    use super::run;
    use crate::book::{Mode, Runner, built_examples};
    use crate::code_block::{headings, section};
    use crate::files::{book, output_dir};
    use crate::pages::RECORD_QUESTIONS_PAGE;

    /// Each question of the page `page`: the text of its `##` heading, and the name of each output
    /// that its section includes.
    fn questions(page: &str) -> Vec<(String, Vec<String>)> {
        let include = Regex::new(r"\{\{#include \.\./output/([^}]+)\.txt\}\}").unwrap();
        headings(page, 2)
            .into_iter()
            .map(|heading| {
                let names = include
                    .captures_iter(section(page, heading))
                    .map(|c| c[1].to_string())
                    .collect();
                (heading.trim_start_matches("## ").to_string(), names)
            })
            .collect()
    }

    #[test]
    fn a_question_is_a_heading_of_the_page_with_the_outputs_of_its_section() {
        let page = "# Page\n\nintro\n{{#include ../output/a.txt}}\n\n## One?\n\n\
                    {{#include ../output/b.txt}}\n\ntext\n## Two?\n";
        assert_eq!(
            questions(page),
            [
                ("One?".to_string(), vec!["b".to_string()]),
                ("Two?".to_string(), vec![]),
            ]
        );
    }

    /// Each `jq` line of the page runs on its record of the chapter, and gives the output that the
    /// page includes. So a change of the record that breaks a line fails the test (#968).
    ///
    /// The test needs the examples and the binaries of strata and of xtask. `just docs-check`
    /// builds them, and then runs it.
    #[test]
    #[ignore = "it needs the examples and the binaries: just docs-check runs it"]
    fn each_jq_line_of_the_questions_for_a_record_gives_the_output_that_the_page_includes() {
        let repo = crate::repository();
        let path = book(&repo).join(RECORD_QUESTIONS_PAGE);
        let page = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{RECORD_QUESTIONS_PAGE}: {e}"));
        let questions = questions(&page);
        assert!(
            !questions.is_empty(),
            "{RECORD_QUESTIONS_PAGE} has no question"
        );
        built_examples(&repo).unwrap_or_else(|e| panic!("{e}"));
        let strata = repo.join("target/release/strata");
        let xtask = repo.join("target/debug/xtask");
        assert!(strata.is_file(), "no strata binary. Run: just build");
        assert!(xtask.is_file(), "no xtask binary. Run: just stand-in");
        let mut r = Runner::start(&repo, &strata, &xtask, Mode::Check).unwrap();
        // the chapter writes the records of the page in its directory
        run(&mut r);
        for (heading, names) in questions {
            let [name] = &names[..] else {
                panic!("{heading}: one output, not {names:?}")
            };
            let file = output_dir(&repo).join(format!("{name}.txt"));
            let text = std::fs::read_to_string(&file)
                .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            let (line, want) = text.split_once('\n').unwrap_or((&text, ""));
            let command = line
                .strip_prefix("$ ")
                .filter(|c| c.starts_with("jq "))
                .unwrap_or_else(|| panic!("{heading}: {line:?} is no jq line"));
            assert!(
                !want.lines().any(|l| l.starts_with("$ ")),
                "{heading}: one command"
            );
            let (code, got, err) = r.run(command, false);
            assert_eq!(code, 0, "{heading}: {command}: {err}");
            assert_eq!(got, want, "{heading}: {command}");
            // a field that the record no longer holds gives null, or no line
            assert!(
                !got.trim().is_empty() && !got.contains("null"),
                "{heading}: {got}"
            );
        }
    }
}
