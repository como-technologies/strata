//! `strata consumers`: list the objects that use a profile version, or the profile versions that
//! pin a pack version and their consumers.

use std::process::ExitCode;

use strata::error::Result;
use strata::ops;
use strata::reference::Ref;

use super::args::ConsumersArgs;
use super::{connect_for, connect_in, now_utc};

pub(crate) fn cmd_consumers(a: &ConsumersArgs) -> Result<ExitCode> {
    let progress = a.out.progress();
    let reference = Ref::parse(&a.r#ref);
    let options = ops::ConsumersOptions {
        list_only: a.list_only,
    };
    // the scope of the command is the project that the ref names, else the flags
    let connect = |scope: Option<&str>| match scope {
        None => connect_for(progress, reference.project(), Some(&a.project)),
        Some(_) => connect_in(progress, Some(&a.project), scope),
    };
    let renderer = a.out.renderer();
    // a pack ref asks where the pack version runs: the profile versions that pin it
    if let Ref::Pack { .. } = reference.without_project() {
        let r = ops::pack_consumers(&reference, &options, connect, &now_utc(), &progress)?;
        print!("{}", renderer.render_pack_consumers(&r)?);
        return Ok(ExitCode::from(r.exit_code()));
    }
    let r = ops::consumers_with(&reference, &options, connect, &now_utc(), &progress)?;
    print!("{}", renderer.render_consumers(&r)?);
    Ok(ExitCode::from(r.exit_code()))
}
