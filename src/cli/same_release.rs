//! `strata same-release`: make sure that two or more records are one release, or find each
//! label with two contents.

use std::process::ExitCode;

use strata::error::Result;
use strata::ops;
use strata::ops::{Chain, LabelOptions, Policy, SameReleaseOptions};
use strata::reference::Ref;
use strata::term::progress::Progress;

use super::args::{Allow, ProjectArgs, SameReleaseArgs};
use super::{connect_for, connect_in, now_utc};

pub(crate) fn cmd_same_release(a: &SameReleaseArgs) -> Result<ExitCode> {
    let progress = a.out.progress();
    let now = now_utc();
    let options = SameReleaseOptions {
        policy: if a.allow.contains(&Allow::RegistryMove) {
            Policy::RegistryMove
        } else {
            Policy::Exact
        },
        allow_no_digest: a.allow.contains(&Allow::NoDigest),
        allow_renumber: a.allow.contains(&Allow::Renumber),
    };
    let c = if a.labels {
        let labels = LabelOptions {
            projects: a.project_name.clone(),
            release: options,
        };
        ops::same_release_labels(
            &labels,
            |scope| connect_in(progress, None, scope),
            &now,
            &progress,
        )?
    } else {
        of_refs(a, options, &now, progress)?
    };
    print!("{}", a.out.renderer().render_chain(&c)?);
    Ok(ExitCode::from(c.exit_code()))
}

/// The chain of the refs of `a`, under `options`. `now` is the time of the report.
fn of_refs(
    a: &SameReleaseArgs,
    options: SameReleaseOptions,
    now: &str,
    progress: Progress,
) -> Result<Chain> {
    let project = ProjectArgs {
        project: a.project.clone(),
        project_name: ops::one_project_name(&a.project_name)?.map(str::to_string),
    };
    let sides = a.sides.projects(&project);
    sides.check(a.records.len())?;
    let mut records = Vec::with_capacity(a.records.len());
    let content = ops::SnapshotOptions::default();
    for (index, r) in a.records.iter().enumerate() {
        let reference = Ref::parse(r);
        let snap = ops::snapshot_for(
            &reference,
            &content,
            || connect_for(progress, reference.project(), sides.of_ref(index)),
            now,
            &progress,
        )?;
        records.push((r.clone(), snap));
    }
    ops::same_release_with(
        &records,
        options,
        |scope| connect_in(progress, Some(&project), scope),
        now,
        &progress,
    )
}
