//! The keys of the chapter `tui` that act on a row. `s`, `c`, and `o` write a local file, and `a`
//! asks Palette about the move of one pin.

use super::REGISTRIES;
use crate::book::Runner;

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

/// The keys that act on a row, at the end: a record that `s` writes goes into the glob.
///
/// `s` on the first version of `:profiles` shows the command that writes the same record. Then it
/// writes the record, and `verify` passes on it. A second `s` asks before it writes over the file.
/// `o` writes the report of `:registries`. `a` asks Palette about the move of kubernetes, the
/// fourth pack line of the detail of 1.0.0.
pub(super) fn keys(r: &mut Runner) {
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

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use strata::api::Method;
    use strata::api::codes::ValidateRoute;
    use strata::closed_set::ClosedSet;

    use super::super::REGISTRIES;
    use super::super::tests::{chapter, same_documents, without_times};
    use super::{ASK, RECORD_FILE, RECORD_WRITE};
    use crate::book::Runner;
    use crate::common_palette::{APP_DEPLOYMENT_LISTING, CLUSTER_SEARCH, PROFILE_SEARCH};
    use crate::palette::route_path;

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
