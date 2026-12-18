//! The arguments of the command line: the commands, and the flags of each one.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use strata::ops::ListKind;
use strata::render::{self, Format};
use strata::term::color::{ColorMode, Paint, Stream};
use strata::term::progress::Progress;
use strata::{TOOL_NAME, ops};

use super::progress;

#[derive(Parser)]
#[command(
    name = TOOL_NAME,
    version,
    about = "Record, compare, and check Palette profile versions, the clusters and other objects that run them, and pack versions",
    override_usage = "strata <COMMAND>\n       strata <A> <B>"
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) cmd: Cmd,
}

impl Cli {
    /// True when the command will write JSON, so an error must be JSON too.
    pub(crate) fn json_selected(&self) -> bool {
        match &self.cmd {
            Cmd::Preflight(a) => {
                a.args.iter().any(|x| x == "--json" || x == "--format=json")
                    || a.args
                        .windows(2)
                        .any(|w| w[0] == "--format" && w[1] == "json")
            }
            Cmd::Snapshot(a) => a.format() == Format::Json,
            cmd => cmd.out().is_some_and(|out| out.format() == Format::Json),
        }
    }
}

/// The exit codes of `strata compare`, after its options. Two clusters on one release can have
/// other values, tiers, and labels, so a difference there does not fail a compare.
const COMPARE_EXIT_CODES: &str = "\
Exit codes:
  0  The roots are equal, and no macro value or imageId differs
  1  The roots differ, or a macro value or an imageId differs. SAME CONTENT also exits 1
  2  Strata could not answer
The cluster values, the cluster tiers, the labels, an INVALID pack, and the answers of --repave and --validate do not change the exit code.";

/// The values that a cluster record holds in clear, after the options of `strata snapshot`.
/// Palette gives the value of each variable that nobody marked sensitive.
const SNAPSHOT_CLEAR_VALUES: &str = "\
A cluster record holds the value of each variable that nobody marked sensitive, in clear. A note names each such variable whose name reads as a secret, and never gives its value. The note changes no exit.";

#[derive(Subcommand)]
// In alphabetical order, which is the order `strata --help` lists them in.
pub(crate) enum Cmd {
    /// Report the pack versions and the profile versions that records hold, and the newer versions of each
    Behind(BehindArgs),
    /// Write a candidate file from a profile version or a record
    Candidate(CandidateArgs),
    /// Compare two profile versions, records, clusters, edge hosts, cluster groups, app profiles,
    /// or pack versions
    #[command(after_help = COMPARE_EXIT_CODES)]
    Compare(CompareArgs),
    /// List the clusters, edge hosts, cluster templates, and app deployments that use a profile
    /// version
    Consumers(ConsumersArgs),
    /// List the profile versions, clusters, projects, saved tag filters, and registries in the scope
    List(ListArgs),
    /// List the versions a registry offers for a pack
    Packs(PacksArgs),
    /// Check that Palette can build a cluster, before the build; runs strata-preflight
    Preflight(PreflightArgs),
    /// Print the values that Palette gave and this release does not know, to read and send
    Report(ReportArgs),
    /// Make sure that two or more records are one release, or find each label with two contents
    SameRelease(SameReleaseArgs),
    /// Print the JSON Schema of a document or of the candidate file
    Schema {
        /// Which document, or the candidate file
        #[arg(value_enum)]
        kind: SchemaKind,
    },
    /// Record a profile version, a cluster, an edge host, a cluster group, an app profile, or a
    /// pack version in a snapshot file, or each cluster of a tag: or filter: set in a directory
    #[command(after_help = SNAPSHOT_CLEAR_VALUES)]
    Snapshot(SnapshotArgs),
    /// Open the terminal UI on the records; runs strata-tui
    Tui(TuiArgs),
    /// Make sure that each record agrees with Palette now
    Verify(VerifyArgs),
}

impl Cmd {
    /// The output flags of the command, for each command that renders a report.
    pub(crate) fn out(&self) -> Option<&OutputArgs> {
        match self {
            Cmd::Behind(a) => Some(&a.out),
            Cmd::Compare(a) => Some(&a.out),
            Cmd::Consumers(a) => Some(&a.out),
            Cmd::List(a) => Some(&a.out),
            Cmd::Packs(a) => Some(&a.out),
            Cmd::Report(a) => Some(&a.out),
            Cmd::SameRelease(a) => Some(&a.out),
            Cmd::Verify(a) => Some(&a.out),
            Cmd::Candidate(_)
            | Cmd::Preflight(_)
            | Cmd::Schema { .. }
            | Cmd::Snapshot(_)
            | Cmd::Tui(_) => None,
        }
    }

    /// The color of standard error for the command, by its `--color` and `--no-color`. For a
    /// command with no such flag, the environment and the stream give the color.
    pub(crate) fn stderr_paint(&self) -> Paint {
        self.out()
            .map_or_else(stderr_paint_auto, OutputArgs::stderr_paint)
    }

    /// The progress notes of the command, as `--quiet` and `STRATA_QUIET` decide. A command that
    /// reads nothing from Palette writes none.
    pub(crate) fn progress(&self) -> Progress {
        match self {
            Cmd::Candidate(a) => a.quiet.progress(),
            Cmd::Snapshot(a) => a.quiet.progress(),
            Cmd::Preflight(_) | Cmd::Schema { .. } | Cmd::Tui(_) => Progress::silent(),
            other => other
                .out()
                .map_or_else(Progress::silent, OutputArgs::progress),
        }
    }
}

#[derive(Args)]
pub(crate) struct OutputArgs {
    /// The report format: terminal, markdown, or json
    #[arg(
        long,
        value_enum,
        default_value = "terminal",
        hide_possible_values = true
    )]
    pub(crate) format: Format,
    /// The same as --format json
    #[arg(long, conflicts_with = "format")]
    pub(crate) json: bool,
    /// Color the report and the messages: auto, always, or never
    #[arg(long, value_enum, default_value = "auto", num_args = 0..=1,
          default_missing_value = "always", hide_possible_values = true)]
    pub(crate) color: ColorMode,
    /// The same as --color=never
    #[arg(long, conflicts_with = "color")]
    pub(crate) no_color: bool,
    #[command(flatten)]
    pub(crate) compact: CompactArgs,
    #[command(flatten)]
    pub(crate) quiet: QuietArgs,
}

/// `-o` and `--output`, for each command that writes its record to a file.
#[derive(Args)]
pub(crate) struct OutputFileArgs {
    /// Write to this file, not to standard output
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
}

/// `--compact`, for each command that writes JSON.
#[derive(Args)]
pub(crate) struct CompactArgs {
    /// Write the JSON on one line
    #[arg(long)]
    pub(crate) compact: bool,
}

/// `--quiet`, for each command.
#[derive(Args)]
pub(crate) struct QuietArgs {
    /// No progress messages, no note of an unknown value, and no warning of the send
    #[arg(short, long)]
    pub(crate) quiet: bool,
}

impl QuietArgs {
    /// The notes of a command with no `--color`: the environment and the stream decide their
    /// color.
    pub(crate) fn progress(&self) -> Progress {
        progress(self.quiet).painted(stderr_paint_auto())
    }
}

/// The color of standard error for a command with no `--color`. `NO_COLOR`, `CLICOLOR_FORCE`,
/// `TERM`, and a terminal decide it.
pub(crate) fn stderr_paint_auto() -> Paint {
    Paint::resolve(ColorMode::Auto, Stream::Stderr)
}

/// `--project` and `--project-name`, for each command that reads Palette.
#[derive(Args, Clone)]
pub(crate) struct ProjectArgs {
    /// Use this project, by uid; '' is tenant scope
    #[arg(long)]
    pub(crate) project: Option<String>,
    /// The same, by project name
    #[arg(long, conflicts_with = "project")]
    pub(crate) project_name: Option<String>,
}

impl ProjectArgs {
    /// The flags, when one of them names a project.
    fn given(self) -> Option<ProjectArgs> {
        (self.project.is_some() || self.project_name.is_some()).then_some(self)
    }
}

/// `--project-a` and `--project-b`, with their names, for each command that reads two sides.
#[derive(Args)]
pub(crate) struct SideProjectArgs {
    /// Read side A, the first ref, in this project, by uid; '' is tenant scope
    #[arg(long)]
    pub(crate) project_a: Option<String>,
    /// The same, by project name
    #[arg(long, conflicts_with = "project_a")]
    pub(crate) project_name_a: Option<String>,
    /// Read side B, the second ref, in this project, by uid; '' is tenant scope
    #[arg(long)]
    pub(crate) project_b: Option<String>,
    /// The same, by project name
    #[arg(long, conflicts_with = "project_b")]
    pub(crate) project_name_b: Option<String>,
}

impl SideProjectArgs {
    /// The project of each side: the flags of the side, else `both`, the flags of `--project`.
    pub(crate) fn projects(&self, both: &ProjectArgs) -> ops::SideProjects<ProjectArgs> {
        let side = |project: &Option<String>, project_name: &Option<String>| {
            ProjectArgs {
                project: project.clone(),
                project_name: project_name.clone(),
            }
            .given()
        };
        ops::SideProjects {
            both: both.clone().given(),
            a: side(&self.project_a, &self.project_name_a),
            b: side(&self.project_b, &self.project_name_b),
        }
    }
}

/// The format that `--json` and `--format` select: `--json` has priority, and the terminal is the
/// default.
fn format_of(json: bool, format: Option<Format>) -> Format {
    if json {
        Format::Json
    } else {
        format.unwrap_or(Format::Terminal)
    }
}

impl OutputArgs {
    pub(crate) fn format(&self) -> Format {
        format_of(self.json, Some(self.format))
    }
    pub(crate) fn paint(&self) -> Paint {
        Paint::resolve(self.color.unless(self.no_color), Stream::Stdout)
    }
    /// The color of standard error, by the flags of the report: the notes, the warnings, and the
    /// error.
    pub(crate) fn stderr_paint(&self) -> Paint {
        Paint::resolve(self.color.unless(self.no_color), Stream::Stderr)
    }
    pub(crate) fn renderer(&self) -> Box<dyn render::Renderer> {
        render::renderer(self.format(), self.paint(), self.compact.compact)
    }
    pub(crate) fn progress(&self) -> Progress {
        progress(self.quiet.quiet).painted(self.stderr_paint())
    }
}

#[derive(Args)]
pub(crate) struct CompareArgs {
    /// The first side: a ref or a snapshot file
    pub(crate) a: String,
    /// The second side: a ref or a snapshot file. The two sides can be of different kinds. Beside a
    /// profile version, cluster:<cluster> holds only the profile that the version replaces, as
    /// cluster:<cluster>/<profile> does. Beside a cluster group, it holds the profiles of the group
    pub(crate) b: String,
    /// Also print the unified diffs of the values and the manifests, and print each long value
    /// whole. Mark each value that came with the new version of its pack
    #[arg(long)]
    pub(crate) full: bool,
    /// With --full: omit from the unified diffs each line that is only a comment or only blanks
    #[arg(long, requires = "full")]
    pub(crate) no_comments: bool,
    /// Ask Palette if the change repaves the cluster side. One side must be a cluster. The other
    /// side is a profile version, or the update that waits for the cluster (cluster:<c>@pending).
    /// With the pack virtual-machine-orchestrator, spectro-vm-dashboard, or
    /// vm-migration-assistant on either side, Palette can save the address that the console of
    /// that pack forwards to. The question can move that address
    #[arg(long)]
    pub(crate) repave: bool,
    /// Ask Palette if it accepts the packs of the change on the cluster side; one side must be a
    /// cluster
    #[arg(long)]
    pub(crate) validate: bool,
    #[command(flatten)]
    pub(crate) project: ProjectArgs,
    #[command(flatten)]
    pub(crate) sides: SideProjectArgs,
    #[command(flatten)]
    pub(crate) out: OutputArgs,
}

#[derive(Args)]
pub(crate) struct SnapshotArgs {
    /// What to record: a ref, or the source with --from-raw
    pub(crate) r#ref: Option<String>,
    #[command(flatten)]
    pub(crate) file: OutputFileArgs,
    #[command(flatten)]
    pub(crate) project: ProjectArgs,
    /// Also save the raw API answers in this directory
    #[arg(long)]
    pub(crate) raw_dir: Option<PathBuf>,
    /// Read the raw answers of --raw-dir, with no network
    #[arg(long, conflicts_with = "raw_dir")]
    pub(crate) from_raw: Option<PathBuf>,
    /// Read a candidate file, or a profile export of Palette, before the version is in Palette
    #[arg(long, conflicts_with_all = ["from_raw", "raw_dir", "ref"])]
    pub(crate) from_candidate: Option<PathBuf>,
    /// Ask Palette whether it takes a candidate or a profile version. Palette checks the name, the
    /// version, and the packs of a candidate, and the packs of a version as an update of itself.
    /// The last line gives the answer. A refusal exits 2 and writes no record
    #[arg(long)]
    pub(crate) validate: bool,
    #[command(flatten)]
    pub(crate) compact: CompactArgs,
    /// Record the digest of the value Palette gives each macro the content uses. It takes
    /// <name>@<version>, a profile uid, cluster:<cluster>, or clustergroup:<group>
    #[arg(long, conflicts_with_all = ["from_raw", "from_candidate"])]
    pub(crate) macros: bool,
    /// For a cluster: record the shape tier, the machine pools and the cloud part, with one more
    /// request
    #[arg(long, conflicts_with_all = ["from_raw", "from_candidate"])]
    pub(crate) shape: bool,
    /// For tag:KEY=VALUE or filter:NAME: write one record for each cluster into this directory,
    /// as <cluster name>.json
    #[arg(long, value_name = "DIR", conflicts_with_all = ["output", "raw_dir", "from_raw", "from_candidate"])]
    pub(crate) dir: Option<PathBuf>,
    /// With --dir: remove each cluster record of the directory whose cluster the query no
    /// longer selects
    #[arg(long, requires = "dir")]
    pub(crate) prune: bool,
    /// With --dir: the report format: terminal, markdown, or json
    // `requires` does not refuse a flag when an argument that conflicts with `dir` is present, so
    // the conflicts of `dir` are here too
    #[arg(
        long,
        value_enum,
        requires = "dir",
        conflicts_with_all = ["output", "raw_dir", "from_raw", "from_candidate"],
        hide_possible_values = true
    )]
    pub(crate) format: Option<Format>,
    /// With --dir: the same as --format json. Without --dir: write an error as one JSON line on
    /// standard error. A record is always JSON
    #[arg(long, conflicts_with = "format")]
    pub(crate) json: bool,
    #[command(flatten)]
    pub(crate) quiet: QuietArgs,
}

impl CompareArgs {
    /// What strata asks Palette about the cluster side.
    pub(crate) fn questions(&self) -> ops::PaletteQuestions {
        ops::PaletteQuestions {
            repave: self.repave,
            validate: self.validate,
        }
    }
}

impl SnapshotArgs {
    /// The format of the report of a set. A record is always JSON.
    pub(crate) fn format(&self) -> Format {
        format_of(self.json, self.format)
    }

    /// What the record holds beyond the content, and what strata asks Palette.
    pub(crate) fn options(&self) -> ops::SnapshotOptions {
        ops::SnapshotOptions {
            macros: self.macros,
            shape: self.shape,
            raw_dir: self.raw_dir.clone(),
            validate: self.validate,
        }
    }

    /// The arguments that choose what the command reads, with `options` for the record.
    pub(crate) fn request<'a>(
        &'a self,
        options: &'a ops::SnapshotOptions,
    ) -> ops::SnapshotRequest<'a> {
        ops::SnapshotRequest {
            reference: self.r#ref.as_deref(),
            from_raw: self.from_raw.as_deref(),
            from_candidate: self.from_candidate.as_deref(),
            dir: self.dir.as_deref(),
            prune: self.prune,
            options,
        }
    }
}

#[derive(Args)]
pub(crate) struct CandidateArgs {
    /// A profile version, by ref or by record
    pub(crate) r#ref: String,
    #[command(flatten)]
    pub(crate) file: OutputFileArgs,
    #[command(flatten)]
    pub(crate) project: ProjectArgs,
    /// Write the values and the manifests to files in this directory
    #[arg(long, requires = "output")]
    pub(crate) files_dir: Option<PathBuf>,
    #[command(flatten)]
    pub(crate) quiet: QuietArgs,
}

#[derive(Args)]
pub(crate) struct VerifyArgs {
    /// Snapshot files; quote a pattern such as 'releases/**/*.json'
    #[arg(required = true)]
    pub(crate) snapshots: Vec<String>,
    #[command(flatten)]
    pub(crate) project: ProjectArgs,
    /// One line for each record and a summary, also for one file
    #[arg(long)]
    pub(crate) summary: bool,
    /// For a record that drifted, read who changed it, and when, from the audit log of Palette
    #[arg(long)]
    pub(crate) who: bool,
    /// Accept a pack with no upstream digest: exit 0 and not 1, and still name it
    #[arg(long)]
    pub(crate) allow_no_digest: bool,
    /// Also give the unified diffs of the values and of each manifest of a drifted record, and give
    /// each long value whole. Mark each value that came with the new version of its pack
    #[arg(long)]
    pub(crate) full: bool,
    #[command(flatten)]
    pub(crate) out: OutputArgs,
}

#[derive(Args)]
pub(crate) struct SameReleaseArgs {
    /// Two or more refs, in promotion order
    #[arg(required_unless_present = "labels", num_args = 2..)]
    pub(crate) records: Vec<String>,
    /// With no refs: find each NAME@VERSION that two or more profile versions answer in the
    /// projects of the key, and compare them. Give --project-name more than one time to search
    /// only those projects
    #[arg(
        long,
        conflicts_with_all = ["records", "project", "project_a", "project_name_a", "project_b", "project_name_b"]
    )]
    pub(crate) labels: bool,
    /// Pass a pair that differs only in this way; give it more than one time for more
    #[arg(long, value_enum)]
    pub(crate) allow: Vec<Allow>,
    /// Use this project, by uid; '' is tenant scope
    #[arg(long)]
    pub(crate) project: Option<String>,
    /// The same, by project name
    #[arg(long, conflicts_with = "project")]
    pub(crate) project_name: Vec<String>,
    #[command(flatten)]
    pub(crate) sides: SideProjectArgs,
    #[command(flatten)]
    pub(crate) out: OutputArgs,
}

#[derive(Args)]
pub(crate) struct BehindArgs {
    /// Record files; quote a pattern such as 'releases/**/*.json'
    #[arg(required = true)]
    pub(crate) records: Vec<String>,
    /// The JSON of a previous run: each pin names the versions that arrived since
    #[arg(long, value_name = "FILE")]
    pub(crate) since: Option<PathBuf>,
    /// Do not compare each pin or profile version that is behind with the newest version. Do not
    /// ask Palette about the move of a pin
    #[arg(long)]
    pub(crate) no_impact: bool,
    /// Report only the pack LAYER/NAME, such as addon/cert-manager. Compare its move and ask
    /// Palette about it, and read no other pack and no profile version
    #[arg(long, value_name = "LAYER/NAME", conflicts_with = "no_impact")]
    pub(crate) pin: Option<String>,
    /// Name a pre-release as a newer version of a pin or a profile version that is not a pre-release
    #[arg(long)]
    pub(crate) pre_release: bool,
    /// Show only the pins and the profile versions that are behind, or that strata could not
    /// check. The JSON keeps each one
    #[arg(long)]
    pub(crate) behind_only: bool,
    #[command(flatten)]
    pub(crate) project: ProjectArgs,
    #[command(flatten)]
    pub(crate) out: OutputArgs,
}

#[derive(Args)]
pub(crate) struct ConsumersArgs {
    /// A profile version or an app profile version, by ref or by record
    pub(crate) r#ref: String,
    /// Read the consumer list that Palette computes, and not each cluster of the fleet. Faster,
    /// but it does not find a consumer that the list omits
    #[arg(long)]
    pub(crate) list_only: bool,
    #[command(flatten)]
    pub(crate) project: ProjectArgs,
    #[command(flatten)]
    pub(crate) out: OutputArgs,
}

#[derive(Args)]
#[command(disable_help_flag = true)]
pub(crate) struct PreflightArgs {
    /// The arguments of strata-preflight, as `strata-preflight --help` lists them
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub(crate) args: Vec<std::ffi::OsString>,
}

#[derive(Args)]
#[command(disable_help_flag = true)]
pub(crate) struct TuiArgs {
    /// The arguments of strata-tui, as `strata-tui --help` lists them
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub(crate) args: Vec<std::ffi::OsString>,
}

#[derive(Args)]
pub(crate) struct PacksArgs {
    /// The pack name, as the registry holds it
    pub(crate) name: String,
    /// Only this registry, by name or uid
    #[arg(long, value_name = "NAME")]
    pub(crate) registry: Option<String>,
    /// Keep the versions of this cloud, such as aws, and the versions of the cloud type all
    #[arg(long, value_name = "TYPE")]
    pub(crate) cloud: Option<String>,
    /// Only the version that `@latest` names in each registry, and the version Palette calls the
    /// latest when it differs
    #[arg(long)]
    pub(crate) latest: bool,
    #[command(flatten)]
    pub(crate) project: ProjectArgs,
    #[command(flatten)]
    pub(crate) out: OutputArgs,
}

#[derive(Args)]
pub(crate) struct ListArgs {
    /// What to list; with none, profiles and clusters
    #[arg(value_enum)]
    pub(crate) kinds: Vec<ListKind>,
    #[command(flatten)]
    pub(crate) project: ProjectArgs,
    /// Also read each version for its packs and their registries, its consumers, and whether it is
    /// published; read each cluster for the profiles it applies
    #[arg(long)]
    pub(crate) detail: bool,
    /// Keep the versions with a pack whose name holds TEXT; reads each version as --detail does
    #[arg(long, value_name = "TEXT")]
    pub(crate) pack: Option<String>,
    /// Keep the clusters with this label, KEY=VALUE or KEY; give it again for each label.
    /// Palette searches every project the key can read, or the project of --project
    #[arg(long, value_name = "KEY=VALUE")]
    pub(crate) tag: Vec<String>,
    /// Keep the clusters that a saved tag filter selects, by name or uid
    #[arg(long, value_name = "NAME")]
    pub(crate) filter: Option<String>,
    /// Keep the clusters whose name or uid holds TEXT; reads each cluster as --detail does
    #[arg(long, value_name = "TEXT")]
    pub(crate) cluster: Option<String>,
    #[command(flatten)]
    pub(crate) out: OutputArgs,
}

#[derive(Args)]
pub(crate) struct ReportArgs {
    /// Print a link that opens a new issue of strata with the report in its body
    #[arg(long, conflicts_with_all = ["format", "json"])]
    pub(crate) link: bool,
    /// Report each line of the log, also the lines that you marked as sent
    #[arg(long)]
    pub(crate) all: bool,
    /// Mark the lines of the report as sent, so that the next report omits them
    #[arg(long)]
    pub(crate) sent: bool,
    #[command(flatten)]
    pub(crate) out: OutputArgs,
}

/// Differences `same-release` can be told to accept.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Allow {
    /// Packs from another registry, with the same tag, version, values, and manifests
    RegistryMove,
    /// A pack with no upstream digest, whose archive the root cannot show
    NoDigest,
    /// Packs whose version alone changed, with the same values, manifests, params, images, and archive files
    Renumber,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum SchemaKind {
    Behind,
    Snapshot,
    Diff,
    VerifySummary,
    Chain,
    Consumers,
    List,
    Packs,
    Set,
    Report,
    Candidate,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use std::collections::BTreeSet;

    fn parses(args: &[&str]) -> bool {
        Cli::try_parse_from(std::iter::once(&TOOL_NAME).chain(args)).is_ok()
    }

    #[test]
    fn each_command_takes_the_flags_that_it_shares_with_the_others() {
        assert!(parses(&["snapshot", "aws-stack@1.0.0", "--compact", "-q"]));
        assert!(parses(&["candidate", "aws-stack@1.0.0", "--quiet"]));
        assert!(parses(&["verify", "r.json", "--compact", "--quiet"]));
        assert!(parses(&["verify", "r.json", "--project", ""]));
        assert!(parses(&["list", "profiles", "--project-name", "lab", "-q"]));
        assert!(!parses(&[
            "verify",
            "r.json",
            "--project",
            "p",
            "--project-name",
            "n"
        ]));
        assert!(!parses(&["list", "--project", "p", "--project-name", "n"]));
    }

    /// Each command that reads Palette, with the arguments that it needs beside a flag.
    const READS_PALETTE: [&[&str]; 9] = [
        &["behind", "r.json"],
        &["candidate", "aws-stack@1.0.0"],
        &["compare", "aws-stack@1.0.0", "aws-stack@1.1.0"],
        &["consumers", "aws-stack@1.0.0"],
        &["list"],
        &["packs", "cert-manager"],
        &["same-release", "aws-stack@1.0.0", "aws-stack@1.1.0"],
        &["snapshot", "aws-stack@1.0.0"],
        &["verify", "r.json"],
    ];

    /// The commands that read no Palette, so they take no project.
    ///
    /// `preflight` runs `strata-preflight`, which reads the project from the environment.
    /// `tests/projects.rs` keeps the same list, with `help`, which clap adds at the build.
    const READS_NO_PALETTE: [&str; 3] = ["preflight", "report", "schema"];

    #[test]
    fn each_command_that_reads_palette_takes_one_project_by_uid_or_by_name() {
        let names: BTreeSet<&str> = READS_PALETTE.iter().map(|args| args[0]).collect();
        let others: BTreeSet<String> = Cli::command()
            .get_subcommands()
            .map(|sub| sub.get_name().to_string())
            .filter(|name| !names.contains(name.as_str()))
            .collect();
        // a command that gives each argument to another binary turns off the help flag of clap.
        // An example is `tui`, which takes the project of its own flags.
        let other_binaries = Cli::command()
            .get_subcommands()
            .filter(|sub| sub.is_disable_help_flag_set())
            .map(|sub| sub.get_name().to_string())
            .collect::<Vec<_>>();
        let listed = READS_NO_PALETTE
            .map(String::from)
            .into_iter()
            .chain(other_binaries)
            .collect::<BTreeSet<_>>();
        assert_eq!(others, listed);
        for args in READS_PALETTE {
            let with = |more: &[&'static str]| [args, more].concat();
            assert!(parses(&with(&["--project", "p1"])), "{args:?}");
            assert!(parses(&with(&["--project", ""])), "{args:?}: tenant scope");
            assert!(parses(&with(&["--project-name", "dev"])), "{args:?}");
            assert!(
                !parses(&with(&["--project", "p1", "--project-name", "dev"])),
                "{args:?}: one project"
            );
        }
    }

    #[test]
    fn compare_and_same_release_take_one_project_for_each_side() {
        for command in ["compare", "same-release"] {
            let args = [command, "aws-stack@1.1.1", "aws-stack@1.1.1"];
            let with = |more: &[&'static str]| [&args[..], more].concat();
            assert!(parses(&with(&[
                "--project-name-a",
                "dev",
                "--project-name-b",
                "prod"
            ])));
            assert!(parses(&with(&["--project-a", "p1", "--project-b", ""])));
            assert!(parses(&with(&[
                "--project-name",
                "dev",
                "--project-b",
                "p2"
            ])));
            for both in [
                ["--project-a", "p1", "--project-name-a", "dev"],
                ["--project-b", "p2", "--project-name-b", "prod"],
            ] {
                assert!(!parses(&with(&both)), "{command}: one project for a side");
            }
        }
        assert!(!parses(&[
            "snapshot",
            "aws-stack@1.1.1",
            "--project-a",
            "p1"
        ]));
    }

    #[test]
    fn the_flag_of_a_side_names_its_project_and_the_other_side_keeps_project() {
        let Cmd::Compare(a) = Cli::try_parse_from([
            TOOL_NAME,
            "compare",
            "x",
            "y",
            "--project-name",
            "dev",
            "--project-name-b",
            "prod",
        ])
        .unwrap()
        .cmd
        else {
            panic!("compare")
        };
        let sides = a.sides.projects(&a.project);
        let name = |side| sides.of(side).and_then(|p| p.project_name.as_deref());
        assert_eq!(name(strata::diff::Side::A), Some("dev"));
        assert_eq!(name(strata::diff::Side::B), Some("prod"));
        assert!(sides.a.is_none(), "side A has no flag of its own");
    }

    #[test]
    fn a_flag_that_commands_share_has_one_help_text() {
        let command = Cli::command();
        for flag in [
            "project",
            "project_name",
            "project_a",
            "project_name_a",
            "project_b",
            "project_name_b",
            "compact",
            "quiet",
        ] {
            let texts: std::collections::BTreeSet<Option<String>> = command
                .get_subcommands()
                .filter_map(|sub| sub.get_arguments().find(|a| a.get_id() == flag))
                .map(|arg| arg.get_help().map(ToString::to_string))
                .collect();
            assert_eq!(texts.len(), 1, "--{flag} has {texts:?}");
        }
    }

    #[test]
    fn the_help_of_quiet_names_each_message_that_it_hides() {
        // `--quiet` also hides the note of an unknown value, the hint, and the warnings of the send
        let command = Cli::command();
        let help: Vec<String> = command
            .get_subcommands()
            .filter_map(|sub| sub.get_arguments().find(|a| a.get_id() == "quiet"))
            .map(|arg| arg.get_help().map(ToString::to_string).unwrap_or_default())
            .collect();
        assert!(!help.is_empty());
        for text in help {
            assert!(text.contains("no note of an unknown value"), "{text}");
            assert!(text.contains("no warning of the send"), "{text}");
        }
    }
}
