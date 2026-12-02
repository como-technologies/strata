//! The record of one ref, for `snapshot`: the options that fit each kind of ref, and the read of
//! each kind.

use std::path::{Path, PathBuf};

use crate::api::registry::{Registries, RegistryListing};
use crate::api::{Palette, PaletteApi};
use crate::candidate::pack::pack_snapshot;
use crate::error::{Error, Result};
use crate::reference::{CLUSTER_GROUP_PREFIX, CLUSTER_PREFIX, Ref};
use crate::snapshot::{Snapshot, SubjectKind};
use crate::term::progress::Progress;

use super::holder::{HolderReads, cluster_group_snapshot, cluster_snapshot, held_snapshot};
use super::validate::{self, profile_validation};
use super::{in_project, names_a_set, source};

/// What `snapshot` records beyond the content of a ref, and what it asks Palette about it.
///
/// Each option fits some kinds of ref. [`snapshot_for`] refuses the others with `Usage`, before
/// any request. The default records the content alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SnapshotOptions {
    /// `--macros`: record the digest of the value that Palette gives each macro that the content
    /// uses. It takes a profile version, a cluster, or a cluster group.
    pub macros: bool,
    /// `--shape`: for a cluster, record the shape tier, the machine pools, and the cloud part,
    /// with one more request.
    pub shape: bool,
    /// `--raw-dir`: also save the raw answers of Palette in this directory.
    ///
    /// It takes a profile version or a cluster. A record that strata reads from the directory
    /// does not say pending, draft, edge host, cluster group, app profile, or pack.
    pub raw_dir: Option<PathBuf>,
    /// `--validate`: ask Palette whether it takes the profile version, as [`profile_validation`]
    /// does. `source.paletteValidation` of the record holds the answer, and the caller decides
    /// what a refusal does.
    pub validate: bool,
}

impl SnapshotOptions {
    /// `Usage` for the first option that does not fit `reference`. Each message names what the
    /// option takes.
    fn check(&self, reference: &Ref) -> Result<()> {
        let usage = |message: String| Err(Error::Usage { message });
        if self.macros
            && !matches!(
                reference,
                Ref::Cluster { .. }
                    | Ref::ClusterGroup { .. }
                    | Ref::Uid(_)
                    | Ref::NameVersion { .. }
            )
        {
            return usage(format!(
                "--macros takes <name>@<version>, a profile uid, {CLUSTER_PREFIX}<cluster>, or \
                 {CLUSTER_GROUP_PREFIX}<group>"
            ));
        }
        if self.validate && matches!(reference, Ref::Draft { .. }) {
            return usage(format!(
                "--validate takes a profile version or --from-candidate, not a draft \
                 ({reference}): give the candidate of the draft, from `strata candidate \
                 {reference}`, to --from-candidate"
            ));
        }
        if self.validate && !reference.is_profile_version() {
            return usage(validate::VALIDATE_TAKES.to_string());
        }
        if self.shape && !matches!(reference, Ref::Cluster { .. }) {
            return usage(
                "--shape needs a cluster ref: a profile has no machine pools".to_string(),
            );
        }
        if self.raw_dir.is_some()
            && !matches!(
                reference,
                Ref::Uid(_) | Ref::NameVersion { .. } | Ref::Cluster { pending: false, .. }
            )
        {
            return usage(
                "--raw-dir takes a profile or a cluster. A record that strata reads from the \
                 directory does not say pending, draft, edge host, cluster group, app profile, \
                 or pack"
                    .to_string(),
            );
        }
        Ok(())
    }
}

/// Turn a ref into a snapshot.
///
/// Strata loads a snapshot file, and reads each other ref through the [`Palette`] that `connect`
/// returns, with `options`. So a comparison of two files needs no credentials. The record names
/// the ref as it displays: the text as typed, with no empty part after a separator.
///
/// `connect` runs only when the ref needs Palette. For `project:<project>/<ref>`, it gives a
/// client of the project that [`Ref::project`] names. `fetched_at` is the time of the read, in
/// RFC 3339: the record states it in `source.fetchedAt`.
///
/// # Errors
///
/// `Usage` for an option that does not fit the ref, and for a set of clusters, before any request.
/// A ref in a project that belongs to no project is `Usage` too, before any request. Then the
/// error of a request, such as a 404 for a uid that Palette does not have.
/// `Usage` for a uid that Palette does not have and that is the name of a profile: the ref gives
/// no version.
/// [`Error::ProjectDenied`] when Palette refuses the key in the project of the ref.
///
/// # Examples
///
/// Record a published profile version, read from an in-memory Palette:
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
/// let record = ops::snapshot_for(
///     &Ref::Uid(uid.to_string()),
///     &SnapshotOptions::default(),
///     || Ok(Palette::new(api)),
///     "2026-09-16T00:00:00Z",
///     &Progress::silent(),
/// )?;
/// assert_eq!(record.source.name, "demo");
/// assert_eq!(record.packs[0].key, "addon/cert-manager");
/// # Ok::<(), strata::Error>(())
/// ```
pub fn snapshot_for<A, F>(
    reference: &Ref,
    options: &SnapshotOptions,
    connect: F,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot>
where
    A: PaletteApi,
    F: FnOnce() -> Result<Palette<A>>,
{
    snapshot_in(reference, options, connect, &mut None, fetched_at, progress)
}

/// [`snapshot_for`], with `listing`, the registry listing of the project of the client, as
/// [`Registries::with_metadata`] takes it. After the record, `listing` holds what the record read.
///
/// # Errors
///
/// The errors of [`snapshot_for`].
pub(super) fn snapshot_in<A, F>(
    reference: &Ref,
    options: &SnapshotOptions,
    connect: F,
    listing: &mut Option<RegistryListing>,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot>
where
    A: PaletteApi,
    F: FnOnce() -> Result<Palette<A>>,
{
    options.check(reference.without_project())?;
    record_of(
        reference, reference, options, connect, listing, fetched_at, progress,
    )
}

/// The record of `reference`, for [`snapshot_in`]. `typed` is the ref as the person wrote it, so
/// the error of a name with no version names its project. The errors are those of
/// [`snapshot_for`].
fn record_of<A, F>(
    typed: &Ref,
    reference: &Ref,
    options: &SnapshotOptions,
    connect: F,
    listing: &mut Option<RegistryListing>,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot>
where
    A: PaletteApi,
    F: FnOnce() -> Result<Palette<A>>,
{
    let text = reference.to_string();
    let mut live = |connect: F, read: &dyn Fn(&Palette<A>) -> Result<Snapshot>| {
        read_live(connect, options.raw_dir.as_deref(), listing, read)
    };
    match reference {
        Ref::Snapshot(path) => Snapshot::load(path),
        Ref::ClusterSet { .. } => Err(names_a_set(reference)),
        // in_project::read refuses a second project, so the ref that it gives has no project
        Ref::InProject { .. } => in_project::read(reference, |inner| {
            record_of(
                typed, inner, options, connect, listing, fetched_at, progress,
            )
        }),
        Ref::NameVersion { name, version } => live(connect, &|palette| {
            let uid = palette.profile_uid(name, Some(version), progress)?;
            profile_snapshot(palette, &uid, options, &text, fetched_at, progress)
        }),
        // a text with no version can be a name, and the error of the read then says so
        Ref::Uid(uid) => live(connect, &|palette| {
            let read = profile_snapshot(palette, uid, options, &text, fetched_at, progress);
            palette.or_name_with_no_version(typed, read)
        }),
        Ref::Draft { id, version } => live(connect, &|palette| {
            let read = draft_snapshot(palette, id, version.as_deref(), &text, fetched_at, progress);
            palette.or_name_with_no_version(typed, read)
        }),
        Ref::Pack {
            registry,
            name,
            version,
        } => live(connect, &|palette| {
            pack_snapshot(
                palette,
                registry.as_deref(),
                name,
                version,
                &text,
                fetched_at,
                progress,
            )
        }),
        Ref::Cluster {
            uid,
            profile,
            pending,
        } => live(connect, &|palette| {
            let reads = HolderReads::cluster(profile.as_deref(), *pending, options);
            cluster_snapshot(palette, uid, &reads, &text, fetched_at, progress)
        }),
        Ref::AppProfile { id, version } => live(connect, &|palette| {
            app_profile_snapshot(palette, id, version.as_deref(), &text, fetched_at, progress)
        }),
        Ref::ClusterGroup { uid } => live(connect, &|palette| {
            cluster_group_snapshot(palette, uid, options.macros, &text, fetched_at, progress)
        }),
        Ref::EdgeHost { uid, profile } => live(connect, &|palette| {
            let reads = HolderReads::of_profile(profile.as_deref());
            held_snapshot(
                palette,
                SubjectKind::EdgeHost,
                uid,
                &reads,
                &text,
                fetched_at,
                progress,
            )
        }),
    }
}

/// The record that `read` makes through the [`Palette`] that `connect` returns. A ref that a
/// request answers connects first, and the record names the project of the client and the
/// registry of each pack. `raw_dir` is the directory of `--raw-dir`, which keeps the registries.
/// `listing` is the registry listing of the project, as [`snapshot_in`] takes it.
pub(super) fn read_live<A, F>(
    connect: F,
    raw_dir: Option<&Path>,
    listing: &mut Option<RegistryListing>,
    read: impl FnOnce(&Palette<A>) -> Result<Snapshot>,
) -> Result<Snapshot>
where
    A: PaletteApi,
    F: FnOnce() -> Result<Palette<A>>,
{
    let palette = connect()?;
    let mut snap = read(&palette)?;
    let mut registries = Registries::with_metadata(&palette, listing.take());
    let named = source::name_registries(&mut registries, &mut snap, raw_dir);
    // the listing goes back before the error, so a failed record keeps what an earlier one read
    *listing = registries.into_metadata();
    named?;
    Ok(snap.with_project(palette.project_uid()))
}

/// A record of the published template of the profile `uid`, with what `options` add.
///
/// The options add the macro digests, the raw answers saved, and the answer of Palette to
/// `--validate`.
fn profile_snapshot<A: PaletteApi>(
    palette: &Palette<A>,
    uid: &str,
    options: &SnapshotOptions,
    reference: &str,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot> {
    let mut raw = palette.fetch_profile(uid, progress)?;
    if options.macros {
        raw.resolved_values = Some(palette.profile_resolved_values(uid)?);
    }
    if let Some(dir) = &options.raw_dir {
        raw.save_dir(dir, fetched_at)?;
    }
    let mut snap = Snapshot::from_raw(&raw, reference, fetched_at)?;
    if options.validate {
        snap.source.palette_validation = Some(profile_validation(palette, &snap)?);
    }
    Ok(snap)
}

/// A record of an app profile, by uid, or by name at `version`. Its consumers are app
/// deployments, and not clusters, so the record counts none.
///
/// `reference` is the text of the ref that the record names as its source. `fetched_at` is the
/// time of the read, in RFC 3339.
///
/// # Errors
///
/// [`Error::AppProfileNotFound`] or [`Error::AppProfileNameAmbiguous`] when a name and `version`
/// name no app profile, or several. The error of a request, such as a 404 for a uid that Palette
/// does not have.
pub fn app_profile_snapshot<A: PaletteApi>(
    palette: &Palette<A>,
    id: &str,
    version: Option<&str>,
    reference: &str,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot> {
    let uid = palette.app_profile_uid(id, version, progress)?;
    Snapshot::from_app_profile(
        &palette.fetch_app_profile(&uid, progress)?,
        reference,
        fetched_at,
    )
}

/// Build a snapshot of the draft of a profile version, for `<ref>@draft`.
///
/// `id` is a uid when there is no `version`, and else a name at `version`. The snapshot has no
/// project: the caller sets it. `reference` is the text of the ref that the record names as its
/// source, and `fetched_at` is the time of the read, in RFC 3339.
///
/// # Errors
///
/// [`Error::ProfileNotFound`] or [`Error::ProfileNameAmbiguous`] when a name and `version` name no
/// profile, or several. [`Error::NoDraft`] for a profile with no draft. The error of a request.
pub fn draft_snapshot<A: PaletteApi>(
    palette: &Palette<A>,
    id: &str,
    version: Option<&str>,
    reference: &str,
    fetched_at: &str,
    progress: &Progress,
) -> Result<Snapshot> {
    let uid = palette.profile_uid(id, version, progress)?;
    let raw = palette.fetch_profile(&uid, progress)?;
    Snapshot::from_raw_draft(&raw, reference, fetched_at)
}
