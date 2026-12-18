//! The keys that write a local file: `s` writes a record, `c` a candidate file, and `o` a report.
//!
//! Each file is the file that a command of strata writes, so the UI names that command, with the
//! path of the file.
//!
//! A key first shows the path, and Enter says yes. A file that exists needs a second yes. The
//! write of a record or of a candidate reads Palette, so it runs off the thread of the UI, as a
//! read does. No key writes to Palette.

use std::path::{Path, PathBuf};

use strata::TOOL_NAME;
use strata::ops;
use strata::render::Format;
use strata::text::shell_words;

use crate::failure::Failure;
use crate::read::JSON_FLAG;

/// The extension of a JSON file: a record, which `s` proposes, or the document of a report.
const JSON_EXTENSION: &str = "json";

/// The extension of a candidate file, which `c` proposes.
const CANDIDATE_EXTENSION: &str = "yaml";

/// The extension of a report in markdown, which `o` proposes. A path with the extension `json`
/// gets the document, and another path gets the text of the terminal.
const MARKDOWN_EXTENSION: &str = "md";

/// What a key writes, before the person gives the path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    /// `s`: the record of the ref, as `snapshot REF -o PATH` writes it.
    Record(String),
    /// `c`: the candidate file of the profile version that the ref or the record file names, as
    /// `candidate REF -o PATH` writes it.
    Candidate(String),
    /// `o`: the report of the view, as its command writes it in the format of the path. It holds
    /// the arguments of the command, as its document names them, with `--json`.
    Report(Vec<String>),
}

impl Pending {
    /// The key that asks for the write.
    pub fn key(&self) -> char {
        match self {
            Pending::Record(_) => 's',
            Pending::Candidate(_) => 'c',
            Pending::Report(_) => 'o',
        }
    }

    /// The command of strata that writes the same file at `path`, with `scope`, the flags of the
    /// scope of the session. A report goes to the file from standard output.
    pub fn command(&self, scope: &[String], path: &str) -> String {
        let (args, into) = match self {
            Pending::Record(reference) => (scoped("snapshot", reference, scope), "-o"),
            Pending::Candidate(reference) => (scoped("candidate", reference, scope), "-o"),
            Pending::Report(args) => (report_args(args, format_of(path)), ">"),
        };
        format!(
            "{TOOL_NAME} {} {into} {}",
            shell_words(&args),
            shell_words(&[path])
        )
    }
}

/// The arguments `command REFERENCE`, and the flags of `scope`.
fn scoped(command: &str, reference: &str, scope: &[String]) -> Vec<String> {
    let mut args = vec![command.to_string(), reference.to_string()];
    args.extend_from_slice(scope);
    args
}

/// `args`, the arguments of a command with `--json`, with `--format FORMAT` in place of `--json`.
pub fn report_args(args: &[String], format: Format) -> Vec<String> {
    let mut args: Vec<String> = args.iter().filter(|a| *a != JSON_FLAG).cloned().collect();
    args.extend(["--format".to_string(), format.as_str().to_string()]);
    args
}

/// The format of a report at `path`, from its extension. `md` gives markdown, and `json` gives the
/// document. Another path gives the text of the terminal, with no color.
pub fn format_of(path: &str) -> Format {
    match Path::new(path).extension().and_then(|e| e.to_str()) {
        Some(MARKDOWN_EXTENSION) => Format::Markdown,
        Some(JSON_EXTENSION) => Format::Json,
        _ => Format::Terminal,
    }
}

/// What a write puts in its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// The record of the ref.
    Record(String),
    /// The candidate file of the ref or of the record file.
    Candidate(String),
    /// The text of a report, which the UI wrote from the document of the view.
    Report(String),
}

/// A file that a key writes, after the yes of the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    /// The path of the file, as the person gave it.
    pub path: String,
    /// What the file holds.
    pub content: Content,
    /// True when the person said yes a second time, to write over the file that exists.
    pub replace: bool,
}

/// What a write gives: the note of its command, such as `wrote r.json (root 1a2b3c4d5e6f)`, or
/// the failure.
pub type Written = std::result::Result<String, Failure>;

impl Write {
    /// The failure of a write that must not replace its file, when the file exists. The UI asks
    /// before it sends such a write, and the check runs again just before the write.
    pub(crate) fn blocked(&self) -> Option<Failure> {
        (!self.replace && Path::new(&self.path).exists()).then(|| Failure {
            words: format!(
                "{} exists, and the UI writes over a file only after a second yes",
                self.path
            ),
            refusal: None,
        })
    }
}

/// The path that `s` proposes for the record of `name`: the folder of `glob`, the glob of the
/// records. So the glob holds the record.
pub fn record_path(glob: &str, name: &str) -> String {
    let file = format!("{}.{JSON_EXTENSION}", file_name(name));
    glob_folder(glob).join(file).display().to_string()
}

/// The path that `c` proposes for the candidate file of `name`, in the folder of the session.
pub fn candidate_path(name: &str) -> String {
    format!("{}.{CANDIDATE_EXTENSION}", file_name(name))
}

/// The path that `o` proposes for the report of `name`, in markdown, in the folder of the
/// session.
pub fn report_path(name: &str) -> String {
    format!("{}.{MARKDOWN_EXTENSION}", file_name(name))
}

/// `name` as one part of a path: each character that is not a letter, a digit, `.`, `_`, `-`,
/// or `@` becomes `-`. So `cluster:payments` gives `cluster-payments`.
fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '@') {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// The folder of `glob`: its path up to the first part that holds a pattern. A glob with no
/// pattern names one file, and its folder is the folder of that file.
fn glob_folder(glob: &str) -> PathBuf {
    let path = Path::new(glob);
    if !ops::is_pattern(glob) {
        return path.parent().map(Path::to_path_buf).unwrap_or_default();
    }
    path.components()
        .take_while(|part| !ops::is_pattern(&part.as_os_str().to_string_lossy()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_goes_to_the_folder_of_the_glob_so_that_the_glob_holds_it() {
        let cases = [
            (
                "releases/**/*.json",
                "aws-stack@1.1.1",
                "releases/aws-stack@1.1.1.json",
            ),
            (
                "runs/*.json",
                "cluster:payments",
                "runs/cluster-payments.json",
            ),
            (
                "/tmp/r/a.json",
                "aws-stack@1.0.0",
                "/tmp/r/aws-stack@1.0.0.json",
            ),
            (
                "a.json",
                "pack:Public Repo/cert-manager@1.21.1",
                "pack-Public-Repo-cert-manager@1.21.1.json",
            ),
        ];
        for (glob, name, want) in cases {
            assert_eq!(record_path(glob, name), want, "{glob} {name}");
        }
    }

    #[test]
    fn the_extension_of_a_report_gives_its_format_and_the_command_names_it() {
        assert_eq!(format_of("records.md"), Format::Markdown);
        assert_eq!(format_of("records.json"), Format::Json);
        assert_eq!(format_of("records.txt"), Format::Terminal);
        assert_eq!(format_of("a-file-with-no-extension"), Format::Terminal);
        let args: Vec<String> = ["verify", "r/*.json", "--summary", JSON_FLAG]
            .iter()
            .map(|a| a.to_string())
            .collect();
        assert_eq!(
            Pending::Report(args).command(&[], "out/records.md"),
            "strata verify 'r/*.json' --summary --format markdown > out/records.md"
        );
        let scope = ["--project-name".to_string(), "dev".to_string()];
        assert_eq!(
            Pending::Record("cluster:payments".to_string()).command(&scope, "r/a b.json"),
            "strata snapshot cluster:payments --project-name dev -o 'r/a b.json'"
        );
    }
}
