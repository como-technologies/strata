//! The run of a binary that a release ships beside strata: `strata preflight` and `strata tui`
//! run one.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use strata::error::Error;

/// Run the binary `name` with `args`: the one beside this binary first, then the one on the PATH.
/// Its exit status is the exit status.
///
/// Each binary is a package of its own, so the strata crate stays free of its dependencies. A
/// release ships the binaries side by side.
pub(crate) fn run_beside(name: &str, args: &[OsString]) -> std::io::Result<ExitCode> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)))
        .filter(|p| p.is_file());
    let program = beside.unwrap_or_else(|| PathBuf::from(name));
    let status = std::process::Command::new(&program).args(args).status()?;
    Ok(match status.code() {
        Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(2)),
        None => ExitCode::from(2),
    })
}

/// The error of a binary `name` that strata could not run, with `e`, the error of the start.
pub(crate) fn not_run(name: &str, e: &std::io::Error) -> Error {
    Error::Usage {
        message: format!(
            "cannot run {name} ({e}): install it beside strata, or on the PATH; the installer of \
             a release puts each binary in one directory"
        ),
    }
}
