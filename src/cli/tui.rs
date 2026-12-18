//! `strata tui`, and `strata` with no argument on a terminal: the run of the `strata-tui` binary.

use std::io::IsTerminal;
use std::process::ExitCode;

use clap::Args;
use strata::error::Result;
use strata::{BOOK_URL, TUI_BINARY};

use super::beside::{not_run, run_beside};

/// `strata tui ...` runs the `strata-tui` binary with the same arguments, as `strata preflight`
/// runs `strata-preflight`.
pub(crate) fn cmd_tui(a: &TuiArgs) -> Result<ExitCode> {
    run_beside(TUI_BINARY, &a.args).map_err(|e| not_run(TUI_BINARY, &e))
}

/// `strata` with no argument. When standard input and standard output are terminals, it runs
/// `strata-tui` with no argument, and gives its exit code.
///
/// `None` when one of the two is no terminal. Then `strata` prints the usage and exits 2, as it
/// did before the UI. So a script or a pipeline sees no change. When `strata-tui` does not run,
/// it prints the usage of `cmd` and one line that says how to install the UI. It gives exit 2.
pub(crate) fn no_argument(cmd: &mut clap::Command) -> Option<ExitCode> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return None;
    }
    let e = match run_beside(TUI_BINARY, &[]) {
        Ok(code) => return Some(code),
        Err(e) => e,
    };
    // the usage that strata prints with no argument, as an error of clap on standard error
    if let Err(usage) = cmd.try_get_matches_from_mut([cmd.get_name().to_string()]) {
        // a print that fails has no other place to go, and the line below still says what to do
        let _ = usage.print();
    }
    eprintln!(
        "strata: no UI: cannot run {TUI_BINARY} ({e}). Install it beside strata: {BOOK_URL}install.html"
    );
    Some(ExitCode::from(2))
}

#[derive(Args)]
#[command(disable_help_flag = true)]
pub(crate) struct TuiArgs {
    /// The arguments of strata-tui, as `strata-tui --help` lists them
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub(crate) args: Vec<std::ffi::OsString>,
}
