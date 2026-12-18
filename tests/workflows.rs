//! Every workflow file under .github/workflows parses as YAML, and has the two keys a workflow
//! needs. GitHub reads each file on each push and records a failed run, with no job, for a file
//! it cannot parse; the reusable workflows never run here, so nothing else shows it. A
//! colon and a space inside an unquoted description is the fault this found.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use strata::reference::LATEST;

use crate::common::{
    BUILD_TEST_PAGE, CHANGES_PAGE, CommandExt, GITHUB_DROP_IN, INSTALL_CASES_PAGE,
    INSTALLING_WORKFLOWS, KNURL_PAGE, LOGGING_TOOL, MACHINE_GIT_USER, VERIFY_WORKFLOW, book_file,
    calls_in, code_spans, context_expression, executable, init_repo, input_expression, isolate_git,
    just_dry_run, on_path, one_line, page_section, recipe, repo_file, repo_yaml, runs_of, script,
    steps, strings, table_rows, text, toml_value, version_of, walk, workflow, workflow_files,
    workflow_text,
};

#[test]
fn every_workflow_file_parses_and_has_on_and_jobs() {
    let files = workflow_files();
    for file in &files {
        let doc = workflow(file);
        let map = doc
            .as_mapping()
            .unwrap_or_else(|| panic!("{file}: not a mapping"));
        for key in ["on", "jobs"] {
            assert!(map.contains_key(key), "{file}: no `{key}` key");
        }
    }
    assert!(
        files.len() >= 5,
        "only {} workflow files under .github/workflows",
        files.len()
    );
}

#[test]
fn the_steps_of_a_workflow_are_the_steps_of_each_job_in_order_and_a_job_with_no_steps_adds_none() {
    let doc: serde_yaml::Value = serde_yaml::from_str(
        "jobs:\n  a:\n    steps:\n      - name: one\n      - name: two\n  b:\n    uses: ./x.yml\n  c:\n    steps:\n      - name: three\n",
    )
    .unwrap();
    let names: Vec<&str> = steps(&doc).filter_map(|s| s["name"].as_str()).collect();
    assert_eq!(names, ["one", "two", "three"]);
}

/// The keys of the jobs that the job `job` of a workflow needs: one key, or a list of keys.
fn needs_of(job: &serde_yaml::Value) -> Vec<&str> {
    match &job["needs"] {
        serde_yaml::Value::String(one) => vec![one.as_str()],
        serde_yaml::Value::Sequence(many) => many
            .iter()
            .map(|need| need.as_str().expect("a need is the key of a job"))
            .collect(),
        _ => Vec::new(),
    }
}

/// The job named `Gate` of the parsed `ci.yml` in `ci`: the one check run that the verify reads.
fn gate_of(ci: &serde_yaml::Value) -> &serde_yaml::Value {
    ci["jobs"]
        .as_mapping()
        .expect("ci.yml has jobs")
        .values()
        .find(|job| job["name"].as_str() == Some("Gate"))
        .expect("ci.yml has a job named Gate")
}

/// The arguments of each `just` command in the `run` steps of the job `job`, in order.
///
/// A job that calls a workflow of this repository with `uses` gives the commands of each job of
/// that workflow. The function also reads each workflow that such a job calls in turn. A step
/// that uses an action of this repository gives the commands of that action: see
/// [`just_runs_in`].
fn just_runs_of(job: &serde_yaml::Value) -> Vec<String> {
    if let Some(called) = job["uses"].as_str() {
        let file = called
            .strip_prefix("./.github/workflows/")
            .unwrap_or_else(|| {
                panic!("the job calls {called}, which is not a workflow of this repository")
            });
        let doc = workflow(file);
        return doc["jobs"]
            .as_mapping()
            .unwrap_or_else(|| panic!("{file} has no jobs"))
            .values()
            .flat_map(just_runs_of)
            .collect();
    }
    just_runs_in(&job["steps"], &BTreeMap::new())
}

/// The arguments of each `just` command in the `run` steps of the sequence `list`, in order.
///
/// A step that uses an action of `.github/actions/` gives the commands of the steps of that
/// action. It also gives the commands of each action that those steps use in turn. `inputs` holds
/// the value of each input of the action that holds `list`. Each `${{ inputs.<name> }}` of a
/// command becomes its value.
///
/// # Panics
///
/// When a command holds an expression of GitHub that `inputs` does not give. The dry run of the
/// command cannot read the expression.
fn just_runs_in(list: &serde_yaml::Value, inputs: &BTreeMap<String, String>) -> Vec<String> {
    let mut runs = Vec::new();
    for step in list.as_sequence().into_iter().flatten() {
        let used = step["uses"].as_str().unwrap_or_default();
        if let Some(name) = used.strip_prefix("./.github/actions/") {
            let action = local_action(name);
            let given = inputs_of(&action, step, inputs);
            runs.extend(just_runs_in(&action["runs"]["steps"], &given));
        }
        for line in step["run"].as_str().into_iter().flat_map(str::lines) {
            let Some(args) = line.trim().strip_prefix("just ") else {
                continue;
            };
            let args = with_inputs(args, inputs);
            assert!(
                !args.contains("${{"),
                "the test cannot give a value to an expression of `just {args}`"
            );
            runs.push(args);
        }
    }
    runs
}

/// The value of each input of the action `action` for the step `step` that uses it.
///
/// The value is the text that the `with` of the step gives, or else the default of the input.
/// `outer` holds the inputs of the action that holds `step`, for an expression in the value. An
/// input that has no text gets no value, so a command that reads it makes [`just_runs_in`] panic.
fn inputs_of(
    action: &serde_yaml::Value,
    step: &serde_yaml::Value,
    outer: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    action["inputs"]
        .as_mapping()
        .into_iter()
        .flatten()
        .filter_map(|(name, input)| {
            let name = name.as_str().expect("the name of an input is a string");
            let value = match &step["with"][name] {
                serde_yaml::Value::Null => &input["default"],
                given => given,
            };
            Some((name.to_string(), with_inputs(value.as_str()?, outer)))
        })
        .collect()
}

/// `text` with each `${{ inputs.<name> }}` replaced by the value that `inputs` gives for `<name>`.
fn with_inputs(text: &str, inputs: &BTreeMap<String, String>) -> String {
    inputs.iter().fold(text.to_string(), |text, (name, value)| {
        text.replace(&input_expression(name), value)
    })
}

/// The action `name` of `.github/actions/`, parsed from its `action.yml`.
fn local_action(name: &str) -> serde_yaml::Value {
    repo_yaml(&format!(".github/actions/{name}/action.yml"))
}

/// The verify reads one check run named `Gate` on the head commit of a pull request, and sets no
/// success while that run has none. The job needs `checks` and `deny-list`, and has no `if`. So
/// GitHub runs it only when each check passed, and skips it when one failed. A renamed job, a lost
/// `needs`, or an `if: always()` lets a verify pass a commit that a check refused.
#[test]
fn the_gate_job_of_ci_needs_the_checks_and_the_deny_list_and_has_no_condition() {
    let doc = workflow("ci.yml");
    let jobs = doc["jobs"].as_mapping().expect("ci.yml has jobs");
    let gate = gate_of(&doc);
    let needs = needs_of(gate);
    assert_eq!(needs.len(), 2, "the Gate needs {needs:?}");
    assert!(
        needs
            .iter()
            .any(|need| jobs.get(*need).is_some_and(|job| job.get("uses").is_some())),
        "the Gate needs {needs:?}, and none is the job that calls the checks workflow"
    );
    assert!(
        needs.contains(&"deny-list"),
        "the Gate needs {needs:?}, and not the scan of the deny list"
    );
    assert!(
        gate.get("if").is_none(),
        "the Gate has a condition: GitHub must skip it when a check fails"
    );
}

/// The job `deny list` gives the secret `STEP14_DENY` to the one step that runs the recipe, and no
/// other step of `ci.yml` gets a secret. The job has no `if`, so it runs on each event. The Gate
/// and the publish of the book need it, so a hit stops the verify and the book of `main`. A trace
/// prints the list, so no line of the job turns one on.
#[test]
fn the_deny_list_job_scans_with_the_secret_on_each_event_and_the_gate_and_the_book_need_it() {
    let doc = workflow("ci.yml");
    let job = &doc["jobs"]["deny-list"];
    assert_eq!(job["name"].as_str(), Some("deny list"));
    assert!(job.get("if").is_none(), "the scan has a condition");
    let runs = runs_of("ci.yml", "deny-list");
    assert_eq!(runs, ["just deny-list"]);
    let step = job["steps"]
        .as_sequence()
        .expect("the job has steps")
        .iter()
        .find(|step| step["run"].as_str() == Some("just deny-list"))
        .unwrap();
    assert_eq!(
        step["env"]["STEP14_DENY"].as_str(),
        Some("${{ secrets.STEP14_DENY }}")
    );
    assert_eq!(
        workflow_text("ci.yml").matches("secrets.").count(),
        1,
        "a step of ci.yml other than the scan gets a secret"
    );
    for key in ["gate", "publish-docs"] {
        assert!(
            needs_of(&doc["jobs"][key]).contains(&"deny-list"),
            "the job {key} of ci.yml does not need the scan of the deny list"
        );
    }
    assert_eq!(recipe("deny-list"), ["scripts/dev/deny-list.sh"]);
    let job_text = serde_yaml::to_string(job).unwrap();
    for trace in ["set -x", "bash -x", "xtrace"] {
        assert!(!job_text.contains(trace), "the job turns on a trace");
    }
}

// ---- the merge queue -----------------------------------------------------------------------------

/// The checks that the ruleset of `main` needs: the code spans of the row `Checks` of the table of
/// rules in "How a change lands".
fn checks_of_the_ruleset() -> Vec<String> {
    let page = repo_file(&book_file(CHANGES_PAGE));
    let row = table_rows(&page, "| Rule |")
        .into_iter()
        .find(|row| row[0] == "Checks")
        .expect("the table of rules in changes.md has a row Checks");
    code_spans(&row[1])
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// The merge queue merges only when each check of the ruleset passed on the merge group commit.
/// `ci.yml` runs on the event `merge_group`. Each check of the ruleset is a job of `checks.yml`
/// that the job `checks` of `ci.yml` calls, and neither job has a condition.
#[test]
fn ci_runs_on_a_merge_group_and_each_check_of_the_ruleset_runs_there_with_no_condition() {
    let ci = workflow("ci.yml");
    let events = ci["on"].as_mapping().expect("ci.yml has a map of events");
    assert!(
        events.contains_key("merge_group"),
        "ci.yml does not run on a merge group"
    );
    let caller = ci["jobs"]
        .as_mapping()
        .expect("ci.yml has jobs")
        .values()
        .find(|job| job["uses"].as_str() == Some("./.github/workflows/checks.yml"))
        .expect("a job of ci.yml calls checks.yml");
    assert!(
        caller.get("if").is_none(),
        "the call of checks.yml has a condition"
    );
    let prefix = format!(
        "{} / ",
        caller["name"].as_str().expect("the call has a name")
    );

    let checks = workflow("checks.yml");
    let jobs = checks["jobs"].as_mapping().expect("checks.yml has jobs");
    let required = checks_of_the_ruleset();
    assert_eq!(required.len(), 4, "{required:?}");
    for check in &required {
        let name = check
            .strip_prefix(&prefix)
            .unwrap_or_else(|| panic!("{check} is no job of the call of checks.yml"));
        let job = jobs
            .values()
            .find(|job| job["name"].as_str() == Some(name))
            .unwrap_or_else(|| panic!("checks.yml has no job named {name}"));
        assert!(
            job.get("if").is_none(),
            "the job {name} of checks.yml has a condition, and the ruleset needs it"
        );
    }
}

/// A merge group skips the benchmarks, because no rule needs them. The publish of the book runs
/// only on `main`, and a merge group runs on a branch of the queue.
#[test]
fn a_merge_group_skips_the_benchmarks_and_the_publish_of_the_book() {
    let checks = workflow("checks.yml");
    assert_eq!(
        checks["jobs"]["bench"]["if"].as_str(),
        Some("github.event_name != 'merge_group'")
    );
    let ci = workflow("ci.yml");
    assert_eq!(
        ci["jobs"]["publish-docs"]["if"].as_str(),
        Some("github.ref == 'refs/heads/main'")
    );
}

/// The verify is a status of the head commit of a pull request, so a merge group commit has none.
/// The job `verify of the merge group` runs only on a merge group, and can write a status. It gives
/// the script the branch and the commit of the merge group.
#[test]
fn the_verify_of_the_merge_group_runs_only_on_a_merge_group_and_gives_the_script_the_group() {
    let ci = workflow("ci.yml");
    let job = &ci["jobs"]["merge-verify"];
    assert_eq!(job["name"].as_str(), Some("verify of the merge group"));
    assert_eq!(
        job["if"].as_str(),
        Some("github.event_name == 'merge_group'")
    );
    assert_eq!(job["permissions"]["contents"].as_str(), Some("read"));
    assert_eq!(job["permissions"]["statuses"].as_str(), Some("write"));
    for (key, value) in [
        ("GH_TOKEN", "${{ github.token }}"),
        ("GH_REPO", "${{ github.repository }}"),
        ("HEAD_REF", "${{ github.event.merge_group.head_ref }}"),
        ("HEAD_SHA", "${{ github.event.merge_group.head_sha }}"),
    ] {
        assert_eq!(job["env"][key].as_str(), Some(value), "{key}");
    }
    assert_eq!(
        runs_of("ci.yml", "merge-verify"),
        ["scripts/dev/merge-group-verify.sh \"$HEAD_REF\" \"$HEAD_SHA\""]
    );
}

/// The ruleset of `main` reads `riff/verify` as a status of a commit. So only the job that sets it
/// on a merge group asks to write a status. Each workflow sets its own permissions, so no job takes
/// the default of the repository.
#[test]
fn only_the_verify_of_the_merge_group_asks_to_write_a_status() {
    let mut writers = Vec::new();
    for file in workflow_files() {
        let doc = workflow(&file);
        assert!(
            doc.get("permissions").is_some(),
            "{file} sets no permissions"
        );
        let jobs = doc["jobs"].as_mapping().expect("a workflow has jobs");
        let scopes = std::iter::once(("the workflow", &doc["permissions"])).chain(
            jobs.iter()
                .map(|(key, job)| (key.as_str().unwrap(), &job["permissions"])),
        );
        for (scope, permissions) in scopes {
            let all = permissions.as_str() == Some("write-all");
            if all || permissions["statuses"].as_str() == Some("write") {
                writers.push(format!("{file} {scope}"));
            }
        }
    }
    assert_eq!(writers, ["ci.yml merge-verify"]);
}

/// The tests of `xtask` hold the routes of the stand-in of Palette, and `cargo test` of the root
/// package does not run them. So the `test` recipe runs them by name, and the job `lint and test`
/// runs the recipe. The job has no step of its own for them, because then they run two times.
/// The line of the recipe has no `-` before it, so a test that fails makes `just test` exit
/// non-zero.
#[test]
fn the_lint_and_test_job_runs_the_tests_of_xtask() {
    let test = recipe("test");
    assert!(
        test.contains(&"cargo test -p xtask".to_string()),
        "{test:?}"
    );

    let runs = runs_of("checks.yml", "lint and test");
    assert!(runs.contains(&"just test".to_string()), "{runs:?}");
    assert!(
        !runs.contains(&"cargo test -p xtask".to_string()),
        "{runs:?}"
    );
}

/// The build of the public items does not read the comment of a private item. A code span that
/// breaks over a line in such a comment failed `cargo doc --document-private-items`, and no check
/// of CI saw it. So `just lint` builds the rustdoc of each package a second time with all items.
/// It keeps the build of the public items too, because only that build warns when a public item
/// links to a private item.
#[test]
fn just_lint_builds_the_rustdoc_of_each_package_with_the_public_items_and_with_all_items() {
    let lint = recipe("lint");
    let docs: Vec<&String> = lint
        .iter()
        .filter(|line| line.contains("cargo doc"))
        .collect();
    assert_eq!(docs.len(), 2, "{lint:?}");
    for line in &docs {
        assert!(line.contains(r#"RUSTDOCFLAGS="-D warnings""#), "{line}");
        let words: Vec<&str> = line.split_whitespace().collect();
        for package in ["strata-palette", "strata-preflight", "xtask"] {
            assert!(
                words.windows(2).any(|pair| pair == ["-p", package]),
                "{line}"
            );
        }
    }
    let all_items = docs
        .iter()
        .filter(|line| line.contains("--document-private-items"))
        .count();
    assert_eq!(
        all_items, 1,
        "one build of all items, one of the public items: {lint:?}"
    );

    assert!(
        runs_of("checks.yml", "lint and test").contains(&"just lint".to_string()),
        "the job lint and test runs the recipe"
    );
}

/// mdbook exits with code 0 on a warning, so `mdbook build docs` alone passes a page that it
/// warns about. The recipe `docs` runs the script that reads the log, and the job `docs` runs the
/// recipe.
#[test]
fn just_docs_builds_the_book_with_the_script_that_fails_on_a_warning_and_the_docs_job_runs_it() {
    assert_eq!(recipe("docs"), ["scripts/dev/build-book.sh docs"]);
    assert!(
        runs_of("checks.yml", "docs").contains(&"just docs".to_string()),
        "the job docs runs the recipe"
    );
}

/// A workflow that installs a release runs `install-strata.sh` from this repository at the tag
/// of `strata-version`. The installer makes sure that the release workflow signed `SHA256SUMS`,
/// and checks each file against the sums. A workflow has no copy of that check, so one path
/// holds the rule of the signature. The checkout of the tag and cosign come before the install.
#[test]
fn each_workflow_that_installs_a_release_runs_the_installer_with_cosign_and_the_tag_checked_out() {
    let version = input_expression(STRATA_VERSION);
    for file in INSTALLING_WORKFLOWS {
        let doc = workflow(file);
        let steps: Vec<&serde_yaml::Value> = steps(&doc).collect();
        let position = |wanted: &dyn Fn(&serde_yaml::Value) -> bool| {
            steps
                .iter()
                .copied()
                .position(wanted)
                .unwrap_or_else(|| panic!("{file}: a step is missing"))
        };
        let checkout = position(&|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("actions/checkout@"))
                && s["with"]["repository"].as_str() == Some("como-technologies/strata")
                && s["with"]["ref"].as_str() == Some(version.as_str())
                && s["with"]["path"].as_str() == Some(".strata")
        });
        let cosign = position(&|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("sigstore/cosign-installer@"))
        });
        let install = position(&|s| {
            s["run"].as_str().is_some_and(|r| {
                r.contains(".strata/scripts/ci/install-strata.sh")
                    && r.contains("--require-signature")
            })
        });
        assert!(
            checkout < install && cosign < install,
            "{file}: the checkout of the tag and cosign come before the installer"
        );
        // the installer reads the token from GH_TOKEN, and the version from the call
        assert_eq!(
            steps[install]["env"]["GH_TOKEN"].as_str(),
            Some("${{ secrets.strata-token || github.token }}"),
            "{file}"
        );
        assert_eq!(
            steps[install]["env"]["VERSION"].as_str(),
            Some(version.as_str()),
            "{file}"
        );
    }
}

/// The check of the signature is in the installer alone. A workflow that copies it, or that
/// downloads a release by hand, can drift from the rule that the installer holds. `release.yml`
/// signs the files and checks them, so it is not one of these workflows.
#[test]
fn no_workflow_copies_the_download_or_the_signature_check_of_a_release() {
    for file in INSTALLING_WORKFLOWS {
        let text = workflow_text(file);
        for copy in ["gh release download", "cosign verify-blob", "sha256sum"] {
            assert!(
                !text.contains(copy),
                "{file}: has its own copy of `{copy}`; run scripts/ci/install-strata.sh"
            );
        }
    }
}

/// `sha256sum` reads a name that starts with a dash as an option, and the shell check SC2035 asks
/// for `./*.sh` in place of `*.sh`. Each name that the release writes is safe today, so this keeps
/// the check clean. The sums then name a script as `./name`: the installer test of that form is
/// `install_strata_checks_the_sums_that_name_a_script_with_a_leading_dot_and_slash`.
#[test]
fn the_release_writes_the_sums_of_the_scripts_with_a_glob_that_starts_with_dot_and_slash() {
    let doc = workflow("release.yml");
    let run = steps(&doc)
        .filter_map(|step| step["run"].as_str())
        .find(|run| run.contains("> SHA256SUMS"))
        .expect("a step writes SHA256SUMS");
    let line = run.lines().find(|l| l.contains("> SHA256SUMS")).unwrap();
    assert!(line.contains(" ./*.sh"), "{line}");
    assert!(!line.contains(" *.sh"), "{line}");
}

/// The last job of the release workflow installs the tag that it published, as a consumer does.
/// It fails when the signature of `SHA256SUMS` does not verify, and when `cosign` is not there.
#[test]
fn the_release_check_installs_the_published_tag_with_a_required_signature() {
    let doc = workflow("release.yml");
    let steps = doc["jobs"]["check"]["steps"]
        .as_sequence()
        .expect("the release workflow has a job named check");
    let at = |wanted: &dyn Fn(&serde_yaml::Value) -> bool| steps.iter().position(wanted);
    let cosign = at(&|s| {
        s["uses"]
            .as_str()
            .is_some_and(|u| u.starts_with("sigstore/cosign-installer@"))
    })
    .expect("the check job installs cosign");
    let install = at(&|s| {
        s["run"].as_str().is_some_and(|r| {
            r.contains("scripts/ci/install-strata.sh") && r.contains("--require-signature")
        })
    })
    .expect("the check job installs the tag with --require-signature");
    assert!(cosign < install, "cosign comes before the installer runs");
}

/// The log of Sigstore can refuse one try of a signature: it stopped v0.30.0 three times with a
/// 409. So the release signs through `scripts/ci/sign-blobs.sh`, which tries again, and no step
/// calls `cosign sign-blob` by itself. The step that checks each bundle stays.
#[test]
fn the_release_signs_each_file_through_the_script_that_tries_again_and_still_verifies_each_bundle()
{
    let doc = workflow("release.yml");
    let run_of = |name: &str| -> String {
        steps(&doc)
            .find(|s| s["name"].as_str() == Some(name))
            .unwrap_or_else(|| panic!("the release has no step named {name}"))["run"]
            .as_str()
            .unwrap_or_else(|| panic!("the step {name} has no run"))
            .to_string()
    };
    let signing = run_of("checksums and signatures");
    let sums = signing
        .find("> SHA256SUMS")
        .expect("the step writes SHA256SUMS");
    let sign = signing
        .find("../scripts/ci/sign-blobs.sh \"${files[@]}\"")
        .expect("the step signs each file through the script");
    assert!(sums < sign, "the sums come before the signatures");
    assert!(
        !workflow_text("release.yml").contains("cosign sign-blob"),
        "a step calls cosign sign-blob and does not try again"
    );
    assert!(run_of("verify what will be published").contains("cosign verify-blob"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(script("ci/sign-blobs.sh"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o111,
            0o111,
            "the workflow runs the script, so it is executable"
        );
    }
}

// ---- the steps of the reusable workflows ---------------------------------------------------------
//
// `act` is not in every container. So these tests run the `run` script of a step in bash, as the
// runner of GitHub does. Each tool that the step calls has a stand-in. The expressions of GitHub
// (`${{ ... }}`) do not run here: a test gives the value that an expression has.

/// A step that ran in a directory of its own, and the calls that its stand-ins logged.
struct StepRun {
    dir: tempfile::TempDir,
    output: std::process::Output,
}

impl StepRun {
    /// The calls of the stand-ins, one for each line: the name of the tool and its arguments.
    fn calls(&self) -> Vec<String> {
        calls_in(&self.dir.path().join("calls.log"))
    }

    /// The text that the step appended to the summary of the job.
    fn summary(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("summary.md")).unwrap_or_default()
    }
}

/// Run the `run` script of the step `step` of the workflow `file` in a fresh directory.
///
/// Each variable of the `env` of the step is empty unless `env` gives it a value. `tools` are the
/// paths, under the directory, of the stand-ins that [`LOGGING_TOOL`] describes. The step gets no
/// git setting of the machine, but `env` can give one.
fn run_step(file: &str, step: &str, env: &[(&str, &str)], tools: &[&str]) -> StepRun {
    let tools: Vec<(&str, &str)> = tools.iter().map(|tool| (*tool, LOGGING_TOOL)).collect();
    run_step_with(file, step, env, &tools)
}

/// [`run_step`] with a stand-in of your own for each tool: its path under the directory, and the
/// body of its script.
fn run_step_with(file: &str, step: &str, env: &[(&str, &str)], tools: &[(&str, &str)]) -> StepRun {
    let doc = workflow(file);
    let step = steps(&doc)
        .find(|s| s["name"].as_str() == Some(step))
        .unwrap_or_else(|| panic!("{file} has no step named {step}"));
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    for (tool, body) in tools {
        let at = dir.path().join(tool);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        executable(&at, body);
    }
    let mut command = Command::new("bash");
    command
        .args(["--noprofile", "--norc", "-eo", "pipefail", "-c"])
        .arg(step["run"].as_str().expect("the step runs a script"))
        .current_dir(dir.path())
        .env("FAKE_LOG", dir.path().join("calls.log"))
        .env("GITHUB_STEP_SUMMARY", dir.path().join("summary.md"));
    for name in step["env"].as_mapping().into_iter().flat_map(|e| e.keys()) {
        command.env(name.as_str().unwrap(), "");
    }
    isolate_git(&mut command).envs(env.iter().copied());
    let output = command.output_locked().unwrap();
    StepRun { dir, output }
}

/// The step runs `preflight.sh` and appends the report to the summary of the job. `shell: bash`
/// sets `pipefail`, so the pipe to `tee` leaves the exit status of the script as the status of the
/// step. A failed run keeps its report in the summary and its status.
#[test]
fn the_preflight_step_appends_the_report_to_the_summary_and_keeps_the_exit_status_of_a_failed_run()
{
    let doc = workflow("preflight.yml");
    let step = steps(&doc)
        .find(|s| s["name"].as_str() == Some("preflight"))
        .unwrap();
    assert_eq!(
        step["shell"].as_str(),
        Some("bash"),
        "without pipefail the pipe hides the status of the script"
    );

    for (exit, summary) in [("0", "# the report\n"), ("1", "# 1 check failed\n")] {
        let run = run_step(
            "preflight.yml",
            "preflight",
            &[("FAKE_OUT", summary), ("FAKE_EXIT", exit)],
            &[".strata/scripts/ci/preflight.sh"],
        );
        assert_eq!(run.output.status.code(), exit.parse::<i32>().ok());
        // the script takes no argument: the step gives it the inputs as variables
        assert_eq!(run.calls(), ["preflight.sh "]);
        assert_eq!(run.summary(), summary);
    }
}

#[test]
fn the_preflight_comment_step_posts_the_report_that_the_preflight_kept() {
    let run = run_step(
        "preflight-comment.yml",
        "comment on the pull request",
        &[("PR", "7"), ("REPO", "o/r")],
        &[".strata/scripts/ci/pr-comment.sh"],
    );
    assert!(run.output.status.success(), "{}", text(&run.output.stderr));
    assert_eq!(
        run.calls(),
        ["pr-comment.sh --preflight preflight/report.md --pr 7 --repo o/r"]
    );
}

/// A caller that grants `contents: read` alone calls `preflight.yml`, as it did before the
/// comment. GitHub fails a call from a caller that grants less than the workflow asks for. It
/// fails the call also when the step that needs the permission does not run. So only
/// `preflight-comment.yml` asks for `pull-requests: write`, and `preflight.yml` has no input that
/// posts a comment.
#[test]
fn the_preflight_workflow_asks_for_no_write_permission_and_posts_no_comment() {
    let preflight = workflow("preflight.yml");
    let permissions = preflight["permissions"]
        .as_mapping()
        .expect("preflight.yml sets its permissions");
    assert_eq!(
        permissions.len(),
        1,
        "preflight.yml asks for more than it did: {permissions:?}"
    );
    assert_eq!(permissions["contents"].as_str(), Some("read"));
    assert!(
        preflight["jobs"]["preflight"].get("permissions").is_none(),
        "the job of preflight.yml sets permissions of its own"
    );
    assert!(
        preflight["on"]["workflow_call"]["inputs"]
            .get("comment")
            .is_none(),
        "preflight.yml has an input `comment`: the comment belongs to preflight-comment.yml"
    );

    let comment = workflow("preflight-comment.yml");
    assert_eq!(
        comment["permissions"]["pull-requests"].as_str(),
        Some("write")
    );
}

/// The comment takes the report from the artifact of the preflight. So the workflow that keeps
/// the report and the workflow that reads it must name the same artifact and file.
#[test]
fn the_comment_workflow_reads_the_artifact_that_the_preflight_workflow_keeps() {
    let artifact = |file: &str, action: &str| -> serde_yaml::Value {
        let doc = workflow(file);
        let step = steps(&doc)
            .find(|s| s["uses"].as_str().is_some_and(|u| u.starts_with(action)))
            .unwrap_or_else(|| panic!("{file} has no step that uses {action}"));
        step["with"].clone()
    };
    let kept = artifact("preflight.yml", "actions/upload-artifact@");
    let read = artifact("preflight-comment.yml", "actions/download-artifact@");
    assert_eq!(kept["name"], read["name"]);

    let step = workflow("preflight-comment.yml")["jobs"]["comment"]["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .filter_map(|s| s["run"].as_str())
        .find(|run| run.contains("pr-comment.sh"))
        .map(str::to_string)
        .expect("the comment workflow runs pr-comment.sh");
    let dir = read["path"].as_str().unwrap();
    assert!(
        step.contains(&format!("--preflight {dir}/report.md")),
        "the comment does not read report.md from the directory of the download: {step}"
    );
}

#[test]
fn the_merge_gate_step_passes_allow_no_digest_when_the_input_is_on() {
    let tools = [".strata/scripts/ci/merge-gate.sh"];
    let on = run_step(
        "merge-gate.yml",
        "check the merge result",
        &[
            ("RECORDS", "releases/**/*.json"),
            ("ALLOW_NO_DIGEST", "--allow-no-digest"),
        ],
        &tools,
    );
    assert!(on.output.status.success(), "{}", text(&on.output.stderr));
    assert_eq!(
        on.calls(),
        ["merge-gate.sh releases/**/*.json --allow-no-digest"]
    );
    let off = run_step(
        "merge-gate.yml",
        "check the merge result",
        &[("RECORDS", "releases/**/*.json")],
        &tools,
    );
    assert_eq!(off.calls(), ["merge-gate.sh releases/**/*.json"]);
}

#[test]
fn the_verify_step_passes_allow_no_digest_and_who_when_the_inputs_are_on() {
    let tools = [".strata/scripts/ci/verify-report.sh"];
    let env = [
        ("RECORDS", "releases/*.json"),
        ("LABEL", "strata-drift"),
        ("REPO", "o/r"),
    ];
    let off = run_step(VERIFY_WORKFLOW, "verify and report", &env, &tools);
    assert_eq!(
        off.calls(),
        ["verify-report.sh releases/*.json --repo o/r --label strata-drift"]
    );
    let mut on_env = env.to_vec();
    on_env.extend([("ALLOW_NO_DIGEST", "--allow-no-digest"), ("WHO", "--who")]);
    let on = run_step(VERIFY_WORKFLOW, "verify and report", &on_env, &tools);
    assert!(on.output.status.success(), "{}", text(&on.output.stderr));
    assert_eq!(
        on.calls(),
        [
            "verify-report.sh releases/*.json --repo o/r --label strata-drift --allow-no-digest --who"
        ]
    );
}

/// The step of the labels runs `same-release --labels` in the markdown form, and appends the report
/// to the summary of the job. `shell: bash` sets `pipefail`, so the exit of strata is the status
/// of the step. It runs only with the input `labels`, and also after a report that failed.
#[test]
fn the_labels_step_appends_the_report_to_the_summary_and_keeps_the_exit_status_of_strata() {
    const STEP: &str = "find each label with two contents";
    let doc = workflow(VERIFY_WORKFLOW);
    let step = steps(&doc)
        .find(|s| s["name"].as_str() == Some(STEP))
        .unwrap();
    assert_eq!(
        step["shell"].as_str(),
        Some("bash"),
        "without pipefail the pipe hides the status of strata"
    );
    assert_eq!(
        step["if"].as_str(),
        Some("${{ !cancelled() && inputs.version-labels }}")
    );
    for (exit, summary) in [("0", "### the labels\n"), ("1", "### 1 label failed\n")] {
        let run = run_step(
            VERIFY_WORKFLOW,
            STEP,
            &[
                ("STRATA_BIN", ".strata/bin/strata"),
                ("FAKE_OUT", summary),
                ("FAKE_EXIT", exit),
            ],
            &[".strata/bin/strata"],
        );
        assert_eq!(run.output.status.code(), exit.parse::<i32>().ok());
        assert_eq!(
            run.calls(),
            ["strata same-release --labels --format markdown"]
        );
        assert_eq!(run.summary(), summary);
    }
}

#[test]
fn the_upstream_step_passes_no_impact_and_save_when_the_inputs_are_on() {
    let tools = [".strata/scripts/ci/upstream-report.sh"];
    let env = [
        ("RECORDS", "releases/*.json"),
        ("LABEL", "strata-behind"),
        ("REPO", "o/r"),
    ];
    let off = run_step("upstream.yml", "check the pins and report", &env, &tools);
    assert!(off.output.status.success(), "{}", text(&off.output.stderr));
    assert_eq!(
        off.calls(),
        ["upstream-report.sh releases/*.json --repo o/r --label strata-behind"]
    );
    let mut on_env = env.to_vec();
    on_env.extend([("NO_IMPACT", "--no-impact"), ("SAVE", "behind.json")]);
    let on = run_step("upstream.yml", "check the pins and report", &on_env, &tools);
    assert_eq!(
        on.calls(),
        [
            "upstream-report.sh releases/*.json --repo o/r --label strata-behind --no-impact --save behind.json"
        ]
    );
}

/// The input of each reusable workflow that names the release of strata that the job checks out.
const STRATA_VERSION: &str = "strata-version";

/// The names that the reusable workflow `doc` declares in `context`, `inputs` or `secrets`, in the
/// order of the file. Each one comes with its declaration.
fn declared<'a>(
    doc: &'a serde_yaml::Value,
    context: &str,
) -> impl Iterator<Item = (&'a str, &'a serde_yaml::Value)> {
    doc["on"]["workflow_call"][context]
        .as_mapping()
        .into_iter()
        .flatten()
        .filter_map(|(name, declaration)| Some((name.as_str()?, declaration)))
}

/// The required inputs of the reusable workflow `doc`, in the order of the file.
fn required_inputs(doc: &serde_yaml::Value) -> Vec<&str> {
    declared(doc, "inputs")
        .filter(|(_, input)| input["required"].as_bool() == Some(true))
        .map(|(name, _)| name)
        .collect()
}

/// The secrets of the reusable workflow `doc` that a step writes to the file of `KUBECONFIG`, in
/// the order of the steps.
fn written_to_kubeconfig(doc: &serde_yaml::Value) -> Vec<&str> {
    steps(doc)
        .filter(|step| {
            step["run"]
                .as_str()
                .is_some_and(|run| run.contains("export KUBECONFIG="))
        })
        .flat_map(|step| checked(doc, step, "secrets"))
        .map(|(name, _)| name)
        .collect()
}

/// The first step of the reusable workflow `file`, which checks its inputs. `doc` is the workflow.
fn input_check<'a>(file: &str, doc: &'a serde_yaml::Value) -> &'a serde_yaml::Value {
    let check = steps(doc).next().expect("a workflow has steps");
    assert!(
        check["name"]
            .as_str()
            .is_some_and(|name| name.starts_with("check the input")),
        "{file}: the check of the inputs is not the first step"
    );
    check
}

/// The names of `context` of the reusable workflow `doc`, `inputs` or `secrets`, that the step
/// `check` reads, in the order of the file. Each one comes with the variable of the step that holds
/// it.
fn checked<'a>(
    doc: &'a serde_yaml::Value,
    check: &'a serde_yaml::Value,
    context: &str,
) -> Vec<(&'a str, &'a str)> {
    declared(doc, context)
        .filter_map(|(name, _)| {
            let expression = context_expression(context, name);
            check["env"]
                .as_mapping()
                .into_iter()
                .flatten()
                .find(|(_, value)| value.as_str() == Some(expression.as_str()))
                .and_then(|(variable, _)| variable.as_str())
                .map(|variable| (name, variable))
        })
        .collect()
}

/// The inputs of the reusable workflow `doc` that the step `check` reads, as [`checked`] gives them.
fn checked_inputs<'a>(
    doc: &'a serde_yaml::Value,
    check: &'a serde_yaml::Value,
) -> Vec<(&'a str, &'a str)> {
    checked(doc, check, "inputs")
}

/// True when the input `name` names a label, such as `label` or `rollback-label`.
fn names_a_label(name: &str) -> bool {
    name == "label" || name.ends_with("-label")
}

/// The reusable workflows of `.github/workflows/` that take the input [`STRATA_VERSION`], in
/// order. The list holds each workflow of [`INSTALLING_WORKFLOWS`], so it is never empty.
fn workflows_with_strata_version() -> Vec<String> {
    let files: Vec<String> = workflow_files()
        .into_iter()
        .filter(|file| {
            workflow(file)["on"]["workflow_call"]["inputs"]
                .get(STRATA_VERSION)
                .is_some()
        })
        .collect();
    for file in INSTALLING_WORKFLOWS {
        assert!(
            files.iter().any(|f| f == file),
            "{file} takes no {STRATA_VERSION}"
        );
    }
    files
}

/// The example value in `out`, the output of the check of the input `input` when the input is
/// empty. The output is one line that names the input and the form of its value, with an example.
fn example_in_message<'a>(out: &'a str, input: &str) -> &'a str {
    let form = out
        .strip_prefix(&format!(
            "::error::The input {input} has no value. Set it to "
        ))
        .and_then(|rest| rest.strip_suffix("\".\n"))
        .filter(|form| !form.contains('\n'))
        .unwrap_or_else(|| {
            panic!("the output is not one line that names the input {input}: {out}")
        });
    form.rsplit_once(", such as \"")
        .unwrap_or_else(|| panic!("the message gives no example of the input {input}: {out}"))
        .1
}

/// A call can give an empty value to an input. The first step of each workflow that takes
/// [`STRATA_VERSION`] checks each required input, and each input that names a label. The step runs
/// with each input that it checks empty, and with only spaces and a new line. The inputs before it
/// have the example of their message. The step stops the job with exit 2, and names the input. The
/// step passes with the example of each input and a value of each secret that it checks. The
/// example of [`STRATA_VERSION`] is the tag of this release, and the example of an input with a
/// default is its default.
#[test]
fn a_reusable_workflow_with_an_empty_input_that_it_checks_stops_before_the_checkout_and_names_it() {
    let tag = format!("v{}", version_of("Cargo.toml"));
    for file in workflows_with_strata_version() {
        let file = file.as_str();
        let doc = workflow(file);
        let check = input_check(file, &doc);
        let step = check["name"].as_str().unwrap_or_default();
        let read = checked_inputs(&doc, check);
        let inputs = &doc["on"]["workflow_call"]["inputs"];
        let must: Vec<&str> = required_inputs(&doc)
            .into_iter()
            .chain(
                declared(&doc, "inputs")
                    .map(|(name, _)| name)
                    .filter(|name| names_a_label(name)),
            )
            .collect();
        assert!(!must.is_empty(), "{file} has no input to check");
        for input in must {
            assert!(
                read.iter().any(|(name, _)| *name == input),
                "{file}: the step {step} does not read the input {input}"
            );
        }
        let mut examples: Vec<(&str, String)> = Vec::new();
        for (input, variable) in read {
            let given: Vec<(&str, &str)> = examples.iter().map(|(v, e)| (*v, e.as_str())).collect();
            let stop = |empty: &str| {
                let mut env = given.clone();
                env.push((variable, empty));
                let run = run_step(file, step, &env, &[]);
                let out = text(&run.output.stdout);
                assert_eq!(
                    run.output.status.code(),
                    Some(2),
                    "{file}, {input} {empty:?}: {out}"
                );
                example_in_message(&out, input).to_string()
            };
            let example = stop("");
            assert_eq!(stop(" \n "), example, "{file}, {input}");
            if input == STRATA_VERSION {
                assert_eq!(
                    example, tag,
                    "{file}: the example is not the tag of this release"
                );
            }
            if let Some(default) = inputs[input]["default"].as_str() {
                assert_eq!(
                    example, default,
                    "{file}: the example of {input} is not its default"
                );
            }
            examples.push((variable, example));
        }
        let mut env: Vec<(&str, &str)> = examples.iter().map(|(v, e)| (*v, e.as_str())).collect();
        env.extend(
            checked(&doc, check, "secrets")
                .into_iter()
                .map(|(_, variable)| (variable, "x")),
        );
        let run = run_step(file, step, &env, &[]);
        assert!(
            run.output.status.success() && run.output.stdout.is_empty(),
            "{file} with {env:?}: {}",
            text(&run.output.stdout)
        );
    }
}

/// No tag is [`LATEST`], so a checkout of it finds no ref. The first step of each workflow that
/// takes [`STRATA_VERSION`] runs with [`LATEST`] in that input, and a value in each other input that
/// it checks. The step stops the job with exit 2. Its one line names the input and [`LATEST`], and
/// gives the tag of this release as its example.
#[test]
fn a_reusable_workflow_with_strata_version_latest_stops_before_the_checkout_and_names_the_input() {
    let tag = format!("v{}", version_of("Cargo.toml"));
    for file in workflows_with_strata_version() {
        let file = file.as_str();
        let doc = workflow(file);
        let check = input_check(file, &doc);
        let step = check["name"].as_str().unwrap_or_default();
        let env: Vec<(&str, &str)> = checked_inputs(&doc, check)
            .into_iter()
            .map(|(input, variable)| {
                let value = if input == STRATA_VERSION { LATEST } else { "x" };
                (variable, value)
            })
            .collect();
        let run = run_step(file, step, &env, &[]);
        let out = text(&run.output.stdout);
        assert_eq!(run.output.status.code(), Some(2), "{file}: {out}");
        let input = STRATA_VERSION;
        let prefix = format!("::error::The input {input} ");
        let example = format!(", such as \"{tag}\".\n");
        assert!(
            out.lines().count() == 1
                && out.starts_with(&prefix)
                && out.contains(LATEST)
                && out.ends_with(&example),
            "{file}: {out}"
        );
    }
}

/// A call can give an empty value to a secret, also to a required one. An example is a secret that
/// the repository of the caller does not have. A step that writes such a secret to the file of
/// `KUBECONFIG` then gives kubectl an empty kubeconfig. The error of kubectl then names no secret.
/// So the first step of each workflow that takes [`STRATA_VERSION`] checks each such secret, after
/// the inputs. The step runs with a value in each input, and with each secret that it checks empty,
/// and then only spaces and a new line. It stops the job with exit 2 before kubectl or a checkout
/// runs. Its one line names the secret, and gives as its example the secret that the GitHub drop-in
/// gives. The page of the install cases names the secret.
#[test]
fn a_reusable_workflow_with_an_empty_kubeconfig_secret_stops_before_the_checkout_and_names_it() {
    let drop_in = repo_file(GITHUB_DROP_IN);
    let section = page_section(&book_file(INSTALL_CASES_PAGE), "## The reusable workflows");
    let mut stops = 0;
    for file in workflows_with_strata_version() {
        let file = file.as_str();
        let doc = workflow(file);
        let check = input_check(file, &doc);
        let step = check["name"].as_str().unwrap_or_default();
        let names = checked(&doc, check, "secrets");
        for name in written_to_kubeconfig(&doc) {
            assert!(
                names.iter().any(|(read, _)| *read == name),
                "{file}: the step {step} does not read the secret {name}"
            );
        }
        let inputs: Vec<(&str, &str)> = checked_inputs(&doc, check)
            .into_iter()
            .map(|(_, variable)| (variable, "x"))
            .collect();
        for (name, variable) in &names {
            for empty in ["", " \n "] {
                let mut env = inputs.clone();
                env.extend(
                    names
                        .iter()
                        .map(|(_, v)| (*v, if v == variable { empty } else { "x" })),
                );
                let run = run_step(file, step, &env, &[]);
                let out = text(&run.output.stdout);
                assert_eq!(
                    run.output.status.code(),
                    Some(2),
                    "{file}, {name} {empty:?}: {out}"
                );
                let example = out
                    .strip_prefix(&format!("::error::The secret {name} has no value. "))
                    .and_then(|rest| rest.strip_suffix(".\n"))
                    .filter(|rest| !rest.contains('\n'))
                    .and_then(|rest| rest.rsplit_once(", such as "))
                    .unwrap_or_else(|| {
                        panic!("{file}: the output is not one line that names {name}: {out}")
                    })
                    .1;
                let given = format!("{name}: {}", context_expression("secrets", example));
                assert!(
                    drop_in.contains(&given),
                    "{file}: {GITHUB_DROP_IN} has no {given}"
                );
                stops += 1;
            }
            assert!(
                section.contains(&format!("secret `{name}`")),
                "the install page does not name the secret {name} of {file}"
            );
        }
    }
    assert!(stops > 0, "no reusable workflow checks a secret");
}

/// The section "The reusable workflows" of the install cases has a table of the inputs that the
/// first step of each workflow checks. The test reads the table and the inputs that the first step
/// of each workflow that takes [`STRATA_VERSION`] reads.
#[test]
fn the_install_page_names_each_input_that_the_first_step_of_a_reusable_workflow_checks() {
    let section = page_section(&book_file(INSTALL_CASES_PAGE), "## The reusable workflows");
    let rows: Vec<(String, Vec<String>)> = table_rows(&section, "| Workflow |")
        .into_iter()
        .map(|row| {
            let inputs = code_spans(&row[1])
                .into_iter()
                .map(str::to_string)
                .collect();
            (row[0].trim_matches('`').to_string(), inputs)
        })
        .collect();
    let workflows: Vec<(String, Vec<String>)> = workflows_with_strata_version()
        .into_iter()
        .map(|file| {
            let doc = workflow(&file);
            let inputs = checked_inputs(&doc, input_check(&file, &doc))
                .into_iter()
                .map(|(input, _)| input.to_string())
                .collect();
            (file, inputs)
        })
        .collect();
    assert_eq!(rows, workflows);
}

#[test]
fn the_promote_gate_step_gives_each_allowed_difference_its_own_option() {
    let tools = [".strata/bin/strata"];
    let env = [("RECORDS", "dev.json prod.json")];
    let none = run_step(
        "promote-gate.yml",
        "the records are one release",
        &env,
        &tools,
    );
    assert!(
        none.output.status.success(),
        "{}",
        text(&none.output.stderr)
    );
    assert_eq!(none.calls(), ["strata same-release dev.json prod.json"]);

    // a list that the caller separates by spaces, or by lines
    for allow in ["registry-move no-digest", "registry-move\nno-digest"] {
        let mut env = env.to_vec();
        env.push(("ALLOW", allow));
        let run = run_step(
            "promote-gate.yml",
            "the records are one release",
            &env,
            &tools,
        );
        assert_eq!(
            run.calls(),
            ["strata same-release dev.json prod.json --allow registry-move --allow no-digest"]
        );
    }
}

/// Each workflow gives the installer the tag of `strata-version`, a directory that holds the
/// binaries beside each other, and `--require-signature`: a runner with no cosign fails the job
/// and does not install a binary that nothing signed.
#[test]
fn the_install_step_of_each_workflow_requires_the_signature_of_the_version_it_was_given() {
    for file in INSTALLING_WORKFLOWS {
        let doc = workflow(file);
        let name = steps(&doc)
            .find(|s| {
                s["run"]
                    .as_str()
                    .is_some_and(|r| r.contains("install-strata.sh"))
            })
            .and_then(|s| s["name"].as_str().map(str::to_string))
            .unwrap_or_else(|| panic!("{file} has no step that runs the installer"));
        let run = run_step(
            file,
            &name,
            &[("VERSION", "v1.2.3")],
            &[".strata/scripts/ci/install-strata.sh"],
        );
        assert!(
            run.output.status.success(),
            "{file}: {}",
            text(&run.output.stderr)
        );
        assert_eq!(
            run.calls(),
            ["install-strata.sh --version v1.2.3 --dir .strata/bin --bin-only --require-signature"],
            "{file}"
        );
    }
}

/// The fuzz targets are tests of the package `strata-fuzz`, and `cargo test` of the root package
/// does not run them. So the `test` recipe runs them by name, and the job `lint and test` runs the
/// recipe. They run on stable Rust, on the corpus and on random bytes.
#[test]
fn the_test_recipe_runs_the_fuzz_targets_and_the_property_tests() {
    assert!(
        recipe("test").contains(&"cargo test -p strata-fuzz".to_string()),
        "{:?}",
        recipe("test")
    );
}

/// True when the Rust file `text` has a test `test` with an `#[ignore = ...]` attribute on the
/// line above its head, at any indent.
fn has_ignored_test(text: &str, test: &str) -> bool {
    let head = format!("fn {test}() {{");
    let lines: Vec<&str> = text.lines().map(str::trim_start).collect();
    lines
        .windows(2)
        .any(|w| w[0].starts_with("#[ignore = ") && w[1] == head)
}

/// The check of the seed corpus reads the files that `just examples` builds, and the job
/// `lint and test` runs `just test` before `just examples`. So `just docs-check` runs the check,
/// and the job `docs` runs that recipe. `cargo test` passes when no test has the name that it
/// gets, so each recipe must name a test of the fuzz package. `just fuzz-seed` writes the files
/// that the check names.
#[test]
fn docs_check_runs_the_check_of_the_seed_corpus_and_each_recipe_names_a_test_of_the_corpus() {
    let corpus = repo_file("fuzz/src/seed/corpus.rs");
    let check = recipe("docs-check")
        .into_iter()
        .find_map(|line| {
            line.strip_prefix(
                "cargo test --quiet -p strata-fuzz -- --ignored --exact seed::corpus::",
            )
            .map(String::from)
        })
        .expect("docs-check runs the check of the seed corpus");
    let write = recipe("fuzz-seed")
        .into_iter()
        .find_map(|line| {
            line.strip_prefix("cargo test -p strata-fuzz -- --ignored ")
                .map(String::from)
        })
        .expect("fuzz-seed runs the write of the seed corpus");
    for test in [&check, &write] {
        assert!(
            has_ignored_test(&corpus, test),
            "fuzz/src/seed/corpus.rs has no ignored test {test}"
        );
    }
    assert!(
        runs_of("checks.yml", "docs").contains(&"just docs-check".to_string()),
        "the job docs runs just docs-check"
    );
}

/// The test of the `jq` lines of "Questions for a record" runs the chapter of the page. It needs
/// the files that `just examples` and `just stand-in` build, so `just docs-check` runs it (#968).
/// `cargo test` passes when no test has the name that it gets, so the recipe must name an ignored
/// test of the chapter.
#[test]
fn docs_check_runs_the_test_of_the_jq_lines_of_the_questions_for_a_record() {
    let chapter = repo_file("xtask/src/chapters/reference.rs");
    let test = recipe("docs-check")
        .into_iter()
        .find_map(|line| {
            line.strip_prefix(
                "cargo test --quiet -p xtask -- --ignored --exact chapters::reference::tests::",
            )
            .map(String::from)
        })
        .expect("docs-check runs the test of the questions for a record");
    assert!(
        has_ignored_test(&chapter, &test),
        "xtask/src/chapters/reference.rs has no ignored test {test}"
    );
}

/// The run of the targets under libFuzzer needs a nightly toolchain and ten minutes for each
/// target. So no pull request and no push starts it. A schedule starts it, and so does a person.
/// The list of targets comes from the recipe, so a new target needs no change of the workflow. A
/// crash fails the job of its target, and the artifact keeps the files that the run added.
#[test]
fn the_fuzz_workflow_runs_each_target_on_nightly_on_a_schedule_and_keeps_the_new_files() {
    let doc = workflow("fuzz.yml");
    let on = doc["on"].as_mapping().expect("the workflow has triggers");
    assert!(
        on.contains_key("schedule") && on.contains_key("workflow_dispatch"),
        "{on:?}"
    );
    for trigger in ["push", "pull_request"] {
        assert!(
            !on.contains_key(trigger),
            "the fuzz workflow starts on {trigger}"
        );
    }

    let runs = |job: &str| runs_of("fuzz.yml", job);
    assert!(
        runs("targets").iter().any(|r| r.contains("just fuzz-list")),
        "the list of targets comes from `just fuzz-list`"
    );
    assert_eq!(
        doc["jobs"]["fuzz"]["strategy"]["matrix"]["target"].as_str(),
        Some("${{ fromJSON(needs.targets.outputs.targets) }}")
    );
    assert!(
        runs("fuzz")
            .iter()
            .any(|r| r.contains(r#"just fuzz "$TARGET" "$FUZZ_TIME""#)),
        "{:?}",
        runs("fuzz")
    );
    let uses: Vec<&str> = doc["jobs"]["fuzz"]["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .filter_map(|step| step["uses"].as_str())
        .collect();
    assert!(uses.contains(&"dtolnay/rust-toolchain@nightly"), "{uses:?}");
    let upload = doc["jobs"]["fuzz"]["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|step| {
            step["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("actions/upload-artifact@"))
        })
        .expect("the job uploads the new files");
    assert_eq!(
        upload["if"].as_str(),
        Some("always()"),
        "a crash fails the job first"
    );
}

/// cargo-bolero and the crate bolero talk with a version of their protocol, and a pair that
/// differs in the minor version fails with "version mismatch". The workflow and the book name the
/// version of cargo-bolero, and it matches the minor version of the crate.
#[test]
fn the_version_of_cargo_bolero_matches_the_crate_and_the_book() {
    let manifest = repo_file("fuzz/Cargo.toml");
    let krate = toml_value(manifest.lines(), "bolero")
        .expect("fuzz/Cargo.toml names the version of bolero");
    let workflow = workflow_text("fuzz.yml");
    let tool = workflow
        .lines()
        .find_map(|line| line.trim().strip_prefix("CARGO_BOLERO_VERSION: "))
        .expect("fuzz.yml names the version of cargo-bolero");
    assert!(
        tool.starts_with(&format!("{krate}.")),
        "cargo-bolero {tool} does not match bolero {krate}"
    );
    let book = repo_file(&book_file(BUILD_TEST_PAGE));
    assert!(
        book.contains(&format!(
            "cargo install cargo-bolero --version {tool} --locked"
        )),
        "the book names another version of cargo-bolero than the workflow"
    );
}

/// The benchmarks run in CI with a short measure time (#214). A benchmark that does not build, or
/// that panics, fails the job. No step reads a time, so no time fails it. The recipe `test` does
/// not run them: they take minutes, and the job `lint and test` is the one every change waits for.
#[test]
fn the_benchmarks_job_runs_the_short_recipe_and_the_tests_do_not_run_the_benchmarks() {
    assert_eq!(runs_of("checks.yml", "benchmarks"), ["just bench-short"]);

    let short = recipe("bench-short");
    assert_eq!(short.len(), 1, "{short:?}");
    let words: Vec<&str> = short[0].split_whitespace().collect();
    assert_eq!(
        &words[..5],
        ["cargo", "bench", "-p", "strata-benches", "--"],
        "{short:?}"
    );
    for flag in ["--warm-up-time", "--measurement-time"] {
        assert!(
            words.contains(&flag),
            "{flag} keeps the run to minutes: {short:?}"
        );
    }

    // `just bench` hands its arguments to criterion, for a baseline or for one benchmark
    assert_eq!(
        recipe("bench *args"),
        ["cargo bench -p strata-benches -- {{args}}"]
    );
    for line in recipe("test").iter().chain(&recipe("lint")) {
        assert!(!line.contains("cargo bench"), "{line}");
    }
}

/// The members of the workspace, as the root `Cargo.toml` lists them: paths from the root.
fn workspace_members() -> Vec<String> {
    let root = repo_file("Cargo.toml");
    root.lines()
        .find_map(|l| l.strip_prefix("members = ["))
        .expect("the workspace lists its members")
        .trim_end_matches(']')
        .split(',')
        .map(|member| member.trim().trim_matches('"').to_string())
        .collect()
}

/// The floor of the Rust version is one line of the root `Cargo.toml`, and the job `the lowest
/// Rust version` reads it. Each member of the workspace takes it with `rust-version.workspace =
/// true`. A member with a floor of its own names a number that the job does not build with.
#[test]
fn each_member_of_the_workspace_takes_the_rust_version_that_the_msrv_job_reads() {
    let root = repo_file("Cargo.toml");
    let floors: Vec<&str> = root
        .lines()
        .filter(|l| l.starts_with("rust-version = "))
        .collect();
    assert_eq!(floors.len(), 1, "the msrv job reads one line: {floors:?}");
    let members = workspace_members();
    assert!(members.len() >= 6, "{members:?}");
    for member in members {
        let manifest = repo_file(&format!("{member}/Cargo.toml"));
        assert!(
            manifest
                .lines()
                .any(|l| l == "rust-version.workspace = true"),
            "{member} does not take the floor of the workspace"
        );
        assert!(
            member == "." || !manifest.lines().any(|l| l.starts_with("rust-version = ")),
            "{member} names a floor of its own"
        );
    }
    let msrv = runs_of("checks.yml", "the lowest Rust version");
    assert!(
        msrv.iter().any(|r| r.contains("^rust-version = ")),
        "the msrv job does not read the line of the root: {msrv:?}"
    );
}

/// The address of the repository is one line of the root `Cargo.toml`. `strata report --link` opens
/// an issue there, and the endpoint of the report writes its issues there. A member with an address
/// of its own could send the two kinds of report to two repositories.
#[test]
fn each_member_of_the_workspace_takes_the_repository_that_the_link_and_the_endpoint_use() {
    let root = repo_file("Cargo.toml");
    let addresses: Vec<&str> = root
        .lines()
        .filter_map(|l| l.strip_prefix("repository = "))
        .collect();
    assert_eq!(
        addresses.len(),
        1,
        "the workspace names one address: {addresses:?}"
    );
    assert_eq!(
        addresses[0].trim_matches('"'),
        env!("CARGO_PKG_REPOSITORY"),
        "the link of `strata report` opens an issue at another address"
    );
    for member in workspace_members() {
        let manifest = repo_file(&format!("{member}/Cargo.toml"));
        assert!(
            member == "." || !manifest.lines().any(|l| l.starts_with("repository = ")),
            "{member} names an address of its own"
        );
    }
    // the manifests that named the address before it was one line
    for member in [
        ".",
        "crates/strata-preflight",
        "fuzz",
        "crates/strata-report-endpoint",
    ] {
        let manifest = repo_file(&format!("{member}/Cargo.toml"));
        assert!(
            manifest.lines().any(|l| l == "repository.workspace = true"),
            "{member} does not take the address of the workspace"
        );
    }
}

/// The observer is a Go module with no `require` line, so it builds with the standard library
/// alone. The last line of the recipe `lint` makes sure of this. The test runs that line in a
/// directory with a `go.mod` of each kind, so a line that no longer fails on a module fails here.
#[test]
fn just_lint_fails_when_a_line_of_the_go_module_of_the_observer_starts_with_require() {
    let lint = recipe("lint");
    let check = lint
        .iter()
        .find(|line| line.contains("grep") && line.contains("observer/go.mod"))
        .unwrap_or_else(|| panic!("the recipe lint reads observer/go.mod: {lint:?}"));
    let exit_code = |go_mod: &str| {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("observer")).unwrap();
        std::fs::write(dir.path().join("observer/go.mod"), go_mod).unwrap();
        Command::new("bash")
            .args(["--noprofile", "--norc", "-c", check])
            .current_dir(dir.path())
            .output_locked()
            .unwrap()
            .status
            .code()
    };

    let module = repo_file("observer/go.mod");
    assert_eq!(exit_code(&module), Some(0), "the module of the repository");
    let with_require = format!("{module}\nrequire example.com/x v1.0.0\n");
    assert_eq!(exit_code(&with_require), Some(1), "a module with a require");
    let with_block = format!("{module}\nrequire (\n\texample.com/x v1.0.0\n)\n");
    assert_eq!(exit_code(&with_block), Some(1), "a module with a block");
}

/// The recipe `lint` also formats and vets the Go code, and the recipe `test` runs its tests. The
/// job `lint and test` runs the two recipes, and has no Go step of its own for them.
#[test]
fn the_lint_and_test_recipes_check_the_go_code_of_the_observer() {
    let lint = recipe("lint");
    for line in [
        r#"test -z "$(gofmt -l observer)""#,
        "go -C observer vet ./...",
    ] {
        assert!(lint.contains(&line.to_string()), "{line}: {lint:?}");
    }
    let test = recipe("test");
    assert!(
        test.contains(&"go -C observer test ./...".to_string()),
        "{test:?}"
    );

    let runs = runs_of("checks.yml", "lint and test");
    assert!(runs.iter().all(|run| !run.contains("go ")), "{runs:?}");
}

/// The runner of GitHub has Go, but not the version of the module. The job `check` installs the
/// version that `observer/go.mod` names, before the first recipe that runs Go, so the version of
/// the module is the one place that names it. The cache is off: the module has no dependency.
#[test]
fn the_check_job_installs_go_from_the_module_of_the_observer_before_it_runs_the_recipes() {
    let doc = workflow("checks.yml");
    let job = doc["jobs"]["check"]["steps"]
        .as_sequence()
        .expect("the job check has steps");
    let position = |matches: &dyn Fn(&serde_yaml::Value) -> bool| job.iter().position(matches);

    let setup = position(&|step| {
        step["uses"]
            .as_str()
            .is_some_and(|uses| uses.starts_with("actions/setup-go@"))
    })
    .expect("the job check installs Go");
    assert_eq!(
        job[setup]["with"]["go-version-file"].as_str(),
        Some("observer/go.mod")
    );
    assert_eq!(job[setup]["with"]["cache"].as_bool(), Some(false));

    for recipe in ["just lint", "just test"] {
        let run = position(&|step| step["run"].as_str() == Some(recipe))
            .unwrap_or_else(|| panic!("the job check runs {recipe}"));
        assert!(
            setup < run,
            "the step that runs {recipe} comes before the install of Go"
        );
    }
}

/// The observer is one static binary at `target/observer/strata-observer`. `CGO_ENABLED=0` makes it
/// static, and the version comes out of the first `version` line of the root `Cargo.toml`, so the
/// binary and the crate cannot name two versions.
#[test]
fn the_observer_build_writes_a_static_binary_that_names_the_version_of_cargo_toml() {
    let build = recipe("observer-build");
    assert_eq!(build.len(), 1, "{build:?}");
    let line = &build[0];
    for part in [
        "CGO_ENABLED=0 go -C observer build",
        "-trimpath",
        r#"-ldflags "-X main.version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)""#,
        "-o ../target/observer/strata-observer .",
    ] {
        assert!(line.contains(part), "{part}: {line}");
    }
    assert!(
        repo_file("Cargo.toml")
            .lines()
            .any(|l| l.starts_with("version = \"")),
        "Cargo.toml has the line that the recipe reads"
    );
}

/// The contract test of the observer needs the strata binary and the stand-in of this commit. The
/// recipe `observer-contract` builds both and runs the script, and gives it its arguments, so
/// `--write` reaches it. The justfile names the recipe with `*args`, and the helper `recipe` does
/// not read such a name.
#[test]
fn the_observer_contract_recipe_builds_strata_and_the_stand_in_and_runs_the_script() {
    let justfile = repo_file("justfile");
    let mut lines = justfile
        .lines()
        .skip_while(|line| !line.starts_with("observer-contract "));
    assert_eq!(
        lines.next(),
        Some("observer-contract *args: build stand-in"),
        "the recipe names its arguments and its two dependencies"
    );
    assert_eq!(
        lines.next().map(str::trim),
        Some("scripts/observer-contract.sh {{args}}")
    );
    assert!(
        lines.next().is_none_or(|line| !line.starts_with(' ')),
        "the recipe has one command"
    );

    let script = Command::new("bash")
        .args(["-n", "scripts/observer-contract.sh"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output_locked()
        .unwrap();
    assert!(
        script.status.success(),
        "{}",
        String::from_utf8_lossy(&script.stderr)
    );
}

/// The job `check` runs the contract test of the observer after `just examples`, because the
/// stand-in reads the examples that the recipe `examples` builds. The job has no step of its own
/// for Go: the recipe starts it.
#[test]
fn the_check_job_runs_the_contract_of_the_observer_after_the_examples() {
    let runs = runs_of("checks.yml", "lint and test");
    let at = |recipe: &str| {
        runs.iter()
            .position(|run| run == recipe)
            .unwrap_or_else(|| panic!("the job check runs {recipe}: {runs:?}"))
    };
    assert!(
        at("just examples") < at("just observer-contract"),
        "{runs:?}"
    );
}

/// The runner of GitHub has `kubectl`, so the job `check` renders the manifests of the observer: the
/// base, and the base with each component. A layout that kustomize refuses, such as a kustomization
/// inside its own base, then fails CI and not a live run.
#[test]
fn the_check_job_renders_the_manifests_of_the_observer_with_and_without_each_component() {
    let runs = runs_of("checks.yml", "lint and test");
    for recipe in [
        "just observer-manifests",
        "just observer-manifests-pods",
        "just observer-manifests-alerts",
    ] {
        assert!(runs.contains(&recipe.to_string()), "{recipe}: {runs:?}");
    }
}

/// The criterion of #903: the job `lint and test` counts the words of each comment sentence that
/// the change adds. The first parent of the commit is the base, so the checkout fetches two commits.
#[test]
fn the_check_job_counts_the_words_of_each_comment_sentence_that_the_change_adds() {
    let runs = runs_of("checks.yml", "lint and test");
    assert!(
        runs.contains(&"just comment-words HEAD^1".to_string()),
        "{runs:?}"
    );
    let doc = workflow("checks.yml");
    let checkout = doc["jobs"]["check"]["steps"]
        .as_sequence()
        .expect("the job check has steps")
        .iter()
        .find(|step| {
            step["uses"]
                .as_str()
                .is_some_and(|uses| uses.starts_with("actions/checkout@"))
        })
        .expect("the job check makes a checkout");
    assert_eq!(checkout["with"]["fetch-depth"].as_u64(), Some(2));

    let justfile = repo_file("justfile");
    assert!(
        justfile.contains(
            "comment-words base=\"origin/main\":\n    cargo run --quiet -p xtask -- comment-words \"{{base}}\"\n"
        ),
        "the recipe runs the check of xtask on its base"
    );
}

// ---- the demo of the observer in the book (#645) ---------------------------------------------------

/// A step of the book runs `strata-observer`, so the recipes that write and check the output build
/// it first. The recipe `observer-playground` builds both binaries and runs the script with the
/// chapter. The justfile names each recipe with an argument or a dependency, which the helper
/// `recipe` does not read.
#[test]
fn the_book_recipes_build_the_observer_and_the_playground_recipe_runs_its_script() {
    let justfile = repo_file("justfile");
    let line = |start: &str| {
        justfile
            .lines()
            .find(|l| l.starts_with(start))
            .unwrap_or_else(|| panic!("the justfile has no recipe {start}"))
            .to_string()
    };
    assert_eq!(
        line("docs-examples:"),
        "docs-examples: examples stand-in observer-build"
    );
    assert_eq!(
        line("docs-check:"),
        "docs-check: examples stand-in observer-build"
    );
    assert_eq!(
        line("observer-playground "),
        r#"observer-playground chapter="observer-2": build observer-build"#
    );
    let mut lines = justfile
        .lines()
        .skip_while(|l| !l.starts_with("observer-playground "))
        .skip(1);
    assert_eq!(
        lines.next().map(str::trim),
        Some("scripts/observer-playground.sh {{chapter}}")
    );
    assert!(
        lines.next().is_none_or(|l| !l.starts_with(' ')),
        "the recipe has one command"
    );
}

/// The job `docs` runs the steps of the book, and a step runs the observer, which the recipe builds
/// with Go. The job installs the version of the module, before the first recipe that builds.
#[test]
fn the_docs_job_installs_go_from_the_module_of_the_observer_before_it_checks_the_book() {
    let doc = workflow("checks.yml");
    let steps = doc["jobs"]["docs"]["steps"]
        .as_sequence()
        .expect("the job docs has steps");
    let setup = steps
        .iter()
        .position(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("actions/setup-go@"))
        })
        .expect("the job docs installs Go");
    assert_eq!(
        steps[setup]["with"]["go-version-file"].as_str(),
        Some("observer/go.mod")
    );
    assert_eq!(steps[setup]["with"]["cache"].as_bool(), Some(false));
    let check = steps
        .iter()
        .position(|s| s["run"].as_str() == Some("just docs-check"))
        .expect("the job docs runs just docs-check");
    assert!(setup < check, "Go comes before the check of the output");
}

/// The contract script and the playground script keep one copy of four functions: they start the
/// stand-in, stop it, write the records, and find the uid of a cluster. Both source
/// `observer-lib.sh`, and no script defines them again or reads the list of the tenant by itself.
#[test]
fn the_scripts_of_the_observer_keep_one_copy_of_each_function_of_the_library() {
    let functions = ["start()", "stop()", "records_dir()", "cluster_uid()"];
    let scripts = ["observer-contract.sh", "observer-playground.sh"];
    for name in scripts {
        let text = repo_file(&format!("scripts/{name}"));
        assert!(
            text.contains(r#"source "$root/scripts/observer-lib.sh""#),
            "{name} sources the library"
        );
        for function in functions {
            assert!(!text.contains(function), "{name} defines {function} again");
        }
        assert!(
            !text.contains(r#""$strata" list"#),
            "{name} reads the list of the tenant, and cluster_uid does it"
        );
        let syntax = Command::new("bash")
            .args(["-n", &format!("scripts/{name}")])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output_locked()
            .unwrap();
        assert!(
            syntax.status.success(),
            "{}",
            String::from_utf8_lossy(&syntax.stderr)
        );
    }
    let lib = repo_file("scripts/observer-lib.sh");
    for function in functions {
        assert_eq!(lib.matches(function).count(), 1, "{function} once");
    }
}

// ---- the image of the observer -------------------------------------------------------------------

/// The rank of a permission level of GitHub.
fn permission_rank(level: &str) -> u8 {
    match level {
        "none" => 0,
        "read" => 1,
        "write" => 2,
        other => panic!("{other} is no level of permission"),
    }
}

/// The permissions that the workflow `doc` asks for: the ones of the workflow, and the ones of each
/// job, as pairs of a permission and its level.
fn permissions_asked(doc: &serde_yaml::Value) -> Vec<(String, String)> {
    let mut asked = Vec::new();
    let jobs = doc["jobs"].as_mapping().expect("a workflow has jobs");
    for scope in
        std::iter::once(&doc["permissions"]).chain(jobs.values().map(|j| &j["permissions"]))
    {
        for (name, level) in scope.as_mapping().into_iter().flatten() {
            asked.push((
                name.as_str().unwrap().to_string(),
                level.as_str().unwrap().to_string(),
            ));
        }
    }
    asked
}

/// A called workflow cannot have more permission than the job that calls it. When the job grants
/// less, GitHub refuses the whole run of the release at its start, and the next release does not
/// ship. The workflow of the release has fewer permissions than the image needs, so the job sets
/// its own and does not take the default of the workflow.
#[test]
fn the_observer_image_job_of_the_release_grants_what_the_called_workflow_needs() {
    let release = workflow("release.yml");
    let job = &release["jobs"]["observer-image"];
    assert_eq!(needs_of(job), ["release"]);
    assert_eq!(
        job["uses"].as_str(),
        Some("./.github/workflows/observer-image.yml")
    );
    let granted = job["permissions"]
        .as_mapping()
        .expect("the job sets its permissions");
    for (permission, level) in [
        ("contents", "read"),
        ("packages", "write"),
        ("id-token", "write"),
    ] {
        assert_eq!(
            granted.get(permission).and_then(|l| l.as_str()),
            Some(level),
            "the job grants {permission}: {level}"
        );
    }
    let level_of = |permission: &str| {
        granted
            .get(permission)
            .and_then(|l| l.as_str())
            .map_or(0, permission_rank)
    };
    let asked = permissions_asked(&workflow("observer-image.yml"));
    assert!(
        !asked.is_empty(),
        "the called workflow asks for permissions"
    );
    for (permission, level) in asked {
        assert!(
            level_of(&permission) >= permission_rank(&level),
            "the called workflow asks for {permission}: {level}, and the job grants less"
        );
    }
    // the release gives the tag that it published as the release of the binaries and as the tag
    assert_eq!(
        job["with"]["version"].as_str(),
        Some("${{ github.ref_name }}")
    );
    assert_eq!(job["with"]["tag"].as_str(), Some("${{ github.ref_name }}"));
}

/// The release calls the workflow, a person starts it from the default branch, and a pull request
/// that changes the observer starts it with a test tag. A push builds no image.
#[test]
fn the_observer_image_workflow_runs_on_a_call_a_dispatch_and_a_pull_request_that_changes_the_observer()
 {
    let doc = workflow("observer-image.yml");
    let on = &doc["on"];
    for trigger in ["workflow_call", "workflow_dispatch"] {
        for input in ["version", "tag"] {
            assert!(
                on[trigger]["inputs"][input].is_mapping(),
                "{trigger} takes the input {input}"
            );
        }
    }
    assert_eq!(
        on["workflow_dispatch"]["inputs"]["version"]["default"],
        "latest"
    );
    assert_eq!(on["workflow_call"]["inputs"]["version"]["required"], true);
    assert_eq!(
        strings(&on["pull_request"]["paths"]),
        [
            "observer/**",
            "deploy/observer/**",
            ".github/workflows/observer-image.yml"
        ]
    );
    for trigger in ["push", "schedule"] {
        assert!(on.get(trigger).is_none(), "{trigger} builds no image");
    }
}

/// The steps of the job `image`, in order: the installer gets the signed binaries of both targets,
/// buildx builds both platforms and pushes, and cosign signs the digest and then verifies the
/// signature. The installer holds the rule of the signature, so the workflow has no copy of it.
#[test]
fn the_observer_image_installs_the_signed_binaries_builds_two_platforms_then_signs_and_verifies() {
    let doc = workflow("observer-image.yml");
    let steps: Vec<&serde_yaml::Value> = steps(&doc).collect();
    let position = |what: &str, wanted: &dyn Fn(&serde_yaml::Value) -> bool| {
        steps
            .iter()
            .copied()
            .position(wanted)
            .unwrap_or_else(|| panic!("a step is missing: {what}"))
    };
    let uses = |prefix: &'static str| {
        move |s: &serde_yaml::Value| s["uses"].as_str().is_some_and(|u| u.starts_with(prefix))
    };
    let runs = |part: &'static str| {
        move |s: &serde_yaml::Value| s["run"].as_str().is_some_and(|r| r.contains(part))
    };
    let cosign = position("cosign", &uses("sigstore/cosign-installer@"));
    let install = position("the installer", &runs("scripts/ci/install-strata.sh"));
    let build = position("the build", &uses("docker/build-push-action@"));
    let sign = position("the signature", &runs("cosign sign --yes"));
    let verify = position("the check of the signature", &runs("cosign verify "));
    assert!(
        cosign < install && install < build && build < sign && sign < verify,
        "cosign, the installer, the build, the signature, and its check come in that order"
    );

    let run = steps[install]["run"].as_str().unwrap();
    for part in [
        "x86_64-unknown-linux-musl",
        "aarch64-unknown-linux-musl",
        "--bin-only",
        "--require-signature",
    ] {
        assert!(run.contains(part), "the installer gets {part}: {run}");
    }
    let with = &steps[build]["with"];
    assert_eq!(with["platforms"], "linux/amd64,linux/arm64");
    assert_eq!(with["push"], true);
    assert_eq!(with["file"], "deploy/observer/Dockerfile");
    assert_eq!(with["context"], ".");

    // the signature covers the digest that the build gave, not a tag that can move
    for step in [sign, verify] {
        let run = steps[step]["run"].as_str().unwrap();
        assert!(run.contains(r#""$IMAGE@$DIGEST""#), "{run}");
        assert_eq!(
            steps[step]["env"]["DIGEST"].as_str(),
            Some("${{ steps.build.outputs.digest }}")
        );
    }
    let verify_run = steps[verify]["run"].as_str().unwrap();
    assert!(
        verify_run.contains("observer-image\\.yml@")
            && verify_run.contains("https://token.actions.githubusercontent.com"),
        "the check names the workflow that signs: {verify_run}"
    );

    let text = workflow_text("observer-image.yml");
    for copy in ["gh release download", "cosign verify-blob", "sha256sum"] {
        assert!(
            !text.contains(copy),
            "the workflow has its own copy of `{copy}`; run scripts/ci/install-strata.sh"
        );
    }
}

/// The tag of the image is the tag that the caller gives. A pull request and a manual run with no
/// tag get `test-` and the first seven characters of the commit. The name of the image is in
/// lower case, as the registry needs.
#[test]
fn the_observer_image_step_names_the_image_from_the_repository_and_the_tag_of_the_call() {
    let named = |tag: &str| {
        let run = run_step(
            "observer-image.yml",
            "name the image",
            &[
                ("TAG", tag),
                ("HEAD_SHA", "0123456789abcdef"),
                ("GITHUB_REPOSITORY", "Como-Technologies/Strata"),
                ("GITHUB_ENV", "env.txt"),
            ],
            &[],
        );
        assert!(run.output.status.success(), "{}", text(&run.output.stderr));
        std::fs::read_to_string(run.dir.path().join("env.txt")).unwrap()
    };
    assert_eq!(
        named(""),
        "IMAGE=ghcr.io/como-technologies/strata-observer\nIMAGE_TAG=test-0123456\n"
    );
    assert_eq!(
        named("v0.29.0"),
        "IMAGE=ghcr.io/como-technologies/strata-observer\nIMAGE_TAG=v0.29.0\n"
    );
}

/// The step gets the binary of each platform from the installer, and puts it where the Dockerfile
/// copies it from. It asks for the release that the caller names, and for `latest` when the pull
/// request gives none.
#[test]
fn the_observer_image_step_puts_the_binary_of_each_platform_where_the_dockerfile_copies_it() {
    // an installer that puts a binary in the directory of --dir, as the real one does
    let installer = r#"#!/usr/bin/env bash
echo "install-strata.sh $*" >> "$FAKE_LOG"
dir=""; target=""; prev=""
for a in "$@"; do
  [ "$prev" = --dir ] && dir=$a
  [ "$prev" = --target ] && target=$a
  prev=$a
done
mkdir -p "$dir"
echo "binary of $target" > "$dir/strata"
"#;
    for (release, asked) in [("v0.29.0", "v0.29.0"), ("", "latest")] {
        let run = run_step_with(
            "observer-image.yml",
            "install the binaries of the release",
            &[("RELEASE", asked)],
            &[("scripts/ci/install-strata.sh", installer)],
        );
        assert!(run.output.status.success(), "{}", text(&run.output.stderr));
        let calls = run.calls();
        assert_eq!(calls.len(), 2, "{calls:?}");
        for call in &calls {
            assert!(
                call.contains(&format!("--version {asked} "))
                    && call.contains("--bin-only")
                    && call.contains("--require-signature"),
                "{release}: {call}"
            );
        }
        for (arch, target) in [
            ("amd64", "x86_64-unknown-linux-musl"),
            ("arm64", "aarch64-unknown-linux-musl"),
        ] {
            let copied =
                std::fs::read_to_string(run.dir.path().join(format!("dist/strata-{arch}")))
                    .unwrap();
            assert_eq!(copied, format!("binary of {target}\n"));
        }
    }
}

/// The step reads the version out of `strata --version`, so the observer names the version of the
/// binary that it carries, also when the caller asks for `latest`.
#[test]
fn the_observer_image_step_reads_the_version_of_the_binary_it_carries() {
    let run = run_step_with(
        "observer-image.yml",
        "read the version of the binary",
        &[("GITHUB_OUTPUT", "output.txt")],
        &[(
            "dist/strata-amd64",
            "#!/usr/bin/env bash\necho strata 0.29.1\n",
        )],
    );
    assert!(run.output.status.success(), "{}", text(&run.output.stderr));
    assert_eq!(
        std::fs::read_to_string(run.dir.path().join("output.txt")).unwrap(),
        "number=0.29.1\n"
    );
}

/// A stand-in that logs its name, its arguments, the kubeconfig that it reads with the mode of
/// that file, and what it got on standard input.
const KUBE_TOOL: &str = r#"#!/usr/bin/env bash
in=""
[ -t 0 ] || in=$(cat)
echo "$(basename "$0") $* | $(cat "$KUBECONFIG") $(stat -c %a "$KUBECONFIG") | $in" >> "$FAKE_LOG"
"#;

/// The step writes the secret kubeconfig to a file that only the job reads, expands each pattern
/// of the records, and gives the output of `observer-records.sh` to `kubectl replace`. A pattern
/// that finds no file stops the step before kubectl runs.
#[test]
fn the_observer_publish_step_replaces_the_secrets_with_the_records_of_each_pattern() {
    let records =
        "#!/usr/bin/env bash\necho \"observer-records.sh $*\" >> \"$FAKE_LOG\"\necho the-secrets\n";
    let temp = tempfile::tempdir().unwrap();
    let temp_path = temp.path().display().to_string();
    let path = format!("bin:{}", std::env::var("PATH").unwrap());
    let tools = [
        (".strata/scripts/ci/observer-records.sh", records),
        ("bin/kubectl", KUBE_TOOL),
        ("releases/observer/a.json", "{}"),
        ("releases/observer/b.json", "{}"),
        ("releases/team/c.json", "{}"),
    ];
    let env = [
        ("RECORDS", "releases/observer/*.json\nreleases/**/c.json"),
        ("NAMESPACE", "team-a"),
        ("REVISION", "abc123"),
        ("KUBECONFIG_TEXT", "the-kubeconfig"),
        ("RUNNER_TEMP", temp_path.as_str()),
        ("PATH", path.as_str()),
    ];
    let run = run_step_with("observer-publish.yml", "publish the records", &env, &tools);
    assert!(run.output.status.success(), "{}", text(&run.output.stderr));
    assert_eq!(
        run.calls(),
        [
            "observer-records.sh --revision abc123 --namespace team-a releases/observer/a.json releases/observer/b.json releases/team/c.json",
            "kubectl replace -f - | the-kubeconfig 600 | the-secrets",
        ]
    );

    let mut none = env.to_vec();
    none[0] = ("RECORDS", "releases/observer/*.json releases/none/*.json");
    let run = run_step_with("observer-publish.yml", "publish the records", &none, &tools);
    assert_eq!(run.output.status.code(), Some(2));
    assert!(
        text(&run.output.stderr).contains("no record matches releases/none/*.json"),
        "{}",
        text(&run.output.stderr)
    );
    assert!(run.calls().is_empty(), "{:#?}", run.calls());
}

/// Run the step of `observer-propose.yml` that proposes the records, with its inputs and `more`.
fn propose_the_records(more: &[(&str, &str)]) -> StepRun {
    let temp = tempfile::tempdir().unwrap();
    let temp_path = temp.path().display().to_string();
    let mut env = vec![
        ("DIR", "releases/observer"),
        ("NAMESPACE", "strata-observer"),
        ("REPO", "o/r"),
        ("KUBECONFIG_TEXT", "the-kubeconfig"),
        ("RUNNER_TEMP", temp_path.as_str()),
    ];
    env.extend_from_slice(more);
    let tools = [(".strata/scripts/ci/observer-propose.sh", KUBE_TOOL)];
    let run = run_step_with("observer-propose.yml", "propose the records", &env, &tools);
    assert!(run.output.status.success(), "{}", text(&run.output.stderr));
    run
}

/// The step gives `--base` only when the input names a branch.
#[test]
fn the_observer_propose_step_gives_the_base_only_when_the_input_names_one() {
    assert_eq!(
        propose_the_records(&[]).calls(),
        [
            "observer-propose.sh --dir releases/observer --namespace strata-observer --repo o/r | the-kubeconfig 600 | "
        ]
    );
    assert_eq!(
        propose_the_records(&[("BASE", "dev")]).calls(),
        [
            "observer-propose.sh --dir releases/observer --namespace strata-observer --repo o/r --base dev | the-kubeconfig 600 | "
        ]
    );
}

/// The step writes the name of the author of the commit into the config of the repository. A git
/// user in the environment of the machine wins over that config. So the test reads the name with
/// [`isolate_git`], which removes that user.
#[test]
fn the_observer_propose_step_sets_the_author_also_when_the_machine_gives_git_another_user() {
    for machine in MACHINE_GIT_USER {
        let run = propose_the_records(machine);
        let mut read = Command::new("git");
        read.args(["config", "user.name"])
            .current_dir(run.dir.path())
            .envs(machine.iter().copied());
        let name = isolate_git(&mut read).output_locked().unwrap();
        assert_eq!(
            text(&name.stdout).trim(),
            "github-actions[bot]",
            "{machine:?}"
        );
    }
}

// ---- the knurl adapter (#705) -------------------------------------------------------------------

/// The names that build the adapter: its recipe and its package.
const ADAPTER_NAMES: [&str; 2] = ["adapter-test", "strata-knurl"];

/// No job of CI builds or tests the adapter, so no workflow or action of strata runs it. A failure
/// of it blocks no merge and no release of strata.
///
/// No recipe of a job that `Gate` needs builds the adapter. The test reads the `just` commands of
/// each such job, of each workflow that the job calls, and of each action that a step uses. Then
/// it reads the commands that `just --dry-run` prints for each recipe, with the commands of its
/// dependencies. It also reads each recipe that a `just` command in them runs.
#[test]
fn no_workflow_or_action_of_strata_and_no_recipe_of_a_job_that_the_gate_needs_runs_the_adapter() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for dir in [".github/workflows", ".github/actions"] {
        for path in walk(&root.join(dir)) {
            let text = std::fs::read_to_string(&path).unwrap();
            let file = path.strip_prefix(root).unwrap().display();
            for name in ADAPTER_NAMES {
                assert!(!text.contains(name), "{file} names {name}");
            }
        }
    }
    let ci = workflow("ci.yml");
    let mut recipes: Vec<String> = needs_of(gate_of(&ci))
        .into_iter()
        .flat_map(|need| just_runs_of(&ci["jobs"][need]))
        .collect();
    for needed in [
        "test",
        "deny-list",
        "build-target x86_64-unknown-linux-musl",
    ] {
        assert!(recipes.iter().any(|r| r == needed), "{recipes:?}");
    }
    let Some(just) = on_path("just") else {
        eprintln!("skipped: this machine has no just; CI reads the recipes");
        return;
    };
    let mut read = BTreeSet::new();
    while let Some(run) = recipes.pop() {
        if !read.insert(run.clone()) {
            continue;
        }
        let args: Vec<&str> = run.split_whitespace().collect();
        let commands = just_dry_run(&just, &args);
        for line in commands.lines() {
            for name in ADAPTER_NAMES {
                assert!(
                    !line.contains(name),
                    "the recipe {run} builds the adapter: {line}"
                );
            }
            recipes.extend(line.trim().strip_prefix("just ").map(str::to_string));
        }
    }
}

/// The page of the adapter says that no job of CI builds or tests the adapter. It names no job of
/// knurl, no workflow, and no schedule. It names no secret of strata, because strata has none for
/// knurl.
#[test]
fn the_page_of_the_adapter_says_that_no_job_of_ci_tests_it_and_names_no_job_of_knurl() {
    let page = one_line(&repo_file(&book_file(KNURL_PAGE)));
    let (_, test) = page
        .split_once(" ## Test it ")
        .expect("the page has the section Test it");
    for words in [
        "No job of CI builds or tests the adapter.",
        "`just adapter-test` runs on a machine that can read knurl.",
    ] {
        assert!(test.contains(words), "the section does not say {words}");
    }
    let lower = page.to_lowercase();
    for words in [
        "strata-adapter.yml",
        "workflow",
        "job of knurl",
        "schedule",
        "each day",
    ] {
        assert!(!lower.contains(words), "the page names {words}");
    }
    assert!(
        !page.contains("UTC"),
        "the page names the time of a schedule"
    );
    assert!(
        !page.contains("KNURL_"),
        "the page names a secret of strata"
    );
}

/// The `with` of the step of `job` that uses the action `github/codeql-action/<action>`.
fn codeql_step<'a>(job: &'a serde_yaml::Value, action: &str) -> &'a serde_yaml::Value {
    let uses = format!("github/codeql-action/{action}@");
    let step = job["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|step| step["uses"].as_str().is_some_and(|u| u.starts_with(&uses)))
        .unwrap_or_else(|| panic!("no step uses {uses}"));
    &step["with"]
}

/// The workflow codeql analyzes the four languages of the default setup of CodeQL, each with the
/// category of that setup. The analysis of Rust and the test of the rule read the config of
/// strata. The config keeps the rule rust/cleartext-logging of strata, and drops the rule of
/// CodeQL with the same id. The test runs the rule on the crate of `codeql-rule.sh` (#843).
#[test]
fn the_codeql_workflow_analyzes_each_language_and_tests_the_rule_of_strata_on_its_crate() {
    let doc = workflow("codeql.yml");
    let analyze = &doc["jobs"]["analyze"];
    let languages: Vec<&str> = analyze["strategy"]["matrix"]["include"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|entry| entry["language"].as_str().unwrap())
        .collect();
    assert_eq!(
        languages,
        ["actions", "go", "javascript-typescript", "rust"]
    );
    let config = "./.github/codeql/rust.yml";
    assert_eq!(
        codeql_step(analyze, "init")["config-file"].as_str(),
        Some(format!("${{{{ matrix.language == 'rust' && '{config}' || '' }}}}").as_str())
    );
    assert_eq!(
        codeql_step(analyze, "analyze")["category"].as_str(),
        Some("/language:${{ matrix.language }}")
    );

    let rule = &doc["jobs"]["rule"];
    let init = codeql_step(rule, "init");
    assert_eq!(init["languages"].as_str(), Some("rust"));
    assert_eq!(init["config-file"].as_str(), Some(config));
    assert_eq!(init["source-root"].as_str(), Some("codeql-rule"));
    let results = codeql_step(rule, "analyze");
    assert_eq!(results["upload"].as_str(), Some("never"));
    assert_eq!(
        results["output"].as_str(),
        Some("${{ runner.temp }}/codeql-rule-results")
    );
    assert_eq!(
        runs_of("codeql.yml", "rule"),
        [
            "scripts/dev/codeql-rule.sh crate codeql-rule",
            "scripts/dev/codeql-rule.sh check \"$RUNNER_TEMP/codeql-rule-results/rust.sarif\" codeql-rule",
        ]
    );

    let config = repo_yaml(config.trim_start_matches("./"));
    let expected: serde_yaml::Value = serde_yaml::from_str(
        "queries:\n  - uses: ./.github/codeql/rust\nquery-filters:\n  - exclude:\n      id: rust/cleartext-logging\n  - include:\n      tags contain: strata\n",
    )
    .unwrap();
    for key in ["queries", "query-filters"] {
        assert_eq!(config[key], expected[key], "{key}");
    }
    let query = repo_file(".github/codeql/rust/CleartextLogging.ql");
    let metadata: Vec<&str> = query
        .lines()
        .take_while(|line| *line != " */")
        .map(|line| line.trim_start_matches([' ', '/', '*']))
        .collect();
    assert!(
        metadata.contains(&"@id rust/cleartext-logging"),
        "{metadata:?}"
    );
    assert!(
        metadata.contains(&"strata"),
        "the tag of the filter: {metadata:?}"
    );
    assert!(query.contains("source instanceof Source and not isOnlyAccountInfo(source)"));
    assert!(!query.contains("observeDiffInformedIncrementalMode"));
    let pack = repo_yaml(".github/codeql/rust/qlpack.yml");
    assert_eq!(pack["dependencies"]["codeql/rust-all"].as_str(), Some("*"));
}

/// The release copies, runs, uploads, and checks each binary that `just build` gives, for each
/// target. The checks upload each one from the build that a release makes. The binary of strata
/// with no terminal prints the usage, in both workflows and after the install.
#[test]
fn the_release_ships_and_checks_each_binary_that_the_build_gives() {
    let build = recipe("build").join("\n");
    let words: Vec<&str> = build.split_whitespace().collect();
    let packages: Vec<&str> = words
        .windows(2)
        .filter(|pair| pair[0] == "-p")
        .map(|pair| pair[1])
        .collect();
    // the package of the root is strata-palette, and it gives the binary strata. Each other
    // package gives the binary of its name.
    let root = repo_file("Cargo.toml");
    let root_package = toml_value(root.lines(), "name").unwrap();
    let binary_of = |package: &str| {
        if package == root_package {
            strata::TOOL_NAME.to_string()
        } else {
            package.to_string()
        }
    };
    assert_eq!(packages.len(), 3, "{build}");
    assert!(packages.contains(&strata::TUI_BINARY), "{build}");
    // the recipe build-target is a script, with one build for Linux and one for the other targets
    let justfile = repo_file("justfile");
    let target_builds: Vec<&str> = justfile
        .lines()
        .filter(|l| l.contains("build --release --target \"{{target}}\""))
        .collect();
    assert_eq!(target_builds.len(), 2, "{target_builds:?}");
    let release = workflow_text("release.yml");
    let checks = workflow_text("checks.yml");
    let target = "${{ matrix.target }}";
    for package in packages {
        let binary = binary_of(package);
        let flag = format!("-p {package}");
        for line in &target_builds {
            assert!(line.contains(&flag), "{line} builds {package}");
        }
        for line in [
            format!("cp \"target/{target}/release/{binary}\" \"{binary}-{target}\""),
            format!("./{binary}-{target} --version"),
            format!("            {binary}-{target}\n"),
            format!("[ -f \"{binary}-$t\" ]"),
            format!(".published/{binary} --version"),
        ] {
            assert!(release.contains(&line), "release.yml: {line}");
        }
        let built = format!("target/x86_64-unknown-linux-musl/release/{binary}\n");
        assert!(checks.contains(&built), "checks.yml uploads {binary}");
    }
    let usage = "scripts/dev/no-terminal.sh";
    assert!(checks.contains(&format!(
        "{usage} target/x86_64-unknown-linux-musl/release/strata"
    )));
    assert!(release.contains(&format!("{usage} \"./strata-{target}\"")));
    assert!(release.contains(&format!("{usage} .published/strata")));
}
