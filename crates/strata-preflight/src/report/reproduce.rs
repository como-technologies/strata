//! The lines that a person runs by hand to see what a check saw.

use serde_json::Value;
use strata::api::{Method, cluster_events_path};
use strata::config::{DEFAULT_BASE_URL, URL_VARS};

use super::Subject;
use crate::curl::palette_curl;
use crate::jq::{self, Jq, Part};
use crate::probe::{Invocation, Outcome, Ran};
use crate::rule::{Check, ExecCheck, PaletteCheck, Rule};

/// The jq object that a program reads as `.response`, built from the `curl` of a request. The
/// status code is in `$code` and the body is in `$body`.
const RESPONSE_OF_CURL: &str =
    "{ok: (($code | tonumber) < 300), status: ($code | tonumber), body: ($body[0] // null)}";

/// The start of a `reproduce` line in which a program of the rule gives no value. The line as the
/// rule writes it follows, and the whole line is words.
pub const NO_VALUE: &str = "# no value in the world: ";

/// A copy of `world` with `null` in place of each empty text, for [`rule_lines`].
///
/// A line of a rule reads an empty text as no value. So `{{ .vpcId // "<vpc id>" }}` gives the
/// placeholder for a `vpcId` that is empty, as for one that is not there.
pub(super) fn empty_texts_as_null(world: &Value) -> Value {
    match world {
        Value::String(text) if text.is_empty() => Value::Null,
        Value::Array(items) => items.iter().map(empty_texts_as_null).collect(),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), empty_texts_as_null(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The `reproduce` lines of `rule` for the engine `cloud`, each one filled from `world` as
/// [`rule_line`] fills it. `world` is the copy of [`empty_texts_as_null`].
pub(super) fn rule_lines(rule: &Rule, cloud: &str, world: &Value, jq: &Jq) -> Vec<String> {
    rule.reproduce
        .for_engine(cloud)
        .iter()
        .map(|line| rule_line(&rule.id, line, world, jq))
        .collect()
}

/// One `reproduce` line of the rule `id`, with each `{{ jq }}` filled from `world`.
///
/// A program that gives no value fills no empty text. It stays in the line as the rule writes
/// it, and the line becomes words after [`NO_VALUE`]. So no line runs a check with an empty value.
fn rule_line(id: &str, line: &str, world: &Value, jq: &Jq) -> String {
    // the loader refuses a template that does not parse, so each line of a loaded rule parses
    let Ok(parts) = jq::parts(id, line) else {
        return line.to_string();
    };
    let mut out = String::with_capacity(line.len());
    let mut no_value = false;
    for part in parts {
        match part {
            Part::Text(text) => out.push_str(text),
            Part::Program(program) => match jq.text(id, program, world, None) {
                Ok(Some(text)) => out.push_str(&text),
                // a program that fails on the world, such as `split` of a value that is not
                // there, gives no value too
                _ => {
                    no_value = true;
                    out.push_str(&format!("{{{{ {program} }}}}"));
                }
            },
        }
    }
    if no_value {
        format!("{NO_VALUE}{out}")
    } else {
        out
    }
}

/// The line that a person runs to see the same thing that the check saw. It is the `jq` over the
/// world file, the `curl` to Palette, or the command.
///
/// `world_dir` is the directory of `world.json` and `entity.json`. A line writes its files there,
/// beside the values of the variables, and not into the current directory.
pub(super) fn auto_reproduce(
    rule: &Rule,
    outcome: &Outcome,
    subject: &Subject,
    world_dir: Option<&str>,
) -> Vec<String> {
    // with no --world, the two files are not on disk: $OUT names where --out DIR --world puts them
    let dir = world_dir.unwrap_or("$OUT");
    let mut lines = Vec::new();
    match &rule.check {
        Some(Check::Static { expr }) => {
            lines.push(format!("jq '{}' {dir}/world.json", tool_program("", expr)));
        }
        // a request for each item: the lines show each request. A POST body depends on the item,
        // so a POST rule gets its lines from its own `reproduce`. A rule with its own lines for
        // the engine shows those, so that no request has two lines.
        Some(Check::Palette(PaletteCheck {
            method,
            each: Some(_),
            ..
        })) => {
            if *method == Method::Get && rule.reproduce.for_engine(&subject.cloud).is_empty() {
                for call in outcome.ran.requests() {
                    lines.push(curl_get(&call.path));
                }
            }
        }
        Some(Check::Palette(PaletteCheck {
            method,
            expr,
            body,
            saves,
            ..
        })) => {
            // the templates did not fill, so the check made no request, and its error says why
            let Ran::Request(call) = &outcome.ran else {
                return lines;
            };
            let path = call.path.as_str();
            let data = match (method, body) {
                // a rule with its own body program sends what the program gives, not the entity
                (Method::Post, Some(program)) => {
                    lines.push(format!(
                        "jq '{}' {dir}/world.json > {dir}/request.json",
                        tool_program("", program)
                    ));
                    format!(
                        " -X POST -H 'Content-Type: application/json' --data @{dir}/request.json"
                    )
                }
                (Method::Post, None) => format!(
                    " -X POST -H 'Content-Type: application/json' --data @{dir}/entity.json"
                ),
                (Method::Get, _) => String::new(),
            };
            let mut line = code_line(&data, path, dir);
            if let Some(saves) = saves {
                line.push_str(saves.comment());
            }
            lines.push(line);
            lines.push(format!(
                "jq --arg code \"$code\" --slurpfile body {dir}/body.json '{}' {dir}/world.json",
                tool_program(&format!(".response = {RESPONSE_OF_CURL} | "), expr)
            ));
        }
        Some(Check::Exec(ExecCheck { expr, .. })) => exec_lines(expr, outcome, dir, &mut lines),
        Some(Check::Watch { .. }) => {
            if let Some(uid) = &subject.cluster_uid {
                lines.push(curl_get(&cluster_events_path(uid)));
            }
        }
        None => {}
    }
    lines
}

/// The lines of a command check: the `curl` of its read of Palette when it has one, then the
/// command. The second command follows when it has one. The `jq` over the world with the answers
/// is the last line. The program reads `.exec`, `.also` after a second command, and `.response`
/// after a read.
fn exec_lines(expr: &str, outcome: &Outcome, dir: &str, lines: &mut Vec<String>) {
    let Ran::Exec {
        first,
        also,
        request,
    } = &outcome.ran
    else {
        return;
    };
    let (mut flags, mut set) = match request {
        Some(call) => {
            lines.push(code_line("", &call.path, dir));
            (
                format!("--arg code \"$code\" --slurpfile body {dir}/body.json "),
                format!(".response = {RESPONSE_OF_CURL} | "),
            )
        }
        None => (String::new(), String::new()),
    };
    lines.push(first.line.clone());
    flags.push_str("--argjson out \"$(<the output>)\" ");
    set.push_str(&output_in_world("exec", "out", first));
    if let Some(also) = also {
        lines.push(also.line.clone());
        flags.push_str("--argjson also \"$(<the output of the second command>)\" ");
        set.push_str(&output_in_world("also", "also", also));
    }
    lines.push(format!(
        "jq {flags}'{}' {dir}/world.json",
        tool_program(&set, expr)
    ));
}

/// The step of the `jq` program that puts the output of `command` in the world as `.key`. The
/// exit code is the one that the command gave. A command that did not start has none, so the step
/// has a placeholder for the exit code.
fn output_in_world(key: &str, output: &str, command: &Invocation) -> String {
    let exit = command
        .exit
        .map_or_else(|| "<the exit code>".to_string(), |exit| exit.to_string());
    format!(".{key} = {{exit: {exit}, stdout: ${output}, stderr: \"\"}} | ")
}

/// The line that sends a request to `path` of Palette, with the options of `data` after the
/// headers. It keeps the body of the answer in `body.json` of `dir`, and its status code in
/// `$code`. Strata does not read an answer for a value, so the file goes beside `world.json`,
/// the one place that holds the values of the variables.
fn code_line(data: &str, path: &str, dir: &str) -> String {
    format!(
        "code=$({})",
        curl_line(
            &format!(" -o {dir}/body.json -w '%{{http_code}}'{data}"),
            path
        )
    )
}

/// The `curl` that reads `path` of Palette.
fn curl_get(path: &str) -> String {
    curl_line("", path)
}

/// A `curl` command that sends the key and the project to `path` of Palette. It starts as a
/// `reproduce` line of a rule starts: see [`palette_curl`]. The name of the variable of the
/// address and its default are the ones that strata reads. `options` go after the headers.
fn curl_line(options: &str, path: &str) -> String {
    format!(
        "{}{options} \"${{{url}:-{DEFAULT_BASE_URL}}}{path}\"",
        palette_curl(),
        url = URL_VARS[0]
    )
}

/// The program of a `jq` line, for single quotes: `prefix` and `program` on one line. A comment
/// goes, because the join puts the rest of the program in it. The `jq` tool lacks the filters
/// that the engine adds, so a definition of each filter that `program` names goes in front.
fn tool_program(prefix: &str, program: &str) -> String {
    one_line(&format!(
        "{}{prefix}{}",
        jq::tool_definitions(program),
        jq::without_comments(program)
    ))
}

fn one_line(expr: &str) -> String {
    expr.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\'', "'\\''")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_curl_line_starts_as_a_line_of_a_rule_and_names_the_address_that_strata_reads() {
        let line = curl_get("/v1/x");
        assert_eq!(
            line,
            format!(
                "{} \"${{{}:-{DEFAULT_BASE_URL}}}/v1/x\"",
                palette_curl(),
                URL_VARS[0]
            )
        );
    }

    #[test]
    fn a_line_with_a_body_puts_its_options_after_the_headers_and_keeps_the_answer() {
        let line = code_line(" -X POST --data @out/request.json", "/v1/y", "out");
        let start = format!(
            "code=$({} -o out/body.json -w '%{{http_code}}'",
            palette_curl()
        );
        assert!(line.starts_with(&start), "{line}");
        let end = format!(
            " -X POST --data @out/request.json \"${{{}:-{DEFAULT_BASE_URL}}}/v1/y\")",
            URL_VARS[0]
        );
        assert!(line.ends_with(&end), "{line}");
    }

    #[test]
    fn a_program_that_names_a_filter_of_the_engine_starts_with_its_definition_and_another_does_not()
    {
        let line = tool_program(".x = 1 | ", "semver_numbers");
        assert!(line.starts_with("def semver_numbers: "), "{line}");
        assert!(line.ends_with("; .x = 1 | semver_numbers"), "{line}");
        let line = tool_program("", r#".n | count_of("host")"#);
        assert!(line.starts_with("def count_of($noun): "), "{line}");
        assert!(line.ends_with(r#"; .n | count_of("host")"#), "{line}");
        assert!(!line.contains("semver_numbers"), "{line}");
        let line = tool_program("", r#"(.v | semver_numbers) | count_of("host")"#);
        assert!(line.starts_with("def semver_numbers: "), "{line}");
        assert!(line.contains("def count_of($noun): "), "{line}");
        assert_eq!(tool_program("", ".a | length"), ".a | length");
    }

    #[test]
    fn an_empty_text_of_the_world_reads_as_no_value_and_each_other_value_stays() {
        let world = json!({"a": "", "b": ["", "x"], "c": {"d": "", "e": 0, "f": false}, "g": "y"});
        assert_eq!(
            empty_texts_as_null(&world),
            json!({"a": null, "b": [null, "x"], "c": {"d": null, "e": 0, "f": false}, "g": "y"})
        );
    }

    #[test]
    fn a_line_with_a_program_that_gives_no_value_becomes_words_with_that_program() {
        let jq = Jq::new();
        let world = empty_texts_as_null(&json!({"region": "us-east-2", "vpcId": "", "n": [1]}));
        let filled = rule_line("r", "aws --region {{ .region }} --n {{ .n }}", &world, &jq);
        assert_eq!(filled, "aws --region us-east-2 --n [1]");
        // an empty text, a value that is not there, a program that fails, and an empty join
        for (program, value) in [
            (".vpcId", "an empty text"),
            (".gone", "no value"),
            (".gone | split(\"/\")", "an error"),
            ("[] | join(\" \")", "an empty join"),
        ] {
            let line =
                format!("aws --region {{{{ .region }}}} --id {{{{{program}}}}} --output text");
            assert_eq!(
                rule_line("r", &line, &world, &jq),
                format!("{NO_VALUE}aws --region us-east-2 --id {{{{ {program} }}}} --output text"),
                "{value}"
            );
        }
    }

    #[test]
    fn a_placeholder_fills_a_value_that_is_empty_and_a_value_that_is_not_there() {
        let jq = Jq::new();
        let line = "aws --filters Name=vpc-id,Values={{ .vpcId // \"<vpc id>\" }}";
        for world in [json!({"vpcId": ""}), json!({})] {
            assert_eq!(
                rule_line("r", line, &empty_texts_as_null(&world), &jq),
                "aws --filters Name=vpc-id,Values=<vpc id>",
                "{world}"
            );
        }
        assert_eq!(
            rule_line("r", line, &json!({"vpcId": "vpc-1"}), &jq),
            "aws --filters Name=vpc-id,Values=vpc-1"
        );
    }

    #[test]
    fn a_program_with_a_comment_gives_one_line_with_no_comment() {
        assert_eq!(tool_program("", "1 # a note\n  | 2\n"), "1 | 2");
        assert_eq!(tool_program("", "'a' # it's"), "'\\''a'\\''");
    }
}
