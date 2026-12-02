//! The record of a holder: a cluster, an edge host, or a cluster group. `snapshot`, `compare`, and
//! `verify` make the record of a holder here, so the records have the same parts in the root.

use std::path::Path;

use crate::api::{Palette, PaletteApi, RawCluster};
use crate::error::Result;
use crate::json::{first_nonempty, str_at, text};
use crate::snapshot::{GroupMember, Snapshot, SubjectKind};
use crate::term::progress::Progress;

use super::list::project_uid_of;
use super::snapshot::SnapshotOptions;

/// What the record of a cluster, an edge host, or a cluster group reads beyond its release.
///
/// The default reads nothing more: the profiles that the holder runs, or pins, as they are.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct HolderReads<'a> {
    /// The profiles to record, as the `profile` of
    /// [`Ref::Cluster`](crate::reference::Ref::Cluster). `None` records them all.
    pub(super) profile: Option<&'a str>,
    /// Record what the holder runs after it accepts the update that waits.
    pub(super) pending: bool,
    /// Record the digest of the value that Palette gives each macro that the content uses.
    pub(super) macros: bool,
    /// Record the shape tier of a cluster, with one more request.
    pub(super) shape: bool,
    /// Record the virtual clusters of a cluster group, with one more request. `verify` reads none:
    /// the record keeps them outside the root, and no verdict shows them.
    pub(super) members: bool,
    /// Save the raw answers of Palette in this directory.
    pub(super) raw_dir: Option<&'a Path>,
}

impl<'a> HolderReads<'a> {
    /// What a record reads of the profiles `profile` of a holder, as `profile` of
    /// [`Ref::EdgeHost`](crate::reference::Ref::EdgeHost), and nothing more.
    fn of_profile(profile: Option<&'a str>) -> Self {
        HolderReads {
            profile,
            ..HolderReads::default()
        }
    }

    /// What `snapshot` reads of a cluster: the `profile` and the `pending` update of its ref, and
    /// what `options` ask for.
    pub(super) fn cluster(
        profile: Option<&'a str>,
        pending: bool,
        options: &'a SnapshotOptions,
    ) -> Self {
        HolderReads {
            profile,
            pending,
            macros: options.macros,
            shape: options.shape,
            members: false,
            raw_dir: options.raw_dir.as_deref(),
        }
    }
}

/// The record of a holder, from its raw documents `raw`, with what `reads` adds.
///
/// A holder is a cluster, an edge host, or a cluster group, and `kind` tells which. `raw` comes
/// from [`Palette::fetch_subject`], or from [`Palette::subject_raw`] when the caller read the
/// document already. `uid` is the holder as the caller names it. The document gives the uid when
/// it has one. `snapshot` and `verify` both make their record here, so the two records have the
/// same parts in the root. The record of a cluster group holds its virtual clusters, outside the
/// root, only when `reads.members` is true.
pub(super) fn holder_snapshot<A: PaletteApi>(
    palette: &Palette<A>,
    kind: SubjectKind,
    mut raw: RawCluster,
    uid: &str,
    reads: &HolderReads<'_>,
    reference: &str,
    fetched_at: &str,
) -> Result<Snapshot> {
    if reads.pending {
        raw = palette.with_pending(raw)?;
    }
    // the ref can name the holder by name, and the document gives its uid
    let uid = first_nonempty(&[str_at(&raw.cluster, "/metadata/uid"), uid]);
    if reads.macros {
        raw.resolved_values = Some(palette.resolved_values(kind, &uid)?);
    }
    if reads.shape {
        raw.cloud_config = Some(palette.cloud_config(&raw.cluster)?);
    }
    if let Some(dir) = reads.raw_dir {
        raw.save_dir(dir, fetched_at)?;
    }
    let snap = Snapshot::from_cluster(&raw, reads.profile, reference, fetched_at)?;
    let mut snap = if reads.pending {
        snap.mark_pending()
    } else {
        snap
    }
    .with_kind(kind);
    if reads.members
        && let Some(c) = snap.source.cluster.as_mut()
    {
        c.members = palette
            .cluster_group_members(&uid)?
            .iter()
            .map(|m| GroupMember {
                uid: text(m, "/metadata/uid"),
                name: text(m, "/metadata/name"),
                project_uid: project_uid_of(m),
            })
            .collect();
    }
    Ok(snap)
}

/// A record of a cluster group: the profiles that it pins, and its virtual clusters. With
/// `macros`, also the digest of the value Palette gives each macro that the pins use, for the
/// group.
///
/// `group` is the uid or the name of the cluster group. `reference` is the text of the ref that
/// the record names as its source, and `fetched_at` is the time of the read, in RFC 3339.
///
/// # Errors
///
/// An error of a request, such as a 404 for a group that Palette does not have.
pub fn cluster_group_snapshot<A: PaletteApi>(
    palette: &Palette<A>,
    group: &str,
    macros: bool,
    reference: &str,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot> {
    let reads = HolderReads {
        macros,
        members: true,
        ..HolderReads::default()
    };
    held_snapshot(
        palette,
        SubjectKind::ClusterGroup,
        group,
        &reads,
        reference,
        fetched_at,
        progress,
    )
}

/// A record of the cluster `uid`, from the document that Palette gives for it, with what `reads`
/// ask for.
pub(super) fn cluster_snapshot<A: PaletteApi>(
    palette: &Palette<A>,
    uid: &str,
    reads: &HolderReads<'_>,
    reference: &str,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot> {
    held_snapshot(
        palette,
        SubjectKind::Cluster,
        uid,
        reads,
        reference,
        fetched_at,
        progress,
    )
}

/// A record of the edge host `uid`, from the document that Palette gives for it. It holds the
/// profiles `profile`, as the `profile` of [`Ref::EdgeHost`](crate::reference::Ref::EdgeHost).
pub(super) fn edge_host_snapshot<A: PaletteApi>(
    palette: &Palette<A>,
    uid: &str,
    profile: Option<&str>,
    reference: &str,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot> {
    let reads = HolderReads::of_profile(profile);
    held_snapshot(
        palette,
        SubjectKind::EdgeHost,
        uid,
        &reads,
        reference,
        fetched_at,
        progress,
    )
}

/// A record of the holder `uid` of `kind`, from the document that Palette gives for it, with what
/// `reads` ask for.
fn held_snapshot<A: PaletteApi>(
    palette: &Palette<A>,
    kind: SubjectKind,
    uid: &str,
    reads: &HolderReads<'_>,
    reference: &str,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot> {
    let raw = palette.fetch_subject(kind, uid, progress)?;
    holder_snapshot(palette, kind, raw, uid, reads, reference, fetched_at)
}
