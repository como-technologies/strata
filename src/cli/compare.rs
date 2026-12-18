//! `strata compare`: compare two profile versions, records, or other objects.

use std::process::ExitCode;

use strata::diff::{Full, Side};
use strata::error::Result;
use strata::ops;
use strata::reference::Ref;

use super::args::CompareArgs;
use super::{connect_for, connect_in, exit_for, now_utc};

pub(crate) fn cmd_compare(a: &CompareArgs) -> Result<ExitCode> {
    let progress = a.out.progress();
    let now = now_utc();
    let (ra, rb) = (Ref::parse(&a.a), Ref::parse(&a.b));
    a.questions().check(&ra, &rb)?;
    let sides = a.sides.projects(&a.project);
    let named = |side| match side {
        Side::A => ra.project(),
        Side::B => rb.project(),
    };
    let connect_side = |side| connect_for(progress, named(side), sides.of(side));
    let (sa, sb) = ops::snapshot_pair(&ra, &rb, connect_side, &now, &progress)?;
    let mut d = ops::compare(&sa, &sb, &now);
    ops::read_version_defaults(&mut d, &ra, &rb, connect_side, &progress)?;
    if a.repave || a.validate {
        // the cluster side names its project; the questions go to that project, and to the
        // project of the side for a record that names none
        let (project, scope) = [(Side::A, &sa), (Side::B, &sb)]
            .into_iter()
            .find(|(_, s)| s.source.cluster.is_some())
            .map_or((sides.both.as_ref(), None), |(side, s)| {
                (sides.of(side), ops::scope_of(&s.source.project_uid))
            });
        let palette = connect_in(progress, project, scope)?;
        if a.repave {
            d.palette_repave = Some(ops::palette_repave(
                &palette,
                &sa,
                &sb,
                d.summary.max_impact,
            )?);
        }
        if a.validate {
            d.palette_validation = Some(ops::palette_validation(&palette, &sa, &sb)?);
            d.update_checks = ops::update_checks(&sa, &sb)?;
        }
    }
    let full = Full::of_flags(a.full, a.no_comments);
    print!("{}", a.out.renderer().render(&d, &sa, &sb, full)?);
    Ok(exit_for(d.nothing_differs()))
}
