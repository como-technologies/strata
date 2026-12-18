//! `strata tui`, and `strata` with no argument: the UI on a terminal, and the usage with no
//! terminal, as before the UI.
//!
//! Each test copies the binary into a folder of its own, so the test decides what is beside it: a
//! stand-in for `strata-tui`, or nothing. A test on a terminal runs `script` of util-linux, which
//! gives the binary a pseudo-terminal.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common::*;

/// The `PATH` of each run: the folders of `script` and of `sh`, and no `strata-tui`.
const PATH: &str = "/usr/bin:/bin";

/// The line of the usage that strata prints with no argument.
const USAGE: &str = "Usage: strata <COMMAND>";

/// A folder with a copy of the strata binary, and, when `tui` is some, a stand-in for
/// `strata-tui` beside it with that body.
fn beside(tui: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let strata = dir.path().join(strata::TOOL_NAME);
    copy_executable(Path::new(strata_command().get_program()), &strata);
    if let Some(body) = tui {
        executable(&dir.path().join(strata::TUI_BINARY), body);
    }
    (dir, strata)
}

/// A stand-in for `strata-tui` that prints its arguments, one on each line, and exits 3.
const ECHO_TUI: &str = "#!/bin/sh\necho \"the UI runs with $# arguments\"\nfor a in \"$@\"; do echo \"$a\"; done\nexit 3\n";

/// `strata` at `bin` with `args`, as a command with no report and the `PATH` of the tests.
fn strata_at(bin: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(bin);
    without_report(&mut command).env("PATH", PATH).args(args);
    command
}

/// Run `strata` at `bin` with no argument on a pseudo-terminal, and give its exit code and what
/// the terminal showed. `NO_COLOR` keeps the usage as plain text: on a terminal, clap colors it
/// when `CI` is set, as on a runner of CI.
#[cfg(target_os = "linux")]
fn on_a_terminal(bin: &Path) -> Run {
    let mut command = Command::new("script");
    without_report(&mut command)
        .env("PATH", PATH)
        .env("NO_COLOR", "1")
        .args(["-q", "-e", "-c"])
        .arg(bin)
        .arg("/dev/null");
    Run::of(&mut command)
}

#[test]
fn strata_with_no_argument_and_no_terminal_prints_the_usage_and_exits_2_and_runs_no_ui() {
    let (_dir, bin) = beside(Some(ECHO_TUI));
    // standard input and standard output are pipes, as in a script or a pipeline
    let run = Run::of(&mut strata_at(&bin, &[]));
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(run.err.contains(USAGE), "{}", run.err);
    assert!(
        run.out.is_empty(),
        "the usage goes to standard error: {}",
        run.out
    );
    assert!(!run.err.contains("the UI runs"), "no UI runs: {}", run.err);
}

#[cfg(target_os = "linux")]
#[test]
fn strata_with_no_argument_on_a_terminal_runs_strata_tui_beside_it_with_no_argument() {
    let (_dir, bin) = beside(Some(ECHO_TUI));
    let run = on_a_terminal(&bin);
    assert_eq!(run.code, 3, "the exit code of strata-tui: {}", run.out);
    assert!(
        run.out.contains("the UI runs with 0 arguments"),
        "{}",
        run.out
    );
    assert!(!run.out.contains(USAGE), "{}", run.out);
}

#[cfg(target_os = "linux")]
#[test]
fn strata_with_no_argument_on_a_terminal_and_no_strata_tui_prints_the_usage_and_how_to_install_it()
{
    let (_dir, bin) = beside(None);
    let run = on_a_terminal(&bin);
    assert_eq!(run.code, 2, "{}", run.out);
    assert!(run.out.contains(USAGE), "{}", run.out);
    let install = run
        .out
        .lines()
        .filter(|l| l.contains("install.html"))
        .collect::<Vec<_>>();
    assert_eq!(
        install.len(),
        1,
        "one line says how to install it: {}",
        run.out
    );
    assert!(
        install[0].contains(&format!("cannot run {}", strata::TUI_BINARY)),
        "{}",
        install[0]
    );
}

#[test]
fn strata_tui_gives_each_argument_to_strata_tui_and_its_exit_code() {
    let (_dir, bin) = beside(Some(ECHO_TUI));
    let run = Run::of(&mut strata_at(
        &bin,
        &["tui", "--print", ":records", "--help"],
    ));
    assert_eq!(run.code, 3, "{}", run.err);
    assert_eq!(
        run.out, "the UI runs with 3 arguments\n--print\n:records\n--help\n",
        "--help goes through, as with strata preflight"
    );
}

#[test]
fn strata_tui_with_no_strata_tui_says_where_to_install_it_and_exits_2() {
    let (_dir, bin) = beside(None);
    let run = Run::of(&mut strata_at(&bin, &["tui"]));
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(
        run.err
            .contains(&format!("cannot run {}", strata::TUI_BINARY))
            && run.err.contains("beside strata"),
        "{}",
        run.err
    );
}
