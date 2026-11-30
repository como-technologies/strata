//! `same-release --labels`: each label `<name>@<version>` that two or more profile versions
//! answer in the projects that the key can see, and whether its versions are one release.
//!
//! Palette lists each version with its scope, and a project lists the versions of the tenant
//! beside its own. Palette does not compare the content of two versions. So strata reads the
//! listing of each project, as `list profiles` does, and compares the roots, as `same-release`
//! does.

use std::collections::BTreeMap;
use std::convert::Infallible;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::archives::{ArchiveCheck, Downloads};
use super::{Chain, PairStatus, SameReleaseOptions, build_pair, chain};
use crate::api::{Palette, PaletteApi, uid_of_project_named};
use crate::error::{ErrorDocument, Identifier, Result};
use crate::model::scope::ProfileScope;
use crate::ops::list::profiles::scoped_profiles;
use crate::ops::list::{ListedProfile, ListedProject, ProjectListings, TENANT_SCOPE};
use crate::ops::{SnapshotOptions, UnreadProject, snapshot_for};
use crate::reference::Ref;
use crate::snapshot::{Pack, Snapshot};
use crate::term::progress::Progress;

/// What `same-release --labels` searches, and what it accepts beside equal roots.
#[derive(Debug, Clone, Default)]
pub struct LabelOptions {
    /// The names of the projects to search, from `--project-name`. Empty searches each project
    /// that the key can see.
    pub projects: Vec<String>,
    /// What counts as the same release, as for two refs: the policy, and each value of `--allow`.
    pub release: SameReleaseOptions,
}

/// One profile version of a label.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LabelVersion {
    /// Profile uid.
    pub uid: String,
    /// The scope of the version, from the profile search. Absent when Palette has no profile
    /// search.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ProfileScope>,
    /// The project of a version of a project. Absent for a version of the tenant or of the
    /// system, which each project lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<ListedProject>,
    /// The root of the version: one sha256 digest of its content. Empty when strata could not
    /// read the version.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub root: String,
    /// The outcome of the compare with the first version of the label that strata read. Absent
    /// for that version, and for a version that strata could not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<PairStatus>,
    /// Why the version is not the same release as the first version, as `pairs[].reasons` gives
    /// it for two refs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
    /// Why strata could not read the version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<ErrorDocument>")]
    pub error: Option<Value>,
}

impl LabelVersion {
    /// True when the compare with the first version fails under the options.
    pub fn differs(&self) -> bool {
        self.status.is_some_and(|s| !s.passed())
    }
}

/// A label `<name>@<version>` that two or more profile versions answer.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    /// `<name>@<version>`.
    pub label: String,
    /// True when strata read each version, and each one is the same release as the first.
    pub same: bool,
    /// Each version: a version of the tenant or of the system first, then by project name, then
    /// by uid. The first version that strata read is the one that each other version is compared
    /// with.
    pub versions: Vec<LabelVersion>,
}

/// A version of a label as the listings give it, before strata reads it.
struct Found {
    /// The version, with no root yet.
    version: LabelVersion,
    /// The project that strata reads the version in: the first project that lists it.
    read_in: String,
}

/// Find each label `<name>@<version>` that two or more profile versions answer in the projects
/// that the key can see, and compare the versions of each label. `generated_at` is the time of
/// the report, in RFC 3339.
///
/// Strata reads the project listing of the tenant through `connect(Some(TENANT_SCOPE))`. In each
/// project, it reads the profile versions with their scope, as `list profiles` does. A version
/// of the tenant that each project lists is one version. Strata then records each version of a
/// label with two or more versions in the first project that lists it, as `snapshot` does. It
/// compares each version with the first one, as `same-release` compares two refs.
///
/// A project or a version that strata cannot read stays in the document with its error, and
/// [`Chain::exit_code`] is then 2.
///
/// # Errors
///
/// An error of `connect`, such as `missing-credential`. An error of the project listing of the
/// tenant. [`crate::Error::ProjectNotFound`] for a name of `options.projects` that no project has.
/// An error of a download, as [`super::same_release_with`] gives it with `--allow renumber`.
pub fn same_release_labels<A, F>(
    options: &LabelOptions,
    mut connect: F,
    generated_at: &str,
    progress: &Progress,
) -> Result<Chain>
where
    A: PaletteApi,
    F: FnMut(Option<&str>) -> Result<Palette<A>>,
{
    let tenant = connect(Some(TENANT_SCOPE))?;
    progress.note("listing projects");
    let projects = searched(ProjectListings::default().of(&tenant)?, &options.projects)?;
    let mut labels: BTreeMap<String, BTreeMap<String, Found>> = BTreeMap::new();
    let mut unread = Vec::new();
    for project in &projects {
        progress.note(&format!("listing the profiles of project {}", project.name));
        match connect(Some(&project.uid)).and_then(|p| scoped_profiles(&p, progress)) {
            Ok(profiles) => add_versions(&mut labels, project, profiles),
            Err(e) if e.is_failed_read() => unread.push(UnreadProject::of(project, &e)),
            Err(e) => return Err(e),
        }
    }
    let mut read = Vec::new();
    for (label, found) in labels.into_iter().filter(|(_, f)| f.len() > 1) {
        let mut found: Vec<Found> = found.into_values().collect();
        found.sort_by_key(|f| {
            let v = &f.version;
            let shared = v.scope.is_some_and(ProfileScope::is_shared);
            (
                !shared,
                v.project.as_ref().map(|p| p.name.clone()),
                v.uid.clone(),
            )
        });
        let records = record_each(found, &mut connect, generated_at, progress)?;
        read.push((label, records));
    }
    let mut downloads = Downloads::new(connect, progress);
    let labels = read
        .into_iter()
        .map(|(label, records)| {
            compare_each(
                label,
                records,
                options.release,
                generated_at,
                &mut |a, b| downloads.check(a, b),
            )
        })
        .collect::<Result<Vec<Label>>>()?;
    Ok(labels_document(
        labels,
        projects,
        unread,
        options.release,
        generated_at,
    ))
}

/// The projects of `listed` that `names` names, in the order of `listed`, or each project of
/// `listed` when `names` is empty.
///
/// # Errors
///
/// [`crate::Error::ProjectNotFound`] for a name that no project of `listed` has.
fn searched(listed: &[ListedProject], names: &[String]) -> Result<Vec<ListedProject>> {
    let entries: Vec<(String, String)> = listed
        .iter()
        .map(|p| (p.name.clone(), p.uid.clone()))
        .collect();
    for name in names {
        uid_of_project_named(&entries, name, Identifier::Name)?;
    }
    Ok(listed
        .iter()
        .filter(|p| names.is_empty() || names.contains(&p.name))
        .cloned()
        .collect())
}

/// Add each version of `profiles`, the listing of `project`, to the versions of its label in
/// `labels`. A version that an earlier project listed, such as a version of the tenant, stays
/// one version.
fn add_versions(
    labels: &mut BTreeMap<String, BTreeMap<String, Found>>,
    project: &ListedProject,
    profiles: Vec<ListedProfile>,
) {
    for p in profiles {
        let shared = p.scope.is_some_and(ProfileScope::is_shared);
        labels
            .entry(p.reference)
            .or_default()
            .entry(p.uid.clone())
            .or_insert_with(|| Found {
                version: LabelVersion {
                    uid: p.uid,
                    scope: p.scope,
                    project: (!shared).then(|| project.clone()),
                    root: String::new(),
                    status: None,
                    reasons: Vec::new(),
                    error: None,
                },
                read_in: project.uid.clone(),
            });
    }
}

/// Record each version of `found`, through `connect`, in the project that lists it. A version
/// that strata cannot read keeps its error, and has no record.
///
/// # Errors
///
/// An error that is no failed read, such as an error of `connect`.
fn record_each<A, F>(
    found: Vec<Found>,
    connect: &mut F,
    generated_at: &str,
    progress: &Progress,
) -> Result<Vec<(LabelVersion, Option<Snapshot>)>>
where
    A: PaletteApi,
    F: FnMut(Option<&str>) -> Result<Palette<A>>,
{
    let mut records = Vec::with_capacity(found.len());
    for Found {
        mut version,
        read_in,
    } in found
    {
        let reference = Ref::Uid(version.uid.clone());
        let options = SnapshotOptions::default();
        let client = || connect(Some(read_in.as_str()));
        match snapshot_for(&reference, &options, client, generated_at, progress) {
            Ok(snap) => {
                version.root.clone_from(&snap.root);
                records.push((version, Some(snap)));
            }
            Err(e) if e.is_failed_read() => {
                version.error = Some(e.to_json());
                records.push((version, None));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(records)
}

/// The label `label` with each version of `records`. Each version that strata read is compared
/// with the first one, under `options`. `check` compares the archives of a renumber.
///
/// # Errors
///
/// An error of `check`.
fn compare_each<E>(
    label: String,
    records: Vec<(LabelVersion, Option<Snapshot>)>,
    options: SameReleaseOptions,
    generated_at: &str,
    check: &mut super::CheckArchives<'_, E>,
) -> std::result::Result<Label, E> {
    let mut first: Option<(String, Snapshot)> = None;
    let mut versions = Vec::with_capacity(records.len());
    let mut all_read = true;
    for (mut version, snap) in records {
        match (snap, &first) {
            (None, _) => all_read = false,
            (Some(snap), None) => first = Some((version.uid.clone(), snap)),
            (Some(snap), Some(base)) => {
                let pair = build_pair(
                    base,
                    &(version.uid.clone(), snap),
                    options,
                    generated_at,
                    check,
                )?;
                version.status = Some(pair.status);
                version.reasons = pair.reasons;
            }
        }
        versions.push(version);
    }
    Ok(Label {
        same: all_read && !versions.iter().any(LabelVersion::differs),
        label,
        versions,
    })
}

/// The document of `same-release --labels`: `labels`, the projects that strata searched in
/// `projects`, and those of `unread`. The summary counts the compares of the versions.
fn labels_document(
    labels: Vec<Label>,
    projects: Vec<ListedProject>,
    unread: Vec<UnreadProject>,
    options: SameReleaseOptions,
    generated_at: &str,
) -> Chain {
    // no record, so no pair and no archive to compare
    let mut none = |_: (&Snapshot, &Pack), _: (&Snapshot, &Pack)| {
        Ok::<_, Infallible>(ArchiveCheck::NotCompared)
    };
    let mut c = match chain(&[], options, generated_at, &mut none) {
        Ok(chain) => chain,
        Err(never) => match never {},
    };
    let compared = labels
        .iter()
        .flat_map(|l| &l.versions)
        .filter(|v| v.status.is_some());
    c.summary.pairs = compared.clone().count();
    c.summary.failed = compared.filter(|v| v.differs()).count();
    c.summary.passed = c.summary.pairs - c.summary.failed;
    c.same = unread.is_empty() && labels.iter().all(|l| l.same);
    c.labels = Some(labels);
    c.projects = projects;
    c.unread = unread;
    c
}
