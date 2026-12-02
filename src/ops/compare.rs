//! The two sides of `compare`, each read as `snapshot` reads it, and the comparison of two records.

use crate::api::{Palette, PaletteApi};
use crate::diff::{self, Diff, Side};
use crate::error::Result;
use crate::model::update::UpdateChecks;
use crate::reference::Ref;
use crate::snapshot::{AppliedProfile, Snapshot, Source, SubjectKind};
use crate::term::progress::Progress;

use super::holder::{HolderReads, holder_snapshot};
use super::in_project;
use super::snapshot::{SnapshotOptions, read_live, snapshot_for};

/// The two sides of a comparison, each as [`snapshot_for`] reads it.
///
/// A cluster ref that selects no profile holds only the profiles that the other side asks about.
/// Beside a cluster group, it holds the profiles that the group pins. Beside one version of a
/// cluster profile, it holds the profile that the version replaces, as
/// [`validate_body`](super::validate_body) does. That is the profile with the uid of the version,
/// else with its name. Else, for a version that builds a cluster, it is the profile that builds
/// the cluster.
///
/// The question is whether the cluster runs the pin or the version, and not what else it runs. So
/// the function reads the other side first. Two clusters stay whole. `connect` gives the
/// [`Palette`] of a [`Side`], for each side that a request answers, so each side can read its own
/// project. `fetched_at` is the time of the read, in RFC 3339.
///
/// # Errors
///
/// The errors of [`snapshot_for`] for the first side that fails.
pub fn snapshot_pair<A, F>(
    a: &Ref,
    b: &Ref,
    mut connect: F,
    fetched_at: &str,
    progress: &Progress,
) -> Result<(Snapshot, Snapshot)>
where
    A: PaletteApi,
    F: FnMut(Side) -> Result<Palette<A>>,
{
    let open = |r: &Ref| matches!(r.without_project(), Ref::Cluster { profile: None, .. });
    let content = SnapshotOptions::default();
    if open(a) && !open(b) {
        let sb = snapshot_for(b, &content, || connect(Side::B), fetched_at, progress)?;
        let sa = side_beside(a, &sb, || connect(Side::A), fetched_at, progress)?;
        Ok((sa, sb))
    } else {
        let sa = snapshot_for(a, &content, || connect(Side::A), fetched_at, progress)?;
        let sb = side_beside(b, &sa, || connect(Side::B), fetched_at, progress)?;
        Ok((sa, sb))
    }
}

/// The record of `r`, one side of a comparison, beside `other`, the record of the other side: see
/// [`snapshot_pair`].
///
/// A ref in a project goes whole to [`snapshot_for`], so the error of a read names the ref as the
/// person wrote it.
fn side_beside<A, F>(
    r: &Ref,
    other: &Snapshot,
    connect: F,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot>
where
    A: PaletteApi,
    F: FnOnce() -> Result<Palette<A>>,
{
    match r.without_project() {
        Ref::Cluster {
            uid,
            profile: None,
            pending,
        } if other.source.is_profile_version() => in_project::read(r, |_| {
            read_live(connect, None, &mut None, |palette| {
                cluster_beside(palette, uid, *pending, &other.source, fetched_at, progress)
            })
        }),
        _ => snapshot_for(
            &narrowed(r, other),
            &SnapshotOptions::default(),
            connect,
            fetched_at,
            progress,
        ),
    }
}

/// The record of the cluster `uid` beside the profile version `target`. It holds only the profile
/// that `target` replaces, and it names the ref as `cluster:<uid>/<profile>`.
///
/// The cluster document shows the profile, so the selection comes after the read. A cluster that
/// runs no profile that `target` replaces stays whole, because the move adds `target`. With
/// `pending`, the record holds the update that waits for the cluster.
fn cluster_beside<A: PaletteApi>(
    palette: &Palette<A>,
    uid: &str,
    pending: bool,
    target: &Source,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot> {
    let raw = palette.fetch_subject(SubjectKind::Cluster, uid, progress)?;
    let running = AppliedProfile::of_cluster(&raw.cluster);
    let profile = AppliedProfile::replaced_by(&running, target).map(|p| p.name.clone());
    let reference = Ref::Cluster {
        uid: uid.to_string(),
        profile: profile.clone(),
        pending,
    };
    let reads = HolderReads {
        profile: profile.as_deref(),
        pending,
        ..HolderReads::default()
    };
    holder_snapshot(
        palette,
        SubjectKind::Cluster,
        raw,
        uid,
        &reads,
        &reference.to_string(),
        fetched_at,
    )
}

/// `cluster:<uid>` narrowed to the profiles that `other` pins, when `other` is a cluster group. A
/// ref in a project keeps its project.
fn narrowed(r: &Ref, other: &Snapshot) -> Ref {
    match (r, other.source.cluster.as_ref()) {
        (Ref::InProject { reference, .. }, _) => r.with_project_of(narrowed(reference, other)),
        (
            Ref::Cluster {
                uid,
                profile: None,
                pending,
            },
            Some(c),
        ) if c.kind == SubjectKind::ClusterGroup && !c.profiles.is_empty() => Ref::Cluster {
            uid: uid.clone(),
            profile: Some(
                c.profiles
                    .iter()
                    .map(|p| p.uid.as_str())
                    .collect::<Vec<_>>()
                    .join("+"),
            ),
            pending: *pending,
        },
        _ => r.clone(),
    }
}

/// Compare two snapshots.
///
/// `a` is the base side and `b` is the candidate side: the diff reads a move from `a` to `b`.
/// `generated_at` is the time of the diff, in RFC 3339. The comparison reads nothing from Palette.
///
/// When `a` and `b` are two versions of one profile, the diff also holds the checks of the move
/// in [`Diff::update_checks`]. They are the required variables that `b` adds, and the skip of a
/// minor version of Kubernetes. Two versions of one profile have one name and two versions, and
/// each side names its uid.
///
/// # Examples
///
/// Two records of one profile version have one root, so the diff says that nothing changed:
///
/// ```
/// # use serde_json::json;
/// use strata::api::{MemoryApi, Palette};
/// use strata::ops::{self, SnapshotOptions};
/// use strata::reference::Ref;
/// use strata::term::progress::Progress;
///
/// # let uid = "64f0000000000000000000a1";
/// # let pack = json!({
/// #     "name": "cert-manager", "layer": "addon", "type": "spectro", "tag": "1.21.1",
/// #     "version": "1.21.1", "packUid": "p1", "registryUid": "r1", "digest": "sha256:0123",
/// #     "values": "installCRDs: true",
/// # });
/// # let api = MemoryApi::new()
/// #     .with(
/// #         format!("/v1/clusterprofiles/{uid}"),
/// #         json!({
/// #             "metadata": {"uid": uid, "name": "demo"},
/// #             "spec": {"version": "1.0.0", "published": {
/// #                 "cloudType": "aws", "type": "add-on", "packs": [pack],
/// #             }},
/// #         }),
/// #     )
/// #     .with(
/// #         format!("/v1/clusterprofiles/{uid}/packs/manifests"),
/// #         json!({"spec": {"packs": []}}),
/// #     )
/// #     .with(format!("/v1/clusterprofiles/{uid}/variables"), json!({"variables": []}));
/// # let record = |at: &str| {
/// #     ops::snapshot_for(
/// #         &Ref::Uid(uid.to_string()),
/// #         &SnapshotOptions::default(),
/// #         || Ok(Palette::new(api.clone())),
/// #         at,
/// #         &Progress::silent(),
/// #     )
/// # };
/// let (a, b) = (record("2026-09-16T00:00:00Z")?, record("2026-09-17T00:00:00Z")?);
/// let diff = ops::compare(&a, &b, "2026-09-17T00:00:00Z");
/// assert!(diff.same, "the roots are equal");
/// # Ok::<(), strata::Error>(())
/// ```
pub fn compare(a: &Snapshot, b: &Snapshot, generated_at: &str) -> Diff {
    let mut d = diff::compute(a, b, generated_at, None);
    d.update_checks = UpdateChecks::of_versions(a, b);
    d
}
