//! `strata preflight`: the run of the `strata-preflight` binary.

use std::process::ExitCode;

use strata::error::Result;

use super::args::PreflightArgs;
use super::beside::{not_run, run_beside};

/// The binary that `strata preflight` runs.
const PREFLIGHT_BIN: &str = "strata-preflight";

/// `strata preflight ...` runs the `strata-preflight` binary with the same arguments: the one
/// beside this binary first, then the one on the PATH. Its exit status is the exit status.
pub(crate) fn cmd_preflight(a: &PreflightArgs) -> Result<ExitCode> {
    run_beside(PREFLIGHT_BIN, &a.args).map_err(|e| not_run(PREFLIGHT_BIN, &e))
}
