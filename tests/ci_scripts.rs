//! The scripts under scripts/ci/, which ship in a release and run in a pipeline.
//! No network: every host and every command outside this repository is a recording stand-in.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::*;
use strata::api::codes::{Denial, OPERATION_FORBIDDEN_CODE, UPGRADE_NOT_SUPPORTED_CODE};
use strata::config::KEY_VARS;
use strata::model::update::MinorSkip;
use strata::reference::LATEST;

/// The scripts a release carries. The release workflow installs the published tag and runs the
/// help of each one; this is the same check, before a tag exists.
const SHIPPED: [&str; 9] = [
    "pr-comment.sh",
    "merge-gate.sh",
    "verify-report.sh",
    "upstream-report.sh",
    "preflight.sh",
    "palette-key.sh",
    "observer-records.sh",
    "observer-propose.sh",
    "install-strata.sh",
];

#[test]
fn every_script_a_release_carries_prints_its_help_and_exits_0() {
    for name in SHIPPED {
        let o = Command::new("bash")
            .arg(script(&format!("ci/{name}")))
            .arg("--help")
            .output_locked()
            .unwrap();
        assert_eq!(
            o.status.code(),
            Some(0),
            "{name} --help: {}",
            text(&o.stderr)
        );
        let help = text(&o.stdout);
        assert!(
            help.contains(name),
            "{name} --help names the script:\n{help}"
        );
        assert!(
            help.lines().count() >= 5,
            "{name} --help says what it does:\n{help}"
        );
        assert!(
            !help.contains("scripts/pr-comment.sh") && !help.contains("scripts/verify-report.sh"),
            "{name} --help names the path the script lives at now:\n{help}"
        );
    }
}

/// The line of each script that prints its help: the comment block from line 2 to the first line
/// of `set -euo`. A script ships alone and cannot source a function, so each one has this line.
const HELP_LINE: &str = r#"sed -n '2,/^set -euo/{/^#/p}' "$0" | sed 's/^# \{0,1\}//'"#;

#[test]
fn each_script_prints_its_whole_header_as_its_help_from_one_line() {
    for name in SHIPPED {
        let source = repo_file(&format!("scripts/ci/{name}"));
        assert!(
            source.contains(HELP_LINE),
            "{name} prints its help from a line range, or in another form than the others"
        );
        // the header ends at the line before the first `set -euo`, and each line of it is a comment
        let expected: Vec<&str> = source
            .lines()
            .skip(1)
            .take_while(|l| !l.starts_with("set -euo"))
            .map(|l| {
                l.strip_prefix("# ")
                    .or_else(|| l.strip_prefix('#'))
                    .unwrap_or_else(|| panic!("{name}: a line of the header is not a comment: {l}"))
            })
            .collect();
        assert_eq!(
            help_of(name).lines().collect::<Vec<_>>(),
            expected,
            "{name} --help is not its header, line for line"
        );
    }
}

/// The files a team copies, and the reusable workflows they call. They name scripts, options and a
/// release version, and nothing else reads them: a renamed option or a moved script breaks a
/// drop-in silently.
const DROP_INS: [&str; 10] = [
    GITHUB_DROP_IN,
    GITLAB_DROP_IN,
    ".github/workflows/comment.yml",
    ".github/workflows/verify.yml",
    ".github/workflows/upstream.yml",
    ".github/workflows/merge-gate.yml",
    ".github/workflows/preflight.yml",
    ".github/workflows/preflight-comment.yml",
    ".github/workflows/observer-propose.yml",
    ".github/workflows/observer-publish.yml",
];

/// The `--help` of one script that ships.
fn help_of(name: &str) -> String {
    let o = Command::new("bash")
        .arg(script(&format!("ci/{name}")))
        .arg("--help")
        .output_locked()
        .unwrap();
    assert!(o.status.success(), "{name} --help failed");
    text(&o.stdout)
}

/// The words of the usage lines of the help of the script `name`, in order. A usage line is
/// `  scripts/ci/NAME <ref>... [--a] [--b X]`, with the indented lines that continue it.
fn usage_tokens(name: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut in_usage = false;
    for line in help_of(name).lines() {
        let begins = line.starts_with(' ') && line.trim_start().starts_with("scripts/ci/");
        in_usage = begins || (in_usage && line.starts_with(' '));
        if in_usage {
            tokens.extend(line.split_whitespace().map(str::to_string));
        }
    }
    tokens
}

/// The options of the script `name` that take a value. In its usage lines, such an option has a
/// placeholder after it, such as `[--label NAME]` or `--preflight FILE`.
fn options_with_a_value(name: &str) -> BTreeSet<String> {
    usage_tokens(name)
        .windows(2)
        .filter_map(|pair| {
            let flag = pair[0].trim_start_matches('[');
            let takes =
                flag.starts_with("--") && !flag.ends_with(']') && !pair[1].starts_with(['-', '[']);
            takes.then(|| flag.to_string())
        })
        .collect()
}

#[test]
fn the_ci_drop_ins_name_only_scripts_that_ship() {
    for file in DROP_INS {
        for token in repo_file(file).split(|c: char| c.is_whitespace() || c == '"' || c == '\'') {
            let token = token.trim_end_matches(&[',', ';', ')'][..]);
            if !token.ends_with(".sh") {
                continue;
            }
            let name = token.rsplit('/').next().unwrap();
            assert!(
                SHIPPED.contains(&name),
                "{file} names {token}, which no release carries"
            );
            // a path under scripts/ is this repository's copy, and must be where it says
            if let Some(rest) = token.split_once("scripts/").map(|(_, r)| r) {
                let at = script(rest);
                assert!(at.exists(), "{file} names {token}, which is not at {at:?}");
            }
        }
    }
}

#[test]
fn the_ci_drop_ins_pass_only_options_the_scripts_have() {
    let helps: Vec<(&str, String)> = SHIPPED.iter().map(|n| (*n, help_of(n))).collect();
    let known = |flag: &str| helps.iter().any(|(_, h)| whole_word(h, flag, &['-']));
    for file in DROP_INS {
        let body = repo_file(file);
        let mut lines = body.lines().peekable();
        while let Some(line) = lines.next() {
            let Some(name) = SHIPPED.iter().find(|n| line.contains(**n)) else {
                continue;
            };
            // the call, and the lines that continue it: a YAML scalar wraps without a backslash
            let mut block = line.to_string();
            let indent = line.len() - line.trim_start().len();
            while let Some(next) = lines.peek() {
                let deeper = next.len() - next.trim_start().len() > indent;
                // "- " starts a list item; "--label" continues the command above it
                let new_key = next.trim_start().starts_with("- ") || next.trim_end().ends_with(':');
                if !deeper || new_key || next.trim().is_empty() {
                    break;
                }
                block.push(' ');
                block.push_str(lines.next().unwrap());
            }
            for word in block.split(|c: char| c.is_whitespace() || c == '"' || c == '\'') {
                if !word.starts_with("--") || word.len() < 4 {
                    continue;
                }
                let flag = word.trim_end_matches(&[',', ';', ')'][..]);
                assert!(
                    known(flag),
                    "{file} passes {flag} to {name}, and no script that ships has it"
                );
            }
        }
        // a flag the file carries another way: quoted in an environment value, such as
        // '--no-verify', or assigned to a shell variable, such as rollback=--allow-rollback.
        // Line by line, and never a comment, because prose holds apostrophes.
        for line in code_lines(&body) {
            let mut carried: Vec<&str> = line
                .split('\'')
                .skip(1)
                .step_by(2)
                .filter(|q| q.starts_with("--") && !q.contains(' '))
                .collect();
            carried.extend(
                line.split(|c: char| c.is_whitespace() || c == '"' || c == '\'')
                    .filter_map(|w| w.split_once("=--").map(|(_, f)| f))
                    .filter(|f| !f.is_empty())
                    .map(|f| {
                        let end = f
                            .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                            .unwrap_or(f.len());
                        &f[..end]
                    })
                    .map(|f| Box::leak(format!("--{f}").into_boxed_str()) as &str),
            );
            for flag in carried {
                let flag = flag.trim_end_matches(&[';', ',', ')'][..]);
                if flag.len() < 4 {
                    continue;
                }
                assert!(
                    known(flag),
                    "{file} carries {flag}, and no script that ships has it"
                );
            }
        }
    }
}

#[test]
fn the_ci_drop_ins_name_the_version_this_repository_is_at() {
    let version = format!("v{}", version_of("Cargo.toml"));
    for file in DROP_INS {
        for token in repo_file(file).split(|c: char| c.is_whitespace() || c == '"' || c == '\'') {
            let token = token.trim_end_matches(&[',', ';', ')', '`'][..]);
            // the pin of an action of another repository, such as sigstore/cosign-installer@v4.1.2
            if token.contains('@') && !token.starts_with("como-technologies/") {
                continue;
            }
            let named = token.rsplit('@').next().unwrap_or(token);
            let looks_like_a_tag = named.starts_with('v')
                && named.len() > 3
                && named[1..].split('.').count() == 3
                && named[1..]
                    .split('.')
                    .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
            if looks_like_a_tag {
                assert_eq!(
                    named, version,
                    "{file} names {named}, and this repository is at {version}: a release bump \
                     must move every drop-in with it"
                );
            }
        }
    }
}

/// The release workflow installs what it published and runs each script the installer installed.
/// Two files hold the two lists, so they can disagree. The check named
/// `install-strata.sh`, which the installer never installs, shows this: the first release to run
/// the check failed on it. This test holds the two lists together.
#[test]
fn the_release_check_runs_the_scripts_the_installer_installs() {
    let installer = repo_file("scripts/ci/install-strata.sh");
    let release = workflow_text("release.yml");

    // `scripts=(pr-comment.sh merge-gate.sh verify-report.sh)` in the installer. --bin-only empties
    // that list at run time; this is the declaration, which names every script a full install gets.
    let installs: Vec<&str> = installer
        .lines()
        .find(|l| l.trim_start().starts_with("scripts=(") && l.contains(".sh"))
        .expect("the installer names the scripts it installs")
        .trim()
        .trim_start_matches("scripts=(")
        .trim_end_matches(')')
        .split_whitespace()
        .collect();

    // `for s in pr-comment.sh merge-gate.sh verify-report.sh; do` in the release check
    let checks: Vec<&str> = release
        .lines()
        .find(|l| l.trim_start().starts_with("for s in ") && l.contains(".sh"))
        .expect("the release workflow names the scripts it runs")
        .trim()
        .trim_start_matches("for s in ")
        .trim_end_matches("; do")
        .split_whitespace()
        .collect();

    assert!(
        !installs.is_empty() && !checks.is_empty(),
        "the parsing broke"
    );
    assert_eq!(
        checks, installs,
        "the release workflow runs scripts the installer does not install, or misses one it does"
    );
}

// ---- the options of the tools that a pipeline wraps -------------------------------------------

/// Where a tool lists its options.
enum Listed {
    /// A script of `scripts/ci/`: the usage lines of its help.
    Script(&'static str),
    /// A command of strata: the `Options:` of the help that the book prints.
    Command(&'static str),
}

impl Listed {
    /// Each option of the tool, except `--help` and `--version`.
    fn options(&self) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let flag_of = |token: &str| {
            let flag = token.trim_matches(['[', ']', ',', ';']);
            flag.starts_with("--").then(|| flag.to_string())
        };
        match self {
            Listed::Script(name) => {
                found.extend(usage_tokens(name).iter().filter_map(|token| flag_of(token)));
            }
            Listed::Command(name) => {
                let help = repo_file(&output_file(&format!("help-{name}")));
                let mut in_options = false;
                for line in help.lines() {
                    if line.trim_start().starts_with('-') && in_options {
                        // `  -q, --quiet` and `      --format <FORMAT>`: the first long name
                        found.extend(line.split_whitespace().find_map(flag_of));
                    }
                    in_options = line == "Options:" || (in_options && !line.is_empty());
                }
            }
        }
        found.remove("--help");
        found.remove("--version");
        found
    }
}

/// One option that a pipeline sets: the reusable workflow takes it from an input, and the GitLab
/// job from a variable. An empty `input` or `variable` means the wrapper sets the option itself,
/// from the event or from the key, and offers no setting for it.
struct Reach {
    flag: &'static str,
    input: &'static str,
    variable: &'static str,
}

const fn reach(flag: &'static str, input: &'static str, variable: &'static str) -> Reach {
    Reach {
        flag,
        input,
        variable,
    }
}

/// Options that a wrapper does not pass on purpose, with the reason.
struct Left {
    flags: &'static [&'static str],
    why: &'static str,
}

/// The options that choose how a command prints. A gate prints to the log of its job, and its
/// exit status is the verdict.
const PRINTING: Left = Left {
    flags: &[
        "--format",
        "--json",
        "--color",
        "--no-color",
        "--compact",
        "--quiet",
    ],
    why: "the gate prints to the log of the job, and its exit status is the verdict",
};

/// A reusable workflow and the GitLab job that wrap the same tool.
struct Wrapper {
    workflow: &'static str,
    job: &'static str,
    tool: Listed,
    reaches: &'static [Reach],
    left: &'static [Left],
}

const HOST: Left = Left {
    flags: &["--host"],
    why: "the script picks the host from the CI variables",
};

const DRY_RUN: Left = Left {
    flags: &["--dry-run"],
    why: "it touches no host, so a person tries it at a terminal",
};

const WRAPPERS: [Wrapper; 10] = [
    Wrapper {
        workflow: "comment.yml",
        job: "strata-comment",
        tool: Listed::Script("pr-comment.sh"),
        reaches: &[
            reach("--pr", "", ""),
            reach("--repo", "", ""),
            reach("--label", "label", LABEL_VARIABLE),
            reach("--threshold", "threshold", THRESHOLD_VARIABLE),
            reach("--repave", "repave", "STRATA_REPAVE"),
        ],
        left: &[
            HOST,
            DRY_RUN,
            Left {
                flags: &["--preflight"],
                why: "preflight-comment.yml posts the report of a preflight",
            },
        ],
    },
    Wrapper {
        workflow: "preflight-comment.yml",
        // GitLab has no workflow of its own for it: preflight.sh posts the note in the job of the
        // preflight, when STRATA_PREFLIGHT_COMMENT is true
        job: "strata-preflight",
        tool: Listed::Script("pr-comment.sh"),
        reaches: &[
            reach("--pr", "", ""),
            reach("--repo", "", ""),
            reach("--preflight", "", ""),
        ],
        left: &[
            HOST,
            DRY_RUN,
            Left {
                flags: &["--label", "--threshold", "--repave"],
                why: "the preflight comment compares nothing and sets no label",
            },
        ],
    },
    Wrapper {
        workflow: "merge-gate.yml",
        job: "strata-merge-gate",
        tool: Listed::Script("merge-gate.sh"),
        reaches: &[
            reach("--no-verify", "verify", ""),
            reach(
                "--allow-rollback",
                "rollback-label",
                ROLLBACK_LABEL_VARIABLE,
            ),
            reach(
                "--allow-no-digest",
                "allow-no-digest",
                "STRATA_ALLOW_NO_DIGEST",
            ),
        ],
        left: &[
            Left {
                flags: &["--base"],
                why: "the workflow sets GITHUB_BASE_REF from its input base",
            },
            Left {
                flags: &["--remote"],
                why: "the checkout of the job names its remote origin",
            },
        ],
    },
    Wrapper {
        workflow: VERIFY_WORKFLOW,
        job: "strata-verify",
        tool: Listed::Script("verify-report.sh"),
        reaches: &[
            reach("--repo", "", ""),
            reach("--label", "label", DRIFT_LABEL_VARIABLE),
            reach(
                "--allow-no-digest",
                "allow-no-digest",
                "STRATA_ALLOW_NO_DIGEST",
            ),
            reach("--who", "who", "STRATA_WHO"),
        ],
        left: &[HOST, DRY_RUN],
    },
    Wrapper {
        workflow: VERIFY_WORKFLOW,
        job: "strata-version-labels",
        tool: Listed::Command("same-release"),
        reaches: &[
            reach("--labels", "version-labels", "STRATA_VERSION_LABELS"),
            reach("--format", "", ""),
        ],
        left: &[
            Left {
                flags: &["--json", "--color", "--no-color", "--compact", "--quiet"],
                why: "the job writes the markdown report to its log or its summary, and its exit status is the verdict",
            },
            Left {
                flags: &["--allow"],
                why: "a label with two contents fails the night job, and a person reads its reason",
            },
            Left {
                flags: &["--project", "--project-name"],
                why: "the night job searches each project that the key can see",
            },
            SIDES,
        ],
    },
    Wrapper {
        workflow: "upstream.yml",
        job: "strata-upstream",
        tool: Listed::Script("upstream-report.sh"),
        reaches: &[
            reach("--repo", "", ""),
            reach("--label", "label", BEHIND_LABEL_VARIABLE),
            reach("--no-impact", "no-impact", "STRATA_NO_IMPACT"),
            reach("--save", "save", "STRATA_SAVE"),
        ],
        left: &[HOST, DRY_RUN],
    },
    Wrapper {
        workflow: "promote-gate.yml",
        job: "strata-promote-gate",
        tool: Listed::Command("same-release"),
        reaches: &[reach("--allow", "allow", "STRATA_PROMOTE_ALLOW")],
        left: &[
            PRINTING,
            PROJECT,
            SIDES,
            Left {
                flags: &["--labels"],
                why: "the gate compares the records of one promotion, and the night job finds each label",
            },
        ],
    },
    Wrapper {
        workflow: "observer-propose.yml",
        job: "strata-observer-propose",
        tool: Listed::Script("observer-propose.sh"),
        reaches: &[
            reach("--dir", "dir", OBSERVER_DIR_VARIABLE),
            reach("--namespace", "namespace", OBSERVER_NAMESPACE_VARIABLE),
            reach("--base", "base", ""),
            reach("--repo", "", ""),
        ],
        left: &[
            HOST,
            DRY_RUN,
            Left {
                flags: &["--branch"],
                why: "one branch for each repository, so that a later run updates the open request",
            },
        ],
    },
    Wrapper {
        workflow: "observer-publish.yml",
        job: "strata-observer-publish",
        tool: Listed::Script("observer-records.sh"),
        reaches: &[
            reach("--revision", "", ""),
            reach("--namespace", "namespace", OBSERVER_NAMESPACE_VARIABLE),
        ],
        left: &[
            Left {
                flags: &["--first-seen"],
                why: "the seed of the chart writes the first-seen records, and the publish writes the approved ones",
            },
            Left {
                flags: &["--set"],
                why: "the job publishes the records of one cluster, and a set of clusters keys its records by uid with the script itself",
            },
        ],
    },
    Wrapper {
        workflow: "retire-gate.yml",
        job: "strata-retire-gate",
        tool: Listed::Command("consumers"),
        reaches: &[],
        left: &[
            PRINTING,
            PROJECT,
            Left {
                flags: &["--list-only"],
                why: "the gate reads each cluster, because the list of Palette can omit a consumer",
            },
        ],
    },
];

/// The options of a tool that a wrapper neither sets nor omits on purpose. Also the options that
/// the wrapper names and the tool does not have.
fn unaccounted(options: &BTreeSet<String>, reaches: &[Reach], left: &[Left]) -> Vec<String> {
    let named: BTreeSet<&str> = reaches
        .iter()
        .map(|r| r.flag)
        .chain(left.iter().flat_map(|l| l.flags.iter().copied()))
        .collect();
    let mut wrong: Vec<String> = options
        .iter()
        .filter(|o| !named.contains(o.as_str()))
        .map(|o| format!("{o} is an option of the tool, and nothing says what the wrapper does"))
        .collect();
    wrong.extend(
        named
            .iter()
            .filter(|n| !options.contains(**n))
            .map(|n| format!("{n} is not an option of the tool")),
    );
    wrong.extend(
        left.iter()
            .filter(|l| l.why.is_empty())
            .map(|l| format!("{:?} is omitted with no reason", l.flags)),
    );
    wrong
}

/// What a workflow runs: the commands and the values of the environment of each step, without
/// the comments.
fn executed_by(workflow: &serde_yaml::Value) -> String {
    let mut text = String::new();
    let mut keep = |value: &str| {
        for line in code_lines(value) {
            text.push_str(line);
            text.push('\n');
        }
    };
    for step in steps(workflow) {
        step["run"].as_str().into_iter().for_each(&mut keep);
        for value in step["env"]
            .as_mapping()
            .into_iter()
            .flat_map(|e| e.values())
        {
            value.as_str().into_iter().for_each(&mut keep);
        }
    }
    text
}

/// The lines of one job of the GitLab drop-in, without the comments.
fn gitlab_job_text(gitlab: &str, job: &str) -> String {
    let head = format!("{job}:");
    let job_lines: Vec<&str> = gitlab
        .lines()
        .skip_while(|l| *l != head)
        .skip(1)
        .take_while(|l| l.is_empty() || l.starts_with(' '))
        .collect();
    without_comments(&job_lines.join("\n"))
}

/// Whether `text` reads the variable, as `$NAME` or `${NAME`, and not a longer name.
fn reads_variable(text: &str, name: &str) -> bool {
    [format!("${name}"), format!("${{{name}")]
        .iter()
        .any(|read| whole_word(text, read, &['_']))
}

#[test]
fn a_flag_or_a_variable_is_not_found_in_a_longer_word_that_starts_with_it() {
    assert!(whole_word("run --tier 3", "--tier", &['-']));
    assert!(whole_word("run --tier", "--tier", &['-']));
    assert!(!whole_word("run --tier-high 3", "--tier", &['-']));
    assert!(!whole_word("run --tiers 3", "--tier", &['-']));
    // the first place is a longer word, and the second place is the word
    assert!(whole_word("--tier-high --tier=3", "--tier", &['-']));

    assert!(reads_variable("echo $NAME-x", "NAME"));
    assert!(reads_variable("echo ${NAME:-}", "NAME"));
    assert!(!reads_variable("echo $NAME_2", "NAME"));
    assert!(!reads_variable("echo ${NAME_2:-}", "NAME"));
    assert!(!reads_variable("echo $NAMES", "NAME"));
}

/// Each reusable workflow takes each option of its script, or of its command, from an input, sets
/// it itself, or omits it with a reason. A new option of the script fails this test until a
/// person decides which one it is.
#[test]
fn each_reusable_workflow_names_each_option_of_its_script() {
    for w in &WRAPPERS {
        let name = w.workflow;
        let wrong = unaccounted(&w.tool.options(), w.reaches, w.left);
        assert!(wrong.is_empty(), "{name}: {wrong:#?}");

        let workflow = workflow(name);
        let inputs = workflow["on"]["workflow_call"]["inputs"]
            .as_mapping()
            .unwrap_or_else(|| panic!("{name} has no inputs"));
        let executed = executed_by(&workflow);
        for r in w.reaches {
            assert!(
                whole_word(&executed, r.flag, &['-']),
                "{name} never passes {} to the tool",
                r.flag
            );
            assert!(
                r.input.is_empty() || inputs.contains_key(r.input),
                "{name} has no input {} for {}",
                r.input,
                r.flag
            );
        }
    }
}

/// The GitLab job reads the variable that takes the place of each input, and passes the option.
#[test]
fn each_gitlab_job_sets_the_options_that_its_reusable_workflow_sets() {
    let gitlab = repo_file(GITLAB_DROP_IN);
    for w in &WRAPPERS {
        let job = gitlab_job_text(&gitlab, w.job);
        assert!(!job.is_empty(), "the drop-in has no job {}", w.job);
        for r in w.reaches.iter().filter(|r| !r.variable.is_empty()) {
            assert!(
                reads_variable(&job, r.variable),
                "{} never reads {} for {}",
                w.job,
                r.variable,
                r.flag
            );
            assert!(
                whole_word(&job, r.flag, &['-']),
                "{} never passes {}",
                w.job,
                r.flag
            );
            assert!(
                gitlab.contains(&format!("\n  {}:", r.variable)),
                "the drop-in gives {} no default",
                r.variable
            );
        }
    }
}

/// The promotion gate reads a ref such as `name@version` in a project, as the retire gate does.
#[test]
fn the_promote_gate_takes_the_project_of_a_ref_as_the_retire_gate_does() {
    let promote = workflow_text("promote-gate.yml");
    let retire = workflow_text("retire-gate.yml");
    assert!(promote.contains("PALETTE_PROJECT: ${{ inputs.project }}"));
    assert!(retire.contains("PALETTE_PROJECT: ${{ inputs.project }}"));
    assert!(promote.contains("PALETTE_PROJECT_UID: ${{ secrets.palette-project-uid }}"));
    let call = &workflow("promote-gate.yml")["on"]["workflow_call"];
    assert!(call["inputs"]["project"].is_mapping());
    assert!(call["secrets"]["palette-project-uid"].is_mapping());
}

/// A script passes to its command the options that a pipeline sets. Only the script does this:
/// the workflow and the job call the script.
struct Passes {
    script: &'static str,
    command: &'static str,
    passed: &'static [Reach],
    left: &'static [Left],
}

const PROJECT: Left = Left {
    flags: &["--project", "--project-name"],
    why: "the project comes from PALETTE_PROJECT_UID or PALETTE_PROJECT",
};

const SIDES: Left = Left {
    flags: &[
        "--project-a",
        "--project-name-a",
        "--project-b",
        "--project-name-b",
    ],
    why: "a record names its project, so a gate over two projects reads a record of each",
};

const FORMATS: Left = Left {
    flags: &["--json", "--color", "--no-color", "--compact"],
    why: "the script asks for the format that it reads",
};

const FULL: Left = Left {
    flags: &["--full"],
    why: "the report names the drift, and the text of the diff is for a person at a terminal",
};

/// The options of `strata preflight` that a pipeline sets. `preflight.sh` reads the variable of
/// each one and passes the option. The reusable workflow sets the variable from the input, and the
/// GitLab drop-in gives the variable a default. An empty input or variable means that the script
/// sets the option itself.
const PREFLIGHT: [Reach; 18] = [
    reach("--cloud", "cloud", "STRATA_PREFLIGHT_CLOUD"),
    reach("--release", "release", "STRATA_PREFLIGHT_RELEASE"),
    reach("--records", "records", "STRATA_PREFLIGHT_RECORDS"),
    reach("--probes", "probes", "STRATA_PREFLIGHT_PROBES"),
    reach("--tier", "tier", "STRATA_PREFLIGHT_TIER"),
    reach("--rule", "rule", "STRATA_PREFLIGHT_RULE"),
    reach("--strict", "strict", "STRATA_PREFLIGHT_STRICT"),
    reach("--ready", "ready", "STRATA_PREFLIGHT_READY"),
    reach("--no-exec", "no-exec", "STRATA_PREFLIGHT_NO_EXEC"),
    reach("--verbose", "verbose", "STRATA_PREFLIGHT_VERBOSE"),
    reach("--watch", "watch", "STRATA_PREFLIGHT_WATCH"),
    reach("--every", "every", "STRATA_PREFLIGHT_EVERY"),
    reach("--limit", "limit", "STRATA_PREFLIGHT_LIMIT"),
    reach("--out", "out", PREFLIGHT_OUT_VARIABLE),
    reach("--world", "world", "STRATA_PREFLIGHT_WORLD"),
    // set by the script: the markdown goes to standard output and to the directory of --out.
    // A run with no key reads nothing from Palette
    reach("--format", "", ""),
    reach("--quiet", "", ""),
    reach("--offline", "", ""),
];

/// The two arguments of `strata preflight`, as the input of the workflow and the variable that
/// `preflight.sh` reads.
const PREFLIGHT_ARGUMENTS: [(&str, &str); 2] = [
    ("source", "STRATA_PREFLIGHT_SOURCE"),
    ("change", "STRATA_PREFLIGHT_CHANGE"),
];

const PASSES: [Passes; 4] = [
    Passes {
        script: "verify-report.sh",
        command: "verify",
        passed: &[
            reach("--allow-no-digest", "", ""),
            reach("--who", "", ""),
            reach("--summary", "", ""),
            reach("--format", "", ""),
            reach("--quiet", "", ""),
        ],
        left: &[PROJECT, FORMATS, FULL],
    },
    Passes {
        script: "merge-gate.sh",
        command: "verify",
        passed: &[
            reach("--allow-no-digest", "", ""),
            reach("--summary", "", ""),
            reach("--json", "", ""),
            reach("--quiet", "", ""),
        ],
        left: &[
            PROJECT,
            FULL,
            Left {
                flags: &["--who"],
                why: "the gate stops the merge, and the drift issue names who",
            },
            Left {
                flags: &["--format", "--color", "--no-color", "--compact"],
                why: "the gate reads the status and the summary",
            },
        ],
    },
    Passes {
        script: "upstream-report.sh",
        command: "behind",
        passed: &[
            reach("--no-impact", "", ""),
            reach("--since", "", ""),
            reach("--format", "", ""),
            reach("--quiet", "", ""),
        ],
        left: &[
            FORMATS,
            PROJECT,
            Left {
                flags: &["--pin"],
                why: "the report covers each pin, and this option limits the run to one pack",
            },
            Left {
                flags: &["--pre-release"],
                why: "an issue opens for a final version, and a pipeline would open one for each build",
            },
            Left {
                flags: &["--behind-only"],
                why: "the script reads the JSON, and the JSON keeps each pin",
            },
        ],
    },
    Passes {
        script: "preflight.sh",
        command: "preflight",
        passed: &PREFLIGHT,
        left: &[
            Left {
                flags: &["--rules", "--promotion", "--ledger", "--schema"],
                why: "a mode that checks no cluster",
            },
            Left {
                flags: &["--json", "--compact", "--color", "--no-color"],
                why: "the script fixes the markdown report",
            },
        ],
    },
];

/// Each option of `strata verify`, `strata behind`, and `strata preflight` reaches the script that
/// wraps it, or the script omits it with a reason.
#[test]
fn each_script_passes_the_options_of_its_command_or_omits_them_on_purpose() {
    for p in &PASSES {
        let options = Listed::Command(p.command).options();
        let wrong = unaccounted(&options, p.passed, p.left);
        assert!(
            wrong.is_empty(),
            "{} for {}: {wrong:#?}",
            p.script,
            p.command
        );
        let code = code_of(&format!("scripts/ci/{}", p.script));
        for r in p.passed {
            assert!(
                whole_word(&code, r.flag, &['-']),
                "{} never passes {} to {}",
                p.script,
                r.flag,
                p.command
            );
        }
    }
}

/// The reusable workflow and the GitLab job build no option of `strata preflight`. They give each
/// input to `preflight.sh` as a variable. The script builds the list in one place.
#[test]
fn the_preflight_workflow_and_the_gitlab_job_give_each_input_to_the_script_as_a_variable() {
    let script = code_of("scripts/ci/preflight.sh");
    let gitlab = repo_file(GITLAB_DROP_IN);
    let job = gitlab_job_text(&gitlab, "strata-preflight");
    let workflow = workflow("preflight.yml");
    let inputs = workflow["on"]["workflow_call"]["inputs"]
        .as_mapping()
        .unwrap();
    let executed = executed_by(&workflow);
    let step = workflow["jobs"]["preflight"]["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("scripts/ci/preflight.sh"))
        })
        .expect("the workflow runs preflight.sh");
    assert!(
        job.contains("preflight.sh"),
        "the job never runs the script"
    );

    let variables = PREFLIGHT
        .iter()
        .filter(|r| !r.variable.is_empty())
        .map(|r| (r.input, r.variable))
        .chain(PREFLIGHT_ARGUMENTS);
    for (input, variable) in variables {
        assert!(
            reads_variable(&script, variable),
            "preflight.sh never reads {variable}"
        );
        assert!(
            inputs.contains_key(input),
            "preflight.yml has no input {input} for {variable}"
        );
        assert_eq!(
            step["env"][variable].as_str(),
            Some(input_expression(input).as_str()),
            "the step does not set {variable} from the input {input}"
        );
        assert!(
            gitlab.contains(&format!("\n  {variable}:")),
            "the drop-in gives {variable} no default"
        );
    }

    // the comment is for GitLab: a caller of preflight.yml calls preflight-comment.yml
    assert!(reads_variable(&script, "STRATA_PREFLIGHT_COMMENT"));
    assert!(whole_word(&script, "--preflight", &['-']));
    assert!(gitlab.contains("\n  STRATA_PREFLIGHT_COMMENT:"));

    // neither of the two names an option of the command, except the one that the job chooses
    for r in &PREFLIGHT {
        assert!(
            !whole_word(&executed, r.flag, &['-']),
            "preflight.yml passes {} itself",
            r.flag
        );
        assert!(
            r.flag == "--offline" || !whole_word(&job, r.flag, &['-']),
            "the GitLab job passes {} itself",
            r.flag
        );
    }
}

/// The key of the project is set for the other jobs, so the static tier reads nothing from
/// Palette unless the job watches a build. The job runs its script lines with the variables that
/// the drop-in sets, and `preflight.sh` is a stand-in that logs its arguments.
#[test]
fn the_gitlab_preflight_job_gives_the_script_offline_for_the_static_tier_without_a_watch() {
    let gitlab = gitlab_drop_in();
    let lines = strings(&gitlab["strata-preflight"]["script"]);
    let run = |tier: &str, watch: &str| -> String {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".strata")).unwrap();
        executable(
            &dir.path().join(".strata/preflight.sh"),
            "#!/usr/bin/env bash\necho \"preflight.sh $*\" >> calls.log\n",
        );
        let o = Command::new("bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c"])
            .arg(lines.join("\n"))
            .current_dir(dir.path())
            .env("STRATA_PREFLIGHT_TIER", tier)
            .env("STRATA_PREFLIGHT_WATCH", watch)
            .output_locked()
            .unwrap();
        assert!(o.status.success(), "{}", text(&o.stderr));
        std::fs::read_to_string(dir.path().join("calls.log"))
            .unwrap()
            .trim()
            .to_string()
    };
    assert_eq!(run("static", "false"), "preflight.sh --offline");
    assert_eq!(run("static", "true"), "preflight.sh");
    assert_eq!(run("", "false"), "preflight.sh");
    assert_eq!(run("palette", "false"), "preflight.sh");
}

/// True for a character of the name of a shell variable: a letter or a digit of ASCII, or `_`.
/// Bash and the GitLab runner read no other character in a name, so a letter such as `é` ends it.
/// `name_char` of the tests also takes a letter that is not ASCII, as a name of Rust or Go does.
fn shell_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The names of the variables that a path of the GitLab file reads, as `$NAME` or `${NAME}`.
fn variables_in(path: &str) -> Vec<&str> {
    path.split('$')
        .skip(1)
        .map(|rest| rest.trim_start_matches('{'))
        .map(|rest| rest.split(|c: char| !shell_name_char(c)))
        .filter_map(|mut name| name.next())
        .filter(|name| !name.is_empty())
        .collect()
}

#[test]
fn a_variable_in_a_path_is_found_with_or_without_braces() {
    assert_eq!(variables_in("$STRATA_SAVE"), ["STRATA_SAVE"]);
    assert_eq!(variables_in("${OUT}/$NAME.json"), ["OUT", "NAME"]);
    assert!(variables_in("preflight/").is_empty());
}

/// A name of a shell variable holds the letters and the digits of ASCII and `_` alone. So a letter
/// that is not ASCII ends the name, as it does in bash. A name that starts with such a letter is no
/// name.
#[test]
fn a_variable_in_a_path_ends_at_a_letter_that_is_not_ascii() {
    assert_eq!(variables_in("$OUTé/report.json"), ["OUT"]);
    assert_eq!(variables_in("${SAVE_2}ü/$Ωx"), ["SAVE_2"]);
}

/// A path of `artifacts` that a variable names is empty when the variable is empty. A GitLab
/// runner then gets an empty path on each run, and it is not sure that this is safe. So a job
/// with such a path has one of two things. In the first, the drop-in gives the variable a value
/// that is not empty. In the second, each rule of the job selects the job only when the variable
/// is set.
#[test]
fn no_gitlab_job_keeps_an_artifact_at_the_path_that_an_empty_variable_names() {
    let gitlab = gitlab_drop_in();
    let mut paths = 0;
    for (job, body) in gitlab.as_mapping().unwrap() {
        let job = job.as_str().unwrap();
        for path in body["artifacts"]["paths"]
            .as_sequence()
            .into_iter()
            .flatten()
            .map(|p| p.as_str().unwrap())
        {
            paths += 1;
            assert!(
                !path.is_empty(),
                "{job} keeps an artifact with an empty path"
            );
            for name in variables_in(path) {
                let default = gitlab["variables"][name].as_str().unwrap_or("");
                let selected_by_it = body["rules"].as_sequence().is_some_and(|rules| {
                    !rules.is_empty()
                        && rules.iter().all(|rule| {
                            rule["when"].as_str() != Some("never")
                                && reads_variable(rule["if"].as_str().unwrap_or(""), name)
                        })
                });
                assert!(
                    !default.is_empty() || selected_by_it,
                    "{job} keeps the path {path}, and {name} is empty by default"
                );
            }
        }
    }
    assert!(
        paths >= 2,
        "the drop-in keeps the artifact of two jobs at least"
    );
}

/// The upstream job has two forms. The job without an artifact runs when `STRATA_SAVE` is empty,
/// which is the default. The job with the artifact runs when `STRATA_SAVE` names a file, and it
/// is the same job otherwise.
#[test]
fn the_gitlab_job_of_the_upstream_report_keeps_an_artifact_only_when_it_saves_a_file() {
    let gitlab = gitlab_drop_in();
    assert_eq!(
        gitlab_drop_in_variable(&gitlab, "STRATA_SAVE"),
        "",
        "the default saves no file"
    );
    let plain = &gitlab["strata-upstream"];
    let saving = &gitlab["strata-upstream-save"];
    assert!(
        plain["artifacts"].is_null(),
        "the job that saves nothing keeps no artifact"
    );
    assert_eq!(
        saving["artifacts"]["paths"][0].as_str(),
        Some("$STRATA_SAVE")
    );
    assert_eq!(saving["extends"].as_str(), Some("strata-upstream"));
    assert!(
        saving["script"].is_null(),
        "the job that saves has the script of the other job, and no copy of it"
    );

    // the job that saves nothing does not run when the variable has a value, and runs otherwise
    let first = &plain["rules"][0];
    assert_eq!(first["if"].as_str(), Some("$STRATA_SAVE"));
    assert_eq!(first["when"].as_str(), Some("never"));
    assert!(
        plain["rules"][1]["if"]
            .as_str()
            .is_some_and(|rule| rule.contains(r#"$CI_PIPELINE_SOURCE == "schedule""#))
    );
    let rule = saving["rules"][0]["if"].as_str().unwrap();
    assert!(
        rule.contains(r#"$CI_PIPELINE_SOURCE == "schedule""#)
            && reads_variable(rule, "STRATA_SAVE"),
        "{rule}"
    );
    assert_eq!(saving["rules"].as_sequence().unwrap().len(), 1);
}

// ---- pr-comment.sh ---------------------------------------------------------------------------

/// A `gh` that records every invocation and saves any comment body that the script gives it. It
/// answers the two listings that the script reads from files that the test controls.
const FAKE_GH: &str = r#"#!/usr/bin/env bash
set -euo pipefail
args="$*"
echo "$args" >> "$FAKE_GH_LOG"
prev=""
for a in "$@"; do
  case "$a" in body=@*) cp "${a#body=@}" "$FAKE_GH_SAVED_BODY" ;; esac
  [ "$prev" = "--body-file" ] && cp "$a" "$FAKE_GH_SAVED_BODY"
  prev="$a"
done
case "$args" in
  *"-X PATCH"*) ;;
  "label create"*) ;;
  "label list"*) if [ -n "${FAKE_GH_REPO_LABELS:-}" ]; then cat "$FAKE_GH_REPO_LABELS"; else echo "[]"; fi ;;
  *"/comments"*) if [ -n "${FAKE_GH_COMMENTS:-}" ]; then cat "$FAKE_GH_COMMENTS"; else echo "[]"; fi ;;
  "pr view"*"--json labels"*) if [ -n "${FAKE_GH_LABELS:-}" ]; then cat "$FAKE_GH_LABELS"; else echo '{"labels":[]}'; fi ;;
  "pr view"*"--json number"*) echo '{"number":7}' ;;
  "repo view"*) echo '{"nameWithOwner":"o/r"}' ;;
esac
"#;

/// A `strata` that logs every call and answers `snapshot <ref> -o <file>` with a canned snapshot.
/// A live ref needs no Palette. Everything else goes to the real binary.
///
/// A `compare` of a file and a live cluster ref answers with the cluster side alone. Its `ref` is
/// `FAKE_CLUSTER_SIDE`, the ref that the comparison reads.
///
/// `compare --repave` is the one question that needs Palette. The real binary decides which pair
/// the question applies to, and it does so before any request. The stand-in asks it with a Palette
/// that nothing listens at, and passes on its refusal of the pair as strata prints it. For any
/// other pair, the stand-in runs the real comparison without the option, and adds the answer.
/// `FAKE_REPAVE_JSON` gives the `paletteRepave` of the report, and `FAKE_REPAVE_TEXT` gives the
/// `Palette:` line of the markdown. When `FAKE_REPAVE_FAIL` is set, it exits 2 as strata does when
/// Palette gives no answer.
const FAKE_STRATA: &str = r#"#!/usr/bin/env bash
set -euo pipefail
echo "$*" >> "$FAKE_STRATA_LOG"
if [ "$1" = snapshot ]; then
  cp "$FAKE_STRATA_SNAPSHOT" "$4"
  exit 0
fi
if [ "$1" = compare ] && [[ $3 == cluster:* ]]; then
  echo "{\"b\":{\"ref\":\"$FAKE_CLUSTER_SIDE\"}}"
  exit 1
fi
if [ "$1" = compare ] && [[ " $* " == *" --repave "* ]]; then
  if [ -n "${FAKE_REPAVE_FAIL:-}" ]; then echo "strata: error: Palette gave no answer" >&2; exit 2; fi
  refusal=$(PALETTE_API_KEY=k PALETTE_API=http://127.0.0.1:9 STRATA_RETRIES=0 \
    "$REAL_STRATA" compare "$2" "$3" --repave 2>&1 >/dev/null | grep '^strata: error: --repave needs' || true)
  if [ -n "$refusal" ]; then echo "$refusal" >&2; exit 2; fi
  args=()
  for a in "$@"; do [ "$a" = --repave ] || args+=("$a"); done
  code=0
  out=$("$REAL_STRATA" "${args[@]}") || code=$?
  if [[ " $* " == *" --format json "* ]]; then
    jq -c --argjson r "$FAKE_REPAVE_JSON" '. + {paletteRepave: $r}' <<<"$out"
  else
    printf '%s\n\n**Palette:** %s\n' "$out" "$FAKE_REPAVE_TEXT"
  fi
  exit "$code"
fi
exec "$REAL_STRATA" "$@"
"#;

/// A `curl` for the GitLab REST API. It logs each call as "METHOD /path field field". It keeps
/// each body file that it receives as body-<n>.md, in call order. It answers a GET from a
/// gl-*.json file under `FAKE_GL` when the test wrote one. It numbers a new issue from 41 up, and
/// gives a new merge request the number 5. It
/// prints the status code `FAKE_GL_STATUS` (200 by default) the way `-w '%{http_code}'` does.
const FAKE_GL_CURL: &str = r#"#!/usr/bin/env bash
set -euo pipefail
out=/dev/null; method=GET; url=""; data=()
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    -X) method=$2; shift 2 ;;
    -H|-w) shift 2 ;;
    --data-urlencode) data+=("$2"); shift 2 ;;
    -*) shift ;;
    *) url=$1; shift ;;
  esac
done
path=${url#*/api/v4}
echo "$method $path ${data[*]-}" >> "$FAKE_GL/curl.log"
n=$(wc -l < "$FAKE_GL/curl.log")
for d in "${data[@]-}"; do
  f=${d#*@}
  case "$d" in *@*) [ -f "$f" ] && cp "$f" "$FAKE_GL/body-$n.md" ;; esac
done
answer='{}'
from() { [ -f "$FAKE_GL/$1" ] && answer=$(cat "$FAKE_GL/$1") || answer=$2; }
case "$method $path" in
  "GET "*"/notes"*) from gl-notes.json "[]" ;;
  "GET "*"/merge_requests?"*) from gl-mrs.json "[]" ;;
  "POST /projects/"*"/merge_requests") answer='{"iid":5,"web_url":"https://gitlab.example/o/r/-/merge_requests/5"}' ;;
  "GET "*"/merge_requests/"*) from gl-mr.json '{"labels":[]}' ;;
  "GET "*"/labels"*) from gl-labels.json "[]" ;;
  "GET "*"/issues"*) from gl-issues.json "[]" ;;
  "POST /projects/"*"/issues") c=$(cat "$FAKE_GL/created" 2>/dev/null || echo 40); c=$((c + 1))
                                echo "$c" > "$FAKE_GL/created"; answer="{\"iid\":$c}" ;;
esac
printf '%s' "$answer" > "$out"
printf '%s' "${FAKE_GL_STATUS:-200}"
"#;

/// The variables of a GitLab job, as the scripts read them.
///
/// The stand-in curl answers from the directory `gl`; the project, the API, and the token are
/// fixed.
fn gitlab_job(gl: &str) -> Vec<(&str, &str)> {
    vec![
        ("FAKE_GL", gl),
        ("GITLAB_CI", "true"),
        ("CI_PROJECT_ID", "42"),
        ("CI_API_V4_URL", "https://gitlab.example/api/v4"),
        ("GITLAB_TOKEN", "a-token"),
    ]
}

struct Host {
    _dir: tempfile::TempDir,
    bin: PathBuf,
    log: PathBuf,
    body: PathBuf,
    comments: PathBuf,
    labels: PathBuf,
    repo_labels: PathBuf,
    gl: PathBuf,
    home: PathBuf,
    a: String,
    a2: String,
    b: String,
    not_a_record: String,
}

/// Snapshot files for fixtures a, a2 and b, plus the fake `gh` on its own bin directory.
fn host() -> Host {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("raw");
    common::make_fixtures(&raw);
    let snap = |name: &str| -> String {
        let out = dir.path().join(format!("{name}.json"));
        snapshot_from_raw(&raw, name, &out);
        out.to_str().unwrap().to_string()
    };
    let bin = fake_bin(
        dir.path(),
        &[
            ("gh", FAKE_GH),
            ("fake-strata", FAKE_STRATA),
            ("curl", FAKE_GL_CURL),
        ],
    );
    Host {
        a: snap("a"),
        a2: snap("a2"),
        b: snap("b"),
        not_a_record: raw.join("a/profile.json").display().to_string(),
        bin,
        log: dir.path().join("gh.log"),
        body: dir.path().join("saved-body.md"),
        comments: dir.path().join("comments.json"),
        labels: dir.path().join("labels.json"),
        repo_labels: dir.path().join("repo-labels.json"),
        gl: {
            let g = dir.path().join("gitlab");
            std::fs::create_dir(&g).unwrap();
            g
        },
        home: {
            let h = dir.path().join("home");
            std::fs::create_dir(&h).unwrap();
            h
        },
        _dir: dir,
    }
}

impl Host {
    fn run(&self, args: &[&str]) -> Output {
        self.run_with(args, &[])
    }

    fn run_with(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        // an empty log means no call, and `lines_of` stops the test when the log is gone
        std::fs::write(&self.log, "").unwrap();
        let _ = std::fs::remove_file(&self.body);
        let mut c = Command::new("bash");
        c.arg(script("ci/pr-comment.sh"))
            .args(args)
            .env("PATH", path_with(&self.bin))
            .env("STRATA_QUIET", "1")
            .env("FAKE_GH_LOG", &self.log)
            .env("FAKE_GH_SAVED_BODY", &self.body)
            .env("HOME", &self.home)
            .env_remove("GITHUB_REPOSITORY")
            .env_remove("PALETTE_API_KEY")
            .env_remove("SPECTROCLOUD_APIKEY");
        // the script runs the binary of the tests, or a stand-in that runs it as REAL_STRATA
        give_strata(&mut c, "STRATA_BIN");
        give_strata(&mut c, "REAL_STRATA");
        if self.repo_labels.exists() {
            c.env("FAKE_GH_REPO_LABELS", &self.repo_labels);
        }
        for (k, v) in envs {
            c.env(k, v);
        }
        if self.comments.exists() {
            c.env("FAKE_GH_COMMENTS", &self.comments);
        }
        if self.labels.exists() {
            c.env("FAKE_GH_LABELS", &self.labels);
        }
        c.output_locked().unwrap()
    }

    fn calls(&self) -> Vec<String> {
        lines_of(&self.log)
    }

    fn saved_body(&self) -> String {
        std::fs::read_to_string(&self.body).expect("gh was handed a comment body")
    }

    /// Run the script the way a GitLab job does: the CI variables, and no --host.
    fn run_gitlab(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        for f in ["body-1.md", "body-2.md", "body-3.md"] {
            let _ = std::fs::remove_file(self.gl.join(f));
        }
        std::fs::write(self.gl.join("curl.log"), "").unwrap();
        let gl = self.gl.display().to_string();
        let mut all = gitlab_job(&gl);
        all.push(("CI_MERGE_REQUEST_IID", "7"));
        all.extend_from_slice(envs);
        self.run_with(args, &all)
    }

    fn put_gl(&self, name: &str, body: &str) {
        std::fs::write(self.gl.join(name), body).unwrap();
    }

    fn gl_calls(&self) -> Vec<String> {
        lines_of(&self.gl.join("curl.log"))
    }

    /// The body file handed to curl on the call with this 1-based number.
    fn gl_handed(&self, call: usize) -> String {
        handed_in(&self.gl, "body", call)
    }
}

#[test]
fn pr_comment_posts_one_marked_comment_and_adds_the_label_at_the_threshold() {
    let h = host();
    let o = h.run(&[&h.a, &h.b, "--pr", "7", "--repo", "o/r"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let calls = h.calls();
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("pr comment 7 --repo o/r --body-file ")),
        "{calls:?}"
    );
    assert!(!calls.iter().any(|c| c.contains("PATCH")), "{calls:?}");
    let body = h.saved_body();
    assert!(
        body.starts_with("<!-- strata -->\n"),
        "marker first so the comment can be found again:\n{body}"
    );
    assert!(
        body.contains("### lab-profile@1.2.0 → lab-profile@1.3.0"),
        "{body}"
    );
    assert!(body.contains("| `~` | k8s | `kubernetes` |"), "{body}");
    let create = calls
        .iter()
        .position(|c| c.starts_with("label create repave --repo o/r"))
        .expect("a label the repository lacks is created, since gh cannot add an unknown label");
    let add = calls
        .iter()
        .position(|c| c == "pr edit 7 --repo o/r --add-label repave")
        .expect("repave reaches the default threshold");
    assert!(create < add, "{calls:?}");
    assert!(
        text(&o.stderr).contains("max impact: repave"),
        "{}",
        text(&o.stderr)
    );

    // a repository that already has the label gets no create
    std::fs::write(&h.repo_labels, r#"[{"name": "bug"}, {"name": "repave"}]"#).unwrap();
    let o = h.run(&[&h.a, &h.b, "--pr", "7", "--repo", "o/r"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        !h.calls().iter().any(|c| c.starts_with("label create")),
        "{:?}",
        h.calls()
    );
    assert!(
        h.calls()
            .contains(&"pr edit 7 --repo o/r --add-label repave".to_string())
    );
}

#[test]
fn pr_comment_updates_the_existing_marked_comment_instead_of_adding_one() {
    let h = host();
    std::fs::write(
        &h.comments,
        r#"[{"id": 9, "body": "unrelated"}, {"id": 123, "body": "<!-- strata -->\nold report"}]"#,
    )
    .unwrap();
    let o = h.run(&[&h.a, &h.b, "--pr", "7", "--repo", "o/r"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let calls = h.calls();
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("api -X PATCH repos/o/r/issues/comments/123 -F body=@")),
        "{calls:?}"
    );
    assert!(
        !calls.iter().any(|c| c.starts_with("pr comment")),
        "{calls:?}"
    );
    assert!(h.saved_body().starts_with("<!-- strata -->\n"));
}

#[test]
fn pr_comment_reads_a_comment_with_no_text_as_one_that_is_not_its_own() {
    let h = host();
    std::fs::write(
        &h.comments,
        r#"[{"id": 9, "body": null}, {"id": 123, "body": "<!-- strata -->\nold report"}]"#,
    )
    .unwrap();
    let o = h.run(&[&h.a, &h.b, "--pr", "7", "--repo", "o/r"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        h.calls()
            .iter()
            .any(|c| c.starts_with("api -X PATCH repos/o/r/issues/comments/123 -F body=@")),
        "{:?}",
        h.calls()
    );
}

#[test]
fn pr_comment_removes_the_label_below_the_threshold_and_touches_nothing_when_already_right() {
    let h = host();
    std::fs::write(
        &h.labels,
        r#"{"labels": [{"name": "repave"}, {"name": "other"}]}"#,
    )
    .unwrap();
    let o = h.run(&[&h.a, &h.a2, "--pr", "7", "--repo", "o/r"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let calls = h.calls();
    assert!(
        calls.contains(&"pr edit 7 --repo o/r --remove-label repave".to_string()),
        "identical profiles are below the threshold: {calls:?}"
    );
    assert!(h.saved_body().contains("IDENTICAL"));

    std::fs::remove_file(&h.labels).unwrap();
    let o = h.run(&[&h.a, &h.a2, "--pr", "7", "--repo", "o/r"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        !h.calls().iter().any(|c| c.starts_with("pr edit")),
        "no label change when the label is already absent: {:?}",
        h.calls()
    );

    // a lower threshold and another label name
    let o = h.run(&[
        &h.a,
        &h.b,
        "--pr",
        "7",
        "--repo",
        "o/r",
        "--label",
        "needs-window",
        "--threshold",
        "in-place",
    ]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        h.calls()
            .contains(&"pr edit 7 --repo o/r --add-label needs-window".to_string())
    );
}

#[test]
fn pr_comment_dry_run_prints_the_comment_and_calls_no_host() {
    let h = host();
    let o = h.run(&[&h.a, &h.b, "--dry-run"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).starts_with("<!-- strata -->\n"),
        "{}",
        text(&o.stdout)
    );
    assert!(
        text(&o.stderr).contains("a run with no --dry-run adds label repave"),
        "{}",
        text(&o.stderr)
    );
    // the note says what a run with no --dry-run does, in ASD-STE100 (#879)
    assert!(!text(&o.stderr).contains("would"), "{}", text(&o.stderr));
    assert!(h.calls().is_empty(), "{:?}", h.calls());
}

#[test]
fn pr_comment_fails_before_posting_when_strata_cannot_compare() {
    let h = host();
    let o = h.run(&[&h.not_a_record, &h.b, "--pr", "7", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("not a strata snapshot"),
        "{}",
        text(&o.stderr)
    );
    assert!(
        h.calls().is_empty(),
        "nothing is posted on a failed comparison: {:?}",
        h.calls()
    );

    // a live ref is snapshotted once, before any comparison; without credentials that step fails
    let o = h.run(&["lab-profile@1.3.0", &h.b, "--pr", "7", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("PALETTE_API_KEY is required"),
        "{}",
        text(&o.stderr)
    );
    assert!(h.calls().is_empty(), "{:?}", h.calls());
}

#[test]
fn pr_comment_snapshots_a_live_ref_once_and_compares_files_offline() {
    let h = host();
    let log = h.bin.parent().unwrap().join("strata.log");
    let o = h.run_with(
        &["lab-profile@1.3.0", &h.a, "--pr", "7", "--repo", "o/r"],
        &[
            ("STRATA_BIN", h.bin.join("fake-strata").to_str().unwrap()),
            ("FAKE_STRATA_SNAPSHOT", &h.b),
            ("FAKE_STRATA_LOG", log.to_str().unwrap()),
        ],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let calls = lines_of(&log);
    let snapshots: Vec<&String> = calls
        .iter()
        .filter(|c| c.starts_with("snapshot "))
        .collect();
    assert_eq!(snapshots.len(), 1, "{calls:?}");
    assert!(
        snapshots[0].starts_with("snapshot lab-profile@1.3.0 -o "),
        "{calls:?}"
    );
    let compares: Vec<&String> = calls.iter().filter(|c| c.starts_with("compare ")).collect();
    assert_eq!(compares.len(), 2, "one per format: {calls:?}");
    assert!(
        compares.iter().all(|c| !c.contains("lab-profile@1.3.0")),
        "the comparisons read the snapshot file, not Palette: {calls:?}"
    );
    assert!(
        h.saved_body()
            .contains("### lab-profile@1.3.0 → lab-profile@1.2.0")
    );
}

/// A live cluster ref with no profile holds only the profile of the other side in `compare`
/// (#615). A record of the whole cluster gives a line for each pack of the other profiles. So
/// the script records the ref that strata names for the cluster side.
#[test]
fn pr_comment_records_a_live_cluster_ref_as_compare_reads_it_beside_the_other_side() {
    let h = host();
    let log = h.strata_log();
    for (a, b) in [
        ("cluster:payments", "lab-profile@1.3.0"),
        ("lab-profile@1.3.0", "cluster:payments"),
    ] {
        std::fs::write(&log, "").unwrap();
        let o = h.run_with(
            &[a, b, "--dry-run"],
            &[
                ("STRATA_BIN", h.bin.join("fake-strata").to_str().unwrap()),
                ("FAKE_STRATA_SNAPSHOT", &h.a),
                ("FAKE_STRATA_LOG", log.to_str().unwrap()),
                ("FAKE_CLUSTER_SIDE", "cluster:payments/lab-profile"),
            ],
        );
        assert!(o.status.success(), "{}", text(&o.stderr));
        let calls = lines_of(&log);
        let reads: Vec<&str> = calls
            .iter()
            .filter(|c| c.starts_with("snapshot ") || c.contains(" cluster:payments "))
            .map(|c| c.split(" -o ").next().unwrap_or(c))
            .collect();
        // the other side first, then the question of the cluster side, then its record
        assert_eq!(reads.len(), 3, "{calls:?}");
        assert_eq!(reads[0], "snapshot lab-profile@1.3.0", "{calls:?}");
        assert!(
            reads[1].starts_with("compare ")
                && reads[1].ends_with(" cluster:payments --format json"),
            "{calls:?}"
        );
        assert_eq!(
            reads[2], "snapshot cluster:payments/lab-profile",
            "{calls:?}"
        );
    }
    // two clusters stay whole, so the script asks nothing more
    std::fs::write(&log, "").unwrap();
    let o = h.run_with(
        &["cluster:payments", "cluster:search", "--dry-run"],
        &[
            ("STRATA_BIN", h.bin.join("fake-strata").to_str().unwrap()),
            ("FAKE_STRATA_SNAPSHOT", &h.a),
            ("FAKE_STRATA_LOG", log.to_str().unwrap()),
        ],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let snapshots: Vec<String> = lines_of(&log)
        .into_iter()
        .filter(|c| c.starts_with("snapshot "))
        .collect();
    assert_eq!(snapshots.len(), 2, "{snapshots:?}");
    assert!(
        snapshots[0].starts_with("snapshot cluster:payments -o "),
        "{snapshots:?}"
    );
}

const PALETTE_REPAVES: &str = r#"{"required": true, "agrees": true}"#;
const PALETTE_REPAVES_TEXT: &str =
    "repave: PackValuesUpdated kubernetes (kubeadmconfig.postKubeadmCommands)";
const PALETTE_KEEPS: &str = r#"{"required": false, "agrees": false}"#;
const PALETTE_KEEPS_TEXT: &str = "no repave";

impl Host {
    /// Run the script with the stand-in `strata` of [`FAKE_STRATA`], which answers `compare
    /// --repave` with `json` (the `paletteRepave` of the report) and `text` (the `Palette:` line).
    /// `more` is any other variable of the run.
    fn run_repave(&self, args: &[&str], json: &str, text: &str, more: &[(&str, &str)]) -> Output {
        let fake = self.bin.join("fake-strata");
        let log = self.strata_log();
        std::fs::write(&log, "").unwrap();
        let mut envs = vec![
            ("STRATA_BIN", fake.to_str().unwrap()),
            ("FAKE_STRATA_LOG", log.to_str().unwrap()),
            ("FAKE_REPAVE_JSON", json),
            ("FAKE_REPAVE_TEXT", text),
        ];
        envs.extend_from_slice(more);
        self.run_with(args, &envs)
    }

    fn strata_log(&self) -> PathBuf {
        self.bin.parent().unwrap().join("strata.log")
    }

    /// The calls of the stand-in `strata` in the last run of [`Host::run_repave`].
    fn strata_calls(&self) -> Vec<String> {
        lines_of(&self.strata_log())
    }

    /// A copy of the snapshot `file` that records a cluster, as `strata snapshot cluster:payments`
    /// does, and else the same.
    fn cluster_of(&self, file: &str) -> String {
        self.edited("cluster.json", file, |source| {
            source["cluster"] =
                serde_json::json!({"uid": "c-1", "name": "payments", "profiles": []});
        })
    }

    /// A copy of the snapshot `file` that Palette does not hold, as a candidate: no uid.
    fn candidate_of(&self, file: &str) -> String {
        self.edited("candidate.json", file, |source| {
            source["uid"] = serde_json::json!("");
            source["template"] = serde_json::json!("candidate");
        })
    }

    fn edited(
        &self,
        name: &str,
        file: &str,
        change: impl FnOnce(&mut serde_json::Value),
    ) -> String {
        let mut doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        change(&mut doc["source"]);
        let out = self._dir.path().join(name);
        std::fs::write(&out, doc.to_string()).unwrap();
        out.display().to_string()
    }
}

#[test]
fn pr_comment_repave_sends_the_question_for_a_cluster_and_a_version_and_the_label_follows_the_answer()
 {
    let h = host();
    let cluster = h.cluster_of(&h.a);

    // the table says repave for this pair, and Palette says no: the label is not added
    let o = h.run_repave(
        &[&cluster, &h.b, "--repave", "--dry-run"],
        PALETTE_KEEPS,
        PALETTE_KEEPS_TEXT,
        &[],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let calls = h.strata_calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        calls.iter().all(|c| c.contains(" --repave")),
        "both renderings carry the question: {calls:?}"
    );
    assert!(
        text(&o.stdout).contains("**Palette:** no repave"),
        "{}",
        text(&o.stdout)
    );
    let said = text(&o.stderr);
    assert!(
        said.contains("max impact: repave;"),
        "the table is read: {said}"
    );
    assert!(
        said.contains("label repave: Palette says no repave; a run with no --dry-run removes label repave, if the pull request has it"),
        "{said}"
    );

    // the table says nothing for this pair, and Palette says repave: the label is added
    let o = h.run_repave(
        &[&cluster, &h.a2, "--repave", "--dry-run"],
        PALETTE_REPAVES,
        PALETTE_REPAVES_TEXT,
        &[],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains(&format!("**Palette:** {PALETTE_REPAVES_TEXT}")),
        "{}",
        text(&o.stdout)
    );
    let said = text(&o.stderr);
    assert!(said.contains("max impact: none;"), "{said}");
    assert!(
        said.contains(
            "label repave: Palette says repave; a run with no --dry-run adds label repave"
        ),
        "{said}"
    );
}

#[test]
fn pr_comment_repave_changes_the_label_on_the_host_by_the_answer_of_palette() {
    let h = host();
    let cluster = h.cluster_of(&h.a);
    std::fs::write(&h.labels, r#"{"labels": [{"name": "repave"}]}"#).unwrap();
    let args = [&cluster[..], &h.b, "--pr", "7", "--repo", "o/r", "--repave"];

    let o = h.run_repave(&args, PALETTE_KEEPS, PALETTE_KEEPS_TEXT, &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        h.calls()
            .contains(&"pr edit 7 --repo o/r --remove-label repave".to_string()),
        "the label goes where the table says repave: {:?}",
        h.calls()
    );
    assert!(h.saved_body().contains("**Palette:** no repave"));
    assert!(
        text(&o.stderr)
            .contains("label repave: Palette says no repave; comment posted; label repave removed"),
        "{}",
        text(&o.stderr)
    );

    // Palette says repave and the label is there: nothing to change
    let o = h.run_repave(&args, PALETTE_REPAVES, PALETTE_REPAVES_TEXT, &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        !h.calls().iter().any(|c| c.starts_with("pr edit")),
        "{:?}",
        h.calls()
    );
    assert!(
        text(&o.stderr)
            .contains("label repave: Palette says repave; comment posted; label repave unchanged"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn pr_comment_repave_reads_the_table_below_may_repave_when_palette_says_no_repave() {
    let h = host();
    let cluster = h.cluster_of(&h.a);
    // "no repave" does not answer a label for the level cluster-wide
    let o = h.run_repave(
        &[
            &cluster,
            &h.b,
            "--repave",
            "--dry-run",
            "--threshold",
            "cluster-wide",
        ],
        PALETTE_KEEPS,
        PALETTE_KEEPS_TEXT,
        &[],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains(
            "label repave: Palette says no repave, and the table decides below may-repave; a run with no --dry-run adds label repave"
        ),
        "{}",
        text(&o.stderr)
    );
    // at `may-repave`, the answer of Palette settles the label
    let o = h.run_repave(
        &[
            &cluster,
            &h.b,
            "--repave",
            "--dry-run",
            "--threshold",
            "may-repave",
        ],
        PALETTE_KEEPS,
        PALETTE_KEEPS_TEXT,
        &[],
    );
    assert!(
        text(&o.stderr)
            .contains("label repave: Palette says no repave; a run with no --dry-run removes label repave, if the pull request has it"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn pr_comment_repave_leaves_to_strata_which_pair_it_applies_to_and_the_table_decides_for_the_rest()
{
    let h = host();
    let cluster = h.cluster_of(&h.a);
    let candidate = h.candidate_of(&h.b);
    let billing = h.edited("billing.json", &h.b, |source| {
        source["cluster"] = serde_json::json!({"uid": "c-2", "name": "billing", "profiles": []});
    });
    let pairs = [
        // two records of profile versions: no cluster, and the commands to use
        (
            [h.a.clone(), h.b.clone()],
            "--repave needs one side that is a cluster, and both sides are records with \
             no cluster. Palette answers only for a cluster, so give the cluster in place of one \
             record: strata compare cluster:<name> <record> --repave. Plain compare of the two \
             records prints the impact\n",
        ),
        // a candidate is not in Palette
        (
            [cluster.clone(), candidate],
            "--repave needs the profile side to be a profile version that Palette holds, with its uid",
        ),
        // two clusters: a pair that the script once passed on to strata
        (
            [cluster, billing],
            "--repave needs one side that is a cluster and one that is a profile version, or",
        ),
    ];
    for ([a, b], refusal) in &pairs {
        let o = h.run_repave(
            &[a, b, "--repave", "--dry-run"],
            PALETTE_KEEPS,
            PALETTE_KEEPS_TEXT,
            &[],
        );
        assert!(o.status.success(), "{}", text(&o.stderr));
        let said = text(&o.stderr);
        // the error line escapes a line break of its message, so the break that ends the whole
        // message comes after the line
        let refusal = match refusal.strip_suffix('\n') {
            Some(message) => format!("{}\n", common::error_text(message)),
            None => common::error_text(refusal),
        };
        assert!(said.contains(&refusal), "strata says why:\n{said}");
        assert!(
            said.contains("pr-comment: --repave got no answer, so the table decides"),
            "{said}"
        );
        assert!(
            said.contains(
                "label repave: the table decides; a run with no --dry-run adds label repave"
            ),
            "{said}"
        );
        assert!(!text(&o.stdout).contains("Palette:"), "{}", text(&o.stdout));
        assert!(
            h.strata_calls()
                .iter()
                .any(|c| c.starts_with("compare ") && c.contains(" --repave")),
            "the script asks strata, which decides: {:?}",
            h.strata_calls()
        );
    }
    // the script reads no record to decide
    assert!(
        !repo_file("scripts/ci/pr-comment.sh").contains(".source"),
        "pr-comment.sh looks in a record: strata decides which pair --repave applies to"
    );
}

#[test]
fn pr_comment_repave_goes_on_with_the_table_when_palette_gives_no_answer() {
    let h = host();
    let cluster = h.cluster_of(&h.a);
    let o = h.run_repave(
        &[&cluster, &h.b, "--repave", "--pr", "7", "--repo", "o/r"],
        PALETTE_KEEPS,
        PALETTE_KEEPS_TEXT,
        &[("FAKE_REPAVE_FAIL", "1")],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let said = text(&o.stderr);
    assert!(
        said.contains("pr-comment: --repave got no answer, so the table decides"),
        "{said}"
    );
    assert!(
        said.contains("max impact: repave; label repave: the table decides;"),
        "{said}"
    );
    assert!(
        h.calls()
            .contains(&"pr edit 7 --repo o/r --add-label repave".to_string()),
        "the table adds the label: {:?}",
        h.calls()
    );
    assert!(!h.saved_body().contains("Palette:"));
}

#[test]
fn pr_comment_without_repave_asks_palette_nothing_and_adds_no_clause_to_the_note() {
    let h = host();
    let cluster = h.cluster_of(&h.a);
    let o = h.run_repave(
        &[&cluster, &h.b, "--dry-run"],
        PALETTE_KEEPS,
        PALETTE_KEEPS_TEXT,
        &[],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        h.strata_calls().iter().all(|c| !c.contains("--repave")),
        "{:?}",
        h.strata_calls()
    );
    assert!(
        text(&o.stderr)
            .trim_end()
            .ends_with("max impact: repave; a run with no --dry-run adds label repave"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn pr_comment_posts_one_marked_note_and_labels_the_merge_request_on_gitlab() {
    let h = host();
    // no --host and no --pr: the CI variables of a GitLab job say both
    let o = h.run_gitlab(&[&h.a, &h.b], &[]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let calls = h.gl_calls();
    assert!(
        calls[0].starts_with("GET /projects/42/merge_requests/7/notes"),
        "{calls:?}"
    );
    assert!(
        calls[1].starts_with("POST /projects/42/merge_requests/7/notes body@"),
        "{calls:?}"
    );
    let body = h.gl_handed(2);
    assert!(
        body.starts_with("<!-- strata -->\n"),
        "marker first so the note can be found again:\n{body}"
    );
    assert!(
        body.contains("### lab-profile@1.2.0 → lab-profile@1.3.0"),
        "{body}"
    );
    let create = calls
        .iter()
        .position(|c| c.starts_with("POST /projects/42/labels name=repave"))
        .expect("a label the project lacks is created first");
    let add = calls
        .iter()
        .position(|c| c == "PUT /projects/42/merge_requests/7 add_labels=repave")
        .expect("repave reaches the default threshold");
    assert!(create < add, "{calls:?}");
    assert!(
        text(&o.stderr).contains("max impact: repave"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn pr_comment_updates_the_marked_note_on_gitlab_and_leaves_a_label_it_has() {
    let h = host();
    h.put_gl(
        "gl-notes.json",
        r#"[{"id": 11, "body": "a review note"}, {"id": 55, "body": "<!-- strata -->\nan older report"}]"#,
    );
    h.put_gl("gl-mr.json", r#"{"labels": ["repave", "review"]}"#);
    let o = h.run_gitlab(&[&h.a, &h.b], &[]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let calls = h.gl_calls();
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("PUT /projects/42/merge_requests/7/notes/55 body@")),
        "the marked note is updated, not doubled: {calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|c| c.starts_with("POST /projects/42/merge_requests/7/notes")),
        "{calls:?}"
    );
    assert!(
        !calls.iter().any(|c| c.contains("add_labels")),
        "the merge request already has the label: {calls:?}"
    );
    assert!(
        text(&o.stderr).contains("comment 55 updated"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn pr_comment_reads_a_note_with_no_text_on_gitlab_as_one_that_is_not_its_own() {
    let h = host();
    h.put_gl(
        "gl-notes.json",
        r#"[{"id": 11, "body": null}, {"id": 55, "body": "<!-- strata -->\nan older report"}]"#,
    );
    let o = h.run_gitlab(&[&h.a, &h.b], &[]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        h.gl_calls()
            .iter()
            .any(|c| c.starts_with("PUT /projects/42/merge_requests/7/notes/55 body@")),
        "{:?}",
        h.gl_calls()
    );
}

#[test]
fn pr_comment_stops_on_what_gitlab_answers_and_asks_for_a_token_that_can_write() {
    let h = host();
    let o = h.run_gitlab(&[&h.a, &h.b], &[("FAKE_GL_STATUS", "403")]);
    assert!(!o.status.success());
    assert!(
        text(&o.stderr).contains("GitLab answered HTTP 403"),
        "{}",
        text(&o.stderr)
    );

    let o = h.run_gitlab(&[&h.a, &h.b], &[("GITLAB_TOKEN", "")]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("set GITLAB_TOKEN"),
        "{}",
        text(&o.stderr)
    );
    assert!(h.gl_calls().is_empty(), "no call before the token is there");
}

/// A markdown report of `strata preflight`.
const PREFLIGHT_REPORT: &str =
    "## Preflight: payments\n\n| check | verdict |\n|---|---|\n| `eks-subnets` | FAIL |\n";

/// The report, in a file of the stand-in home.
fn preflight_report(h: &Host) -> String {
    let report = h.home.join("report.md");
    std::fs::write(&report, PREFLIGHT_REPORT).unwrap();
    report.display().to_string()
}

#[test]
fn pr_comment_preflight_posts_the_report_under_its_own_marker_and_touches_no_label() {
    let h = host();
    let report = preflight_report(&h);
    // no strata is needed: the report is a file
    let o = h.run_with(
        &["--preflight", &report, "--pr", "7", "--repo", "o/r"],
        &[("STRATA_BIN", "/nonexistent/strata")],
    );
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let calls = h.calls();
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("pr comment 7 --repo o/r --body-file ")),
        "{calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|c| c.contains("label") || c.starts_with("pr edit")),
        "a preflight report sets no label: {calls:?}"
    );
    let body = h.saved_body();
    assert!(
        body.starts_with("<!-- strata-preflight -->\n## Preflight: payments"),
        "{body}"
    );
    assert!(body.contains("| `eks-subnets` | FAIL |"), "{body}");
    assert!(
        text(&o.stderr).contains("comment posted"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn pr_comment_preflight_updates_its_own_comment_and_leaves_the_comparison_comment() {
    let h = host();
    let report = preflight_report(&h);
    std::fs::write(
        &h.comments,
        r#"[{"id": 9, "body": "<!-- strata -->\nthe comparison"}, {"id": 123, "body": "<!-- strata-preflight -->\nthe last push"}]"#,
    )
    .unwrap();
    let o = h.run(&["--preflight", &report, "--pr", "7", "--repo", "o/r"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let calls = h.calls();
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("api -X PATCH repos/o/r/issues/comments/123 -F body=@")),
        "{calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|c| c.contains("comments/9") || c.starts_with("pr comment")),
        "{calls:?}"
    );

    // a pull request with a comparison comment and no preflight comment gets a second comment.
    // The comparison run does not change the preflight comment
    std::fs::write(
        &h.comments,
        r#"[{"id": 9, "body": "<!-- strata -->\nthe comparison"}]"#,
    )
    .unwrap();
    let o = h.run(&["--preflight", &report, "--pr", "7", "--repo", "o/r"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        h.calls().iter().any(|c| c.starts_with("pr comment 7")),
        "{:?}",
        h.calls()
    );
    std::fs::write(
        &h.comments,
        r#"[{"id": 5, "body": "<!-- strata-preflight -->\nthe report"}]"#,
    )
    .unwrap();
    let o = h.run(&[&h.a, &h.b, "--pr", "7", "--repo", "o/r"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        h.calls().iter().any(|c| c.starts_with("pr comment 7")),
        "the comparison does not take the preflight comment: {:?}",
        h.calls()
    );
}

#[test]
fn pr_comment_preflight_dry_run_prints_the_comment_and_calls_no_host() {
    let h = host();
    let report = preflight_report(&h);
    let o = h.run(&["--preflight", &report, "--dry-run"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).starts_with("<!-- strata-preflight -->\n## Preflight: payments"),
        "{}",
        text(&o.stdout)
    );
    // the note says what a run with no --dry-run does, in ASD-STE100 (#879)
    assert!(
        text(&o.stderr).contains(
            "a run with no --dry-run posts the preflight comment, or updates the one that carries <!-- strata-preflight -->"
        ),
        "{}",
        text(&o.stderr)
    );
    assert!(!text(&o.stderr).contains("would"), "{}", text(&o.stderr));
    assert!(h.calls().is_empty(), "{:?}", h.calls());
}

#[test]
fn pr_comment_preflight_stops_on_a_missing_report_and_on_a_comparison_option() {
    let h = host();
    let report = preflight_report(&h);
    let missing = h.home.join("none.md").display().to_string();
    let o = h.run(&["--preflight", &missing, "--pr", "7", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("missing or empty"),
        "{}",
        text(&o.stderr)
    );
    let empty = h.home.join("empty.md");
    std::fs::write(&empty, "").unwrap();
    let o = h.run(&[
        "--preflight",
        empty.to_str().unwrap(),
        "--pr",
        "7",
        "--repo",
        "o/r",
    ]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));

    for extra in [
        vec![h.a.as_str()],
        vec!["--label", "x"],
        vec!["--threshold", "sync"],
        vec!["--repave"],
    ] {
        let mut args = vec!["--preflight", report.as_str(), "--pr", "7", "--repo", "o/r"];
        args.extend(extra.iter().copied());
        let o = h.run(&args);
        assert_eq!(o.status.code(), Some(2), "{extra:?}: {}", text(&o.stderr));
        assert!(
            text(&o.stderr).contains("--preflight takes no ref"),
            "{extra:?}: {}",
            text(&o.stderr)
        );
    }
    assert!(
        h.calls().is_empty(),
        "no host call on a wrong use: {:?}",
        h.calls()
    );
}

#[test]
fn pr_comment_preflight_posts_and_updates_one_marked_note_on_gitlab() {
    let h = host();
    let report = preflight_report(&h);
    let o = h.run_gitlab(&["--preflight", &report], &[]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let calls = h.gl_calls();
    assert!(
        calls[0].starts_with("GET /projects/42/merge_requests/7/notes"),
        "{calls:?}"
    );
    assert!(
        calls[1].starts_with("POST /projects/42/merge_requests/7/notes body@"),
        "{calls:?}"
    );
    assert_eq!(calls.len(), 2, "a note, and no label: {calls:?}");
    assert!(
        h.gl_handed(2)
            .starts_with("<!-- strata-preflight -->\n## Preflight: payments"),
        "{}",
        h.gl_handed(2)
    );

    h.put_gl(
        "gl-notes.json",
        r#"[{"id": 11, "body": "<!-- strata -->\nthe comparison"}, {"id": 55, "body": "<!-- strata-preflight -->\nthe last push"}]"#,
    );
    let o = h.run_gitlab(&["--preflight", &report], &[]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        h.gl_calls()
            .iter()
            .any(|c| c.starts_with("PUT /projects/42/merge_requests/7/notes/55 body@")),
        "{:?}",
        h.gl_calls()
    );
    assert!(
        text(&o.stderr).contains("comment 55 updated"),
        "{}",
        text(&o.stderr)
    );
}

// ---- install-strata.sh -------------------------------------------------------------------------

/// A `curl` for the release API of a code host: the release document, and each asset by its id.
/// The page of a release gives each asset by its name, and so does the page of the latest release.
/// The log has each address, with the header `Authorization` when the request has one. With no
/// `-o`, the file takes the last segment of the address, as `-O` does.
const FAKE_RELEASE_CURL: &str = r#"#!/usr/bin/env bash
set -euo pipefail
out=""; url=""; auth=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    -H) case "$2" in Authorization:*) auth=" ($2)" ;; esac; shift 2 ;;
    -*) shift ;;
    *) url=$1; shift ;;
  esac
done
[ -n "$out" ] || out=${url##*/}
echo "$url$auth" >> "$FAKE_REL/curl.log"
case "$url" in
  */releases/tags/*|*/releases/latest) cp "$FAKE_REL/release.json" "$out" ;;
  */releases/assets/*) cp "$FAKE_REL/assets/${url##*/}" "$out" ;;
  # no release has the tag latest: the page of the latest release has an address of its own
  */releases/download/latest/*) echo "no such URL: $url" >&2; exit 22 ;;
  */releases/download/*|*/releases/latest/download/*)
    id=$(jq -r --arg n "${url##*/}" '.assets[] | select(.name == $n) | .id' "$FAKE_REL/release.json")
    cp "$FAKE_REL/assets/$id" "$out" ;;
  *) echo "no such URL: $url" >&2; exit 22 ;;
esac
"#;

/// The SHA-256 digest of a file, as `sha256sum` prints it.
fn sha256_of(path: &Path) -> String {
    let sum = Command::new("sha256sum").arg(path).output_locked().unwrap();
    text(&sum.stdout)
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
}

/// The tools that `install-strata.sh` and the stand-in `curl` call, found on the `PATH` of the test.
const INSTALLER_TOOLS: [&str; 13] = [
    "bash",
    "chmod",
    "cp",
    "head",
    "jq",
    "mkdir",
    "mktemp",
    "mv",
    "rm",
    "sed",
    "sha256sum",
    "tail",
    "uname",
];

/// A directory with a link to each tool of the installer, and to no `cosign`. A machine of a
/// developer can have a real `cosign` on its `PATH`, which the tests that name its absence must
/// not find.
fn tools_without_cosign(d: &Path) -> PathBuf {
    let tools = d.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    let path = std::env::var("PATH").unwrap();
    for name in INSTALLER_TOOLS {
        let found = path
            .split(':')
            .map(|dir| Path::new(dir).join(name))
            .find(|p| p.is_file())
            .unwrap_or_else(|| panic!("{name} is not on the PATH"));
        std::os::unix::fs::symlink(found, tools.join(name)).unwrap();
    }
    tools
}

/// A release with the four files a job downloads, the checksums over them, and the bundle that
/// signs the checksums. The bundle of the stand-in `cosign` is the digest of the file it signs.
/// The installer of the release is the installer of this tree.
fn release() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let assets = d.join("assets");
    std::fs::create_dir(&assets).unwrap();
    let installer = std::fs::read_to_string(script("ci/install-strata.sh")).unwrap();
    let files = [
        (
            "1",
            "strata-x86_64-unknown-linux-musl",
            "#!/bin/sh\necho strata 9.9.9\n",
        ),
        ("2", "pr-comment.sh", "#!/bin/sh\necho comment\n"),
        ("3", "verify-report.sh", "#!/bin/sh\necho report\n"),
        ("4", "install-strata.sh", installer.as_str()),
        ("6", "merge-gate.sh", "#!/bin/sh\necho gate\n"),
        ("7", "upstream-report.sh", "#!/bin/sh\necho upstream\n"),
        (
            "8",
            "strata-preflight-x86_64-unknown-linux-musl",
            "#!/bin/sh\necho strata-preflight 9.9.9\n",
        ),
        ("10", "preflight.sh", "#!/bin/sh\necho preflight\n"),
        ("11", "observer-records.sh", "#!/bin/sh\necho records\n"),
        ("12", "observer-propose.sh", "#!/bin/sh\necho propose\n"),
        ("13", "palette-key.sh", "#!/bin/sh\necho key\n"),
        (
            "14",
            "strata-tui-x86_64-unknown-linux-musl",
            "#!/bin/sh\necho strata-tui 9.9.9\n",
        ),
    ];
    let mut sums = String::new();
    let mut listed = Vec::new();
    for (id, name, body) in files {
        std::fs::write(assets.join(id), body).unwrap();
        sums.push_str(&format!("{}  {}\n", sha256_of(&assets.join(id)), name));
        listed.push(serde_json::json!({"name": name, "id": id.parse::<u32>().unwrap()}));
    }
    std::fs::write(assets.join("5"), &sums).unwrap();
    listed.push(serde_json::json!({"name": "SHA256SUMS", "id": 5}));
    std::fs::write(
        assets.join("9"),
        format!("signed {}", sha256_of(&assets.join("5"))),
    )
    .unwrap();
    listed.push(serde_json::json!({"name": "SHA256SUMS.sigstore.json", "id": 9}));
    std::fs::write(
        d.join("release.json"),
        serde_json::json!({"tag_name": "v9.9.9", "assets": listed}).to_string(),
    )
    .unwrap();
    fake_bin(d, &[("curl", FAKE_RELEASE_CURL)]);
    tools_without_cosign(d);
    dir
}

/// A `bash` with the environment that each install in the release `d` of [`release`] gets. The
/// `PATH` has only the folders `bin` and `tools` of `d`, and `FAKE_REL` names `d`. The command
/// removes `STRATA_QUIET` and each variable of [`INSTALLER_TOKENS`].
fn bash_for_install(d: &Path) -> Command {
    let mut c = Command::new("bash");
    c.env(
        "PATH",
        format!("{}:{}", d.join("bin").display(), d.join("tools").display()),
    )
    .env("FAKE_REL", d)
    .env_remove("STRATA_QUIET");
    for name in INSTALLER_TOKENS {
        c.env_remove(name);
    }
    c
}

fn install(d: &Path, args: &[&str]) -> Output {
    install_with(d, args, &[])
}

/// The installer with the variables `envs` set after the others of the test.
fn install_with(d: &Path, args: &[&str], envs: &[(&str, &str)]) -> Output {
    bash_for_install(d)
        .arg(script("ci/install-strata.sh"))
        .args(args)
        .current_dir(d)
        .env("STRATA_API", "https://host.example/api")
        .env(REPO_VARIABLE, "o/r")
        .envs(envs.iter().copied())
        .output_locked()
        .unwrap()
}

#[test]
fn install_strata_takes_the_binary_and_the_scripts_of_one_release_and_checks_them() {
    let r = release();
    let d = r.path();
    let o = install(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            "here",
            "--target",
            "x86_64-unknown-linux-musl",
        ],
    );
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert_eq!(
        text(&o.stdout).trim(),
        "here/strata",
        "the path of the binary, for STRATA_BIN"
    );
    for name in [
        "strata",
        "strata-preflight",
        strata::TUI_BINARY,
        "pr-comment.sh",
        "merge-gate.sh",
        "verify-report.sh",
        "upstream-report.sh",
        "palette-key.sh",
        "observer-records.sh",
        "observer-propose.sh",
        "SHA256SUMS",
    ] {
        assert!(d.join("here").join(name).exists(), "{name} is installed");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in [
            "strata",
            "strata-preflight",
            strata::TUI_BINARY,
            "pr-comment.sh",
            "merge-gate.sh",
            "verify-report.sh",
            "upstream-report.sh",
            "palette-key.sh",
            "observer-records.sh",
            "observer-propose.sh",
        ] {
            let mode = std::fs::metadata(d.join("here").join(name))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111, "{name} is executable");
        }
    }
    assert!(
        text(&o.stderr).contains("v9.9.9 installed in here, checksums verified"),
        "{}",
        text(&o.stderr)
    );
}

/// `STRATA_QUIET` stops the progress messages of the binary of strata. The notes of a script state
/// its result, and one of them tells that the script did not check the signature. So no script
/// reads the variable.
#[test]
fn install_strata_prints_its_notes_when_strata_quiet_is_set() {
    let r = release();
    let d = r.path();
    let o = install_with(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            "here",
            "--target",
            "x86_64-unknown-linux-musl",
        ],
        &[("STRATA_QUIET", "1")],
    );
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let notes = text(&o.stderr);
    assert!(notes.contains("signature not verified"), "{notes}");
    assert!(
        notes.contains("v9.9.9 installed in here, checksums verified"),
        "{notes}"
    );
}

#[test]
fn no_script_that_ships_reads_strata_quiet_in_its_code() {
    for name in SHIPPED {
        assert!(
            !code_of(&format!("scripts/ci/{name}")).contains("STRATA_QUIET"),
            "{name} reads STRATA_QUIET: the notes of a script state its result"
        );
    }
}

/// `--bin-only` is how a person installs onto their PATH. The binary arrives, and nothing beside
/// it: no CI scripts, and no SHA256SUMS.
#[test]
fn install_strata_bin_only_installs_the_binary_and_nothing_beside_it() {
    let r = release();
    let d = r.path();
    let o = install(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            "here",
            "--target",
            "x86_64-unknown-linux-musl",
            "--bin-only",
        ],
    );
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert_eq!(
        text(&o.stdout).trim(),
        "here/strata",
        "the path of the binary, for STRATA_BIN"
    );
    assert!(
        d.join("here").join("strata").exists(),
        "strata is installed"
    );
    assert!(
        d.join("here").join("strata-preflight").exists(),
        "strata-preflight is installed beside it, so `strata preflight` runs"
    );
    assert!(
        d.join("here").join(strata::TUI_BINARY).exists(),
        "strata-tui is installed beside it, so `strata tui` runs"
    );
    for name in [
        "pr-comment.sh",
        "merge-gate.sh",
        "verify-report.sh",
        "upstream-report.sh",
        "palette-key.sh",
        "observer-records.sh",
        "observer-propose.sh",
        "SHA256SUMS",
    ] {
        assert!(
            !d.join("here").join(name).exists(),
            "{name} is not installed with --bin-only"
        );
    }
}

#[test]
fn install_strata_installs_nothing_when_a_file_does_not_match_the_checksums() {
    let r = release();
    let d = r.path();
    // the release serves another binary than the one SHA256SUMS signed
    std::fs::write(d.join("assets/1"), "#!/bin/sh\necho another build\n").unwrap();
    let o = install(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            "here",
            "--target",
            "x86_64-unknown-linux-musl",
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("do not match SHA256SUMS"),
        "{}",
        text(&o.stderr)
    );
    assert!(
        !d.join("here/strata").exists(),
        "the check comes before anything is installed"
    );
}

/// The installer gives the binaries short names, and `SHA256SUMS` names them by their release
/// names. So `--ignore-missing` in the folder of an install checks no binary, and passes on a
/// binary that changed. The check of "Check an install" on the page of the install cases gives the
/// lines of the target the short names. It fails on a changed binary and on a missing binary.
#[test]
fn the_check_of_an_install_in_the_book_covers_the_three_binaries_that_ignore_missing_skips() {
    let r = release();
    let d = r.path();
    let home = d.join("home");
    let dir = home.join(".local/bin");
    let target = "x86_64-unknown-linux-musl";
    let o = install(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            dir.to_str().unwrap(),
            "--target",
            target,
        ],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let section = page_section(&book_file(INSTALL_CASES_PAGE), "## Check an install");
    let check = block_with(&section, "bash", "sha256sum --check");
    let work = d.join("work");
    std::fs::create_dir(&work).unwrap();
    // the block of the page, with `$v`, `$t`, and `$url` of "One file by hand"
    let run_check = || {
        bash_for_install(d)
            .args(["-c", &check])
            .current_dir(&work)
            .env("HOME", &home)
            .env("v", "v9.9.9")
            .env("t", target)
            .env("url", "https://github.com/o/r/releases/download/v9.9.9")
            .output_locked()
            .unwrap()
    };
    let (strata, preflight, tui) = (
        dir.join(strata::TOOL_NAME),
        dir.join("strata-preflight"),
        dir.join(strata::TUI_BINARY),
    );
    let o = run_check();
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        format!(
            "{}: OK\n{}: OK\n{}: OK\n",
            strata.display(),
            preflight.display(),
            tui.display()
        ),
        "the check covers each binary of the install"
    );

    std::fs::write(&strata, "#!/bin/sh\necho another build\n").unwrap();
    let skipped = bash_for_install(d)
        .args(["-c", "sha256sum --check --ignore-missing SHA256SUMS"])
        .current_dir(&dir)
        .output_locked()
        .unwrap();
    assert!(
        skipped.status.success(),
        "--ignore-missing skips the binary that changed: {}",
        text(&skipped.stderr)
    );
    let o = run_check();
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains(&format!("{}: FAILED\n", strata.display())),
        "{}",
        text(&o.stdout)
    );

    std::fs::remove_file(&preflight).unwrap();
    let o = run_check();
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains(&format!("{}: FAILED open or read\n", preflight.display())),
        "a missing binary fails the check: {}",
        text(&o.stdout)
    );
}

/// A release from before strata-tui has no such asset. It installs, with strata-preflight, and the
/// installer says that `strata tui` does not run from the install.
#[test]
fn install_strata_installs_a_release_with_no_strata_tui_and_says_so() {
    let r = release();
    let d = r.path();
    let doc = std::fs::read_to_string(d.join("release.json")).unwrap();
    let doc = doc.replace(
        "\"strata-tui-x86_64-unknown-linux-musl\"",
        "\"another-asset\"",
    );
    std::fs::write(d.join("release.json"), doc).unwrap();
    let o = install(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            "here",
            "--target",
            "x86_64-unknown-linux-musl",
            "--bin-only",
        ],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(d.join("here").join(strata::TOOL_NAME).exists());
    assert!(d.join("here").join("strata-preflight").exists());
    assert!(!d.join("here").join(strata::TUI_BINARY).exists());
    assert!(
        text(&o.stderr).contains(
            "the release v9.9.9 has no strata-tui-x86_64-unknown-linux-musl; strata tui will not run from this install"
        ),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn install_strata_says_which_file_a_release_does_not_have() {
    let r = release();
    let d = r.path();
    let doc = std::fs::read_to_string(d.join("release.json")).unwrap();
    let doc = doc.replace("\"pr-comment.sh\"", "\"something-else.sh\"");
    std::fs::write(d.join("release.json"), doc).unwrap();
    let o = install(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            "here",
            "--target",
            "x86_64-unknown-linux-musl",
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("the release v9.9.9 has no pr-comment.sh"),
        "{}",
        text(&o.stderr)
    );
}

/// A `cosign` that checks a bundle the way a real one checks a signature: the bundle must name the
/// digest of the file. It records its arguments, so a test sees the identity and the issuer. Its
/// `version` prints the line `GitVersion:` as a real `cosign version` does, with the text
/// `@VERSION@` replaced.
const FAKE_COSIGN: &str = r#"#!/usr/bin/env bash
set -euo pipefail
echo "$*" >> "$FAKE_REL/cosign.log"
if [ "$1" = version ]; then
  printf 'GitVersion:    @VERSION@\nGitCommit:     0000\n'
  exit 0
fi
[ "$1" = verify-blob ] || { echo "no such command: $1" >&2; exit 64; }
blob=$2
shift 2
bundle=""
while [ $# -gt 0 ]; do
  case "$1" in
    --bundle) bundle=$2; shift 2 ;;
    *) shift ;;
  esac
done
digest=$(sha256sum "$blob")
[ "$(< "$bundle")" = "signed ${digest%% *}" ] || { echo "Error: invalid signature when validating the bundle" >&2; exit 1; }
echo "Verified OK" >&2
"#;

/// The installer, with a stand-in `cosign` of version 3 in front of the tools, and the arguments
/// of the release `v9.9.9` of `o/r`.
fn install_signed(d: &Path, extra: &[&str]) -> Output {
    install_signed_by(d, "v3.1.4", extra)
}

/// The same, with a stand-in `cosign` that prints `version` as its version.
fn install_signed_by(d: &Path, version: &str, extra: &[&str]) -> Output {
    fake_bin(d, &[("cosign", &FAKE_COSIGN.replace("@VERSION@", version))]);
    let mut args = vec![
        "--version",
        "v9.9.9",
        "--dir",
        "here",
        "--target",
        "x86_64-unknown-linux-musl",
    ];
    args.extend_from_slice(extra);
    install(d, &args)
}

#[test]
fn install_strata_verifies_the_signature_of_the_sums_and_says_so() {
    let r = release();
    let d = r.path();
    let o = install_signed(d, &["--require-signature"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        text(&o.stderr).contains("signature verified"),
        "{}",
        text(&o.stderr)
    );
    assert!(d.join("here/strata").exists(), "the binary is installed");
    let log = std::fs::read_to_string(d.join("cosign.log")).unwrap();
    assert!(
        log.contains(
            "--certificate-identity \
             https://github.com/o/r/.github/workflows/release.yml@refs/tags/v9.9.9"
        ),
        "the identity is the release workflow of the repository, at the tag: {log}"
    );
    assert!(
        log.contains("--certificate-oidc-issuer https://token.actions.githubusercontent.com"),
        "{log}"
    );
}

#[test]
fn install_strata_installs_nothing_when_the_bundle_is_the_signature_of_another_file() {
    let r = release();
    let d = r.path();
    // a valid signature, but of a file that is not SHA256SUMS
    std::fs::write(d.join("assets/9"), "signed 0000").unwrap();
    let o = install_signed(d, &["--require-signature"]);
    assert_eq!(o.status.code(), Some(2));
    let err = text(&o.stderr);
    assert!(
        err.contains("the signature of SHA256SUMS in v9.9.9 does not verify")
            && err.contains("invalid signature"),
        "{err}"
    );
    assert!(
        !d.join("here/strata").exists(),
        "the check comes before anything is installed"
    );

    // the same stop without the option: a signature that fails is never skipped
    let o = install_signed(d, &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
}

#[test]
fn install_strata_without_cosign_installs_and_says_that_it_did_not_verify() {
    let r = release();
    let d = r.path();
    let o = install(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            "here",
            "--target",
            "x86_64-unknown-linux-musl",
        ],
    );
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        text(&o.stderr).contains("signature not verified: cosign is not on the PATH"),
        "{}",
        text(&o.stderr)
    );
    assert!(d.join("here/strata").exists());
    let calls = std::fs::read_to_string(d.join("curl.log")).unwrap();
    assert!(
        !calls.contains("/releases/assets/9"),
        "no bundle comes down when nothing reads it: {calls}"
    );
}

/// The installer runs with an empty `--version`, and with a version of only spaces and a new line.
/// It stops with exit 2 before any request, and its message names the empty version, not a token.
#[test]
fn install_strata_stops_on_an_empty_version_before_any_request_and_names_the_version() {
    for version in ["", " \n "] {
        let r = release();
        let d = r.path();
        let o = install(
            d,
            &[
                "--version",
                version,
                "--dir",
                "here",
                "--target",
                "x86_64-unknown-linux-musl",
            ],
        );
        let err = text(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{version:?}: {err}");
        assert!(
            err.contains(
                "install-strata: the version is empty; give --version the tag of a release"
            ) && !err.contains("TOKEN"),
            "{version:?}: {err}"
        );
        assert!(!d.join("curl.log").exists(), "no request went out");
        assert!(!d.join("here").exists(), "nothing is installed");
    }
}

/// The installer runs with each option that takes a value at the end of the line. It stops with
/// exit 2 before any request, and its message names the option.
#[test]
fn install_strata_stops_on_an_option_with_no_value_and_names_the_option() {
    for option in ["--version", "--dir", "--repo", "--target"] {
        let r = release();
        let d = r.path();
        let o = install(d, &["--bin-only", option]);
        let err = text(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{option}: {err}");
        assert_eq!(err, format!("install-strata: {option} needs a value\n"));
        assert!(!d.join("curl.log").exists(), "no request went out");
    }
}

#[test]
fn install_strata_requires_cosign_before_any_download_when_asked_to() {
    let r = release();
    let d = r.path();
    let o = install(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            "here",
            "--target",
            "x86_64-unknown-linux-musl",
            "--require-signature",
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("--require-signature needs cosign"),
        "{}",
        text(&o.stderr)
    );
    assert!(!d.join("curl.log").exists(), "no request went out");
    assert!(!d.join("here").exists(), "nothing is installed");
}

/// The release writes the sums of its scripts with `./*.sh`, so `SHA256SUMS` names a script as
/// `./name`. `sha256sum --check` opens that path, and finds the file in the directory of the
/// installer.
#[test]
fn install_strata_checks_the_sums_that_name_a_script_with_a_leading_dot_and_slash() {
    let r = release();
    let d = r.path();
    let sums = std::fs::read_to_string(d.join("assets/5")).unwrap();
    let dotted: String = sums
        .lines()
        .map(|l| match l.split_once("  ") {
            Some((sum, name)) if name.ends_with(".sh") => format!("{sum}  ./{name}\n"),
            _ => format!("{l}\n"),
        })
        .collect();
    assert!(dotted.contains("  ./pr-comment.sh\n"), "{dotted}");
    std::fs::write(d.join("assets/5"), dotted).unwrap();
    // the signature covers the new sums
    std::fs::write(
        d.join("assets/9"),
        format!("signed {}", sha256_of(&d.join("assets/5"))),
    )
    .unwrap();
    let o = install_signed(d, &["--require-signature"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        d.join("here/pr-comment.sh").exists(),
        "the script is installed"
    );

    // a script that does not match its line still stops the install
    std::fs::write(d.join("assets/2"), "#!/bin/sh\necho another comment\n").unwrap();
    let o = install(
        d,
        &[
            "--version",
            "v9.9.9",
            "--dir",
            "again",
            "--target",
            "x86_64-unknown-linux-musl",
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("do not match SHA256SUMS"),
        "{}",
        text(&o.stderr)
    );
}

/// The bundles of a release are in the format of cosign 3. A cosign 2 probably cannot read them,
/// so the installer does not call it, and installs as it does without cosign.
#[test]
fn install_strata_with_a_cosign_older_than_3_installs_and_says_that_it_did_not_check() {
    let r = release();
    let d = r.path();
    let o = install_signed_by(d, "v2.4.1", &[]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        text(&o.stderr).contains("signature not verified: cosign older than 3"),
        "{}",
        text(&o.stderr)
    );
    assert!(d.join("here/strata").exists(), "the binary is installed");
    let log = std::fs::read_to_string(d.join("cosign.log")).unwrap();
    assert!(
        !log.contains("verify-blob"),
        "a cosign older than 3 checks nothing: {log}"
    );
    let calls = std::fs::read_to_string(d.join("curl.log")).unwrap();
    assert!(
        !calls.contains("/releases/assets/9"),
        "no bundle comes down when nothing reads it: {calls}"
    );
}

#[test]
fn install_strata_requires_cosign_3_before_any_download_when_asked_to() {
    let r = release();
    let d = r.path();
    let o = install_signed_by(d, "v2.4.1", &["--require-signature"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("--require-signature needs cosign 3 or later"),
        "{}",
        text(&o.stderr)
    );
    assert!(!d.join("curl.log").exists(), "no request went out");
    assert!(!d.join("here").exists(), "nothing is installed");
}

/// A version that the installer cannot read does not stop a cosign that works. It runs the check,
/// and the check decides.
#[test]
fn install_strata_tries_a_cosign_that_prints_no_version_number() {
    let r = release();
    let d = r.path();
    let o = install_signed_by(d, "devel", &["--require-signature"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        text(&o.stderr).contains("signature verified"),
        "{}",
        text(&o.stderr)
    );
    // a cosign with two digits in its major version is newer than 3
    let o = install_signed_by(d, "v10.0.0", &["--require-signature"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
}

#[test]
fn install_strata_requires_a_bundle_in_the_release_when_asked_to() {
    let r = release();
    let d = r.path();
    let doc = std::fs::read_to_string(d.join("release.json")).unwrap();
    std::fs::write(
        d.join("release.json"),
        doc.replace("SHA256SUMS.sigstore.json", "something-else.json"),
    )
    .unwrap();
    let o = install_signed(d, &["--require-signature"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("the release v9.9.9 has no SHA256SUMS.sigstore.json"),
        "{}",
        text(&o.stderr)
    );
    assert!(!d.join("here/strata").exists());

    // without the option, the install continues and says what it did not check
    let o = install_signed(d, &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("signature not verified: the release v9.9.9 has no"),
        "{}",
        text(&o.stderr)
    );
}

/// A `uname` for a runner of GitLab on Linux and x86-64, the target of the binary of [`release`].
const FAKE_UNAME: &str = "#!/bin/sh\ncase \"$1\" in -s) echo Linux ;; -m) echo x86_64 ;; esac\n";

/// Run the lines of the template `.strata` of the GitLab drop-in, then `"$STRATA_BIN" --version`,
/// as a job of the drop-in runs them. See [`gitlab_run`] for `d` and `envs`.
fn gitlab_install(d: &Path, envs: &[(&str, &str)]) -> Output {
    let mut lines = gitlab_lines(&gitlab_drop_in(), ".strata", "before_script");
    lines.push(r#""$STRATA_BIN" --version"#.to_string());
    gitlab_run(d, &lines.join("\n"), envs)
}

/// Run `script` as a job of the GitLab drop-in runs it. The job gets each variable of the drop-in,
/// then `envs`, and no token. It gets no `STRATA_RECORDS`, `STRATA_A`, or `STRATA_B`, which have no
/// default. Its project folder is `project` in the release `d`. `apt-get` is a stand-in.
fn gitlab_run(d: &Path, script: &str, envs: &[(&str, &str)]) -> Output {
    fake_bin(d, &[("apt-get", "#!/bin/sh\n"), ("uname", FAKE_UNAME)]);
    let project = d.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let mut c = bash_for_install(d);
    c.args(["--noprofile", "--norc", "-eo", "pipefail", "-c"])
        .arg(script)
        .current_dir(&project)
        .env("CI_PROJECT_DIR", &project)
        .env_remove("STRATA_API")
        .env_remove(RECORDS_VARIABLE);
    for name in COMMENT_REFS {
        c.env_remove(name);
    }
    c.envs(gitlab_drop_in_variables(&gitlab_drop_in()));
    c.envs(envs.iter().copied()).output_locked().unwrap()
}

/// Each variable of the GitLab drop-in `gitlab`, with the value that the drop-in gives it.
fn gitlab_drop_in_variables(gitlab: &serde_yaml::Value) -> Vec<(&str, &str)> {
    gitlab["variables"]
        .as_mapping()
        .expect("the drop-in has variables")
        .keys()
        .map(|name| name.as_str().unwrap())
        .map(|name| (name, gitlab_drop_in_variable(gitlab, name)))
        .collect()
}

/// The variable of the GitLab drop-in that names the records of the merge gate and of the two
/// reports. The drop-in gives it no default.
const RECORDS_VARIABLE: &str = "STRATA_RECORDS";

/// The variable of the repository of the strata releases. The GitLab drop-in sets it, and the
/// installer reads it.
const REPO_VARIABLE: &str = "STRATA_REPO";

/// The variable of the label of `strata-comment` in the GitLab drop-in.
const LABEL_VARIABLE: &str = "STRATA_LABEL";

/// The variable of the lowest impact that adds the label of `strata-comment`.
const THRESHOLD_VARIABLE: &str = "STRATA_THRESHOLD";

/// The variable of the label that allows a backwards pin in `strata-merge-gate`.
const ROLLBACK_LABEL_VARIABLE: &str = "STRATA_ROLLBACK_LABEL";

/// The variable of the label of the issues of `strata-verify`.
const DRIFT_LABEL_VARIABLE: &str = "STRATA_DRIFT_LABEL";

/// The variable of the label of the issues of `strata-upstream`.
const BEHIND_LABEL_VARIABLE: &str = "STRATA_BEHIND_LABEL";

/// The variable of the directory of `--out` that `preflight.sh` reads.
const PREFLIGHT_OUT_VARIABLE: &str = "STRATA_PREFLIGHT_OUT";

/// The variable of the namespace of the observer, for its two jobs in the GitLab drop-in.
const OBSERVER_NAMESPACE_VARIABLE: &str = "STRATA_OBSERVER_NAMESPACE";

/// The variable of the folder of the records of `strata-observer-propose`.
const OBSERVER_DIR_VARIABLE: &str = "STRATA_OBSERVER_DIR";

/// The variable of the approved records of `strata-observer-publish`.
const OBSERVER_RECORDS_VARIABLE: &str = "STRATA_OBSERVER_RECORDS";

/// The variables of the two refs of the comment job of the GitLab drop-in. The drop-in gives them
/// no default.
const COMMENT_REFS: [&str; 2] = ["STRATA_A", "STRATA_B"];

/// The value that the header comment of the GitLab drop-in gives the variable `name`, in its
/// example of the variables.
fn gitlab_header_example(name: &str) -> String {
    let line = format!("{name}: ");
    repo_file(GITLAB_DROP_IN)
        .lines()
        .take_while(|l| l.starts_with('#'))
        .find_map(|l| l.trim_start_matches(['#', ' ']).strip_prefix(&line))
        .and_then(|example| example.split_whitespace().next())
        .unwrap_or_else(|| panic!("the header of {GITLAB_DROP_IN} gives {name} no example"))
        .to_string()
}

/// The lines that GitLab runs for `job` of the drop-in `gitlab`: its `before_script`, then its
/// `script`.
fn gitlab_job_lines(gitlab: &serde_yaml::Value, job: &str) -> Vec<String> {
    ["before_script", "script"]
        .into_iter()
        .flat_map(|key| gitlab_lines(gitlab, job, key))
        .collect()
}

/// The lines of `key` of `job`, such as `script`. A job with no such key takes it from the job
/// that it extends. A `!reference [job, key]` gives the lines of that key.
fn gitlab_lines(gitlab: &serde_yaml::Value, job: &str, key: &str) -> Vec<String> {
    let body = &gitlab[job];
    if body[key].is_null() {
        return body["extends"]
            .as_str()
            .map(|parent| gitlab_lines(gitlab, parent, key))
            .unwrap_or_default();
    }
    body[key]
        .as_sequence()
        .unwrap_or_else(|| panic!("{key} of {job} is not a list"))
        .iter()
        .flat_map(|line| match line {
            serde_yaml::Value::Tagged(tagged) if tagged.tag == "reference" => {
                let at = strings(&tagged.value);
                gitlab_lines(gitlab, at[0], at[1])
            }
            line => vec![
                line.as_str()
                    .unwrap_or_else(|| panic!("a line of {job} is not text: {line:?}"))
                    .to_string(),
            ],
        })
        .collect()
}

/// The jobs of the GitLab drop-in `gitlab`. A hidden job, such as `.strata`, is a template and not
/// a job.
fn gitlab_jobs(gitlab: &serde_yaml::Value) -> impl Iterator<Item = &str> {
    gitlab
        .as_mapping()
        .unwrap()
        .keys()
        .map(|job| job.as_str().unwrap())
        .filter(|job| !job.starts_with('.'))
}

/// The jobs of the GitLab drop-in `gitlab` that read the variable `name` in a line that they run.
fn jobs_that_read<'a>(gitlab: &'a serde_yaml::Value, name: &str) -> Vec<&'a str> {
    gitlab_jobs(gitlab)
        .filter(|job| reads_variable(&gitlab_job_lines(gitlab, job).join("\n"), name))
        .collect()
}

/// The jobs of the GitLab drop-in `gitlab` that read the variable `name` in a line that they run,
/// or check it with `need`. A job can give a variable to a script through the environment alone,
/// as `strata-preflight` gives each `STRATA_PREFLIGHT_*` to `preflight.sh`.
fn jobs_that_read_or_check<'a>(gitlab: &'a serde_yaml::Value, name: &str) -> Vec<&'a str> {
    let check = format!("need {name} ");
    gitlab_jobs(gitlab)
        .filter(|job| {
            let lines = gitlab_job_lines(gitlab, job).join("\n");
            reads_variable(&lines, name) || lines.contains(&check)
        })
        .collect()
}

/// The variables of the GitLab drop-in `gitlab` that a job puts in an address, on a line with
/// `https://`.
fn variables_in_addresses(gitlab: &serde_yaml::Value) -> BTreeSet<&str> {
    let addresses: Vec<String> = gitlab_jobs(gitlab)
        .flat_map(|job| gitlab_job_lines(gitlab, job))
        .flat_map(|lines| {
            lines
                .lines()
                .filter(|line| line.contains("https://"))
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect();
    gitlab_drop_in_variables(gitlab)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| addresses.iter().any(|line| reads_variable(line, name)))
        .collect()
}

/// The jobs of the GitLab drop-in `gitlab` that read `STRATA_RECORDS`. They are the merge gate, the
/// two reports, and `strata-upstream-save`, which extends the upstream report.
fn records_jobs(gitlab: &serde_yaml::Value) -> Vec<&str> {
    let jobs = jobs_that_read(gitlab, RECORDS_VARIABLE);
    assert_eq!(jobs.len(), 4, "{jobs:?}");
    jobs
}

/// `STRATA_RECORDS` has no default. Each job that reads it runs as GitLab runs it, with the
/// variable unset, empty, and only a space. The job stops with exit 2 before the install, and its
/// message names the variable and a value of the right form.
#[test]
fn a_gitlab_job_with_no_strata_records_stops_before_the_install_and_names_the_variable() {
    let gitlab = gitlab_drop_in();
    let r = release();
    let d = r.path();
    for job in records_jobs(&gitlab) {
        let script = gitlab_job_lines(&gitlab, job).join("\n");
        for envs in [
            &[][..],
            &[(RECORDS_VARIABLE, "")],
            &[(RECORDS_VARIABLE, " ")],
        ] {
            let o = gitlab_run(d, &script, envs);
            let err = text(&o.stderr);
            assert_eq!(o.status.code(), Some(2), "{job} with {envs:?}: {err}");
            assert!(
                err.contains(RECORDS_VARIABLE) && err.contains(r#""releases/**/*.json""#),
                "{job} with {envs:?}: {err}"
            );
            assert!(
                !d.join("curl.log").exists(),
                "{job} with {envs:?} downloaded strata before the check"
            );
        }
    }
}

/// `STRATA_A` and `STRATA_B` have no default. The comment job runs as GitLab runs it, with one of
/// the two unset, empty, and only a space. The job stops with exit 2 before the install. Its message
/// names the variable and the example of the header. With both, the install runs.
#[test]
fn the_gitlab_comment_job_with_no_strata_a_or_strata_b_stops_before_the_install_and_names_it() {
    let gitlab = gitlab_drop_in();
    let [job] = jobs_that_read(&gitlab, COMMENT_REFS[0])[..] else {
        panic!("one job of the drop-in reads {}", COMMENT_REFS[0]);
    };
    assert_eq!(jobs_that_read(&gitlab, COMMENT_REFS[1]), [job]);
    let script = gitlab_job_lines(&gitlab, job).join("\n");
    let examples = COMMENT_REFS.map(gitlab_header_example);
    let refs: Vec<(&str, &str)> = COMMENT_REFS
        .into_iter()
        .zip(examples.iter().map(String::as_str))
        .collect();
    let r = release();
    let d = r.path();
    for (missing, example) in &refs {
        for value in [None, Some(""), Some(" ")] {
            let mut envs: Vec<(&str, &str)> = refs
                .iter()
                .copied()
                .filter(|(name, _)| name != missing)
                .collect();
            envs.extend(value.map(|v| (*missing, v)));
            let o = gitlab_run(d, &script, &envs);
            let err = text(&o.stderr);
            assert_eq!(o.status.code(), Some(2), "{missing} {value:?}: {err}");
            assert!(
                err.contains(&format!("{missing} has no value"))
                    && err.contains(&format!(r#""{example}""#)),
                "{missing} {value:?}: {err}"
            );
            assert!(
                !d.join("curl.log").exists(),
                "{missing} {value:?}: the job downloaded strata before the check"
            );
        }
    }
    let before = gitlab_lines(&gitlab, job, "before_script").join("\n");
    let o = gitlab_run(d, &before, &refs);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        d.join("curl.log").exists(),
        "the job did not install strata"
    );
}

/// The variables of the GitLab drop-in that are in the address of a download: the installer of
/// strata, and kubectl. The drop-in gives each one a default, and a pipeline can set it empty.
const DOWNLOAD_VARIABLES: [&str; 3] = [VERSION_VARIABLE, REPO_VARIABLE, KUBECTL_VARIABLE];

/// The variable of the version of kubectl that the two jobs of the observer install.
const KUBECTL_VARIABLE: &str = "STRATA_KUBECTL_VERSION";

/// The variables of the GitLab drop-in that a job gives to a script or to the path of an artifact,
/// other than [`DOWNLOAD_VARIABLES`]. The drop-in gives each one a default, and a pipeline can set
/// it empty.
const OPTION_VARIABLES: [&str; 9] = [
    LABEL_VARIABLE,
    THRESHOLD_VARIABLE,
    PREFLIGHT_OUT_VARIABLE,
    ROLLBACK_LABEL_VARIABLE,
    DRIFT_LABEL_VARIABLE,
    BEHIND_LABEL_VARIABLE,
    OBSERVER_NAMESPACE_VARIABLE,
    OBSERVER_DIR_VARIABLE,
    OBSERVER_RECORDS_VARIABLE,
];

/// The variables with no default that a job checks before the install, each with the example of
/// the header of the drop-in. With these values, the checks of the variables pass.
fn needed_variables() -> Vec<(&'static str, String)> {
    COMMENT_REFS
        .into_iter()
        .chain([RECORDS_VARIABLE])
        .map(|name| (name, gitlab_header_example(name).replace('"', "")))
        .collect()
}

/// Each job of the GitLab drop-in `gitlab` that reads a variable of `names` runs as GitLab runs
/// it. The variable is empty, and then only a space. The job stops with exit 2 before the first
/// download. Its message names the variable, and gives the default of the drop-in as its example.
/// With the defaults, the lines before the script of each such job install strata.
fn assert_an_empty_value_stops_each_job_before_the_download(
    gitlab: &serde_yaml::Value,
    names: &[&str],
) {
    let examples = needed_variables();
    let needed: Vec<(&str, &str)> = examples.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let r = release();
    let d = r.path();
    let mut checked = BTreeSet::new();
    for name in names {
        let example = format!(r#""{}""#, gitlab_drop_in_variable(gitlab, name));
        let jobs = jobs_that_read_or_check(gitlab, name);
        assert!(!jobs.is_empty(), "no job of the drop-in reads {name}");
        for job in jobs {
            let script = gitlab_job_lines(gitlab, job).join("\n");
            for value in ["", " "] {
                let mut envs = needed.clone();
                envs.push((name, value));
                let o = gitlab_run(d, &script, &envs);
                let err = text(&o.stderr);
                assert_eq!(o.status.code(), Some(2), "{job}, {name} {value:?}: {err}");
                assert!(
                    err.contains(&format!("{name} has no value")) && err.contains(&example),
                    "{job}, {name} {value:?}: {err}"
                );
                assert!(
                    !d.join("curl.log").exists(),
                    "{job}, {name} {value:?}: the job downloaded a file before the check"
                );
            }
            checked.insert(job);
        }
    }
    for job in checked {
        let before = gitlab_lines(gitlab, job, "before_script").join("\n");
        let o = gitlab_run(d, &before, &needed);
        assert!(o.status.success(), "{job}: {}", text(&o.stderr));
        std::fs::remove_file(d.join("curl.log"))
            .unwrap_or_else(|e| panic!("{job} did not install strata: {e}"));
    }
}

/// [`DOWNLOAD_VARIABLES`] holds each variable of the drop-in in an address. An empty value of each
/// one stops each job that reads it before the first download, as
/// [`assert_an_empty_value_stops_each_job_before_the_download`] says.
#[test]
fn an_empty_variable_of_a_download_stops_a_gitlab_job_before_the_download_and_names_it() {
    let gitlab = gitlab_drop_in();
    assert_eq!(
        variables_in_addresses(&gitlab),
        BTreeSet::from(DOWNLOAD_VARIABLES)
    );
    assert_an_empty_value_stops_each_job_before_the_download(&gitlab, &DOWNLOAD_VARIABLES);
}

/// [`OPTION_VARIABLES`] holds each variable of the drop-in that names a label: its name ends with
/// `_LABEL`. An empty value of each variable of the list stops each job that reads it before the
/// first download, as [`assert_an_empty_value_stops_each_job_before_the_download`] says.
#[test]
fn an_empty_label_or_option_stops_a_gitlab_job_before_the_download_and_names_it() {
    let gitlab = gitlab_drop_in();
    for (name, _) in gitlab_drop_in_variables(&gitlab) {
        assert!(
            !name.ends_with("_LABEL") || OPTION_VARIABLES.contains(&name),
            "{name} names a label, and it is not in the list"
        );
    }
    assert_an_empty_value_stops_each_job_before_the_download(&gitlab, &OPTION_VARIABLES);
}

/// The installer takes [`LATEST`], and no release has that tag. A job runs the lines of `.strata`
/// with `STRATA_VERSION` at [`LATEST`]. It downloads the installer from the address of the latest
/// release, and the installer reads the latest release from the API. Then the binary runs.
#[test]
fn a_gitlab_job_with_strata_version_latest_installs_the_latest_release() {
    let r = release();
    let d = r.path();
    let o = gitlab_install(d, &[(VERSION_VARIABLE, LATEST)]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert_eq!(text(&o.stdout).lines().last(), Some("strata 9.9.9"));
    let repo = gitlab_drop_in_variable(&gitlab_drop_in(), REPO_VARIABLE).to_string();
    let calls = std::fs::read_to_string(d.join("curl.log")).unwrap();
    let calls: Vec<&str> = calls.lines().collect();
    let page = format!("https://github.com/{repo}/releases/{LATEST}/download/");
    assert!(
        calls.first().is_some_and(|call| call.starts_with(&page)),
        "the job downloads the installer from the page of the latest release: {calls:?}"
    );
    assert_eq!(
        calls.get(1).copied(),
        Some(format!("https://api.github.com/repos/{repo}/releases/{LATEST}").as_str()),
        "the installer reads the latest release"
    );
}

/// The address of kubectl takes no [`LATEST`]. Each job that reads [`KUBECTL_VARIABLE`] runs with
/// it at [`LATEST`]. The job stops with exit 2 before the first download. Its message names the
/// variable and [`LATEST`], and gives the default of the drop-in as its example.
#[test]
fn a_gitlab_job_with_kubectl_version_latest_stops_before_the_download_and_names_it() {
    let gitlab = gitlab_drop_in();
    let example = format!(
        r#""{}""#,
        gitlab_drop_in_variable(&gitlab, KUBECTL_VARIABLE)
    );
    let examples = needed_variables();
    let mut envs: Vec<(&str, &str)> = examples.iter().map(|(n, v)| (*n, v.as_str())).collect();
    envs.push((KUBECTL_VARIABLE, LATEST));
    let r = release();
    let d = r.path();
    let jobs = jobs_that_read(&gitlab, KUBECTL_VARIABLE);
    assert_eq!(jobs.len(), 2, "{jobs:?}");
    for job in jobs {
        let o = gitlab_run(d, &gitlab_job_lines(&gitlab, job).join("\n"), &envs);
        let err = text(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{job}: {err}");
        assert!(
            err.contains(&format!("{KUBECTL_VARIABLE} is {LATEST}")) && err.contains(&example),
            "{job}: {err}"
        );
        assert!(
            !d.join("curl.log").exists(),
            "{job}: the job downloaded a file before the check"
        );
    }
}

/// "The pipeline" of the page of GitLab names each variable of [`DOWNLOAD_VARIABLES`] and of
/// [`OPTION_VARIABLES`], outside its example of the variables.
#[test]
fn the_gitlab_page_names_each_variable_that_a_job_checks_before_the_install() {
    let section = page_section(&book_file(GITLAB_PAGE), "## The pipeline");
    let prose = outside_code_blocks(&section);
    let named = code_spans(&prose);
    for name in DOWNLOAD_VARIABLES.into_iter().chain(OPTION_VARIABLES) {
        assert!(
            named.contains(&name),
            "\"The pipeline\" of {GITLAB_PAGE} does not name {name}"
        );
    }
}

/// A shell with no `globstar` reads `releases/**/*.json` as `releases/*/*.json`. Each job that reads
/// `STRATA_RECORDS` runs its `script` lines with the variable set to two patterns. Each script of
/// the job and `git` are stand-ins, and a script prints its arguments.
#[test]
fn each_gitlab_job_of_the_records_gives_each_pattern_of_strata_records_to_its_script() {
    let gitlab = gitlab_drop_in();
    for job in records_jobs(&gitlab) {
        let r = release();
        let d = r.path();
        fake_bin(d, &[("git", "#!/bin/sh\n")]);
        // the shell finds this record for `releases/**/*.json`
        let prod = d.join("project/releases/prod");
        std::fs::create_dir_all(&prod).unwrap();
        std::fs::write(prod.join("eks.json"), "{}").unwrap();
        let scripts = d.join("project/.strata");
        std::fs::create_dir(&scripts).unwrap();
        for name in SHIPPED {
            executable(&scripts.join(name), "#!/bin/sh\necho \"$*\"\n");
        }
        let o = gitlab_run(
            d,
            &gitlab_lines(&gitlab, job, "script").join("\n"),
            &[
                (RECORDS_VARIABLE, "releases/**/*.json other/*.json"),
                ("CI_SERVER_HOST", "gitlab.example"),
            ],
        );
        let out = text(&o.stdout);
        assert!(o.status.success(), "{job}: {out}{}", text(&o.stderr));
        // one call of a script, and its first two arguments
        let calls: Vec<Vec<&str>> = out
            .lines()
            .map(|call| call.split_whitespace().take(2).collect())
            .collect();
        assert_eq!(
            calls,
            [["releases/**/*.json", "other/*.json"]],
            "{job}: {out}"
        );
    }
}

/// The repository is public, so a job of the GitLab drop-in installs strata with no token of strata
/// (#483). The page of the release gives the installer, and the API of GitHub gives the release, to
/// a request with no token. With `STRATA_TOKEN`, the log shows the token, so the log can show one.
#[test]
fn the_gitlab_drop_in_installs_strata_with_no_token() {
    let r = release();
    let d = r.path();
    let o = gitlab_install(d, &[]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert_eq!(
        text(&o.stdout).lines().last(),
        Some("strata 9.9.9"),
        "the job runs the binary of STRATA_BIN"
    );
    assert!(d.join("project/.strata/merge-gate.sh").exists());

    let gitlab = gitlab_drop_in();
    let (repo, version) = (
        gitlab_drop_in_variable(&gitlab, REPO_VARIABLE),
        gitlab_drop_in_variable(&gitlab, VERSION_VARIABLE),
    );
    let calls = std::fs::read_to_string(d.join("curl.log")).unwrap();
    let calls: Vec<&str> = calls.lines().collect();
    assert_eq!(
        calls.first().copied(),
        Some(
            format!("https://github.com/{repo}/releases/download/{version}/install-strata.sh")
                .as_str()
        ),
        "the job downloads the installer from the page of the release"
    );
    assert_eq!(
        calls.get(1).copied(),
        Some(format!("https://api.github.com/repos/{repo}/releases/tags/{version}").as_str()),
        "the installer reads the release of STRATA_VERSION"
    );
    let with_token: Vec<&&str> = calls
        .iter()
        .filter(|l| l.contains("Authorization"))
        .collect();
    assert!(
        with_token.is_empty(),
        "a request has a token: {with_token:?}"
    );

    std::fs::remove_file(d.join("curl.log")).unwrap();
    let o = gitlab_install(d, &[("STRATA_TOKEN", "a-token")]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let calls = std::fs::read_to_string(d.join("curl.log")).unwrap();
    assert!(
        calls.contains(&format!(
            "/releases/tags/{version} (Authorization: Bearer a-token)"
        )),
        "{calls}"
    );
}

// ---- merge-gate.sh ----------------------------------------------------------------------------

/// A repository with a main branch that holds `releases/dev.json`, and a branch `work` that
/// changes it. `main_side` is what another merge request put on main in the meantime.
struct Gate {
    dir: tempfile::TempDir,
}

impl Gate {
    fn new(base: &str, branch: &str, main_side: &str) -> Gate {
        Gate::build(base, branch, main_side, false)
    }

    /// The same, and the branch then merged main and kept its own record, which is what a hand
    /// merge of a conflict does. The branch carries main, and still pins its own version.
    fn merged_keeping_its_own(base: &str, branch: &str, main_side: &str) -> Gate {
        Gate::build(base, branch, main_side, true)
    }

    fn build(base: &str, branch: &str, main_side: &str, merge_ours: bool) -> Gate {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        init_repo(d);
        std::fs::create_dir(d.join("releases")).unwrap();
        std::fs::write(d.join("releases/dev.json"), base).unwrap();
        commit_all(d, "the record");
        git(d, &["checkout", "-q", "-b", "work"]);
        std::fs::write(d.join("releases/dev.json"), branch).unwrap();
        git(d, &["commit", "-qam", "the branch moves dev"]);
        git(d, &["checkout", "-q", "main"]);
        if main_side != base {
            std::fs::write(d.join("releases/dev.json"), main_side).unwrap();
            git(d, &["commit", "-qam", "another merge request moved dev"]);
        }
        // a remote named origin is this repository itself, which is what a fetch in CI reads
        git(d, &["remote", "add", "origin", d.to_str().unwrap()]);
        git(d, &["checkout", "-q", "work"]);
        if merge_ours {
            git(d, &["fetch", "-q", "origin", "main"]);
            git(
                d,
                &["merge", "-q", "-X", "ours", "--no-edit", "origin/main"],
            );
        }
        Gate { dir }
    }

    /// Write the record and commit it on the branch that is checked out.
    fn pin(&self, content: &str, message: &str) {
        std::fs::write(self.dir.path().join("releases/dev.json"), content).unwrap();
        git(self.dir.path(), &["commit", "-qam", message]);
    }

    /// What the gate reads to find a rollback a commit declares: the messages of the commits the
    /// branch carries and the target branch does not. A failure of a rollback test says nothing
    /// without this, because the gate only reports that it found no declaration.
    fn branch_messages(&self) -> String {
        let d = self.dir.path();
        let refs = git(d, &["log", "--oneline", "--all", "--decorate"]);
        let range = git(d, &["log", "--format=%B", "HEAD", "--not", "origin/main"]);
        format!(
            "\n-- git log --format=%B HEAD --not origin/main --\n{}\n-- every commit --\n{}",
            text(&range.stdout),
            text(&refs.stdout)
        )
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_env(args, &[])
    }

    /// The same run, with `env` after the other variables of the gate.
    ///
    /// The git isolation comes last.
    fn run_env(&self, args: &[&str], env: &[(&str, &std::path::Path)]) -> Output {
        let mut c = Command::new("bash");
        c.arg(script("ci/merge-gate.sh"))
            .args(args)
            .current_dir(self.dir.path())
            // a key in the ~/.palette.env of the machine must not reach the gate
            .env("HOME", self.dir.path())
            .env("STRATA_QUIET", "1")
            .env_remove("PALETTE_API_KEY")
            .env_remove("SPECTROCLOUD_APIKEY")
            // The script reads its target branch and its remote from the CI of the caller. A pull
            // request run of this repository sets GITHUB_BASE_REF. Without these lines, a test
            // gets the base of that run and not the base that it gives.
            .env_remove("GITHUB_BASE_REF")
            .env_remove("CI_MERGE_REQUEST_TARGET_BRANCH_NAME")
            .env_remove("STRATA_REMOTE");
        give_strata(&mut c, "STRATA_BIN").envs(env.iter().copied());
        isolate_git(&mut c).output_locked().unwrap()
    }
}

/// The record of fixture a with the pack kubernetes at each of `versions`, in the order given. All
/// carry one header, the way records written by one job do: the ref and the time are what the job
/// wrote, not the change.
fn gate_records_at(versions: &[&str]) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("raw");
    common::make_fixtures(&raw);
    versions
        .iter()
        .enumerate()
        .map(|(i, version)| {
            let name = format!("pin-{i}");
            common::rewrite(&raw.join("a"), &raw.join(&name), &[("1.29.4", version)]);
            let out = dir.path().join(format!("{name}.json"));
            snapshot_from_raw(&raw, &name, &out);
            let doc = std::fs::read_to_string(&out).unwrap();
            let doc = field(&doc, "\"ref\": \"", "releases/dev.json");
            field(&doc, "\"fetchedAt\": \"", "2026-09-17T00:00:00Z")
        })
        .collect()
}

/// The record of fixture a, the record the branch pins, and the later record another merge
/// request put on main. All three carry one header, the way records written by one job do.
fn gate_records() -> (String, String, String) {
    let mut records = gate_records_at(&["1.29.4", "1.30.2", "1.31.0"]).into_iter();
    let (base, branch, main_side) = (
        records.next().unwrap(),
        records.next().unwrap(),
        records.next().unwrap(),
    );
    assert_ne!(base, branch);
    assert_ne!(branch, main_side);
    (base, branch, main_side)
}

/// Replace the value that follows the first `key` in a JSON document.
fn field(doc: &str, key: &str, value: &str) -> String {
    let i = doc
        .find(key)
        .unwrap_or_else(|| panic!("no {key} in the document"))
        + key.len();
    let j = doc[i..].find('"').unwrap() + i;
    format!("{}{}{}", &doc[..i], value, &doc[j..])
}

#[test]
fn merge_gate_stops_a_branch_that_would_replace_a_newer_pin() {
    let (base, branch, main_side) = gate_records();
    // the branch settled the conflict by keeping its own record, so git merges and says nothing
    let g = Gate::merged_keeping_its_own(&base, &branch, &main_side);
    let o = g.run(&["releases/*.json", "--base", "main", "--no-verify"]);
    assert_eq!(
        o.status.code(),
        Some(1),
        "the gate is red:\n{}{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    let out = text(&o.stdout);
    assert!(
        out.contains("BEHIND: releases/dev.json replaces what main pinned with an older version"),
        "{out}"
    );
    assert!(
        out.contains("k8s/kubernetes: main has 1.31.0, the merge result has 1.30.2"),
        "the line names the pack and both versions:\n{out}"
    );
    assert!(
        out.contains("main never pinned this release in the last 50 commits of releases/dev.json"),
        "the evidence says this is not a return to anything main ran:\n{out}"
    );
    assert!(
        out.contains("the branch wrote this record before main moved to"),
        "the evidence says the author never saw the later release:\n{out}"
    );
    assert!(
        out.contains("Rollback: releases/dev.json to lab-profile@1.2.0"),
        "the report gives the line that declares a rollback:\n{out}"
    );
    assert!(
        text(&o.stderr).contains("1 record: 1 behind main"),
        "{}",
        text(&o.stderr)
    );
}

/// The red or green gate for a branch that moves the pin of kubernetes from `on_main` to
/// `on_branch`, with the output of the gate.
fn gate_for_pin_move(on_main: &str, on_branch: &str) -> (Output, String) {
    let records = gate_records_at(&[on_main, on_branch]);
    let g = Gate::new(&records[0], &records[1], &records[0]);
    let o = g.run(&["releases/*.json", "--base", "main", "--no-verify"]);
    let out = format!("{}{}", text(&o.stdout), text(&o.stderr));
    (o, out)
}

#[test]
fn merge_gate_reads_the_move_of_a_pin_from_a_pre_release_to_its_final_as_a_move_forward() {
    let (o, out) = gate_for_pin_move("1.30.2-g0123456789ab", "1.30.2");
    assert!(o.status.success(), "the gate is green:\n{out}");
    assert!(out.contains("1 record: 0 behind main"), "{out}");
}

#[test]
fn merge_gate_reads_the_move_of_a_pin_from_a_final_to_its_pre_release_as_a_move_back() {
    let (o, out) = gate_for_pin_move("1.30.2", "1.30.2-g0123456789ab");
    assert_eq!(o.status.code(), Some(1), "the gate is red:\n{out}");
    assert!(
        out.contains("k8s/kubernetes: main has 1.30.2, the merge result has 1.30.2-g0123456789ab"),
        "the line names the pack and both versions:\n{out}"
    );
}

#[test]
fn merge_gate_reads_the_order_of_two_pre_releases_and_of_a_move_to_a_later_version() {
    // the order is that of Semantic Versioning: 11 is above 2, and a later version is above a pre-release
    let (o, out) = gate_for_pin_move("1.30.2-rc.2", "1.30.2-rc.11");
    assert!(o.status.success(), "rc.11 is above rc.2:\n{out}");
    let (o, out) = gate_for_pin_move("1.30.2-rc.11", "1.30.2-rc.2");
    assert_eq!(o.status.code(), Some(1), "rc.2 is below rc.11:\n{out}");
    let (o, out) = gate_for_pin_move("1.30.2-rc.2", "1.31.0");
    assert!(o.status.success(), "1.31.0 is above 1.30.2-rc.2:\n{out}");
    let (o, out) = gate_for_pin_move("1.30.2+5", "1.30.2+4");
    assert!(o.status.success(), "build data has no precedence:\n{out}");
}

/// Issue #616. A version that does not parse reads as its first three numbers, as in Palette.
/// Issue #714: one or two numbers and a tail of text are a pre-release of the version of their
/// numbers.
#[test]
fn merge_gate_reads_a_version_that_does_not_parse_by_its_three_numbers_and_the_rest_as_a_move_back()
{
    let (o, out) = gate_for_pin_move("1.2.3.4", "1.3.0");
    assert!(o.status.success(), "1.3.0 is above 1.2.3.4:\n{out}");
    let (o, out) = gate_for_pin_move("1.3.0", "1.2.3.4");
    assert_eq!(o.status.code(), Some(1), "the gate is red:\n{out}");
    assert!(
        out.contains("k8s/kubernetes: main has 1.3.0, the merge result has 1.2.3.4"),
        "the line names the pack and both versions:\n{out}"
    );
    // a tail of text is below the version of its numbers
    let (o, out) = gate_for_pin_move("1.1.8.develop", "1.1.8");
    assert!(o.status.success(), "1.1.8 is above 1.1.8.develop:\n{out}");
    let (o, out) = gate_for_pin_move("1.1.10", "1.1.8.develop");
    assert_eq!(
        o.status.code(),
        Some(1),
        "1.1.8.develop is below 1.1.10:\n{out}"
    );
    // one or two numbers and a tail of text are below the version of the numbers, and above a
    // lower version
    let (o, out) = gate_for_pin_move("1.2.x", "1.3.0");
    assert!(o.status.success(), "1.3.0 is above 1.2.x:\n{out}");
    let (o, out) = gate_for_pin_move("1.1.10", "1.2.develop");
    assert!(o.status.success(), "1.2.develop is above 1.1.10:\n{out}");
    let (o, out) = gate_for_pin_move("1.2.0-rc.1", "1.2.develop");
    assert_eq!(
        o.status.code(),
        Some(1),
        "1.2.develop is below 1.2.0-rc.1:\n{out}"
    );
    let (o, out) = gate_for_pin_move("1.10.0", "1.2.develop");
    assert_eq!(
        o.status.code(),
        Some(1),
        "1.2.develop is below 1.10.0:\n{out}"
    );
}

/// A branch that deliberately returns the record to the release that main pinned before.
fn rollback_gate() -> (Gate, String) {
    let (base, branch, main_side) = gate_records();
    let g = Gate::merged_keeping_its_own(&base, &branch, &main_side);
    (g, base)
}

#[test]
fn merge_gate_passes_a_rollback_that_a_commit_declares() {
    let (g, base) = rollback_gate();
    g.pin(
        &base,
        "pin the release of last week\n\nRollback: releases/dev.json to lab-profile@1.2.0\n",
    );
    let o = g.run(&["releases/*.json", "--base", "main", "--no-verify"]);
    assert!(
        o.status.success(),
        "{}{}{}",
        text(&o.stdout),
        text(&o.stderr),
        g.branch_messages()
    );
    let out = text(&o.stdout);
    assert!(
        out.contains(
            "ROLLBACK: releases/dev.json returns to lab-profile@1.2.0, declared in a commit of the branch"
        ),
        "{out}{}",
        g.branch_messages()
    );
    assert!(
        out.contains("main pinned this release before, on "),
        "the evidence confirms that main ran this release:\n{out}"
    );
    assert!(
        text(&o.stderr).contains("1 record: 0 behind main, 1 declared rollback"),
        "{}",
        text(&o.stderr)
    );
}

/// A declaration the gate must find however long the branch log is. `git log | grep -q` answers
/// 141 under `set -o pipefail` when grep leaves at the first match and git log still has more to
/// write. A long log then turned a declared rollback into BEHIND. The long message here fills the
/// pipe, which makes that race certain instead of occasional.
#[test]
fn merge_gate_finds_a_declaration_behind_a_log_too_long_for_one_pipe() {
    let (g, base) = rollback_gate();
    // a log larger than one pipe buffer, so git log still has bytes to write when grep leaves.
    // One message must stay under the limit on a single argument, so this is several commits.
    // What they write does not matter: the gate reads the record of HEAD, which is written last.
    for filler in ["{}\n", "[]\n", "{ }\n", "[ ]\n"] {
        g.pin(
            filler,
            &format!(
                "a commit of the branch\n\n{}",
                "filler line\n".repeat(5_000)
            ),
        );
    }
    g.pin(
        &base,
        "pin the release of last week\n\nRollback: releases/dev.json to lab-profile@1.2.0\n",
    );
    let o = g.run(&["releases/*.json", "--base", "main", "--no-verify"]);
    assert!(
        o.status.success(),
        "a long log must not hide the declaration{}{}{}",
        text(&o.stdout),
        text(&o.stderr),
        g.branch_messages()
    );
    assert!(
        text(&o.stdout).contains("ROLLBACK: releases/dev.json returns to lab-profile@1.2.0"),
        "{}",
        text(&o.stdout)
    );
}

#[test]
fn merge_gate_passes_a_rollback_that_the_label_allows() {
    let (g, base) = rollback_gate();
    g.pin(&base, "pin the release of last week");
    let o = g.run(&[
        "releases/*.json",
        "--base",
        "main",
        "--no-verify",
        "--allow-rollback",
    ]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        text(&o.stdout).contains(
            "ROLLBACK: releases/dev.json returns to lab-profile@1.2.0, by the label on the merge request"
        ),
        "{}",
        text(&o.stdout)
    );
}

#[test]
fn merge_gate_stays_red_when_the_declaration_names_another_release() {
    let (g, base) = rollback_gate();
    g.pin(
        &base,
        "pin the release of last week\n\nRollback: releases/dev.json to lab-profile@9.9.9\n",
    );
    let o = g.run(&["releases/*.json", "--base", "main", "--no-verify"]);
    assert_eq!(
        o.status.code(),
        Some(1),
        "a declaration counts only for the release it names"
    );
    let out = text(&o.stdout);
    assert!(out.contains("BEHIND: releases/dev.json"), "{out}");
    // and the evidence still tells the reviewer that main ran this release before
    assert!(
        out.contains("main pinned this release before, on "),
        "{out}"
    );
}

#[test]
fn merge_gate_passes_a_branch_that_carries_the_target_branch_and_moves_forward() {
    let (base, branch, main_side) = gate_records();
    // the target branch did not move, and the branch moves the pin forward
    let g = Gate::new(&base, &branch, &base);
    let o = g.run(&["releases/*.json", "--base", "main", "--no-verify"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        text(&o.stderr).contains("the merge result is clear against main"),
        "{}",
        text(&o.stderr)
    );

    // and a branch that settled the conflict by taking the later record is clear too
    let g = Gate::merged_keeping_its_own(&base, &main_side, &main_side);
    let o = g.run(&["releases/*.json", "--base", "main", "--no-verify"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
}

#[test]
fn merge_gate_reads_a_conflict_as_a_release_and_leaves_the_checkout_alone() {
    let (base, branch, main_side) = gate_records();
    let g = Gate::new(&base, &branch, &main_side);
    let o = g.run(&["releases/*.json", "--base", "main", "--no-verify"]);
    assert_eq!(o.status.code(), Some(1));
    let out = text(&o.stdout);
    assert!(
        out.contains("CONFLICT: this branch does not merge origin/main cleanly"),
        "{out}"
    );
    assert!(out.contains("releases/dev.json"), "{out}");
    assert!(
        out.contains("1.31.0") && out.contains("1.30.2"),
        "the conflict is explained as the two releases:\n{out}"
    );
    let status = git(g.dir.path(), &["status", "--porcelain"]);
    assert!(
        text(&status.stdout).trim().is_empty(),
        "the merge is aborted, so the job leaves a clean checkout: {}",
        text(&status.stdout)
    );
}

#[test]
fn merge_gate_needs_a_target_branch_and_a_record() {
    let (base, branch, main_side) = gate_records();
    let g = Gate::new(&base, &branch, &main_side);
    let o = g.run(&["releases/*.json", "--no-verify"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("pass --base"),
        "{}",
        text(&o.stderr)
    );

    // a branch that merges cleanly, so the patterns are what is left to fail on
    let clean = Gate::new(&base, &branch, &base);
    let o = clean.run(&["releases/none/*.json", "--base", "main", "--no-verify"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("no record in the merge result matches"),
        "{}",
        text(&o.stderr)
    );
}

/// A record directly in `releases/` and a record in `releases/prod/` each move a pin back. The gate
/// runs with a pattern with `**`, a pattern with `*`, and a path, and each run names the records
/// that it finds.
#[test]
fn merge_gate_finds_the_records_that_strata_finds_for_a_pattern() {
    let (_, branch, main_side) = gate_records();
    let g = Gate::new(&main_side, &branch, &main_side);
    let d = g.dir.path();
    git(d, &["checkout", "-q", "main"]);
    std::fs::create_dir(d.join("releases/prod")).unwrap();
    std::fs::write(d.join("releases/prod/eu.json"), &main_side).unwrap();
    commit_all(d, "prod pins the later version");
    git(d, &["checkout", "-q", "work"]);
    git(d, &["merge", "-q", "--no-edit", "main"]);
    std::fs::write(d.join("releases/prod/eu.json"), &branch).unwrap();
    git(d, &["commit", "-qam", "the branch moves prod back"]);

    let behind = |pattern: &str| -> Vec<String> {
        let o = g.run(&[pattern, "--base", "main", "--no-verify"]);
        let out = text(&o.stdout);
        assert_eq!(
            o.status.code(),
            Some(1),
            "{pattern}: {out}{}",
            text(&o.stderr)
        );
        out.lines()
            .filter_map(|l| l.strip_prefix("BEHIND: "))
            .filter_map(|l| l.split_whitespace().next())
            .map(str::to_string)
            .collect()
    };
    assert_eq!(
        behind("releases/**/*.json"),
        ["releases/dev.json", "releases/prod/eu.json"]
    );
    assert_eq!(behind("releases/*.json"), ["releases/dev.json"]);
    assert_eq!(behind("releases/prod/*.json"), ["releases/prod/eu.json"]);
    assert_eq!(behind("releases/dev.json"), ["releases/dev.json"]);
}

#[test]
fn merge_gate_says_when_it_does_not_verify_and_finds_the_key_where_strata_does() {
    let (base, branch, _) = gate_records();
    // a branch that merges cleanly and moves no pin back, so verify is the only check left
    let g = Gate::new(&base, &branch, &base);

    let o = g.run(&["releases/*.json", "--base", "main", "--no-verify"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("not verified: --no-verify"),
        "{}",
        text(&o.stderr)
    );

    // no key anywhere: the gate omits verify, and the last line says so
    let o = g.run(&["releases/*.json", "--base", "main"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains(&format!("not verified: {NO_KEY}")),
        "{}",
        text(&o.stderr)
    );

    // a key in ~/.palette.env alone is a key, as strata reads it: the gate verifies. This address
    // answers nothing, so the record cannot be checked, and the gate fails closed.
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        home.path().join(".palette.env"),
        format!("PALETTE_API_KEY=k\nPALETTE_API={REFUSED}\nSTRATA_RETRIES=0\n"),
    )
    .unwrap();
    let o = g.run_env(
        &["releases/*.json", "--base", "main"],
        &[("HOME", home.path())],
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains("ERROR: releases/dev.json could not be checked"),
        "{}",
        text(&o.stdout)
    );
    assert!(
        text(&o.stderr).contains("1 did not verify"),
        "{}",
        text(&o.stderr)
    );
}

/// A `strata` for the gate. `verify` answers as for a record with a pack that has no upstream
/// digest, unless `--allow-no-digest` accepts it. Every other command is the real strata. Each
/// call of verify is logged.
const FAKE_UNVERIFIED_STRATA: &str = r#"#!/usr/bin/env bash
if [ "$1" != verify ]; then exec "$REAL_STRATA" "$@"; fi
echo "$*" >> "$FAKE_LOG"
case " $* " in *" --allow-no-digest "*) echo "OK: unchanged"; exit 0 ;; esac
case " $* " in
  *" --summary "*) echo '{"records":[{"path":"releases/dev.json","status":"unverified"}]}' ;;
  *) echo "UNVERIFIED: csi/csi-aws-ebs has no upstream digest" ;;
esac
exit 1
"#;

/// A `strata` of release 0.25.0 for the gate. It writes no `versionMove`: its schema of the
/// comparison lacks the field, and a comparison in JSON carries none. Every other answer is the
/// real strata.
const FAKE_OLD_STRATA: &str = r#"#!/usr/bin/env bash
case "$1" in
  schema) "$REAL_STRATA" "$@" | jq 'del(.. | .versionMove?)' ;;
  compare)
    case " $* " in
      *" json "*) "$REAL_STRATA" "$@" | jq 'del(.versionMove) | del(.packs[]?.versionMove)' ;;
      *) exec "$REAL_STRATA" "$@" ;;
    esac ;;
  *) exec "$REAL_STRATA" "$@" ;;
esac
"#;

#[test]
fn merge_gate_stops_with_exit_2_when_strata_is_older_than_the_script() {
    // a pin that moves back from 1.31.0 to 1.30.2: with the strata of 0.25.0 no move is backward,
    // so the gate was green
    let records = gate_records_at(&["1.31.0", "1.30.2"]);
    let g = Gate::new(&records[0], &records[1], &records[0]);
    let bin = tempfile::tempdir().unwrap();
    let old = bin.path().join("strata");
    executable(&old, FAKE_OLD_STRATA);
    let args = ["releases/*.json", "--base", "main", "--no-verify"];
    let o = g.run_env(&args, &[("STRATA_BIN", old.as_path())]);
    let err = text(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "{err}{}", text(&o.stdout));
    assert!(
        err.contains("merge-gate: strata is older than this script"),
        "{err}"
    );
    assert!(!text(&o.stdout).contains("BEHIND"), "{}", text(&o.stdout));

    // the strata of this release finds the backward pin
    let o = g.run(&args);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stdout));
    assert!(text(&o.stdout).contains("BEHIND"), "{}", text(&o.stdout));
}

#[test]
fn merge_gate_names_an_unverified_record_and_passes_allow_no_digest_on() {
    let (base, branch, _) = gate_records();
    let g = Gate::new(&base, &branch, &base);
    let bin = tempfile::tempdir().unwrap();
    let fake = bin.path().join("strata");
    executable(&fake, FAKE_UNVERIFIED_STRATA);
    let log = bin.path().join("verify.log");
    let run = |extra: &[&str]| {
        let mut c = Command::new("bash");
        c.arg(script("ci/merge-gate.sh"))
            .args(["releases/*.json", "--base", "main"])
            .args(extra)
            .current_dir(g.dir.path())
            .env("HOME", g.dir.path())
            .env("STRATA_BIN", &fake)
            .env("FAKE_LOG", &log)
            .env("STRATA_QUIET", "1")
            .env("PALETTE_API_KEY", "k")
            .env_remove("GITHUB_BASE_REF")
            .env_remove("CI_MERGE_REQUEST_TARGET_BRANCH_NAME")
            .env_remove("STRATA_REMOTE");
        give_strata(&mut c, "REAL_STRATA");
        isolate_git(&mut c).output_locked().unwrap()
    };

    // red, and the report says why: a pack with no digest, not a drift
    let o = run(&[]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(
        out.contains("UNVERIFIED: releases/dev.json holds a pack with no upstream digest"),
        "{out}"
    );
    assert!(out.contains("--allow-no-digest accepts it"), "{out}");
    assert!(!out.contains("DRIFTED"), "{out}");

    // the option reaches verify, and the gate is clear
    std::fs::remove_file(&log).unwrap();
    let o = run(&["--allow-no-digest"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let calls = lines_of(&log);
    assert!(
        !calls.is_empty() && calls.iter().all(|l| l.contains("--allow-no-digest")),
        "{calls:?}"
    );
}

// ---- verify-report.sh ------------------------------------------------------------------------

/// A `strata` for verify-report.sh. The call `verify --summary ...` answers from summary.json and
/// summary.exit. The call `verify <path> --format markdown` answers from <basename>.md, .err, and
/// .exit. All these files are under `FAKE_VERIFY`. This `strata` logs every call.
const FAKE_VERIFY_STRATA: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_VERIFY/strata.log"
[ "$1" = verify ] || exit 9
if [ "$2" = --summary ]; then
  cat "$FAKE_VERIFY/summary.json" 2>/dev/null
  cat "$FAKE_VERIFY/summary.err" >&2 2>/dev/null
  exit "$(cat "$FAKE_VERIFY/summary.exit")"
fi
key=$(basename "$2" .json)
cat "$FAKE_VERIFY/$key.md" 2>/dev/null
[ -f "$FAKE_VERIFY/$key.err" ] && cat "$FAKE_VERIFY/$key.err" >&2
exit "$(cat "$FAKE_VERIFY/$key.exit")"
"#;

/// The stand-ins of one script that opens issues: verify-report.sh or upstream-report.sh.
///
/// The directory holds a `strata` that answers from the files that a test puts there. Its `gh`
/// and `curl` log each call and keep each body there.
struct Report {
    script: PathBuf,
    dir: tempfile::TempDir,
}

impl Report {
    /// The stand-ins of the script `name` under scripts/, with `strata_stand_in` as its strata.
    fn new(name: &str, strata_stand_in: &str) -> Report {
        let dir = tempfile::tempdir().unwrap();
        fake_bin(
            dir.path(),
            &[
                ("strata", strata_stand_in),
                ("gh", FAKE_ISSUES_GH),
                ("curl", FAKE_GL_CURL),
            ],
        );
        Report {
            script: script(name),
            dir,
        }
    }

    /// verify-report.sh, with the strata that answers `verify`.
    fn verify() -> Report {
        Report::new("ci/verify-report.sh", FAKE_VERIFY_STRATA)
    }

    /// Write the file `name` where the stand-ins read it.
    fn put(&self, name: &str, body: &str) {
        std::fs::write(self.dir.path().join(name), body).unwrap();
    }

    /// Run the script with the stand-in `jq` `stand_in`: see [`JQ_1_6`] and [`JQ_STRICT_TRIM`].
    fn use_jq(&self, stand_in: &str) {
        executable(&self.dir.path().join("bin/jq"), stand_in);
    }

    /// The summary that strata prints for verify-report.sh, from (path, status, name, version)
    /// per record. Each record is of a profile version, so its subject is `name@version`.
    fn summary(&self, exit: i32, records: &[(&str, &str, &str, &str)]) {
        let records: Vec<serde_json::Value> = records
            .iter()
            .map(|(path, status, name, version)| {
                let subject = if name.is_empty() {
                    String::new()
                } else {
                    format!("{name}@{version}")
                };
                let mut r = serde_json::json!({"path": path, "status": status, "name": name,
                    "version": version, "subject": subject, "uid": UID_A,
                    "recordedAt": "2026-09-16T01:56:23Z"});
                if *status == "error" {
                    r["error"] = serde_json::json!({"kind": "api", "message": "GET /v1/clusterprofiles/64f0 failed with HTTP 404"});
                }
                r
            })
            .collect();
        self.put(
            "summary.json",
            &serde_json::json!({"schema": strata::ops::VERIFY_SUMMARY_SCHEMA, "records": records})
                .to_string(),
        );
        self.put("summary.exit", &exit.to_string());
    }

    /// The report and the exit code of `strata verify <path> --format markdown` for one record,
    /// for verify-report.sh.
    fn record(&self, key: &str, exit: i32, report: &str, err: &str) {
        self.put(&format!("{key}.md"), report);
        self.put(&format!("{key}.exit"), &exit.to_string());
        let e = self.dir.path().join(format!("{key}.err"));
        if err.is_empty() {
            let _ = std::fs::remove_file(e);
        } else {
            std::fs::write(e, err).unwrap();
        }
    }

    /// Run the script as a GitHub job does, with no variable of a GitLab job.
    fn run(&self, args: &[&str]) -> Output {
        self.run_with(args, &[])
    }

    /// Run the script with `envs` after the other variables.
    fn run_with(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        // a test reads the calls of one run, not of the runs before it. An empty log means no call,
        // and `lines_of` stops the test when the log is gone.
        let _ = std::fs::remove_file(self.dir.path().join("since-used.json"));
        for f in ["gh.log", "strata.log", "curl.log"] {
            std::fs::write(self.dir.path().join(f), "").unwrap();
        }
        let mut c = Command::new("bash");
        c.arg(&self.script)
            .args(args)
            .env("PATH", path_with(&self.dir.path().join("bin")))
            .env("FAKE_VERIFY", self.dir.path())
            .env_remove("STRATA_BIN")
            .env_remove("GITHUB_REPOSITORY")
            .envs(envs.iter().copied());
        c.output_locked().unwrap()
    }

    /// Run the script as a GitLab job does: the stand-in curl answers from the same directory,
    /// so its log is there too.
    fn run_gitlab(&self, args: &[&str]) -> Output {
        let dir = self.dir.path().display().to_string();
        self.run_with(args, &gitlab_job(&dir))
    }

    /// The lines of the log `name` of a stand-in, or none when it made no call.
    fn log(&self, name: &str) -> Vec<String> {
        lines_of(&self.dir.path().join(name))
    }

    /// The body or comment handed to gh on the call with this 1-based number.
    fn handed(&self, kind: &str, call: usize) -> String {
        handed_in(self.dir.path(), kind, call)
    }
}

#[test]
fn verify_report_opens_one_issue_per_record_that_did_not_verify_and_closes_it_once_it_does() {
    let d = Report::verify();
    d.summary(
        2,
        &[
            ("releases/a.json", "unchanged", "lab-profile", "1.2.0"),
            ("releases/b.json", "drifted", "lab-profile", "1.3.0"),
            ("releases/c.json", "error", "lab-profile", "1.0.0"),
        ],
    );
    d.record("b", 1, "## lab-profile@1.3.0\n\n**Result:** CHANGED\n", "");
    d.record(
        "c",
        2,
        "",
        "strata: GET /v1/clusterprofiles/64f0 failed with HTTP 404\n",
    );

    // first run: no issues yet, and no label
    let o = d.run(&["releases/*.json", "--repo", "o/r"]);
    assert_eq!(
        o.status.code(),
        Some(2),
        "a record that could not be checked: {}",
        text(&o.stderr)
    );
    assert_eq!(
        d.log("strata.log"),
        vec![
            "verify --summary --quiet --format json releases/*.json",
            "verify releases/b.json --quiet --format markdown",
            "verify releases/c.json --quiet --format markdown",
        ],
        "one summary, then each record that did not verify on its own for its report"
    );
    let calls = d.log("gh.log");
    assert_eq!(calls.len(), 5, "{calls:#?}");
    assert!(
        calls[0].starts_with("issue list --repo o/r --label strata-drift --state open"),
        "{}",
        calls[0]
    );
    assert!(
        calls[1].starts_with("label list --repo o/r"),
        "{}",
        calls[1]
    );
    assert!(
        calls[2].starts_with("label create strata-drift --repo o/r"),
        "{}",
        calls[2]
    );
    assert!(
        calls[3].starts_with("issue create --repo o/r --title strata verify: lab-profile@1.3.0 drifted (releases/b.json)"),
        "{}",
        calls[3]
    );
    assert!(calls[3].contains("--label strata-drift"), "{}", calls[3]);
    assert!(
        !calls[3].contains("--milestone"),
        "the shipped script sets no milestone: {}",
        calls[3]
    );
    let b = d.handed("body", 4);
    assert!(
        b.starts_with("<!-- strata-verify: releases/b.json -->\n"),
        "{b}"
    );
    assert!(
        b.contains("`strata verify releases/b.json` reports drift"),
        "{b}"
    );
    assert!(
        b.contains("**Result:** CHANGED"),
        "the report is in the issue: {b}"
    );
    assert!(
        calls[4].starts_with(
            "issue create --repo o/r --title strata verify: releases/c.json could not be checked"
        ),
        "{}",
        calls[4]
    );
    let c = d.handed("body", 5);
    assert!(
        c.starts_with("<!-- strata-verify: releases/c.json -->\n"),
        "{c}"
    );
    assert!(
        c.contains("api: GET /v1/clusterprofiles/64f0 failed with HTTP 404"),
        "{c}"
    );
    let err = text(&o.stderr);
    assert!(
        err.contains("3 records: 1 unchanged, 1 drifted, 1 could not be checked; opened #41 for releases/b.json; opened #42 for releases/c.json"),
        "{err}"
    );
    assert!(
        !err.contains('✓'),
        "gh's success messages stay out of the report: {err}"
    );

    // second run: b still drifts, c verifies again, a keeps verifying and has an old issue; an
    // issue for a record not given stays open
    d.summary(
        1,
        &[
            ("releases/a.json", "unchanged", "lab-profile", "1.2.0"),
            ("releases/b.json", "drifted", "lab-profile", "1.3.0"),
            ("releases/c.json", "error", "lab-profile", "1.0.0"),
        ],
    );
    d.record(
        "b",
        1,
        "## lab-profile@1.3.0\n\n**Result:** CHANGED, again\n",
        "",
    );
    d.record("c", 0, "", "");
    d.put(
        "issues.json",
        r#"[{"number":7,"title":"old","body":"<!-- strata-verify: releases/a.json -->\nold"},
            {"number":41,"title":"t","body":"<!-- strata-verify: releases/b.json -->\r\nedited on the web"},
            {"number":42,"title":"t","body":"<!-- strata-verify: releases/c.json -->\nold"},
            {"number":50,"title":"t","body":"<!-- strata-verify: releases/other.json -->\nold"}]"#,
    );
    let o = d.run(&["releases/*.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let calls = d.log("gh.log");
    assert_eq!(calls.len(), 4, "{calls:#?}");
    assert!(
        calls[1].starts_with("issue close 7 --repo o/r --comment"),
        "{}",
        calls[1]
    );
    assert!(
        d.handed("comment", 2).contains("`releases/a.json` verifies again: lab-profile@1.2.0 is unchanged since 2026-09-16T01:56:23Z"),
        "{}",
        d.handed("comment", 2)
    );
    assert!(
        calls[2].starts_with("issue edit 41 --repo o/r --title strata verify: lab-profile@1.3.0 drifted (releases/b.json)"),
        "{}",
        calls[2]
    );
    assert!(d.handed("body", 3).contains("CHANGED, again"));
    assert!(
        calls[3].starts_with("issue close 42 --repo o/r --comment"),
        "{}",
        calls[3]
    );
    assert!(
        calls
            .iter()
            .all(|c| !c.contains(" 50 ") && !c.starts_with("issue create")),
        "exactly one issue per record, and none touched for a record not given: {calls:#?}"
    );
    assert!(
        text(&o.stderr).contains("3 records: 2 unchanged, 1 drifted, 0 could not be checked; closed #7 for releases/a.json; updated #41 for releases/b.json; closed #42 for releases/c.json"),
        "{}",
        text(&o.stderr)
    );
    assert!(!text(&o.stderr).contains('✓'), "{}", text(&o.stderr));

    // a host call that fails stops the script and shows what the host said
    d.put(
        "issues.json",
        r#"[{"number":99,"title":"t","body":"<!-- strata-verify: releases/a.json -->\nold"}]"#,
    );
    let o = d.run(&["releases/*.json", "--repo", "o/r"]);
    assert_ne!(o.status.code(), Some(0));
    assert!(
        text(&o.stderr).contains("Could not resolve to an issue with the number of 99"),
        "{}",
        text(&o.stderr)
    );

    // a clean run with no open issues only lists them
    d.summary(
        0,
        &[("releases/a.json", "unchanged", "lab-profile", "1.2.0")],
    );
    d.put("issues.json", "[]");
    let o = d.run(&["releases/a.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(d.log("gh.log").len(), 1);
}

/// The title of an issue and the comment of its close name a record of four profiles by their
/// count (#851). These are the words of the heading of `compare`. The script reads `subject` of
/// the summary that strata writes, and not the joined names and versions.
#[test]
fn verify_report_names_a_record_of_four_profiles_by_their_count_in_the_title_and_the_close() {
    let raw = tempfile::tempdir().unwrap();
    make_fixtures(raw.path());
    let api = serve_four_profiles(raw.path());
    let record = snapshot_of_ref(&api, &cluster_ref(CLUSTER_UID, None, false), "t0").unwrap();
    let heading = "4 profiles on cluster lab-cluster";
    assert_eq!(record.source.title(), heading);
    let d = Report::verify();
    // the summary that strata writes for the record, and the path of the record in it
    let summary = |s: strata::ops::VerifySummary| -> String {
        d.put("summary.json", &serde_json::to_string(&s).unwrap());
        d.put("summary.exit", &s.exit_code().to_string());
        s.records[0].path.clone()
    };

    // the cluster runs two of the four profiles now, so the record drifts
    let moved = serve_cluster(strata::api::MemoryApi::new(), raw.path(), "cluster-merged");
    let path = summary(verify_summary(&record, &moved));
    d.record(
        "record",
        1,
        &format!("## {heading}\n\n**Result:** CHANGED\n"),
        "",
    );
    d.put("issues.json", "[]");
    let o = d.run(&["runs/*.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let calls = d.log("gh.log");
    assert!(
        calls.iter().any(|c| c.starts_with(&format!(
            "issue create --repo o/r --title strata verify: {heading} drifted ({path})"
        ))),
        "{calls:#?}"
    );

    // the cluster runs the four profiles again, so the record verifies and its issue closes
    let path = summary(verify_summary(&record, &api));
    d.put(
        "issues.json",
        &serde_json::json!([{"number": 7, "title": "t",
            "body": format!("<!-- strata-verify: {path} -->\nold")}])
        .to_string(),
    );
    let o = d.run(&["runs/*.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let calls = d.log("gh.log");
    assert!(
        calls[1].starts_with("issue close 7 --repo o/r --comment"),
        "{calls:#?}"
    );
    let comment = d.handed("comment", 2);
    assert!(
        comment.contains(&format!(
            "`{path}` verifies again: {heading} is unchanged since t0"
        )),
        "{comment}"
    );
    for out in [calls.join("\n"), comment] {
        assert!(!out.contains("lab-profile+lab-addons"), "{out}");
    }
}

#[test]
fn verify_report_opens_updates_and_closes_gitlab_issues_the_same_way() {
    let d = Report::verify();
    d.summary(
        2,
        &[
            ("releases/a.json", "unchanged", "lab-profile", "1.2.0"),
            ("releases/b.json", "drifted", "lab-profile", "1.3.0"),
            ("releases/c.json", "error", "lab-profile", "1.0.0"),
        ],
    );
    d.record("a", 0, "", "");
    d.record("b", 1, "| `~` | k8s | `kubernetes` |\n", "");
    d.record(
        "c",
        2,
        "",
        "api: GET /v1/clusterprofiles/64f0 failed with HTTP 404\n",
    );
    // one issue is already open for the record that verifies again, and one for the record that
    // still cannot be checked
    d.put(
        "gl-issues.json",
        r#"[{"iid": 7, "title": "strata verify: lab-profile@1.2.0 drifted (releases/a.json)",
             "description": "<!-- strata-verify: releases/a.json -->\nan older report"},
            {"iid": 9, "title": "strata verify: releases/c.json could not be checked",
             "description": "<!-- strata-verify: releases/c.json -->\nan older report"}]"#,
    );

    let o = d.run_gitlab(&["releases/*.json"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    let calls = d.log("curl.log");
    assert!(
        calls[0].starts_with("GET /projects/42/issues?labels=strata-drift&state=opened"),
        "{calls:?}"
    );
    // the record that verifies again is answered with a note and then closed
    let note = calls
        .iter()
        .position(|c| {
            c.starts_with("POST /projects/42/issues/7/notes body=`releases/a.json` verifies again")
        })
        .expect("the closing comment says why");
    let close = calls
        .iter()
        .position(|c| c == "PUT /projects/42/issues/7 state_event=close")
        .expect("and then the issue closes");
    assert!(note < close, "{calls:?}");
    // the record that drifted has no issue yet, so the label comes first and the issue is new
    let label = calls
        .iter()
        .position(|c| c.starts_with("POST /projects/42/labels name=strata-drift"))
        .expect("a label the project lacks is created first");
    let open = calls
        .iter()
        .position(|c| {
            c.starts_with("POST /projects/42/issues title=strata verify: lab-profile@1.3.0 drifted (releases/b.json)")
                && c.contains("labels=strata-drift")
        })
        .expect("the new issue carries the label");
    assert!(label < open, "{calls:?}");
    // the record that still cannot be checked updates the issue it already has
    assert!(
        calls.iter().any(|c| c.starts_with(
            "PUT /projects/42/issues/9 title=strata verify: releases/c.json could not be checked"
        )),
        "{calls:?}"
    );
    assert!(
        !calls.iter().any(|c| c.starts_with("POST /projects/42/issues title=strata verify: releases/c.json")),
        "no second issue for a record that has one: {calls:?}"
    );
    assert!(
        text(&o.stderr).contains("3 records: 1 unchanged, 1 drifted, 1 could not be checked"),
        "{}",
        text(&o.stderr)
    );
}

/// What a `strata` that checked nothing prints on standard output: nothing, or only white space.
const PRINTED_NOTHING: [&str; 2] = ["", " \n"];

/// The exit codes that a `strata` that checked nothing can have: a crash gives 2, and a `strata`
/// that fails without a code gives 0.
const EXITS_OF_NOTHING: [&str; 2] = ["0", "2"];

#[test]
fn verify_report_touches_no_issue_when_verify_checks_nothing() {
    for old_jq in [false, true] {
        for printed in PRINTED_NOTHING {
            for exit in EXITS_OF_NOTHING {
                let d = Report::verify();
                if old_jq {
                    d.use_jq(JQ_1_6);
                }
                d.put("summary.json", printed);
                d.put(
                    "summary.err",
                    r#"{"error":{"kind":"pattern","message":"'releases/*.json' matched no files"}}"#,
                );
                d.put("summary.exit", exit);
                let o = d.run(&["releases/*.json", "--repo", "o/r"]);
                let case =
                    format!("old jq: {old_jq}, strata printed {printed:?} and exited {exit}");
                assert_eq!(o.status.code(), Some(2), "{case}");
                assert!(d.log("gh.log").is_empty(), "{case}: {:?}", d.log("gh.log"));
                let err = text(&o.stderr);
                assert!(err.contains("matched no files"), "{case}: {err}");
                assert!(
                    err.contains(&format!(
                        "verify-report: strata verify checked nothing (exit {exit})"
                    )),
                    "{case}: {err}"
                );
            }
        }
    }
}

/// The stand-in `jq`s that a run of a script uses. They are the `jq` of the machine and the `jq`
/// of `ubuntu-latest`, which stops on a null in `rtrimstr`.
fn jq_stand_ins() -> [(&'static str, Option<&'static str>); 2] {
    [
        ("the jq of the machine", None),
        ("the jq of ubuntu-latest", Some(JQ_STRICT_TRIM)),
    ]
}

#[test]
fn the_jq_of_ubuntu_latest_stops_on_a_null_in_rtrimstr_and_trims_a_string() {
    let dir = tempfile::tempdir().unwrap();
    let bin = fake_bin(dir.path(), &[("jq", JQ_STRICT_TRIM)]);
    let jq = |program: &str| {
        Command::new(bin.join("jq"))
            .args(["-n", "-c", program])
            .env("PATH", path_with(&bin))
            .output_locked()
            .unwrap()
    };
    let o = jq(r#"null | rtrimstr("\r")"#);
    assert!(!o.status.success(), "{}", text(&o.stdout));
    assert!(
        text(&o.stderr).contains("endswith() requires string inputs"),
        "{}",
        text(&o.stderr)
    );
    let o = jq(r#"["a\r", "b", ""] | map(rtrimstr("\r"))"#);
    assert_eq!(
        text(&o.stdout),
        "[\"a\",\"b\",\"\"]\n",
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn verify_report_goes_on_when_an_open_issue_has_no_text_in_its_body() {
    // GitHub gives `"body": null` for an issue that a person opens with no text
    for (jq, stand_in) in jq_stand_ins() {
        let d = Report::verify();
        if let Some(stand_in) = stand_in {
            d.use_jq(stand_in);
        }
        d.summary(
            1,
            &[
                ("releases/a.json", "unchanged", "lab-profile", "1.2.0"),
                ("releases/b.json", "drifted", "lab-profile", "1.3.0"),
            ],
        );
        d.record("b", 1, "**Result:** CHANGED\n", "");
        d.put(
            "issues.json",
            r#"[{"number":3,"title":"t","body":null},
                {"number":4,"title":"t","body":""},
                {"number":7,"title":"t","body":"<!-- strata-verify: releases/a.json -->\nold"}]"#,
        );
        let o = d.run(&["releases/*.json", "--repo", "o/r"]);
        assert_eq!(o.status.code(), Some(1), "{jq}: {}", text(&o.stderr));
        let calls = d.log("gh.log");
        assert!(
            calls
                .iter()
                .any(|c| c.starts_with("issue close 7 --repo o/r")),
            "{jq}: the issue of a record that verifies closes: {calls:#?}"
        );
        assert!(
            calls
                .iter()
                .any(|c| c.starts_with("issue create --repo o/r")),
            "{jq}: the record that drifted gets an issue: {calls:#?}"
        );
        assert!(
            calls
                .iter()
                .all(|c| !c.starts_with("issue close 3 ") && !c.starts_with("issue close 4 ")),
            "{jq}: an issue with no text is not touched: {calls:#?}"
        );
    }
}

#[test]
fn verify_report_dry_run_prints_each_report_and_calls_no_host() {
    let d = Report::verify();
    d.summary(
        1,
        &[
            ("releases/a.json", "unchanged", "lab-profile", "1.2.0"),
            ("releases/b.json", "drifted", "lab-profile", "1.3.0"),
        ],
    );
    d.record("b", 1, "**Result:** CHANGED\n", "");
    let o = d.run(&["releases/*.json", "--dry-run"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(d.log("gh.log").is_empty(), "{:?}", d.log("gh.log"));
    let out = text(&o.stdout);
    assert!(
        out.contains("<!-- strata-verify: releases/b.json -->"),
        "{out}"
    );
    assert!(out.contains("**Result:** CHANGED"), "{out}");
    let err = text(&o.stderr);
    assert!(
        err.contains(
            "a run with no --dry-run closes the open issue for releases/a.json, if one is open"
        ),
        "{err}"
    );
    assert!(
        err.contains("a run with no --dry-run opens or updates the issue for releases/b.json"),
        "{err}"
    );
    // each note says what a run with no --dry-run does, in ASD-STE100 (#879)
    assert!(!err.contains("would"), "{err}");
}

/// The criterion of #832: the issue of a record that strata could not check shows the error as
/// text. The error can quote an answer with tags of HTML. A line of three backticks in the output
/// of strata does not end the block of the output.
#[test]
fn verify_report_shows_each_tag_of_an_answer_in_the_error_of_a_record_as_text() {
    let d = Report::verify();
    d.summary(2, &[("releases/c.json", "error", "lab-profile", "1.0.0")]);
    let message = format!("GET /v1/x failed with HTTP 403: {}", common::ANSWER_TAGS);
    let mut summary = read_json(&d.dir.path().join("summary.json"));
    summary["records"][0]["error"]["message"] = serde_json::json!(message);
    d.put("summary.json", &summary.to_string());
    d.record(
        "c",
        2,
        "",
        &format!("strata: {message}\n```\n{}\n", common::ANSWER_TAGS),
    );
    let o = d.run(&["releases/*.json", "--dry-run"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    let body = out
        .strip_prefix("<!-- strata-verify: releases/c.json -->\n")
        .unwrap_or_else(|| panic!("the marker starts the body:\n{out}"));
    assert!(
        body.contains(&format!(
            ": api: GET /v1/x failed with HTTP 403: {}\n",
            strata::text::html_text(common::ANSWER_TAGS)
        )),
        "{body}"
    );
    assert!(body.contains("\n````\nstrata: GET /v1/x"), "{body}");
    common::assert_only_strata_tags(&common::outside_code_blocks(body));
}

/// A name, a version, or a tag of an answer with tags of HTML and a backtick. A code span that
/// counts no backtick ends at the backtick, and the tags after it are HTML.
fn with_tags(value: &str) -> String {
    format!("{value}`{}", common::ANSWER_TAGS)
}

/// Make sure that GitHub shows each tag of an answer as text in `markdown`, a body or a comment of
/// a report script. The marker and the state at the start of a body are each one whole comment of
/// HTML, with no tag. A code span or a code block shows a tag as text.
fn assert_issue_shows_tags_as_text(markdown: &str) {
    let mut rest = markdown;
    while let Some(comment) = rest.strip_prefix("<!-- ") {
        let (line, next) = comment.split_once('\n').unwrap_or((comment, ""));
        assert!(
            line.ends_with(" -->") && !line.contains('<') && line.matches("-->").count() == 1,
            "one whole comment with no tag: <!-- {line}"
        );
        rest = next;
    }
    common::assert_only_strata_tags(&common::without_code(&common::outside_code_blocks(rest)));
}

/// The criterion of #832: each body and each comment of verify-report.sh shows each text of a
/// record as text. The name and the version hold tags of HTML and a backtick. The path holds a
/// tag, a backtick, and the end of a comment of HTML.
#[test]
fn verify_report_shows_the_tags_and_the_backtick_of_a_record_as_text_in_each_issue_and_comment() {
    use strata::text::{code_span, html_text, markdown_cell};
    let d = Report::verify();
    let key = |k: &str| format!("{k}` --> <b>");
    let path = |k: &str| format!("releases/{}.json", key(k));
    let (name, version) = (with_tags("lab-profile"), with_tags("1.2.0"));
    let paths = [path("a"), path("b"), path("c"), path("e")];
    let records: Vec<(&str, &str, &str, &str)> = paths
        .iter()
        .zip(["unchanged", "drifted", "unverified", "error"])
        .map(|(p, status)| (p.as_str(), status, name.as_str(), version.as_str()))
        .collect();
    d.summary(2, &records);
    d.record(&key("b"), 1, "## a report\n\n**Result:** CHANGED\n", "");
    d.record(&key("c"), 1, "## a report\n\n**Result:** UNVERIFIED\n", "");
    d.record(&key("e"), 2, "", "strata: failed\n");
    let marker = |p: &str| format!("<!-- strata-verify: {} -->", html_text(p));
    let issue = serde_json::json!([{"number": 7, "title": "t", "body": format!("{}\nold", marker(&paths[0]))}]);
    d.put("issues.json", &issue.to_string());
    let o = d.run(&["releases/*.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));

    // the marker of the escaped path finds the issue, and the comment closes it
    let calls = d.log("gh.log");
    assert!(
        calls[1].starts_with("issue close 7 --repo o/r"),
        "{calls:#?}"
    );
    let comment = d.handed("comment", 2);
    assert!(
        comment.starts_with(&format!(
            "{} verifies again: {} is unchanged since 2026-09-16T01:56:23Z (checked ",
            code_span(&paths[0]),
            markdown_cell(&format!("{name}@{version}"))
        )),
        "{comment}"
    );
    assert_issue_shows_tags_as_text(&comment);

    // the issues of the other records: the calls after `label list` and `label create`
    for (call, p, said) in [
        (5, &paths[1], "reports drift"),
        (6, &paths[2], "cannot verify the record"),
        (7, &paths[3], "could not check the record"),
    ] {
        let body = d.handed("body", call);
        assert!(
            body.starts_with(&format!(
                "{}\n{} {said}, checked ",
                marker(p),
                code_span(&format!("strata verify {p}"))
            )),
            "{body}"
        );
        assert_issue_shows_tags_as_text(&body);
    }
}

#[test]
fn verify_report_opens_an_issue_for_an_unverified_record_and_passes_allow_no_digest_on() {
    let d = Report::verify();
    d.summary(
        1,
        &[
            ("releases/a.json", "unchanged", "lab-profile", "1.2.0"),
            ("releases/b.json", "unverified", "lab-profile", "1.3.0"),
        ],
    );
    d.record(
        "b",
        1,
        "**UNVERIFIED**: pack addon/x has no upstream digest\n",
        "",
    );
    let o = d.run(&["releases/*.json", "--dry-run"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.contains("cannot verify the record"), "{out}");
    assert!(out.contains("**UNVERIFIED**: pack addon/x"), "{out}");
    let err = text(&o.stderr);
    assert!(
        err.contains("a run with no --dry-run opens or updates the issue for releases/b.json: strata verify: lab-profile@1.3.0 cannot be verified (releases/b.json)"),
        "{err}"
    );
    assert!(
        err.contains("2 records: 1 unchanged, 0 drifted, 1 unverified, 0 could not be checked"),
        "{err}"
    );

    // the option reaches both calls of verify
    let o = d.run(&["releases/*.json", "--allow-no-digest", "--dry-run"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let log = d.log("strata.log");
    assert!(
        log.len() == 2 && log.iter().all(|l| l.contains("--allow-no-digest")),
        "{log:?}"
    );
}

#[test]
fn verify_report_asks_who_changed_a_record_that_drifted_and_puts_the_answer_in_its_issue() {
    let d = Report::verify();
    d.summary(
        1,
        &[
            ("releases/a.json", "unchanged", "lab-profile", "1.2.0"),
            ("releases/b.json", "drifted", "lab-profile", "1.3.0"),
        ],
    );
    // what `strata verify --who` adds to the report of a record that drifted
    d.record(
        "b",
        1,
        "**DRIFT**: published version lab-profile@1.3.0 differs\n\n**who:** 1 write in the audit log since the record\n\n- 2026-09-18T14:02:11.482Z John Doe (user) update\n",
        "",
    );

    // without the option, the check of the record asks for no audit log
    let o = d.run(&["releases/*.json", "--dry-run"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(
        d.log("strata.log").iter().all(|l| !l.contains("--who")),
        "{:?}",
        d.log("strata.log")
    );

    // with it, the check of each record that did not verify asks, and the summary does not
    let o = d.run(&["releases/*.json", "--who", "--dry-run"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let log = d.log("strata.log");
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(
        log[0].contains("--summary") && !log[0].contains("--who"),
        "{log:?}"
    );
    assert_eq!(
        log[1],
        "verify releases/b.json --quiet --format markdown --who"
    );
    let out = text(&o.stdout);
    assert!(out.contains("John Doe (user) update"), "{out}");
    assert!(
        out.starts_with("<!-- strata-verify: releases/b.json -->"),
        "{out}"
    );

    // the issue that a run opens holds the same body
    let o = d.run(&["releases/*.json", "--who", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let create = d
        .log("gh.log")
        .iter()
        .position(|l| l.starts_with("issue create"))
        .expect("an issue is opened")
        + 1;
    assert!(
        d.handed("body", create).contains("John Doe (user) update"),
        "{}",
        d.handed("body", create)
    );
}

#[test]
fn verify_report_opens_the_issue_of_a_drifted_record_when_palette_refuses_the_audit_log() {
    // The library prints the report for a key without the permission of the audit log. So the
    // script and the renderer cannot differ.
    let dir = tempfile::tempdir().unwrap();
    make_fixtures(dir.path());
    let recorded = strata::ops::snapshot_from_dir(&dir.path().join("a"), "a", "t0").unwrap();
    let denied = format!(r#"{{"code":"{}"}}"#, Denial::Route.as_str());
    let api = serve_fixture(strata::api::MemoryApi::new(), dir.path(), "b", UID_A).failing(
        profile_audits_route(UID_A, "t0"),
        403,
        denied.as_str(),
    );
    let options = strata::ops::VerifyOptions {
        who: true,
        ..Default::default()
    };
    let v = strata::ops::verify_with(
        &recorded,
        &strata::api::Palette::new(&api),
        "t1",
        &options,
        &strata::term::progress::Progress::silent(),
    )
    .unwrap();
    let verdict = markdown().verdict(&v.diff).unwrap();

    let d = Report::verify();
    d.summary(1, &[("releases/b.json", "drifted", "lab-profile", "1.3.0")]);
    // strata exits 1 for the drift: the refused audit log changes no status
    d.record("b", 1, &format!("{verdict}\n"), "");
    let o = d.run(&["releases/*.json", "--who", "--dry-run"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let (out, err) = (text(&o.stdout), text(&o.stderr));
    assert!(out.contains("**DRIFT**"), "{out}");
    assert!(
        out.contains(&format!(
            "who: not read: HTTP 403: {}",
            Denial::Route.as_str()
        )),
        "{out}"
    );
    assert!(
        err.contains("a run with no --dry-run opens or updates the issue for releases/b.json: strata verify: lab-profile@1.3.0 drifted"),
        "{err}"
    );
    assert!(!out.contains("could not check"), "{out}");
}
#[test]
fn live_scripts_refuse_a_strata_binary_older_than_the_sources() {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("examples/live");
    let release = root.path().join("target/release");
    for d in [&live, &release, &root.path().join("src")] {
        std::fs::create_dir_all(d).unwrap();
    }
    copy_scripts(
        root.path(),
        &["examples/live/lib.sh", "examples/live/common.sh"],
    );
    executable(
        &live.join("probe.sh"),
        "script=probe\n. \"$(dirname \"$0\")/lib.sh\"\necho ran \"$strata\"\n",
    );
    let strata = release.join("strata");
    executable(&strata, "#!/bin/sh\n");
    let source = root.path().join("src/lib.rs");
    std::fs::write(&source, "// changed after the build\n").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
    std::fs::File::options()
        .write(true)
        .open(&strata)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let probe = || {
        Command::new("bash")
            .arg(live.join("probe.sh"))
            .env_remove("STRATA_BIN")
            .output_locked()
            .unwrap()
    };

    let o = probe();
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    assert!(
        text(&o.stderr).contains(&format!(
            "probe: {} is older than {}; run just build",
            strata.display(),
            source.display()
        )),
        "{}",
        text(&o.stderr)
    );

    // rebuilt: the binary is newer than every source
    std::fs::File::options()
        .write(true)
        .open(&strata)
        .unwrap()
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5))
        .unwrap();
    let o = probe();
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));

    // a binary chosen with STRATA_BIN is the caller's to keep current
    std::fs::write(&source, "// changed again\n").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&source)
        .unwrap()
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
        .unwrap();
    let o = Command::new("bash")
        .arg(live.join("probe.sh"))
        .env("STRATA_BIN", &strata)
        .output_locked()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
}

/// The calls of `jq` that a script of the live example makes on an empty input, each with the exit
/// code it prints. lib.sh is the first argument.
const JQ_PROBE: &str = r#"
STRATA_BIN=/bin/true script=probe . "$1"
: | jq -e . > /dev/null;                          echo "empty input $?"
: > empty.json; jq -e '.a == 1' empty.json;       echo "empty file $?"
bash -c ': | jq -e . > /dev/null; echo "in bash -c $?"'
echo '{"a":1}' | jq -e '.a == 1' > /dev/null;     echo "true $?"
echo '{"a":1}' | jq -e '.a == 2' > /dev/null;     echo "false $?"
echo '{"a":1}' | jq -er '.b // empty' > /dev/null; echo "no output $?"
echo '{}' | jq -r '.a // empty';                  echo "no -e $?"
"#;

#[test]
fn live_scripts_take_jq_e_on_an_empty_input_as_a_failure_with_each_jq() {
    for old_jq in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let commands: &[(&str, &str)] = if old_jq { &[("jq", JQ_1_6)] } else { &[] };
        let bin = fake_bin(dir.path(), commands);
        let o = Command::new("bash")
            .args(["-c", JQ_PROBE, "probe"])
            .arg(live_script("lib.sh"))
            .current_dir(dir.path())
            .env("PATH", path_with(&bin))
            .env_remove("STRATA_BIN")
            .output_locked()
            .unwrap();
        assert_eq!(
            text(&o.stdout),
            "empty input 4\nempty file 4\nin bash -c 4\ntrue 0\nfalse 1\nno output 4\nno -e 0\n",
            "old jq: {old_jq}: {}",
            text(&o.stderr)
        );
    }
}

/// A `tofu` for lib.sh's applies: logs each call and has no outputs.
const FAKE_TOFU_APPLY: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_TF_LOG"
case "$*" in
  *"output -json"*) echo '{}' ;;
esac
"#;

/// Run the bash `probe` as the script `probe.sh` of `root`, where `tofu` is the stand-in
/// `fake_tofu`, which logs each call to `tf.log`. `env` adds variables. The probe sources lib.sh,
/// so it gets a key and a strata.
fn lib_probe(root: &Path, fake_tofu: &str, probe: &str, env: &[(&str, &str)]) -> Output {
    let bin = fake_bin(root, &[("tofu", fake_tofu)]);
    let script = root.join("probe.sh");
    executable(&script, &format!("#!/usr/bin/env bash\n{probe}\n"));
    Command::new(&script)
        .env("PATH", path_with(&bin))
        .env("WORK", root)
        .env("HOME", root)
        .env(KEY_VARS[0], "k")
        .env("STRATA_BIN", "/bin/true")
        .env("FAKE_TF_LOG", root.join("tf.log"))
        .envs(env.iter().copied())
        .output_locked()
        .unwrap()
}

#[test]
fn live_applies_take_the_script_flag_and_the_baseline_restore_turns_it_off() {
    let root = tempfile::tempdir().unwrap();
    let log = root.path().join("tf.log");
    for flag in ["true", "false"] {
        let _ = std::fs::remove_file(&log);
        let probe = format!(
            "cd \"$WORK\" && script=probe flag={flag} && . \"{}\" && hold_versions && apply -var addon_version=1.0.1 && apply_baseline && echo done",
            live_script("lib.sh").display()
        );
        let o = lib_probe(root.path(), FAKE_TOFU_APPLY, &probe, &[]);
        assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
        let calls = lines_of(&log);
        // each call starts with tf.sh's -chdir
        let applies: Vec<&str> = calls
            .iter()
            .filter_map(|c| c.split_once(' ').map(|(_, rest)| rest))
            .filter(|c| c.starts_with("apply "))
            .collect();
        // tf.sh reads one object at a time: Palette refuses a read now and then under a
        // parallel refresh.
        let with =
            "apply -parallelism=1 -input=false -auto-approve -no-color -var immutable_profiles=";
        assert_eq!(
            applies,
            [
                format!("{with}{flag}"),
                format!("{with}{flag} -var addon_version=1.0.1"),
                format!("{with}false"),
            ],
            "hold_versions and apply take the flag with no -target, read serially, and apply_baseline turns it off: {calls:?}"
        );
    }
}

/// A `tofu` for lib.sh's applies that refuses a read with [`OPERATION_FORBIDDEN_CODE`]: on each
/// apply with `FAKE_TF_ALWAYS` set, and else on each odd apply. It logs each call and has no
/// outputs.
fn fake_tofu_refused_read() -> String {
    format!(
        r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_TF_LOG"
case "$*" in
  *"output -json"*) echo '{{}}' ;;
  *" apply "*)
    applies=$(grep -c ' apply ' "$FAKE_TF_LOG")
    if [ -n "${{FAKE_TF_ALWAYS:-}}" ] || [ $((applies % 2)) = 1 ]; then
      echo "Error: {OPERATION_FORBIDDEN_CODE}"
      exit 1
    fi
    echo "Apply complete! Resources: 0 added, 0 changed, 0 destroyed." ;;
esac
"#
    )
}

/// `tf_apply` and `try_apply` of lib.sh run the apply of `tofu_apply`, which runs it again one
/// time after a refused read. `tf_apply` prints each line of a step, and `try_apply` prints only
/// the output of tofu. A second refusal is the result.
#[test]
fn tf_apply_and_try_apply_run_the_apply_again_one_time_after_a_refused_read() {
    let probe = format!(
        "cd \"$WORK\" && script=probe flag=false && . \"{lib}\" && EXPECTED_FAILURE={OPERATION_FORBIDDEN_CODE} tf_apply false -var a=1; echo \"apply $?\"; try_apply -var b=2 > try.txt; echo \"try $?\"",
        lib = live_script("lib.sh").display()
    );
    let again = format!("tofu apply again: Palette refused a read with {OPERATION_FORBIDDEN_CODE}");
    for always in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let env: &[(&str, &str)] = if always {
            &[("FAKE_TF_ALWAYS", "1")]
        } else {
            &[]
        };
        let o = lib_probe(root.path(), &fake_tofu_refused_read(), &probe, env);
        // the output of tofu: the refusal, and then the second answer
        let output = std::fs::read_to_string(root.path().join("try.txt")).unwrap();
        let refusals = output
            .lines()
            .filter(|l| l.contains(OPERATION_FORBIDDEN_CODE))
            .count();
        assert_eq!(
            (output.lines().count(), refusals),
            (2, if always { 2 } else { 1 }),
            "always: {always}: {output}"
        );
        let code = u8::from(always);
        let apply = format!("tofu apply -var immutable_profiles=false -var a=1\n{again}\n{output}");
        assert_eq!(
            text(&o.stdout),
            format!("{apply}apply {code}\ntry {code}\n"),
            "always: {always}: {}",
            text(&o.stderr)
        );
        let try_steps =
            format!("tofu apply -var immutable_profiles=false -var b=2\n{again}\n{output}");
        assert_eq!(
            std::fs::read_to_string(root.path().join("steps.log")).unwrap(),
            format!("{apply}{try_steps}"),
            "always: {always}"
        );
        let applies = lines_of(&root.path().join("tf.log"))
            .iter()
            .filter(|c| c.contains(" apply "))
            .count();
        assert_eq!(applies, 4, "always: {always}: two applies for each call");
    }
}

// ---- upstream-report.sh ----------------------------------------------------------------------

/// A `strata` for upstream-report.sh. The call `behind ...` prints report.json and exits with
/// report.exit. Both files are under `FAKE_VERIFY`. The call also keeps the file that `--since`
/// names as since-used.json. This `strata` logs every call.
const FAKE_BEHIND_STRATA: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_VERIFY/strata.log"
[ "$1" = behind ] || exit 9
prev=""
for a in "$@"; do
  [ "$prev" = "--since" ] && cp "$a" "$FAKE_VERIFY/since-used.json"
  prev="$a"
done
cat "$FAKE_VERIFY/report.json"
exit "$(cat "$FAKE_VERIFY/report.exit")"
"#;

impl Report {
    /// upstream-report.sh, with the strata that answers `behind`.
    fn upstream() -> Report {
        Report::new("ci/upstream-report.sh", FAKE_BEHIND_STRATA)
    }

    /// The report that strata prints for upstream-report.sh: csi-aws-ebs pinned at 1.63.1 with
    /// `newer`, and kubernetes current.
    fn report(&self, exit: i32, newer: &[&str], arrived: Option<&[&str]>) {
        let mut csi = serde_json::json!({
            "name": "csi-aws-ebs", "layer": "csi", "registry": "Public Repo",
            "registryUid": "reg-public", "version": "1.63.1", "tag": "1.63.1",
            "pinnedBy": [{"path": "releases/dev.json", "subject": "aws-stack@1.1.0"}],
            "newer": newer.iter().map(|v| serde_json::json!({"version": v})).collect::<Vec<_>>(),
            "behind": !newer.is_empty(),
        });
        if let Some(first) = newer.first() {
            csi["bump"] = serde_json::json!({"to": first, "impact": "cluster-wide", "flags": ["IDENTITY", "AUTHORED"]});
        }
        if let Some(a) = arrived {
            csi["arrived"] = serde_json::json!(a);
        }
        let k8s = serde_json::json!({
            "name": "kubernetes", "layer": "k8s", "registry": "Public Repo",
            "registryUid": "reg-public", "version": "1.36.2", "tag": "1.36.2",
            "pinnedBy": [{"path": "releases/dev.json", "subject": "aws-stack@1.1.0"}],
            "newer": [], "behind": false,
        });
        self.put(
            "report.json",
            &serde_json::json!({"schema": strata::ops::BEHIND_SCHEMA, "tool": {"name": "strata", "version": "0.11.0"},
                "generatedAt": "2026-09-26T06:00:00Z", "records": ["releases/dev.json"],
                "pins": [csi, k8s], "summary": {"pins": 2, "behind": 1, "floating": 0, "errors": 0, "arrived": 0}})
            .to_string(),
        );
        self.put("report.exit", &exit.to_string());
    }
}

#[test]
fn upstream_report_opens_one_issue_per_pack_behind_names_what_arrived_and_closes_it_when_current() {
    let u = Report::upstream();
    // first run: csi-aws-ebs is behind, kubernetes is current, and no issue is open
    u.report(1, &["1.65.0"], None);
    let o = u.run(&["releases/*.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(
        u.log("strata.log"),
        ["behind --quiet --format json releases/*.json"],
        "no issue holds a previous run yet"
    );
    let calls = u.log("gh.log");
    assert_eq!(calls.len(), 4, "{calls:#?}");
    assert!(calls[0].starts_with("issue list --repo o/r --label strata-behind --state open"));
    assert!(
        calls[2].starts_with("label create strata-behind --repo o/r"),
        "{}",
        calls[2]
    );
    assert!(
        calls[3].starts_with(
            "issue create --repo o/r --title strata behind: csi-aws-ebs 1.63.1 behind 1.65.0 in Public Repo"
        ),
        "{}",
        calls[3]
    );
    assert!(
        !calls[3].contains("--milestone"),
        "the shipped script sets no milestone: {}",
        calls[3]
    );
    let body = u.handed("body", 4);
    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(lines[0], "<!-- strata-behind: csi-aws-ebs reg-public -->");
    assert!(
        lines[1].starts_with(
            "<!-- strata-behind-state: {\"generatedAt\":\"2026-09-26T06:00:00Z\",\"pins\":[{"
        ),
        "{}",
        lines[1]
    );
    assert!(
        body.contains("| `1.63.1` | 1.65.0 | 1.65.0: cluster-wide IDENTITY AUTHORED | - | `releases/dev.json` (aws-stack@1.1.0) |"),
        "{body}"
    );
    assert!(
        body.contains("this run is the first to find it behind"),
        "{body}"
    );
    assert!(
        text(&o.stderr).contains("2 packs: 1 behind, 1 current, 0 could not be checked; opened #41 for csi-aws-ebs in Public Repo"),
        "{}",
        text(&o.stderr)
    );

    // second run: the issue holds the first run, which goes to --since; 1.66.0 arrived since
    let issue = serde_json::json!([{"number": 41, "title": "t", "body": body}]);
    u.put("issues.json", &issue.to_string());
    u.report(1, &["1.66.0", "1.65.0"], Some(&["1.66.0"]));
    let o = u.run(&["releases/*.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let strata_call = &u.log("strata.log")[0];
    assert!(strata_call.contains("--since "), "{strata_call}");
    let previous = read_json(&u.dir.path().join("since-used.json"));
    assert_eq!(previous["schema"], strata::ops::BEHIND_SCHEMA);
    assert_eq!(previous["generatedAt"], "2026-09-26T06:00:00Z");
    assert_eq!(previous["pins"][0]["newer"][0]["version"], "1.65.0");
    let calls = u.log("gh.log");
    assert_eq!(calls.len(), 2, "{calls:#?}");
    assert!(
        calls[1].starts_with("issue edit 41 --repo o/r --title strata behind: csi-aws-ebs 1.63.1 behind 1.66.0 in Public Repo"),
        "{}",
        calls[1]
    );
    assert!(
        u.handed("body", 2)
            .contains("| 1.66.0, 1.65.0 | 1.66.0: cluster-wide IDENTITY AUTHORED | 1.66.0 |"),
        "{}",
        u.handed("body", 2)
    );
    assert!(
        u.handed("body", 2)
            .contains("**arrived** names the versions that arrived since")
    );

    // third run: the pin is current, so the issue closes
    u.report(0, &[], None);
    let o = u.run(&["releases/*.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let calls = u.log("gh.log");
    assert!(
        calls[1].starts_with("issue close 41 --repo o/r --comment"),
        "{calls:#?}"
    );
    assert!(u.handed("comment", 2).contains(
        "Each pin of `csi-aws-ebs` in Public Repo is at the newest version it can move to"
    ));
}

#[test]
fn upstream_report_writes_the_answer_of_palette_to_the_bump_as_behind_writes_it() {
    let u = Report::upstream();
    u.report(1, &["1.65.0"], None);
    let error = |pack: &str, code: &str, message: &str, clusters: &[&str]| serde_json::json!({"pack": pack, "code": code, "message": message, "clusters": clusters});
    let refuses = |errors: Vec<serde_json::Value>| {
        Some(serde_json::json!({"accepts": false, "errors": errors}))
    };
    let upgrade =
        |clusters: &[&str]| error("csi-aws-ebs", UPGRADE_NOT_SUPPORTED_CODE, "m", clusters);
    // the answer of Palette in the bump, and the message of a request that failed
    let cases = [
        (Some(serde_json::json!({"accepts": true})), None),
        (refuses(vec![upgrade(&["fred"])]), None),
        (refuses(vec![upgrade(&["fred", "wilma"])]), None),
        (refuses(vec![upgrade(&["betty", "fred", "wilma"])]), None),
        // an error that names no cluster gives its pack and its message, or only its message
        (
            refuses(vec![error(
                "csi-aws-ebs",
                "DisabledPacksForbidden",
                "m",
                &[],
            )]),
            None,
        ),
        (refuses(vec![error("", "NameInvalid", "m", &[])]), None),
        // one line for each error, and a message with the mark of a column
        (
            refuses(vec![
                upgrade(&["fred", "wilma"]),
                error("csi-aws-ebs", "DisabledPacksForbidden", "a | b", &[]),
            ]),
            None,
        ),
        // a request that failed, with no answer or with a refusal that stands
        (None, Some("HTTP 403: no access")),
        (
            refuses(vec![upgrade(&["fred"])]),
            Some("1 record of project prod was not asked"),
        ),
        // a message with tags of HTML shows each tag as text, as in the markdown of `behind`
        (
            refuses(vec![error(
                "csi-aws-ebs",
                "PackValidationFailed",
                common::ANSWER_TAGS,
                &[],
            )]),
            Some(common::ANSWER_TAGS),
        ),
    ];
    // the skip of a minor version of Kubernetes comes under the answer of Palette. It names the
    // next step, or only the next minor version (#623)
    let skip = MinorSkip::of("k8s", "kubernetes", "1.34.9", "1.36.2").unwrap();
    let next = MinorSkip {
        next_step: Some("1.35.6".to_string()),
        ..skip.clone()
    };
    let checks = [skip, next];
    let cases = cases
        .into_iter()
        .map(|(validation, failed)| (validation, failed, None))
        .chain(
            checks
                .into_iter()
                .map(|skip| (Some(serde_json::json!({"accepts": true})), None, Some(skip))),
        );
    for (validation, failed, skip) in cases {
        let mut report = read_json(&u.dir.path().join("report.json"));
        if let Some(validation) = validation {
            report["pins"][0]["bump"]["paletteValidation"] = validation;
        }
        if let Some(failed) = failed {
            report["pins"][0]["bump"]["paletteValidationError"] = serde_json::json!(failed);
        }
        if let Some(skip) = skip {
            report["pins"][0]["bump"]["updateChecks"] = serde_json::json!({"skippedMinor": skip});
        }
        u.put("report.json", &report.to_string());

        // the cell is the bump line of `behind --format markdown` without its "bump to", and then
        // the same lines under it
        let behind: strata::ops::BehindReport = serde_json::from_value(report).unwrap();
        let md = common::markdown().render_behind(&behind, false).unwrap();
        let row = md
            .lines()
            .find(|l| l.starts_with("| `csi-aws-ebs`"))
            .unwrap();
        let cell = cells(row)[4].strip_prefix("bump to ").unwrap();
        let o = u.run(&["releases/*.json", "--dry-run"]);
        assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
        let body = text(&o.stdout);
        assert!(
            body.contains(&format!("| 1.65.0 | {cell} | - |")),
            "{cell}\n{body}"
        );
    }

    // the cell, word for word
    let mut report = read_json(&u.dir.path().join("report.json"));
    report["pins"][0]["bump"]
        .as_object_mut()
        .unwrap()
        .remove("updateChecks");
    report["pins"][0]["bump"]["paletteValidation"] =
        refuses(vec![upgrade(&["betty", "fred", "wilma"])]).unwrap();
    report["pins"][0]["bump"]["paletteValidationError"] = serde_json::json!("m");
    u.put("report.json", &report.to_string());
    let o = u.run(&["releases/*.json", "--dry-run"]);
    assert!(
        text(&o.stdout).contains(&format!(
            "| 1.65.0 | 1.65.0: cluster-wide IDENTITY AUTHORED<br>palette refuses: \
             {UPGRADE_NOT_SUPPORTED_CODE} on clusters betty, fred, and wilma<br>palette gave no answer: m \
             | - |"
        )),
        "{}",
        text(&o.stdout)
    );

    // a report with no answer of Palette, as --no-impact writes it, keeps the cell as it was
    let mut report = read_json(&u.dir.path().join("report.json"));
    let bump = report["pins"][0]["bump"].as_object_mut().unwrap();
    bump.remove("paletteValidation");
    bump.remove("paletteValidationError");
    u.put("report.json", &report.to_string());
    let o = u.run(&["releases/*.json", "--dry-run"]);
    assert!(
        text(&o.stdout).contains("| 1.65.0 | 1.65.0: cluster-wide IDENTITY AUTHORED | - |"),
        "{}",
        text(&o.stdout)
    );
}

/// The criterion of #832: the issue of a pack that is behind shows each text of an answer as text.
/// These are the name of the registry, the error of a pin that strata could not check, and a
/// refusal of Palette. The state line holds the same texts, and a `-->` in a text does not end its
/// comment. So the next run reads the same pins.
#[test]
fn upstream_report_shows_each_tag_of_an_answer_as_text_and_keeps_the_state_line_whole() {
    let u = Report::upstream();
    u.report(1, &["1.65.0"], None);
    let answer = format!("{} -->", common::ANSWER_TAGS);
    let mut report = read_json(&u.dir.path().join("report.json"));
    let mut failed = report["pins"][0].clone();
    failed["version"] = serde_json::json!("1.62.0");
    failed["behind"] = serde_json::json!(false);
    failed["newer"] = serde_json::json!([]);
    failed.as_object_mut().unwrap().remove("bump");
    failed["error"] = serde_json::json!({"kind": "api",
        "message": format!("GET /v1/x failed with HTTP 403: {answer}")});
    report["pins"][0]["bump"]["paletteValidation"] = serde_json::json!({"accepts": false,
        "errors": [{"pack": "csi-aws-ebs", "code": "PackValidationFailed", "message": answer,
                    "clusters": []}]});
    report["pins"].as_array_mut().unwrap().push(failed);
    for pin in report["pins"].as_array_mut().unwrap() {
        if pin["name"] == "csi-aws-ebs" {
            pin["registry"] = serde_json::json!(common::ANSWER_TAGS);
        }
    }
    u.put("report.json", &report.to_string());
    let o = u.run(&["releases/*.json", "--dry-run"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    let body = text(&o.stdout);
    let lines: Vec<&str> = body.lines().collect();
    let state = lines[1]
        .strip_prefix("<!-- strata-behind-state: ")
        .and_then(|l| l.strip_suffix(" -->"))
        .unwrap_or_else(|| panic!("the second line holds the state:\n{body}"));
    assert!(!state.contains(['<', '>', '&']), "{state}");
    let state: serde_json::Value = serde_json::from_str(state).unwrap();
    assert_eq!(
        state["pins"][0]["bump"]["paletteValidation"]["errors"][0]["message"],
        answer.as_str()
    );
    let shown = lines[2..].join("\n");
    common::assert_answer_tags_as_text(&shown);
    let html = strata::text::html_text;
    for line in [
        format!("behind in {}, checked", html(common::ANSWER_TAGS)),
        format!(
            "<br>palette refuses: PackValidationFailed for pack csi-aws-ebs: {} |",
            html(&answer)
        ),
        format!(
            "| not checked: GET /v1/x failed with HTTP 403: {} |",
            html(&answer)
        ),
    ] {
        assert!(shown.contains(&line), "{line}\n{shown}");
    }

    // the next run gives the same pins to `strata behind --since`
    let issue = serde_json::json!([{"number": 41, "title": "t", "body": body}]);
    u.put("issues.json", &issue.to_string());
    let o = u.run(&["releases/*.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    let previous = read_json(&u.dir.path().join("since-used.json"));
    assert_eq!(previous["pins"], state["pins"]);
}

/// The criterion of #832: the body and the close comment of upstream-report.sh show each text of
/// an answer as text. The name of the pack, its version, and its floating tag hold tags of HTML
/// and a backtick. The path that pins it holds a backtick.
#[test]
fn upstream_report_shows_the_tags_and_the_backtick_of_a_pack_as_text_in_its_issue_and_comment() {
    use strata::text::{code_cell, code_span, html_text};
    let u = Report::upstream();
    let (name, version, tag) = (
        with_tags("csi-aws-ebs"),
        with_tags("1.63.1"),
        with_tags("latest"),
    );
    let path = "releases/a`b.json";
    let tagged = |newer: &[&str]| {
        u.report(if newer.is_empty() { 0 } else { 1 }, newer, None);
        let mut report = read_json(&u.dir.path().join("report.json"));
        let pin = &mut report["pins"][0];
        pin["name"] = serde_json::json!(name);
        pin["version"] = serde_json::json!(version);
        pin["floating"] = serde_json::json!(true);
        pin["tag"] = serde_json::json!(tag);
        pin["registry"] = serde_json::json!(common::ANSWER_TAGS);
        pin["pinnedBy"][0] = serde_json::json!({"path": path, "subject": common::ANSWER_TAGS});
        u.put("report.json", &report.to_string());
    };

    tagged(&["1.65.0"]);
    let o = u.run(&["releases/*.json", "--dry-run"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let body = text(&o.stdout);
    let marker = format!("<!-- strata-behind: {} reg-public -->\n", html_text(&name));
    assert!(body.starts_with(&marker), "{body}");
    let registry = html_text(common::ANSWER_TAGS);
    for line in [
        format!(
            "`strata behind` finds {} behind in {registry}, checked ",
            code_span(&name)
        ),
        format!(
            "| {} (floating tag {}) | 1.65.0 |",
            code_cell(&version),
            code_cell(&tag)
        ),
        format!("| - | {} ({registry}) |", code_cell(path)),
    ] {
        assert!(body.contains(&line), "{line}\n{body}");
    }
    assert_issue_shows_tags_as_text(&body);

    // the next run finds the issue by its marker, and the comment closes it
    let issue = serde_json::json!([{"number": 41, "title": "t", "body": body}]);
    u.put("issues.json", &issue.to_string());
    tagged(&[]);
    let o = u.run(&["releases/*.json", "--repo", "o/r"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let calls = u.log("gh.log");
    assert!(
        calls[1].starts_with("issue close 41 --repo o/r"),
        "{calls:#?}"
    );
    let comment = u.handed("comment", 2);
    assert!(
        comment.starts_with(&format!(
            "Each pin of {} in {registry} is at the newest version",
            code_span(&name)
        )),
        "{comment}"
    );
    assert_issue_shows_tags_as_text(&comment);
}

#[test]
fn upstream_report_dry_run_prints_each_issue_and_calls_no_host() {
    let u = Report::upstream();
    u.report(1, &["1.65.0"], None);
    let o = u.run(&["releases/*.json", "--dry-run", "--no-impact"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(u.log("gh.log").is_empty(), "no host call");
    assert_eq!(
        u.log("strata.log"),
        ["behind --quiet --format json --no-impact releases/*.json"]
    );
    assert!(text(&o.stdout).starts_with("<!-- strata-behind: csi-aws-ebs reg-public -->"));
    assert!(text(&o.stderr).contains(
        "a run with no --dry-run opens or updates the issue for csi-aws-ebs in Public Repo"
    ));
    assert!(
        text(&o.stderr)
            .contains("a run with no --dry-run closes the open issue for kubernetes in Public Repo, if one is open")
    );
    // each note says what a run with no --dry-run does, in ASD-STE100 (#879)
    assert!(!text(&o.stderr).contains("would"), "{}", text(&o.stderr));
}

/// The criterion of #854: the issue of a pin that is behind a newer minor version names the next
/// patch, from `nextPatch` of `strata behind`. The script splits no version. The patch is a text of
/// an answer, so each tag of HTML in it shows as text.
#[test]
fn upstream_report_names_the_next_patch_of_a_pin_that_is_behind_a_newer_minor_version() {
    let u = Report::upstream();
    u.report(1, &["1.65.0", "1.63.4"], None);
    let issue_with = |patch: &str| {
        let mut report = read_json(&u.dir.path().join("report.json"));
        report["pins"][0]["nextPatch"] = serde_json::json!(patch);
        u.put("report.json", &report.to_string());
        let o = u.run(&["releases/*.json", "--dry-run"]);
        assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
        text(&o.stdout)
    };
    let body = issue_with("1.63.4");
    assert!(
        body.contains(
            "| `1.63.1` | 1.65.0, 1.63.4; next patch 1.63.4 | 1.65.0: cluster-wide IDENTITY \
             AUTHORED | - |"
        ),
        "{body}"
    );
    // the state line keeps the field, so the next run gives it to `--since`
    assert!(
        body.lines()
            .nth(1)
            .unwrap()
            .contains("\"nextPatch\":\"1.63.4\""),
        "{body}"
    );

    let body = issue_with(common::ANSWER_TAGS);
    let cell = strata::text::markdown_cell(&format!(
        "1.65.0, 1.63.4; next patch {}",
        common::ANSWER_TAGS
    ));
    assert!(
        body.contains(&format!("| `1.63.1` | {cell} |")),
        "{cell}\n{body}"
    );
    let shown: Vec<&str> = body.lines().skip(2).collect();
    common::assert_answer_tags_as_text(&shown.join("\n"));
}

/// A dry run calls no host, so it needs no token. The three scripts that have a host agree on
/// this on GitLab too, where the token is the only credential.
#[test]
fn a_dry_run_on_gitlab_needs_no_token_in_each_script_that_has_a_host() {
    let no_token = [("GITLAB_TOKEN", "")];
    let not_asked = |o: &Output| {
        assert!(
            !text(&o.stderr).contains("set GITLAB_TOKEN"),
            "{}",
            text(&o.stderr)
        );
    };

    let h = host();
    let o = h.run_gitlab(&[&h.a, &h.b, "--dry-run"], &no_token);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    not_asked(&o);
    assert!(text(&o.stdout).starts_with("<!-- strata -->\n"));
    assert!(h.gl_calls().is_empty(), "a dry run calls no host");

    let report = preflight_report(&h);
    let o = h.run_gitlab(&["--preflight", &report, "--dry-run"], &no_token);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(text(&o.stdout).starts_with("<!-- strata-preflight -->\n"));
    assert!(h.gl_calls().is_empty(), "a dry run calls no host");

    for report in [Report::verify(), Report::upstream()] {
        report.summary(
            0,
            &[("releases/a.json", "unchanged", "lab-profile", "1.2.0")],
        );
        report.report(0, &[], None);
        let dir = report.dir.path().display().to_string();
        let mut job = gitlab_job(&dir);
        job.extend_from_slice(&no_token);
        let o = report.run_with(&["releases/*.json", "--dry-run"], &job);
        assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
        not_asked(&o);
        assert!(report.log("curl.log").is_empty(), "a dry run calls no host");
    }

    // the same job without the option writes to the host, and so it asks for the token
    let o = h.run_gitlab(&[&h.a, &h.b], &no_token);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("set GITLAB_TOKEN"));
}

/// The scripts that ship with `--label`. The first is the script of the comment, which runs on
/// [`host`]. The others are the two scripts of the issues, each with its name and its [`Report`].
fn scripts_with_a_label() -> (&'static str, Vec<(String, Report)>) {
    let reports: Vec<(String, Report)> = [Report::verify(), Report::upstream()]
        .into_iter()
        .map(|r| {
            let name = r.script.file_name().and_then(|n| n.to_str()).unwrap();
            (name.to_string(), r)
        })
        .collect();
    let with_label: Vec<&str> = SHIPPED
        .into_iter()
        .filter(|name| Listed::Script(name).options().contains("--label"))
        .collect();
    let [comment] = with_label
        .iter()
        .copied()
        .filter(|name| !reports.iter().any(|(report, _)| report == name))
        .collect::<Vec<_>>()[..]
    else {
        panic!("one script with --label opens no issue: {with_label:?}");
    };
    assert_eq!(with_label.len(), reports.len() + 1, "{with_label:?}");
    (comment, reports)
}

/// The run `o` of the script `name` with the arguments `given` stopped with exit 2. Its standard
/// error is one line of the script that holds `says`.
fn assert_stops_and_says(name: &str, given: &str, o: &Output, says: &str) {
    let err = text(&o.stderr);
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{name} {given}: {err}");
    assert!(
        err.lines().count() == 1 && err.starts_with(&format!("{stem}: ")) && err.contains(says),
        "{name} {given}: {err}"
    );
}

/// An empty `--label`, or one of only spaces, names no label. Each script that ships with the
/// option runs with such a label. It stops with exit 2 before it calls strata or a host, and its
/// one line of error names `--label`.
#[test]
fn each_script_that_takes_a_label_stops_on_an_empty_label_before_any_call_and_names_the_option() {
    let (comment, reports) = scripts_with_a_label();
    for label in ["", " "] {
        let given = format!("--label {label:?}");
        let h = host();
        let o = h.run(&[&h.a, &h.b, "--pr", "7", "--repo", "o/r", "--label", label]);
        assert_stops_and_says(comment, &given, &o, "--label");
        assert!(h.calls().is_empty(), "{:?}", h.calls());
        for (name, report) in &reports {
            let o = report.run(&["releases/*.json", "--repo", "o/r", "--label", label]);
            assert_stops_and_says(name, &given, &o, "--label");
            for log in ["gh.log", "strata.log"] {
                assert!(report.log(log).is_empty(), "{name}: {:?}", report.log(log));
            }
        }
    }
}

/// Each script that ships with `--label` runs with each option that takes a value at the end of
/// the line. The script stops with exit 2 before it calls strata or a host, and its message names
/// the option.
#[test]
fn each_script_that_takes_a_label_stops_on_an_option_with_no_value_and_names_the_option() {
    let (comment, reports) = scripts_with_a_label();
    let options = options_with_a_value(comment);
    assert!(options.contains("--label"), "{options:?}");
    let h = host();
    for option in &options {
        let o = h.run(&[&h.a, &h.b, option]);
        assert_stops_and_says(comment, option, &o, &format!("{option} needs a value"));
        assert!(h.calls().is_empty(), "{option}: {:?}", h.calls());
    }
    for (name, report) in &reports {
        let options = options_with_a_value(name);
        assert!(options.contains("--label"), "{name}: {options:?}");
        for option in &options {
            let o = report.run(&["releases/*.json", option]);
            assert_stops_and_says(name, option, &o, &format!("{option} needs a value"));
            for log in ["gh.log", "strata.log"] {
                assert!(report.log(log).is_empty(), "{name}: {:?}", report.log(log));
            }
        }
    }
}

/// The host layer of `verify-report.sh` is the host layer of `upstream-report.sh`, line for line.
/// Each script stays one download that stands alone, so the copy is on purpose. A change to one
/// copy must reach the other. Only the label and its default, its description, the variables of the
/// options, the options, and the line of usage differ.
#[test]
fn the_host_layer_of_the_two_report_scripts_differs_only_in_the_lines_of_their_options() {
    const OWN: [&str; 13] = [
        "default_label=",
        "--repo|--host|--label",
        "label=",
        "label_description=",
        "allow=(",
        "who=(",
        "impact=(",
        "save=\"\"",
        "--allow-no-digest)",
        "--who)",
        "--no-impact)",
        "--save)",
        "[ ${#patterns[@]} -gt 0 ]",
    ];
    // from the first function of the layer to the line where the check starts
    let layer = |name: &str| -> Vec<String> {
        let text = repo_file(&format!("scripts/ci/{name}"));
        text.lines()
            .skip_while(|l| !l.starts_with("die() {"))
            .take_while(|l| !l.starts_with("strata=${STRATA_BIN"))
            .filter(|l| !OWN.iter().any(|own| l.trim_start().starts_with(own)))
            .map(String::from)
            .collect()
    };
    let verify = layer("verify-report.sh");
    let upstream = layer("upstream-report.sh");
    assert!(
        verify.len() > 80 && verify.iter().any(|l| l.starts_with("gitlab_api()")),
        "the layer is not found: {} lines",
        verify.len()
    );
    for (i, (v, u)) in verify.iter().zip(&upstream).enumerate() {
        assert_eq!(v, u, "the layers differ at line {} of the layer", i + 1);
    }
    assert_eq!(verify.len(), upstream.len(), "one layer is longer");
}

/// The lines of the jq functions of markdown in the script `path`: from their comment to `md`.
fn markdown_layer(path: &str) -> Vec<String> {
    repo_file(path)
        .lines()
        .skip_while(|l| !l.starts_with("# The jq functions that write a text into markdown"))
        .scan(false, |done, l| {
            let line = (!*done).then(|| l.to_string());
            *done = *done || l.starts_with("md() {");
            line
        })
        .collect()
}

/// The jq functions of markdown of `observer-propose.sh` and of `lib.sh` of the live example are
/// those of the two report scripts, line for line. Each script stands alone, so the copy is on
/// purpose, and a change to one copy must reach the others.
#[test]
fn each_script_that_writes_markdown_has_the_jq_functions_of_the_report_scripts() {
    let layer = markdown_layer("scripts/ci/verify-report.sh");
    assert!(
        layer.len() > 10 && layer.last().is_some_and(|l| l.starts_with("md() {")),
        "the functions are not found: {layer:#?}"
    );
    for path in [
        "scripts/ci/upstream-report.sh",
        "scripts/ci/observer-propose.sh",
        "examples/live/lib.sh",
    ] {
        assert_eq!(
            markdown_layer(path),
            layer,
            "the functions differ in {path}"
        );
    }
}

/// The criteria of #872, #890, #894, #942, and #983: the jq functions of the scripts write each
/// text as the helpers of `strata::text` do. So `cell` shows each mark of markdown of a quoted text
/// as text, also two backticks. It keeps a run of `_` inside a word as it is. A `@name` of the text
/// notifies nobody, and a `#12` links to no issue. It keeps each bare address that GitHub surely
/// links as it is, and ends its link before the escape after it. `line` keeps each `|`, and each
/// function writes each control character and each mark of direction as a visible escape.
#[test]
fn the_jq_functions_of_markdown_write_each_text_as_the_helpers_of_strata() {
    use strata::text::{code_cell, code_span, html_text, markdown_cell, markdown_line};
    let script = repo_file("scripts/ci/verify-report.sh");
    let program = script
        .split_once("markdown_jq='")
        .and_then(|(_, rest)| rest.split_once("'\n"))
        .map(|(program, _)| program)
        .expect("the script holds markdown_jq");
    let helpers = [
        ("html", html_text as fn(&str) -> String),
        ("line", markdown_line),
        ("cell", markdown_cell),
        ("span", code_span),
        ("code", code_cell),
    ];
    for t in [
        common::ANSWER_TAGS,
        common::ANSWER_MARKS,
        "``a`` ~~gone~~ ![i](x) a\\*b\\|c",
        common::ANSWER_MENTIONS,
        "(@a) @@b é@c _@d *@e\n@f|@g &@a <@b a@-b @",
        common::ANSWER_ISSUES,
        "a#1 é#2 (#3) gh-4 Gh-5 éGH-6 €gH-7 _GH-8 #a # GH- GH-x G-1 H-1 high-1 1GH-2 @a &#12;",
        "https://a.example/#12 #12 x\ry x\r\ny\r a|https://a.example/b|c",
        common::ANSWER_ADDRESSES,
        "www.a.example/@b x (www.a.example/@b) \"www.a.example/@b\" 'https://a.example/@b'",
        "https://a.example/x_(y)) https://a.example/x_*~.\" http://A.b-c.example:8080/x?y=@z#`f`[g](h)",
        "https://-a.example/@b https://a_b.example/@b https://localhost/@b xhttps://a.example/@b",
        "https://a.example/é@b https://a.example/<b> https://a.example/a&amp; https:// www. a|https://a.example/b|c",
        " \thttps://a.example/@b\n www.a.example/@c\r\x0c@d  www.a.example/\x0b@e",
        "aws_stack LTS__24.x é_ü __init__ a_ _b a_-b",
        "first\nsecond | `x` &amp;",
        common::ANSWER_CONTROLS,
        common::ANSWER_DIRECTION,
        "\u{1}\u{1f}\u{7f}\u{85}\u{9f} \u{61c}\u{200e}\u{200f}\u{202a}\u{2066}\u{2069} a\\nb ``\n``",
        common::ANSWER_ADDRESS_LINES,
        "https://a.example/b_*.\r(www.a.example/c)\u{202e} \u{1b}https://a.example/*d* \nhttps://a.example/*e*",
        "f\u{1b}www.a.example/@g https://a.example/h~\t\u{1b}(https://a.example/i)\n https://localhost/j\nk\n",
        "",
    ] {
        for (function, helper) in helpers {
            let o = Command::new("jq")
                .args([
                    "-njr",
                    "--arg",
                    "t",
                    t,
                    &format!("{program} $t | {function}"),
                ])
                .output_locked()
                .unwrap();
            assert!(o.status.success(), "{}", text(&o.stderr));
            assert_eq!(text(&o.stdout), helper(t), "{function} of {t:?}");
        }
    }
    common::assert_answer_marks_as_text(&markdown_cell(common::ANSWER_MARKS));
    common::assert_answer_mentions_as_text(&markdown_cell(common::ANSWER_MENTIONS));
    common::assert_answer_issues_as_text(&markdown_cell(common::ANSWER_ISSUES));
    common::assert_answer_addresses_as_they_are(&markdown_cell(common::ANSWER_ADDRESSES));
    common::assert_answer_controls_as_markdown(&markdown_cell(common::ANSWER_CONTROLS));
    common::assert_answer_address_lines_as_markdown(&markdown_cell(common::ANSWER_ADDRESS_LINES));
}

/// The GitLab functions and the host block of `pr-comment.sh` are those of `verify-report.sh`, line
/// for line. Like the two report scripts, `pr-comment.sh` is one download with no other file. So
/// the copy is on purpose, and a change to one copy must reach the others. Only the name of the
/// script in a message, the object that the token writes, and the description of the label differ.
#[test]
fn the_gitlab_layer_of_pr_comment_is_the_gitlab_layer_of_the_report_scripts() {
    /// Where a part of a script ends.
    enum End {
        /// The line that starts the part is the whole part.
        SameLine,
        /// The first line that is this text, which ends a function.
        Line(&'static str),
        /// The line before the first empty line.
        BeforeEmpty,
    }
    let part = |name: &str, from: &str, end: &End| -> Vec<String> {
        let text = repo_file(&format!("scripts/ci/{name}"))
            .replace("pr-comment:", "$script:")
            .replace("cannot write notes", "cannot write issues")
            .replace(
                "strata: the maximum impact reached the threshold",
                "$label_description",
            );
        let lines: Vec<&str> = text.lines().skip_while(|l| !l.starts_with(from)).collect();
        let length = match end {
            End::SameLine => 1,
            End::Line(last) => lines.iter().position(|l| l == last).map_or(0, |n| n + 1),
            End::BeforeEmpty => lines.iter().position(|l| l.is_empty()).unwrap_or(0),
        };
        lines[..length].iter().map(|l| l.to_string()).collect()
    };
    let parts = [
        ("the quiet call", "quietly() {", End::Line("}")),
        ("the call of the API", "gitlab_api() {", End::Line("}")),
        ("the repo", "gitlab_repo() {", End::SameLine),
        (
            "the labels of the repo",
            "gitlab_repo_labels() {",
            End::SameLine,
        ),
        (
            "the create of a label",
            "gitlab_create_label() {",
            End::Line("}"),
        ),
        ("the dispatch", "host() {", End::SameLine),
        (
            "the host block",
            "# The CI variables name the host when nothing else does.",
            End::BeforeEmpty,
        ),
    ];
    for (what, from, end) in parts {
        let comment = part("pr-comment.sh", from, &end);
        assert!(!comment.is_empty(), "{what} is not found in pr-comment.sh");
        assert_eq!(
            comment,
            part("verify-report.sh", from, &end),
            "{what} differs in pr-comment.sh"
        );
    }
}

#[test]
fn upstream_report_keeps_the_report_of_the_run_in_the_file_that_save_names() {
    let u = Report::upstream();
    u.report(1, &["1.65.0"], None);
    let saved = u.dir.path().join("kept/behind.json");
    std::fs::create_dir(saved.parent().unwrap()).unwrap();
    let o = u.run(&[
        "releases/*.json",
        "--dry-run",
        "--save",
        saved.to_str().unwrap(),
    ]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let kept: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&saved).expect("the report is kept"))
            .unwrap();
    assert_eq!(kept["schema"], strata::ops::BEHIND_SCHEMA);
    assert_eq!(kept["summary"]["behind"], 1);
}

#[test]
fn upstream_report_touches_no_issue_when_behind_checks_nothing() {
    for old_jq in [false, true] {
        for printed in PRINTED_NOTHING {
            for exit in EXITS_OF_NOTHING {
                let u = Report::upstream();
                if old_jq {
                    u.use_jq(JQ_1_6);
                }
                u.put("report.json", printed);
                u.put("report.exit", exit);
                let o = u.run(&["releases/*.json", "--repo", "o/r"]);
                let case =
                    format!("old jq: {old_jq}, strata printed {printed:?} and exited {exit}");
                assert_eq!(o.status.code(), Some(2), "{case}");
                assert!(
                    text(&o.stderr).contains(&format!(
                        "strata behind checked nothing (exit {exit}); no issue was touched"
                    )),
                    "{case}: {}",
                    text(&o.stderr)
                );
                assert_eq!(
                    u.log("gh.log").len(),
                    1,
                    "{case}: only the list of open issues"
                );
            }
        }
    }
}

#[test]
fn upstream_report_goes_on_when_an_open_issue_has_no_text_in_its_body() {
    // GitHub gives `"body": null` for an issue that a person opens with no text
    for (jq, stand_in) in jq_stand_ins() {
        let u = Report::upstream();
        if let Some(stand_in) = stand_in {
            u.use_jq(stand_in);
        }
        u.put(
            "issues.json",
            r#"[{"number":3,"title":"t","body":null},
                {"number":4,"title":"t","body":""},
                {"number":41,"title":"t","body":"<!-- strata-behind: csi-aws-ebs reg-public -->\nold"}]"#,
        );
        // the pack is behind: the issue that holds its marker is the one that changes
        u.report(1, &["1.65.0"], None);
        let o = u.run(&["releases/*.json", "--repo", "o/r"]);
        assert_eq!(o.status.code(), Some(1), "{jq}: {}", text(&o.stderr));
        let calls = u.log("gh.log");
        assert!(
            calls
                .iter()
                .any(|c| c.starts_with("issue edit 41 --repo o/r")),
            "{jq}: {calls:#?}"
        );
        // the pack is current: its issue closes
        u.report(0, &[], None);
        let o = u.run(&["releases/*.json", "--repo", "o/r"]);
        assert_eq!(o.status.code(), Some(0), "{jq}: {}", text(&o.stderr));
        let calls = u.log("gh.log");
        assert!(
            calls
                .iter()
                .any(|c| c.starts_with("issue close 41 --repo o/r")),
            "{jq}: {calls:#?}"
        );
        assert!(
            calls.iter().all(|c| !c.starts_with("issue close 3 ")
                && !c.starts_with("issue close 4 ")
                && !c.starts_with("issue edit 3 ")
                && !c.starts_with("issue edit 4 ")),
            "{jq}: an issue with no text is not touched: {calls:#?}"
        );
    }
}

// ---- preflight.sh ------------------------------------------------------------------------------

/// A job directory with the stand-in `strata` and `gh`, and a record that a pattern could match.
struct PreflightJob {
    dir: tempfile::TempDir,
    bin: PathBuf,
}

fn preflight_job() -> PreflightJob {
    let dir = tempfile::tempdir().unwrap();
    let bin = fake_bin(dir.path(), &[("strata", LOGGING_TOOL), ("gh", FAKE_GH)]);
    // a shell without globstar reads `releases/**/*.json` as `releases/*/*.json`, and finds this
    std::fs::create_dir_all(dir.path().join("releases/prod")).unwrap();
    std::fs::write(dir.path().join("releases/prod/eks.json"), "{}").unwrap();
    PreflightJob { dir, bin }
}

impl PreflightJob {
    /// Run `preflight.sh` with the variables `envs` and the arguments `args`, and no key. A runner
    /// sets `GITHUB_REPOSITORY`, which `pr-comment.sh` reads: the stand-in `gh` must give the repo.
    /// The home is the job directory, so a key in the `~/.palette.env` of the machine does not
    /// reach the script.
    fn run(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        let d = self.dir.path();
        std::fs::write(d.join("strata.log"), "").unwrap();
        std::fs::write(d.join("gh.log"), "").unwrap();
        let mut c = Command::new("bash");
        c.arg(script("ci/preflight.sh"))
            .args(args)
            .current_dir(d)
            .env("PATH", path_with(&self.bin))
            .env("HOME", d)
            .env("STRATA_BIN", self.bin.join("strata"))
            .env("FAKE_LOG", d.join("strata.log"))
            .env("FAKE_GH_LOG", d.join("gh.log"))
            .env("FAKE_GH_SAVED_BODY", d.join("saved-body.md"))
            .env_remove("GITHUB_REPOSITORY")
            .env_remove("PALETTE_API_KEY")
            .env_remove("SPECTROCLOUD_APIKEY");
        for (k, v) in envs {
            c.env(k, v);
        }
        c.output_locked().unwrap()
    }

    /// The calls of the stand-in `strata`, one for each line.
    fn strata_calls(&self) -> Vec<String> {
        lines_of(&self.dir.path().join("strata.log"))
    }

    fn gh_calls(&self) -> Vec<String> {
        lines_of(&self.dir.path().join("gh.log"))
    }
}

#[test]
fn preflight_sh_builds_the_list_of_arguments_from_the_variables() {
    let job = preflight_job();
    let o = job.run(
        &[],
        &[
            ("STRATA_PREFLIGHT_SOURCE", "cluster:64f0"),
            ("STRATA_PREFLIGHT_CHANGE", "change.json"),
            ("STRATA_PREFLIGHT_CLOUD", "eks"),
            ("STRATA_PREFLIGHT_TIER", "static,palette"),
            ("STRATA_PREFLIGHT_PROBES", "probes.yaml"),
            ("STRATA_PREFLIGHT_RELEASE", "4.10"),
            ("STRATA_PREFLIGHT_READY", "80"),
            ("STRATA_PREFLIGHT_EVERY", "5"),
            ("STRATA_PREFLIGHT_LIMIT", "60"),
            ("STRATA_PREFLIGHT_STRICT", "true"),
            ("STRATA_PREFLIGHT_NO_EXEC", "true"),
            ("STRATA_PREFLIGHT_WATCH", "true"),
            ("STRATA_PREFLIGHT_WORLD", "true"),
            ("STRATA_PREFLIGHT_RULE", "eks-subnets  eks-roles"),
            (
                "STRATA_PREFLIGHT_RECORDS",
                "releases/**/*.json other/*.json",
            ),
            (PREFLIGHT_OUT_VARIABLE, "out"),
            ("PALETTE_API_KEY", "a-key"),
            ("FAKE_OUT", PREFLIGHT_REPORT),
        ],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(
        job.strata_calls(),
        [
            "strata preflight cluster:64f0 change.json --cloud eks --tier static,palette \
             --probes probes.yaml --release 4.10 --ready 80 --every 5 --limit 60 --strict \
             --no-exec --watch --world --quiet --rule eks-subnets --rule eks-roles \
             --records releases/**/*.json --records other/*.json --out out --format markdown"
        ]
    );
    assert_eq!(text(&o.stdout), PREFLIGHT_REPORT);
}

/// Strata expands a record pattern. A shell that expands it first reads `**` as `*`, and drops the
/// records that only `**` finds.
#[test]
fn preflight_sh_passes_each_record_pattern_as_typed_and_expands_none() {
    let job = preflight_job();
    let o = job.run(
        &[],
        &[
            ("STRATA_PREFLIGHT_SOURCE", "clusters/payments.json"),
            (
                "STRATA_PREFLIGHT_RECORDS",
                "releases/**/*.json releases/*/*.json",
            ),
        ],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(
        job.strata_calls(),
        [
            "strata preflight clusters/payments.json --quiet --offline --records releases/**/*.json \
          --records releases/*/*.json --out preflight --format markdown"
        ]
    );
}

#[test]
fn preflight_sh_gives_no_option_for_an_empty_variable_and_a_value_other_than_true() {
    let job = preflight_job();
    let o = job.run(
        &[],
        &[
            ("STRATA_PREFLIGHT_SOURCE", "clusters/payments.json"),
            ("STRATA_PREFLIGHT_CLOUD", ""),
            ("STRATA_PREFLIGHT_STRICT", "false"),
            ("STRATA_PREFLIGHT_VERBOSE", "false"),
            ("STRATA_PREFLIGHT_WORLD", "false"),
            ("PALETTE_API_KEY", "a-key"),
        ],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(
        job.strata_calls(),
        ["strata preflight clusters/payments.json --quiet --out preflight --format markdown"]
    );
}

/// The line of the log of a run that reads nothing from Palette, before its reason.
const PREFLIGHT_OFFLINE: &str = "preflight: the run is offline, so it reads nothing from Palette: ";

/// Strata reads the key from `PALETTE_API_KEY`, `SPECTROCLOUD_APIKEY`, and `~/.palette.env`. A
/// script that looks in the first place alone runs a job with a key on the static tier. That job
/// passes with most of its checks off.
#[test]
fn preflight_sh_finds_the_key_where_strata_does_and_says_in_the_log_when_the_run_is_offline() {
    let job = preflight_job();
    let source = ("STRATA_PREFLIGHT_SOURCE", "clusters/payments.json");
    let file = job.dir.path().join(".palette.env");
    for (args, key, palette_env, offline) in [
        (vec![], Some(("PALETTE_API_KEY", "a-key")), "", None),
        (vec![], Some(("SPECTROCLOUD_APIKEY", "a-key")), "", None),
        (vec![], None, "PALETTE_API_KEY=a-key\n", None),
        (vec![], None, "export SPECTROCLOUD_APIKEY=\"a-key\"\n", None),
        (vec![], None, "", Some(NO_KEY)),
        (
            vec![],
            None,
            "# PALETTE_API_KEY=a-key\nPALETTE_API_KEY=''\n",
            Some(NO_KEY),
        ),
        (
            vec!["--offline"],
            Some(("PALETTE_API_KEY", "a-key")),
            "",
            Some("--offline"),
        ),
    ] {
        std::fs::write(&file, palette_env).unwrap();
        let mut envs = vec![source];
        envs.extend(key);
        let o = job.run(&args, &envs);
        let case = format!("{args:?} {key:?} {palette_env:?}");
        assert!(o.status.success(), "{case}: {}", text(&o.stderr));
        let calls = job.strata_calls();
        assert_eq!(
            calls[0].contains(" --offline "),
            offline.is_some(),
            "{case}: {calls:?}"
        );
        let log = text(&o.stderr);
        match offline {
            Some(why) => assert!(
                log.contains(&format!("{PREFLIGHT_OFFLINE}{why}\n")),
                "{case}: {log}"
            ),
            None => assert!(!log.contains(PREFLIGHT_OFFLINE), "{case}: {log}"),
        }
        assert!(
            !log.contains("a-key"),
            "{case}: the log holds no key: {log}"
        );
    }
}

/// The script needs `palette-key.sh` beside it. A copy of the script alone stops with exit 2
/// before strata runs, and does not read a missing script as no key.
#[test]
fn preflight_sh_stops_with_exit_2_when_palette_key_sh_is_not_beside_it() {
    let job = preflight_job();
    let alone = job.dir.path().join("alone");
    copy_scripts(&alone, &["scripts/ci/preflight.sh"]);
    let o = Command::new("bash")
        .arg(alone.join("scripts/ci/preflight.sh"))
        .current_dir(job.dir.path())
        .env("HOME", job.dir.path())
        .env("STRATA_BIN", job.bin.join("strata"))
        .env("FAKE_LOG", job.dir.path().join("strata.log"))
        .env("STRATA_PREFLIGHT_SOURCE", "clusters/payments.json")
        .env_remove("PALETTE_API_KEY")
        .env_remove("SPECTROCLOUD_APIKEY")
        .output_locked()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("palette-key.sh beside this script did not answer"),
        "{}",
        text(&o.stderr)
    );
    assert!(!text(&o.stderr).contains(PREFLIGHT_OFFLINE));
    assert!(
        !job.dir.path().join("strata.log").exists(),
        "strata does not run"
    );
}

#[test]
fn preflight_sh_omits_quiet_for_a_verbose_run() {
    let job = preflight_job();
    let o = job.run(
        &[],
        &[
            ("STRATA_PREFLIGHT_SOURCE", "clusters/payments.json"),
            ("STRATA_PREFLIGHT_VERBOSE", "true"),
        ],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let call = &job.strata_calls()[0];
    assert!(call.contains(" --verbose "), "{call}");
    assert!(!call.contains("--quiet"), "{call}");
}

#[test]
fn preflight_sh_exits_with_the_status_of_strata_and_prints_the_report_of_a_failed_run() {
    let job = preflight_job();
    for code in ["1", "2"] {
        let o = job.run(
            &[],
            &[
                ("STRATA_PREFLIGHT_SOURCE", "clusters/payments.json"),
                ("FAKE_EXIT", code),
                ("FAKE_OUT", PREFLIGHT_REPORT),
            ],
        );
        assert_eq!(o.status.code(), code.parse::<i32>().ok());
        assert_eq!(text(&o.stdout), PREFLIGHT_REPORT);
    }
}

#[test]
fn preflight_sh_stops_with_exit_2_before_strata_runs_when_it_cannot_run() {
    let job = preflight_job();
    let source = ("STRATA_PREFLIGHT_SOURCE", "clusters/payments.json");
    // a source of only spaces names no file
    let spaces = (source.0, " ");
    for (args, envs, said) in [
        (vec![], vec![], "STRATA_PREFLIGHT_SOURCE"),
        (
            vec![],
            vec![("STRATA_PREFLIGHT_SOURCE", "")],
            "STRATA_PREFLIGHT_SOURCE",
        ),
        (vec![], vec![spaces], source.0),
        (vec!["--nope"], vec![source], "unknown option --nope"),
        (
            vec![],
            vec![source, ("STRATA_BIN", "/nonexistent/strata")],
            "no strata at /nonexistent/strata",
        ),
    ] {
        let o = job.run(&args, &envs);
        assert_eq!(o.status.code(), Some(2), "{args:?} {envs:?}");
        assert!(text(&o.stderr).contains(said), "{}", text(&o.stderr));
        assert!(job.strata_calls().is_empty(), "{:?}", job.strata_calls());
    }
}

#[test]
fn preflight_sh_posts_the_report_also_after_a_failed_preflight_when_the_comment_is_on() {
    let job = preflight_job();
    let source = ("STRATA_PREFLIGHT_SOURCE", "clusters/payments.json");
    let o = job.run(
        &[],
        &[
            source,
            ("STRATA_PREFLIGHT_COMMENT", "true"),
            ("FAKE_EXIT", "1"),
            ("FAKE_OUT", PREFLIGHT_REPORT),
        ],
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let calls = job.gh_calls();
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("pr comment 7 --repo o/r --body-file ")),
        "{calls:?}"
    );
    assert_eq!(
        std::fs::read_to_string(job.dir.path().join("saved-body.md")).unwrap(),
        format!("<!-- strata-preflight -->\n{PREFLIGHT_REPORT}"),
        "the comment is the report of --out"
    );

    // a comment is off unless the variable is true
    for value in ["", "false"] {
        let o = job.run(
            &[],
            &[
                source,
                ("STRATA_PREFLIGHT_COMMENT", value),
                ("FAKE_OUT", PREFLIGHT_REPORT),
            ],
        );
        assert!(o.status.success(), "{}", text(&o.stderr));
        assert!(job.gh_calls().is_empty(), "{:?}", job.gh_calls());
    }
}

#[test]
fn preflight_sh_turns_a_failed_comment_into_exit_2_and_keeps_a_failed_status_of_strata() {
    let job = preflight_job();
    // strata wrote no report, so pr-comment.sh stops: the comment of the last push stays
    for (strata_exit, exit) in [("0", 2), ("1", 1)] {
        let o = job.run(
            &[],
            &[
                ("STRATA_PREFLIGHT_SOURCE", "clusters/payments.json"),
                ("STRATA_PREFLIGHT_COMMENT", "true"),
                ("FAKE_EXIT", strata_exit),
            ],
        );
        assert_eq!(o.status.code(), Some(exit), "{}", text(&o.stderr));
        assert!(
            text(&o.stderr).contains("missing or empty"),
            "{}",
            text(&o.stderr)
        );
    }
}

// ---- palette-key.sh ----------------------------------------------------------------------------

/// What `palette-key.sh` prints when it finds no key: the places where strata looks for one.
/// `merge-gate.sh` and `preflight.sh` give it as their reason.
const NO_KEY: &str = "no Palette key in PALETTE_API_KEY, SPECTROCLOUD_APIKEY, or ~/.palette.env";

/// Run `palette-key.sh` with the home `home` and the variables `envs`, and no other key.
fn palette_key(home: &Path, args: &[&str], envs: &[(&str, &str)]) -> Output {
    palette_key_in(home, home, args, envs)
}

/// [`palette_key`] in the working folder `work`.
fn palette_key_in(home: &Path, work: &Path, args: &[&str], envs: &[(&str, &str)]) -> Output {
    Command::new("bash")
        .arg(script("ci/palette-key.sh"))
        .args(args)
        .current_dir(work)
        .env("HOME", home)
        .env_remove("PALETTE_API_KEY")
        .env_remove("SPECTROCLOUD_APIKEY")
        .envs(envs.iter().copied())
        .output_locked()
        .unwrap()
}

/// True when strata finds a key with the home `home`, in the working folder `work`, and no key in
/// the environment. The address refuses a connection. So a run with a key fails at the request,
/// and a run with no key fails before it, with `missing-credential`.
fn strata_finds_a_key(home: &Path, work: &Path) -> bool {
    let mut c = strata_command();
    isolate_palette(&mut c, home)
        .env_remove("PALETTE_API_KEY")
        .current_dir(work);
    let o = c
        .args(["list", "--json", "projects"])
        .output_locked()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    !text(&o.stderr).contains("\"missing-credential\"")
}

#[test]
fn palette_key_sh_finds_a_key_in_each_place_that_strata_reads_and_names_the_places_without_one() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join(".palette.env");
    for (envs, palette_env) in [
        (vec![("PALETTE_API_KEY", "k")], ""),
        (vec![("SPECTROCLOUD_APIKEY", "k")], ""),
        (vec![], "PALETTE_API_KEY=k\n"),
        (vec![], "SPECTROCLOUD_APIKEY=k\n"),
    ] {
        std::fs::write(&file, palette_env).unwrap();
        let o = palette_key(home.path(), &[], &envs);
        assert_eq!(o.status.code(), Some(0), "{envs:?} {palette_env:?}");
        assert!(
            o.stdout.is_empty() && o.stderr.is_empty(),
            "a key gives no line, and never the key: {}{}",
            text(&o.stdout),
            text(&o.stderr)
        );
    }

    // an empty variable is no key, as for strata, and no file is no key either
    std::fs::remove_file(&file).unwrap();
    let o = palette_key(
        home.path(),
        &[],
        &[("PALETTE_API_KEY", ""), ("SPECTROCLOUD_APIKEY", "")],
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), format!("{NO_KEY}\n"));

    let o = palette_key(home.path(), &["--nope"], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("unknown option --nope"),
        "{}",
        text(&o.stderr)
    );
}

/// The script reads `~/.palette.env` in the same way as strata. Each line here gives strata a key
/// or no key, and the script must give the same answer. Each home here gives strata the file or
/// no file, and the script must agree too.
#[test]
fn palette_key_sh_reads_the_file_as_strata_reads_it() {
    // An empty or a relative home names a folder from the working folder, such as a checkout.
    // Neither one reads the file there. The absolute path of the same folder reads it.
    let work = tempfile::tempdir().unwrap();
    std::fs::create_dir(work.path().join("home")).unwrap();
    for file in [".palette.env", "home/.palette.env"] {
        std::fs::write(work.path().join(file), "PALETTE_API_KEY=k\n").unwrap();
    }
    let absolute = work.path().join("home");
    for (home, key) in [
        (Path::new(""), false),
        (Path::new("home"), false),
        (Path::new("./home"), false),
        (absolute.as_path(), true),
    ] {
        assert_eq!(
            strata_finds_a_key(home, work.path()),
            key,
            "strata: HOME={home:?}"
        );
        let o = palette_key_in(home, work.path(), &[], &[]);
        assert_eq!(
            o.status.code(),
            Some(if key { 0 } else { 1 }),
            "palette-key.sh: HOME={home:?}"
        );
    }

    let home = tempfile::tempdir().unwrap();
    for (palette_env, key) in [
        ("PALETTE_API_KEY=k\n", true),
        ("export SPECTROCLOUD_APIKEY=\"k\"\n", true),
        ("  PALETTE_API_KEY = 'k'  \r\n", true),
        ("PALETTE_API_KEY=\nSPECTROCLOUD_APIKEY=k", true),
        ("PALETTE_API_KEY=\"\"\nPALETTE_API_KEY=k\n", true),
        ("PALETTE_API_KEY=\"\"\n", false),
        ("SPECTROCLOUD_APIKEY=''\n", false),
        ("# PALETTE_API_KEY=k\n", false),
        ("export\tPALETTE_API_KEY=k\n", false),
        ("PALETTE_API_KEY_OLD=k\nPALETTE_API=k\n", false),
        ("", false),
    ] {
        std::fs::write(home.path().join(".palette.env"), palette_env).unwrap();
        assert_eq!(
            strata_finds_a_key(home.path(), home.path()),
            key,
            "strata: {palette_env:?}"
        );
        let o = palette_key(home.path(), &[], &[]);
        assert_eq!(
            o.status.code(),
            Some(if key { 0 } else { 1 }),
            "palette-key.sh: {palette_env:?}"
        );
    }
}

// ---- observer-records.sh -----------------------------------------------------------------------

/// A `strata` for `observer-records.sh --first-seen`. It logs its arguments to `FAKE_LOG` and
/// exits with `FAKE_EXIT` when that is set. `snapshot cluster:UID` writes the file `FAKE_CLUSTER`
/// to the file of `-o`. `snapshot NAME@VERSION` writes a record of that profile.
const FAKE_RECORDS_STRATA: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_LOG"
[ -z "${FAKE_EXIT-}" ] || exit "$FAKE_EXIT"
out=""; prev=""
for a in "$@"; do [ "$prev" = -o ] && out=$a; prev=$a; done
case "$2" in
  cluster:*) cp "$FAKE_CLUSTER" "$out" ;;
  *) jq -n --arg n "${2%@*}" --arg v "${2#*@}" \
       '{schema: "strata-snapshot/1", source: {name: $n, version: $v}, packs: []}' > "$out" ;;
esac
"#;

/// A directory for one run of `observer-records.sh`: the stand-in `strata` and the record files.
struct ObserverRecords {
    dir: tempfile::TempDir,
}

impl ObserverRecords {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fake_bin(dir.path(), &[("strata", FAKE_RECORDS_STRATA)]);
        std::fs::write(dir.path().join("strata.log"), "").unwrap();
        ObserverRecords { dir }
    }

    /// A record file of a profile, with `padding` characters of text that gzip cannot shrink much.
    fn record(&self, name: &str, version: &str, padding: usize) -> PathBuf {
        let file = self
            .dir
            .path()
            .join(format!("{}-{version}.json", name.replace('/', "-")));
        let mut doc = profile_doc(name, version);
        doc["padding"] = noise(padding, padding as u64 + version.len() as u64).into();
        std::fs::write(&file, doc.to_string()).unwrap();
        file
    }

    /// A file with the document `doc`. The folders of `name` are made.
    fn file(&self, name: &str, doc: &serde_json::Value) -> PathBuf {
        let file = self.dir.path().join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, doc.to_string()).unwrap();
        file
    }

    /// The script with the arguments `args` and the variables `envs`.
    fn run(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        let d = self.dir.path();
        let mut c = Command::new("bash");
        c.arg(script("ci/observer-records.sh"))
            .args(args)
            .current_dir(d)
            .env("PATH", path_with(&d.join("bin")))
            .env("STRATA_BIN", d.join("bin/strata"))
            .env("FAKE_LOG", d.join("strata.log"))
            .env("FAKE_CLUSTER", d.join("cluster.json"))
            .env_remove("OBSERVER_SECRET_LIMIT")
            .env_remove("FAKE_EXIT");
        for (k, v) in envs {
            c.env(k, v);
        }
        c.output_locked().unwrap()
    }

    /// The shell text `command` in the directory of the run, as a reader runs the command of a
    /// page. The script is in `scripts/ci/`, as in the repository of a team. [`kubectl_input`]
    /// gives what the stand-in `kubectl` got.
    fn run_shell(&self, command: &str, envs: &[(&str, &str)]) -> Output {
        let d = self.dir.path();
        std::fs::create_dir_all(d.join("scripts/ci")).unwrap();
        let link = d.join("scripts/ci/observer-records.sh");
        if !link.exists() {
            std::os::unix::fs::symlink(script("ci/observer-records.sh"), link).unwrap();
        }
        run_with_kubectl(d, command, envs)
    }

    fn strata_calls(&self) -> Vec<String> {
        lines_of(&self.dir.path().join("strata.log"))
    }
}

/// A record of a profile version, as `strata snapshot` writes it. The script reads the schema, the
/// name, the version, and whether the source is a cluster.
fn profile_doc(name: &str, version: &str) -> serde_json::Value {
    serde_json::json!({
        "schema": "strata-snapshot/1",
        "source": {"name": name, "version": version},
    })
}

/// `len` characters of a fixed pseudo-random text of letters and digits.
fn noise(len: usize, seed: u64) -> String {
    let mut x = seed;
    (0..len)
        .map(|_| {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            match (x >> 33) % 62 {
                c @ 0..=9 => (b'0' + c as u8) as char,
                c @ 10..=35 => (b'a' + (c - 10) as u8) as char,
                c => (b'A' + (c - 36) as u8) as char,
            }
        })
        .collect()
}

/// The four Secrets that the script wrote, in order.
fn records_secrets(out: &str) -> Vec<serde_yaml::Value> {
    use serde::Deserialize;
    serde_yaml::Deserializer::from_str(out)
        .map(|doc| serde_yaml::Value::deserialize(doc).unwrap())
        .collect()
}

/// The keys of the `data` of one Secret, with their values.
fn secret_data(secret: &serde_yaml::Value) -> Vec<(String, String)> {
    secret["data"]
        .as_mapping()
        .expect("a Secret has a data mapping, also an empty one")
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().unwrap().to_string(),
                v.as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// The text of a value in a Secret: `base64 -d`, and `gunzip` when `gzipped`.
fn unpacked(value: &str, gzipped: bool) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("value");
    std::fs::write(&file, value).unwrap();
    let pipe = if gzipped {
        r#"base64 -d "$0" | gunzip"#
    } else {
        r#"base64 -d "$0""#
    };
    let o = Command::new("bash")
        .arg("-c")
        .arg(pipe)
        .arg(&file)
        .output_locked()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    text(&o.stdout)
}

/// A Kubernetes key of a Secret: letters, digits, `-`, `_`, and `.`.
fn is_secret_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// The script refused the run with exit 2, and printed no Secret. A Secret that a refusal printed
/// goes to `kubectl apply` in the pipe. Then the apply puts half of the records in the cluster.
fn assert_refused(o: &Output, message: &str) {
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains(message),
        "the message says {message:?}: {}",
        text(&o.stderr)
    );
    assert_eq!(text(&o.stdout), "", "a refusal prints no Secret");
}

#[test]
fn observer_records_sh_writes_four_secrets_with_each_record_gzipped_and_the_empty_ones_empty() {
    let job = ObserverRecords::new();
    let release = job.record("aws-stack", "1.0.0", 40);
    let addon = job.record("csi/addon", "2.1.0-rc.1", 40);
    let o = job.run(
        &[
            "--revision",
            "abc123",
            release.to_str().unwrap(),
            addon.to_str().unwrap(),
        ],
        &[],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let secrets = records_secrets(&text(&o.stdout));
    assert_eq!(secrets.len(), 4);
    for (i, secret) in secrets.iter().enumerate() {
        assert_eq!(secret["apiVersion"], "v1");
        assert_eq!(secret["kind"], "Secret");
        assert_eq!(secret["type"], "Opaque");
        assert_eq!(
            secret["metadata"]["name"],
            format!("strata-observer-records-{i}").as_str()
        );
        assert_eq!(secret["metadata"]["namespace"], "strata-observer");
        assert_eq!(
            secret["metadata"]["labels"]["app.kubernetes.io/name"],
            "strata-observer"
        );
    }
    let first = secret_data(&secrets[0]);
    let keys: Vec<&str> = first.iter().map(|(k, _)| k.as_str()).collect();
    // the key of a name with a slash and a version with a plus or a dash stays in the alphabet
    let expected = [
        "meta.json",
        "aws-stack_1.0.0.json.gz",
        "csi_addon_2.1.0-rc.1.json.gz",
    ];
    assert_eq!(keys, expected);
    assert!(keys.iter().all(|k| is_secret_key(k)), "{keys:?}");
    // a message names the key from `expected`, because CodeQL reads each text of a Secret as a
    // secret
    let records = expected[1..].iter().zip([&release, &addon]);
    for ((_, value), (key, file)) in first[1..].iter().zip(records) {
        let record: serde_json::Value = serde_json::from_str(&unpacked(value, true)).unwrap();
        assert_eq!(
            record,
            serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(file).unwrap())
                .unwrap(),
            "{key} reads back as the record"
        );
    }
    // an empty Secret in the apply removes the content that an older apply put there
    for (i, manifest) in secrets.iter().enumerate().skip(1) {
        assert!(
            secret_data(manifest).is_empty(),
            "Secret {i} of the apply holds data"
        );
    }
}

#[test]
fn observer_records_sh_says_in_meta_json_that_a_review_approved_the_revision() {
    let job = ObserverRecords::new();
    let record = job.record("aws-stack", "1.0.0", 10);
    let o = job.run(
        &[
            "--revision",
            "0a1b2c3",
            "--namespace",
            "team-observer",
            record.to_str().unwrap(),
        ],
        &[],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let secrets = records_secrets(&text(&o.stdout));
    let meta = &secret_data(&secrets[0])[0];
    assert_eq!(meta.0, "meta.json");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&unpacked(&meta.1, false)).unwrap(),
        serde_json::json!({"baseline": "approved", "revision": "0a1b2c3"})
    );
    for secret in &secrets {
        assert_eq!(secret["metadata"]["namespace"], "team-observer");
    }
}

#[test]
fn observer_records_sh_fills_the_first_secret_that_has_room_and_leaves_the_last_one_empty() {
    let job = ObserverRecords::new();
    let files: Vec<PathBuf> = ["a", "b", "c"]
        .iter()
        .map(|n| job.record(n, "1.0.0", 900))
        .collect();
    let args: Vec<&str> = ["--revision", "r"]
        .into_iter()
        .chain(files.iter().map(|f| f.to_str().unwrap()))
        .collect();
    // the limit holds one record and not two: the size of an encoded record is between 800 and 1500
    let o = job.run(&args, &[("OBSERVER_SECRET_LIMIT", "1500")]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let secrets = records_secrets(&text(&o.stdout));
    let sizes: Vec<usize> = secrets
        .iter()
        .map(|s| {
            secret_data(s)
                .iter()
                .filter(|(k, _)| k != "meta.json")
                .count()
        })
        .collect();
    assert_eq!(sizes, [1, 1, 1, 0], "one record in each of three Secrets");
    for secret in &secrets[..3] {
        let data = secret_data(secret);
        let length = data.last().unwrap().1.len();
        assert!(
            (800..1500).contains(&length),
            "the setup of the test: {length} characters"
        );
    }
    assert!(secret_data(&secrets[3]).is_empty());
}

#[test]
fn observer_records_sh_refuses_records_that_do_not_fit_in_four_secrets() {
    let job = ObserverRecords::new();
    let files: Vec<PathBuf> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|n| job.record(n, "1.0.0", 900))
        .collect();
    let args: Vec<&str> = ["--revision", "r"]
        .into_iter()
        .chain(files.iter().map(|f| f.to_str().unwrap()))
        .collect();
    let o = job.run(&args, &[("OBSERVER_SECRET_LIMIT", "1500")]);
    assert_refused(
        &o,
        "the records do not fit in four Secrets: e_1.0.0.json.gz",
    );
    // one record that is larger than the limit fits no Secret at all
    let o = job.run(
        &["--revision", "r", files[0].to_str().unwrap()],
        &[("OBSERVER_SECRET_LIMIT", "100")],
    );
    assert_refused(
        &o,
        "the records do not fit in four Secrets: a_1.0.0.json.gz",
    );
}

#[test]
fn observer_records_sh_refuses_a_run_that_gives_neither_flag_or_both() {
    let job = ObserverRecords::new();
    let record = job.record("aws-stack", "1.0.0", 10);
    let record = record.to_str().unwrap();
    let message = "give --revision or --first-seen, and not both";
    assert_refused(&job.run(&[record], &[]), message);
    assert_refused(
        &job.run(&["--revision", "r", "--first-seen", "c-1", record], &[]),
        message,
    );
    assert!(job.strata_calls().is_empty(), "strata did not run");
}

#[test]
fn observer_records_sh_refuses_a_record_of_a_cluster_because_it_holds_clear_values() {
    let job = ObserverRecords::new();
    let cluster = job.file(
        "payments.json",
        &serde_json::json!({
            "schema": "strata-snapshot/1",
            "source": {"name": "payments", "version": "1.0.0",
                       "cluster": {"uid": "c-1", "variables": {"token": "s3cr3t"}}},
        }),
    );
    let good = job.record("aws-stack", "1.0.0", 10);
    let o = job.run(
        &[
            "--revision",
            "r",
            good.to_str().unwrap(),
            cluster.to_str().unwrap(),
        ],
        &[],
    );
    assert_refused(&o, "payments.json is not a profile record");
    assert!(!text(&o.stderr).contains("s3cr3t"), "{}", text(&o.stderr));
}

#[test]
fn observer_records_sh_refuses_a_file_that_is_no_snapshot_and_a_file_that_is_no_json() {
    let job = ObserverRecords::new();
    let other = job.file(
        "report.json",
        &serde_json::json!({"schema": "strata-diff/1"}),
    );
    assert_refused(
        &job.run(&["--revision", "r", other.to_str().unwrap()], &[]),
        "report.json is not a profile record",
    );
    let text_file = job.dir.path().join("notes.txt");
    std::fs::write(&text_file, "not json\n").unwrap();
    assert_refused(
        &job.run(&["--revision", "r", text_file.to_str().unwrap()], &[]),
        "notes.txt is not a profile record",
    );
}

#[test]
fn observer_records_sh_refuses_two_records_of_one_profile_version() {
    let job = ObserverRecords::new();
    let one = job.record("aws-stack", "1.0.0", 10);
    let other = job.dir.path().join("copy.json");
    std::fs::copy(&one, &other).unwrap();
    let o = job.run(
        &[
            "--revision",
            "r",
            one.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
        &[],
    );
    assert_refused(&o, "two records are for aws-stack_1.0.0.json.gz");
}

/// A record of a set of clusters: `name@version` with the uid `uid`.
fn set_record(job: &ObserverRecords, file: &str, uid: &str) -> PathBuf {
    let mut doc = profile_doc("platform-addons", "1.0.0");
    doc["source"]["uid"] = uid.into();
    job.file(file, &doc)
}

/// Two projects can hold one name and version with two uids. With `--set`, the key of each record
/// holds its uid, so the two records go in, and two records of one uid collide.
#[test]
fn observer_records_sh_with_set_keys_each_record_by_its_uid_and_refuses_two_of_one_uid() {
    let job = ObserverRecords::new();
    let dev = set_record(&job, "dev.json", "u-dev");
    let prod = set_record(&job, "prod.json", "u-prod");
    let o = job.run(
        &[
            "--set",
            "--revision",
            "r",
            dev.to_str().unwrap(),
            prod.to_str().unwrap(),
        ],
        &[],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    let keys: Vec<String> = secret_data(&records_secrets(&text(&o.stdout))[0])
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(
        keys,
        [
            "meta.json",
            "platform-addons_1.0.0_u-dev.json.gz",
            "platform-addons_1.0.0_u-prod.json.gz"
        ]
    );
    // with no --set, the two records are for one profile version
    let o = job.run(
        &[
            "--revision",
            "r",
            dev.to_str().unwrap(),
            prod.to_str().unwrap(),
        ],
        &[],
    );
    assert_refused(&o, "two records are for platform-addons_1.0.0.json.gz");
    let copy = set_record(&job, "copy.json", "u-dev");
    let o = job.run(
        &[
            "--set",
            "--revision",
            "r",
            dev.to_str().unwrap(),
            copy.to_str().unwrap(),
        ],
        &[],
    );
    assert_refused(
        &o,
        "two records are for platform-addons_1.0.0_u-dev.json.gz",
    );
    let o = job.run(&["--set", "--first-seen", "c-1"], &[]);
    assert_refused(&o, "--first-seen records one cluster, and not a set");
    assert!(job.strata_calls().is_empty(), "strata did not run");
}

#[test]
fn observer_records_sh_refuses_no_record_and_an_option_it_does_not_have() {
    let job = ObserverRecords::new();
    assert_refused(&job.run(&["--revision", "r"], &[]), "no record");
    assert_refused(
        &job.run(&["--revision", "r", "--dry-run"], &[]),
        "unknown option --dry-run",
    );
    let o = job.run(&["--revision"], &[]);
    assert_ne!(o.status.code(), Some(0));
    assert_eq!(text(&o.stdout), "");
    assert!(text(&o.stderr).contains("--revision needs a value"));
}

#[test]
fn observer_records_sh_refuses_first_seen_with_a_record_file() {
    let job = ObserverRecords::new();
    let record = job.record("aws-stack", "1.0.0", 10);
    let o = job.run(&["--first-seen", "c-1", record.to_str().unwrap()], &[]);
    assert_refused(&o, "--first-seen takes no record file");
    assert!(job.strata_calls().is_empty(), "strata did not run");
}

/// The everyday loop links "The records of each version" of the observer page. That section tells
/// the pipeline to write the records of the project of the cluster, one for each version. The
/// layout is the one of "One change, start to end". It holds a record of `dev` and of `prod` for each
/// version, and a record of a cluster. The command of the page runs on it. The globs that the page
/// replaced fail on it.
#[test]
fn observer_records_sh_accepts_the_records_that_the_loop_page_names_on_the_layout_of_the_walkthrough()
 {
    let job = ObserverRecords::new();
    for version in ["1.0.0", "1.1.0"] {
        for project in ["dev", "prod"] {
            let file = format!("releases/{version}/{project}.json");
            job.file(&file, &profile_doc("aws-stack", version));
        }
    }
    let mut cluster = profile_doc("payments", "1.0.0");
    cluster["source"]["cluster"] = serde_json::json!({"uid": "c-1"});
    job.file("fleet/prod/payments.json", &cluster);

    let command = block_with(
        &page_section(&book_file(OBSERVER_PAGE), "### The records of each version"),
        "bash",
        "observer-records.sh",
    );
    let envs = [("GIT_SHA", "abc123")];
    let o = job.run_shell(&command, &envs);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let applied = kubectl_input(job.dir.path());
    for key in ["aws-stack_1.0.0.json.gz:", "aws-stack_1.1.0.json.gz:"] {
        assert_eq!(applied.matches(key).count(), 1, "{key}");
    }

    for (glob, message) in [
        (
            "releases/*/*.json",
            "two records are for aws-stack_1.0.0.json.gz",
        ),
        ("releases/*.json", "releases/*.json is not a profile record"),
        ("fleet/*/*.json", "payments.json is not a profile record"),
    ] {
        let o = job.run_shell(&command.replace("releases/*/dev.json", glob), &envs);
        assert_refused(&o, message);
    }
}

/// The install steps of the service page name the folder `releases/`, with one record for each
/// profile version. The command of the page runs on that folder. A second record of a version and a
/// record of a cluster stop it.
#[test]
fn observer_records_sh_accepts_the_folder_of_records_that_the_install_steps_name() {
    let job = ObserverRecords::new();
    for (name, version) in [
        ("aws-stack", "1.0.0"),
        ("aws-stack", "1.1.0"),
        ("platform-addons", "1.0.0"),
    ] {
        let file = format!("releases/{name}_{version}.json");
        job.file(&file, &profile_doc(name, version));
    }
    let steps = page_section(&book_file(OBSERVER_PAGE), "## Install with kubectl");
    let command = block_with(&steps, "bash", "observer-records.sh");
    let envs = [("GIT_SHA", "abc123")];
    let o = job.run_shell(&command, &envs);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let applied = kubectl_input(job.dir.path());
    for key in [
        "aws-stack_1.0.0.json.gz:",
        "aws-stack_1.1.0.json.gz:",
        "platform-addons_1.0.0.json.gz:",
    ] {
        assert_eq!(applied.matches(key).count(), 1, "{key}");
    }

    let copy = job.file("releases/copy.json", &profile_doc("aws-stack", "1.0.0"));
    let o = job.run_shell(&command, &envs);
    assert_refused(&o, "two records are for aws-stack_1.0.0.json.gz");
    std::fs::remove_file(copy).unwrap();

    let mut cluster = profile_doc("payments", "1.0.0");
    cluster["source"]["cluster"] = serde_json::json!({"uid": "c-1"});
    job.file("releases/payments.json", &cluster);
    let o = job.run_shell(&command, &envs);
    assert_refused(&o, "payments.json is not a profile record");
}

#[test]
fn observer_records_sh_first_seen_records_each_profile_of_the_cluster_and_says_so_in_meta_json() {
    let job = ObserverRecords::new();
    job.file(
        "cluster.json",
        &serde_json::json!({
            "schema": "strata-snapshot/1",
            "source": {"cluster": {"uid": "c-1", "profiles": [
                {"name": "aws-stack", "version": "1.0.0"},
                {"name": "csi-addon", "version": "2.1.0"},
            ]}},
        }),
    );
    let o = job.run(&["--first-seen", "c-1"], &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let calls = job.strata_calls();
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert!(
        calls[0].starts_with("snapshot cluster:c-1 -o ") && calls[0].ends_with(" -q"),
        "{calls:?}"
    );
    assert!(calls[1].starts_with("snapshot aws-stack@1.0.0 -o "));
    assert!(calls[2].starts_with("snapshot csi-addon@2.1.0 -o "));
    let secrets = records_secrets(&text(&o.stdout));
    let data = secret_data(&secrets[0]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&unpacked(&data[0].1, false)).unwrap(),
        serde_json::json!({"baseline": "first-seen", "firstSeenFrom": "c-1"}),
        "no revision: no person approved this content"
    );
    let keys: Vec<&str> = data.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        [
            "meta.json",
            "aws-stack_1.0.0.json.gz",
            "csi-addon_2.1.0.json.gz"
        ]
    );
    let record: serde_json::Value = serde_json::from_str(&unpacked(&data[1].1, true)).unwrap();
    assert_eq!(record["source"]["name"], "aws-stack");
    assert!(
        !text(&o.stdout).contains("cluster:c-1"),
        "no record of the cluster is in a Secret"
    );
}

#[test]
fn observer_records_sh_prints_no_secret_when_strata_fails() {
    let job = ObserverRecords::new();
    let o = job.run(&["--first-seen", "c-1"], &[("FAKE_EXIT", "2")]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), "", "a failed read prints no Secret");
}

#[test]
fn observer_records_sh_leaves_no_file_of_its_work_in_the_temporary_directory() {
    let job = ObserverRecords::new();
    job.file(
        "cluster.json",
        &serde_json::json!({
            "schema": "strata-snapshot/1",
            "source": {"cluster": {"uid": "c-1", "profiles": [{"name": "aws-stack", "version": "1.0.0"}]}},
        }),
    );
    let tmp = job.dir.path().join("tmp");
    std::fs::create_dir(&tmp).unwrap();
    let tmp_path = tmp.display().to_string();
    // a clear value of a cluster could be in a file of the work directory
    for envs in [vec![], vec![("FAKE_EXIT", "2")]] {
        let mut all = vec![("TMPDIR", tmp_path.as_str())];
        all.extend(envs);
        job.run(&["--first-seen", "c-1"], &all);
        assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0);
    }
}

// ---- sign-blobs.sh ---------------------------------------------------------------------------------
//
// The release workflow signs each file with this script, and no release carries it. A stand-in
// `cosign` fails the first `FAKE_FAILS` tries for each file with the answer of the transparency log
// that stopped v0.30.0. It logs each try, and each bundle that an earlier try left. A stand-in
// `sleep` logs the pause and returns at once, so a test runs the real 5 tries and 30 seconds.

const FAKE_SIGNING_COSIGN: &str = r#"#!/usr/bin/env bash
[ "$1 $2 $4" = "sign-blob --yes --bundle" ] || { echo "cosign: unexpected arguments: $*" >&2; exit 64; }
file=$3
bundle=$5
[ ! -e "$bundle" ] || echo "left behind $bundle" >> "$FAKE_LOG"
echo "sign $file" >> "$FAKE_LOG"
if [ "$(grep -c "^sign $file\$" "$FAKE_LOG")" -le "${FAKE_FAILS:-0}" ]; then
  printf partial > "$bundle"
  echo "Error: signing $file: signing bundle: error signing bundle: [POST /api/v1/log/entries][409] createLogEntryConflict" >&2
  exit 1
fi
printf 'bundle of %s' "$file" > "$bundle"
"#;

const FAKE_SLEEP: &str = "#!/usr/bin/env bash\necho \"sleep $*\" >> \"$FAKE_LOG\"\n";

/// A run of `sign-blobs.sh` in a directory that holds the files `a.bin` and `b.bin`.
struct Signing {
    dir: tempfile::TempDir,
}

impl Signing {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fake_bin(
            dir.path(),
            &[("cosign", FAKE_SIGNING_COSIGN), ("sleep", FAKE_SLEEP)],
        );
        for name in ["a.bin", "b.bin"] {
            std::fs::write(dir.path().join(name), name).unwrap();
        }
        Self { dir }
    }

    /// Run the script with `args`. The first `fails` tries of each file fail.
    fn run(&self, args: &[&str], fails: u32, envs: &[(&str, &str)]) -> Output {
        let d = self.dir.path();
        let mut c = Command::new("bash");
        c.arg(script("ci/sign-blobs.sh"))
            .args(args)
            .current_dir(d)
            .env("PATH", path_with(&d.join("bin")))
            .env("FAKE_LOG", d.join("calls.log"))
            .env("FAKE_FAILS", fails.to_string())
            .env_remove("SIGN_TRIES")
            .env_remove("SIGN_WAIT");
        for (k, v) in envs {
            c.env(k, v);
        }
        c.output_locked().unwrap()
    }

    /// The tries and the pauses of the run, in order.
    fn calls(&self) -> Vec<String> {
        lines_of(&self.dir.path().join("calls.log"))
    }

    fn bundle(&self, file: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.path().join(format!("{file}.sigstore.json"))).ok()
    }
}

#[test]
fn sign_blobs_signs_a_file_after_two_refusals_of_the_log_and_leaves_no_partial_bundle() {
    let job = Signing::new();
    let o = job.run(&["a.bin", "b.bin"], 2, &[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    for file in ["a.bin", "b.bin"] {
        assert_eq!(
            job.bundle(file).as_deref(),
            Some(format!("bundle of {file}").as_str()),
            "{file} has the bundle of the try that worked"
        );
    }
    assert_eq!(
        job.calls(),
        [
            "sign a.bin",
            "sleep 30",
            "sign a.bin",
            "sleep 30",
            "sign a.bin",
            "sign b.bin",
            "sleep 30",
            "sign b.bin",
            "sleep 30",
            "sign b.bin",
        ],
        "three tries for each file, 30 seconds between two tries, and no bundle left behind"
    );
    assert!(
        text(&o.stdout).contains("sign-blobs: a.bin, try 3 of 5"),
        "{}",
        text(&o.stdout)
    );
    assert!(
        text(&o.stderr).contains("[POST /api/v1/log/entries][409]"),
        "the error of each failed try is in the log of the job:\n{}",
        text(&o.stderr)
    );
}

#[test]
fn sign_blobs_signs_a_file_at_the_first_try_with_no_pause() {
    let job = Signing::new();
    let o = job.run(&["a.bin", "b.bin"], 0, &[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(job.calls(), ["sign a.bin", "sign b.bin"]);
    assert_eq!(job.bundle("b.bin").as_deref(), Some("bundle of b.bin"));
}

#[test]
fn sign_blobs_stops_with_an_error_after_five_tries_and_does_not_sign_the_next_file() {
    let job = Signing::new();
    let o = job.run(&["a.bin", "b.bin"], 99, &[]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(
        job.calls(),
        [
            "sign a.bin",
            "sleep 30",
            "sign a.bin",
            "sleep 30",
            "sign a.bin",
            "sleep 30",
            "sign a.bin",
            "sleep 30",
            "sign a.bin",
        ],
        "five tries of the first file, four pauses, and no try of the second file"
    );
    let stderr = text(&o.stderr);
    assert!(
        stderr.contains("[POST /api/v1/log/entries][409]"),
        "the last error of cosign is printed:\n{stderr}"
    );
    assert!(
        stderr.contains("sign-blobs: cosign did not sign a.bin in 5 tries"),
        "{stderr}"
    );
    assert_eq!(job.bundle("a.bin"), None, "no partial bundle stays");
    assert_eq!(job.bundle("b.bin"), None);
}

#[test]
fn sign_blobs_takes_the_number_of_tries_and_the_pause_from_the_environment() {
    let job = Signing::new();
    let o = job.run(&["a.bin"], 99, &[("SIGN_TRIES", "2"), ("SIGN_WAIT", "7")]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(job.calls(), ["sign a.bin", "sleep 7", "sign a.bin"]);
}

#[test]
fn sign_blobs_exits_2_for_no_file_an_unknown_option_and_a_value_that_is_no_number() {
    let job = Signing::new();
    for (args, envs, message) in [
        (vec![], vec![], "no file to sign"),
        (vec!["--now"], vec![], "unknown option --now"),
        (
            vec!["a.bin"],
            vec![("SIGN_TRIES", "0")],
            "SIGN_TRIES must be a number above 0",
        ),
        (
            vec!["a.bin"],
            vec![("SIGN_WAIT", "soon")],
            "SIGN_WAIT must be a number of seconds",
        ),
    ] {
        let o = job.run(&args, 0, &envs);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o.stderr));
        assert!(text(&o.stderr).contains(message), "{}", text(&o.stderr));
    }
    assert!(
        !job.dir.path().join("calls.log").exists(),
        "cosign did not run"
    );
}

#[test]
fn sign_blobs_prints_its_header_as_its_help() {
    let o = Command::new("bash")
        .arg(script("ci/sign-blobs.sh"))
        .arg("--help")
        .output_locked()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let help = text(&o.stdout);
    assert!(help.contains("sign-blobs.sh FILE..."), "{help}");
    assert!(help.contains("up to 5 times"), "{help}");
}

// ---- observer-propose.sh -----------------------------------------------------------------------

/// A `kubectl` for `observer-propose.sh`. It logs its arguments to `FAKE_LOG`. It answers
/// `-n NS get secret NAME -o json` with the file NAME.json under `FAKE_SECRETS`. When that file is
/// not there, it exits 1 with the words of an API server that refuses the read.
const FAKE_PROPOSE_KUBECTL: &str = r#"#!/usr/bin/env bash
echo "kubectl $*" >> "$FAKE_LOG"
name=$5
[ -f "$FAKE_SECRETS/$name.json" ] \
  || { echo "Error from server (Forbidden): secrets \"$name\" is forbidden" >&2; exit 1; }
cat "$FAKE_SECRETS/$name.json"
"#;

/// A `gh` for `observer-propose.sh`. It logs its arguments to `FAKE_LOG`, and copies the body file
/// of a request to `FAKE_BODY`. `repo view` gives the default branch main. `pr list` gives the
/// number `FAKE_PR` when that is set, as `--jq` gives it.
const FAKE_PROPOSE_GH: &str = r#"#!/usr/bin/env bash
echo "gh $*" >> "$FAKE_LOG"
prev=""
for a in "$@"; do [ "$prev" = --body-file ] && cp "$a" "$FAKE_BODY"; prev=$a; done
case "$1 $2" in
  "repo view") echo main ;;
  "pr list") printf '%s\n' "${FAKE_PR:-}" ;;
  "pr create") echo "https://github.com/o/r/pull/9" ;;
esac
"#;

/// A repository with a remote origin, the Secrets of an observer, and the stand-ins.
struct Propose {
    dir: tempfile::TempDir,
}

impl Propose {
    /// An origin with one commit on main, a clone of it in `work`, and no Secret.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        fake_bin(
            d,
            &[
                ("kubectl", FAKE_PROPOSE_KUBECTL),
                ("gh", FAKE_PROPOSE_GH),
                ("curl", FAKE_GL_CURL),
            ],
        );
        std::fs::create_dir(d.join("secrets")).unwrap();
        std::fs::create_dir(d.join("gitlab")).unwrap();
        git(d, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
        git(d, &["clone", "-q", "origin.git", "work"]);
        let work = d.join("work");
        std::fs::write(work.join("README.md"), "the records\n").unwrap();
        commit_all(&work, "first");
        git(&work, &["push", "-q", "origin", "HEAD:main"]);
        std::fs::write(d.join("calls.log"), "").unwrap();
        Propose { dir }
    }

    /// The Secrets as `observer-records.sh` writes them for `args`, as kubectl gives them.
    fn secrets_of(&self, args: &[&str]) {
        let job = ObserverRecords::new();
        job.file(
            "cluster.json",
            &serde_json::json!({"schema": "strata-snapshot/1", "source": {"cluster": {
            "uid": "c-1",
            "profiles": [
                {"name": "aws-stack", "version": "1.0.0"},
                {"name": "barney", "version": "2.0.0"},
            ]}}}),
        );
        let args: Vec<String> = args
            .iter()
            .map(|a| match *a {
                "RECORD" => job
                    .file("aws-stack.json", &profile_doc("aws-stack", "1.0.0"))
                    .display()
                    .to_string(),
                a => a.to_string(),
            })
            .collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let o = job.run(&args, &[]);
        assert!(o.status.success(), "{}", text(&o.stderr));
        for secret in records_secrets(&text(&o.stdout)) {
            let name = secret["metadata"]["name"].as_str().unwrap().to_string();
            let json = serde_json::to_value(&secret).unwrap();
            let file = self.dir.path().join(format!("secrets/{name}.json"));
            std::fs::write(file, json.to_string()).unwrap();
        }
    }

    /// The Secrets of the seed: the first-seen records of two profiles of the cluster c-1.
    fn first_seen(&self) {
        self.secrets_of(&["--first-seen", "c-1"]);
    }

    /// The Secrets after a publish: one approved record at the revision r1.
    fn approved(&self) {
        self.secrets_of(&["--revision", "r1", "RECORD"]);
    }

    /// The script in the clone, as a job of GitHub runs it, with `envs` added.
    fn run(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        let d = self.dir.path();
        std::fs::write(d.join("gitlab/curl.log"), "").unwrap();
        let mut c = Command::new("bash");
        c.arg(script("ci/observer-propose.sh"))
            .args(args)
            .current_dir(d.join("work"))
            .env("PATH", path_with(&d.join("bin")))
            .env("FAKE_LOG", d.join("calls.log"))
            .env("FAKE_SECRETS", d.join("secrets"))
            .env("FAKE_BODY", d.join("body.md"))
            .env("GITHUB_REPOSITORY", "o/r")
            .env_remove("GITLAB_CI")
            .env_remove("CI_PROJECT_ID")
            .env_remove("GITLAB_TOKEN")
            .env_remove("FAKE_PR");
        isolate_git(&mut c);
        c.envs(envs.iter().copied());
        c.output_locked().unwrap()
    }

    fn gitlab(&self) -> String {
        self.dir.path().join("gitlab").display().to_string()
    }

    /// The calls of the stand-ins since the last [`Propose::clear`].
    fn calls(&self) -> Vec<String> {
        lines_of(&self.dir.path().join("calls.log"))
    }

    fn clear(&self) {
        std::fs::write(self.dir.path().join("calls.log"), "").unwrap();
    }

    fn gl_calls(&self) -> Vec<String> {
        lines_of(&self.dir.path().join("gitlab/curl.log"))
    }

    fn body(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("body.md")).expect("gh got a body file")
    }

    /// Whether the origin has the branch `branch`.
    fn has_branch(&self, branch: &str) -> bool {
        let mut c = Command::new("git");
        c.args([
            "rev-parse",
            "--verify",
            "-q",
            &format!("refs/heads/{branch}"),
        ])
        .current_dir(self.dir.path().join("origin.git"));
        isolate_git(&mut c)
            .output_locked()
            .unwrap()
            .status
            .success()
    }

    /// The files of the branch `branch` of the origin.
    fn files_of(&self, branch: &str) -> Vec<String> {
        let origin = self.dir.path().join("origin.git");
        text(&git(&origin, &["ls-tree", "-r", "--name-only", branch]).stdout)
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The file `path` on the branch `branch` of the origin, as JSON.
    fn json_on(&self, branch: &str, path: &str) -> serde_json::Value {
        let origin = self.dir.path().join("origin.git");
        let shown = git(&origin, &["show", &format!("{branch}:{path}")]);
        serde_json::from_str(&text(&shown.stdout)).unwrap()
    }

    /// The number of commits of the branch `branch` of the origin.
    fn commits_of(&self, branch: &str) -> usize {
        let origin = self.dir.path().join("origin.git");
        text(&git(&origin, &["rev-list", "--count", branch]).stdout)
            .trim()
            .parse()
            .unwrap()
    }
}

const RECORD_FILES: [&str; 2] = [
    "releases/observer/aws-stack_1.0.0.json",
    "releases/observer/barney_2.0.0.json",
];

/// The script writes back each record that `observer-records.sh` packed, on its own branch, and
/// opens one request. While the request is open, a later run pushes nothing, so a change of a
/// reviewer stays.
#[test]
fn observer_propose_opens_one_pull_request_with_the_first_seen_records_and_leaves_it_while_open() {
    let p = Propose::new();
    p.first_seen();
    let o = p.run(&[], &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("opened https://github.com/o/r/pull/9 with the 2 records"),
        "{}",
        text(&o.stderr)
    );
    let branch = "strata-observer-records";
    assert_eq!(
        p.files_of(branch),
        ["README.md", RECORD_FILES[0], RECORD_FILES[1]]
    );
    assert_eq!(
        p.json_on(branch, RECORD_FILES[1]),
        serde_json::json!({"schema": "strata-snapshot/1",
            "source": {"name": "barney", "version": "2.0.0"}, "packs": []}),
        "the file is the record that the Secret holds"
    );
    assert_eq!(p.files_of("main"), ["README.md"], "main does not change");

    let calls = p.calls();
    for i in 0..4 {
        let get =
            format!("kubectl -n strata-observer get secret strata-observer-records-{i} -o json");
        assert!(calls.contains(&get), "{calls:#?}");
    }
    assert!(
        calls
            .iter()
            .filter(|c| c.starts_with("kubectl"))
            .all(|c| c.contains(" get secret ")),
        "kubectl only reads: {calls:#?}"
    );
    let created: Vec<&String> = calls
        .iter()
        .filter(|c| c.starts_with("gh pr create"))
        .collect();
    assert_eq!(created.len(), 1, "{calls:#?}");
    assert!(
        created[0].contains("--repo o/r --base main --head strata-observer-records"),
        "{}",
        created[0]
    );
    let body = p.body();
    assert!(
        body.starts_with("<!-- strata-observer-records -->\n"),
        "{body}"
    );
    assert!(body.contains("the cluster `c-1`"), "{body}");
    for file in RECORD_FILES {
        assert!(body.contains(&format!("- `{file}`")), "{body}");
    }

    assert_eq!(
        p.commits_of(branch),
        2,
        "the branch is the commit of main and one commit of the records"
    );

    // a reviewer changes a record on the branch, and a later run comes while the request is open
    let review = p.dir.path().join("review");
    git(
        p.dir.path(),
        &["clone", "-q", "-b", branch, "origin.git", "review"],
    );
    std::fs::write(
        review.join(RECORD_FILES[0]),
        "{\"schema\": \"strata-snapshot/1\"}\n",
    )
    .unwrap();
    git(&review, &["commit", "-q", "-am", "the review"]);
    git(&review, &["push", "-q", "origin", branch]);
    p.clear();
    let o = p.run(&[], &[("FAKE_PR", "9")]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("the request 9 of the branch strata-observer-records is open"),
        "{}",
        text(&o.stderr)
    );
    let calls = p.calls();
    assert!(
        !calls
            .iter()
            .any(|c| c.starts_with("gh pr create") || c.starts_with("gh pr edit")),
        "no second request and no edit: {calls:#?}"
    );
    assert_eq!(p.commits_of(branch), 3, "the commit of the reviewer stays");
}

/// The criterion of #872: the body writes the name of the cluster and the path of each record
/// with the code span of strata. The span counts the backticks. So a backtick in a name or a path
/// does not end the span, and GitHub shows each one whole.
#[test]
fn observer_propose_writes_a_name_and_a_path_with_a_backtick_in_a_code_span_of_strata() {
    let p = Propose::new();
    p.secrets_of(&["--first-seen", "c-`1"]);
    let dir = "releases/ob`server";
    let o = p.run(&["--dir", dir], &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let body = p.body();
    let files: Vec<String> = RECORD_FILES
        .iter()
        .map(|f| f.replace("releases/observer", dir))
        .collect();
    assert!(
        body.contains(&format!(
            "the cluster {} recorded",
            strata::text::code_span("c-`1")
        )),
        "{body}"
    );
    for file in &files {
        assert!(
            body.contains(&format!("- {}\n", strata::text::code_span(file))),
            "{body}"
        );
    }
    assert_eq!(
        common::code_spans(&body),
        ["c-`1", files[0].as_str(), files[1].as_str()],
        "{body}"
    );
}

/// Approved records need no review, and records that the base holds need no request.
#[test]
fn observer_propose_changes_nothing_for_approved_records_or_for_records_that_the_base_holds() {
    let p = Propose::new();
    p.approved();
    let o = p.run(&[], &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("the records are approved, at the revision r1"),
        "{}",
        text(&o.stderr)
    );
    assert!(
        p.calls().iter().all(|c| c.starts_with("kubectl")),
        "{:#?}",
        p.calls()
    );
    assert!(!p.has_branch("strata-observer-records"));

    // the first-seen records, which main holds already
    p.first_seen();
    let o = p.run(&["--dry-run"], &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let work = p.dir.path().join("work");
    git(&work, &["add", "releases"]);
    git(&work, &["commit", "-q", "-m", "the records"]);
    git(&work, &["push", "-q", "origin", "HEAD:main"]);
    p.clear();
    let o = p.run(&[], &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("the branch holds these 2 records already"),
        "{}",
        text(&o.stderr)
    );
    assert!(
        !p.calls().iter().any(|c| c.starts_with("gh pr create")),
        "{:#?}",
        p.calls()
    );
    assert!(!p.has_branch("strata-observer-records"));
}

/// A dry run writes the files to the folder that `--dir` names and prints the change. It does not
/// commit, push, or call a host.
#[test]
fn observer_propose_dry_run_writes_the_files_and_prints_the_change_and_calls_no_host() {
    let p = Propose::new();
    p.first_seen();
    let o = p.run(
        &["--dry-run", "--dir", "records", "--namespace", "team-a"],
        &[],
    );
    // the stand-in reads the same files for each namespace
    assert!(o.status.success(), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    for file in ["records/aws-stack_1.0.0.json", "records/barney_2.0.0.json"] {
        assert!(out.contains(&format!("?? {file}")), "{out}");
        assert!(p.dir.path().join("work").join(file).exists(), "{file}");
    }
    let calls = p.calls();
    assert!(
        calls
            .iter()
            .all(|c| c.starts_with("kubectl -n team-a get secret")),
        "{calls:#?}"
    );
    assert!(!p.has_branch("strata-observer-records"));
}

/// On GitLab the script opens a merge request through the API. While it is open, a later run
/// changes nothing.
#[test]
fn observer_propose_on_gitlab_opens_one_merge_request_and_a_later_run_leaves_it() {
    let p = Propose::new();
    p.first_seen();
    let gl = p.gitlab();
    let envs = gitlab_job(&gl);
    let o = p.run(&["--base", "main"], &envs);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr)
            .contains("opened https://gitlab.example/o/r/-/merge_requests/5 with the 2 records"),
        "{}",
        text(&o.stderr)
    );
    let calls = p.gl_calls();
    assert_eq!(calls.len(), 2, "{calls:#?}");
    assert!(calls[0].starts_with(
        "GET /projects/42/merge_requests?state=opened&source_branch=strata-observer-records&target_branch=main"
    ));
    assert!(
        calls[1].starts_with(
            "POST /projects/42/merge_requests source_branch=strata-observer-records target_branch=main title=Approve the first-seen records of the observer description@"
        ) && calls[1].ends_with(" remove_source_branch=true"),
        "{}",
        calls[1]
    );
    let body = handed_in(&p.dir.path().join("gitlab"), "body", 2);
    assert!(
        body.starts_with("<!-- strata-observer-records -->\n"),
        "{body}"
    );
    assert!(p.has_branch("strata-observer-records"));
    assert!(!p.calls().iter().any(|c| c.starts_with("gh")), "no gh");

    // a later run, with the merge request open
    std::fs::write(p.dir.path().join("gitlab/gl-mrs.json"), r#"[{"iid": 5}]"#).unwrap();
    let o = p.run(&["--base", "main"], &envs);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("the request 5 of the branch strata-observer-records is open"),
        "{}",
        text(&o.stderr)
    );
    let calls = p.gl_calls();
    assert_eq!(calls.len(), 1, "only the list: {calls:#?}");
    assert!(calls[0].starts_with("GET /projects/42/merge_requests?"));
}

/// A Secret that kubectl cannot get stops the script before git or the host, with the words of
/// kubectl.
#[test]
fn observer_propose_exits_2_with_the_words_of_kubectl_when_it_cannot_get_a_secret() {
    let p = Propose::new();
    p.first_seen();
    std::fs::remove_file(p.dir.path().join("secrets/strata-observer-records-2.json")).unwrap();
    let o = p.run(&[], &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains(
            "kubectl cannot get the Secret strata-observer-records-2 in the namespace strata-observer: Error from server (Forbidden)"
        ),
        "{}",
        text(&o.stderr)
    );
    assert!(!p.calls().iter().any(|c| c.starts_with("gh")));
    assert!(!p.has_branch("strata-observer-records"));
}

/// Each script of the observer runs with each option that takes a value, in three forms. The option
/// is at the end of the line, or has an empty value, or a value of only spaces. The script stops
/// with exit 2 before it calls strata, kubectl, or a host, and prints no Secret. Its one line of
/// error names the option. Before, `${2:?}` stopped the script with exit 1, and the script used a
/// value of only spaces.
#[test]
fn each_script_of_the_observer_stops_on_an_option_with_no_value_or_an_empty_one_and_names_it() {
    let names: Vec<&str> = SHIPPED
        .into_iter()
        .filter(|name| name.starts_with("observer-"))
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fake_bin(
        d,
        &[
            (strata::TOOL_NAME, FAKE_RECORDS_STRATA),
            ("kubectl", FAKE_PROPOSE_KUBECTL),
            ("gh", FAKE_PROPOSE_GH),
        ],
    );
    let log = d.join("calls.log");
    for name in names {
        let options = options_with_a_value(name);
        assert!(options.contains("--namespace"), "{name}: {options:?}");
        for option in &options {
            for value in [None, Some(""), Some(" ")] {
                let given: Vec<&str> = [Some(option.as_str()), value]
                    .into_iter()
                    .flatten()
                    .collect();
                let o = Command::new("bash")
                    .arg(script(&format!("ci/{name}")))
                    .args(&given)
                    .current_dir(d)
                    .env("PATH", path_with(&d.join("bin")))
                    .env("FAKE_LOG", &log)
                    .output_locked()
                    .unwrap();
                let says = format!("{option} needs a value");
                assert_stops_and_says(name, &format!("{given:?}"), &o, &says);
                assert_eq!(text(&o.stdout), "", "{name} {given:?}");
                assert!(!log.exists(), "{name} {given:?}: {:?}", lines_of(&log));
            }
        }
    }
}
