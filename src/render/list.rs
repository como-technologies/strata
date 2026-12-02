//! The lines of `list` and `packs`, and of a set of records.

use std::path::Path;

use super::changes::variable_path;
use super::notes::marks_invalid;
use super::verify::record_label;
use super::{Kind, count_of, count_of_noun, entry_error, joined_note};
use crate::closed_set::{ClosedSet, Open};
use crate::diff::invalid_packs;
use crate::ops::{ListKind, Listing, PackListing, Resolved, SetRecord, SetReport};
use crate::reference::{Ref, registry_in_ref};
use crate::snapshot::{SecretLikeVariable, Snapshot};
use crate::text::{and_list, dash, name_or_uid};

/// The profile type of a listed profile as a cell of a report: `cluster` or `add-on`, and `-`
/// when the listing has no type.
pub(crate) fn profile_type_cell(pr: &crate::ops::ListedProfile) -> &str {
    dash(pr.profile_type.as_ref().map_or("", Open::as_str))
}

/// `clusters: not read (<the message of the error>)`: one line for each kind of the listing that
/// strata could not read. The lines are in the order of [`ListKind`].
pub(crate) fn unread_lines(l: &Listing) -> Vec<String> {
    ListKind::ALL
        .iter()
        .filter_map(|kind| {
            let error = l.errors.get(&Open::Known(*kind))?;
            let message = error_text(Some(error));
            Some(format!("{}: not read ({message})", kind.as_str()))
        })
        .collect()
}

/// `env=prod, team`: the labels of a cluster, with a tag that has no value by its key alone.
pub(crate) fn labels_text(labels: &std::collections::BTreeMap<String, String>) -> String {
    labels
        .iter()
        .map(|(k, v)| {
            if v == crate::ops::TAG_WITHOUT_VALUE {
                k.clone()
            } else {
                format!("{k}={v}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `the list holds no virtual cluster: Palette has no search, or its search takes no
/// environment`, for a list of clusters whose Palette has no search for the virtual clusters.
pub(crate) fn virtual_line(l: &Listing) -> Option<String> {
    (l.includes_virtual == Some(false)).then(|| {
        "the list holds no virtual cluster: Palette has no search, or its search takes no \
         environment"
            .to_string()
    })
}

/// `group dev-group`: the cluster group of a virtual cluster, by name, or by uid when Palette
/// gives no name. None when Palette names no group.
pub(crate) fn virtual_group(v: &crate::ops::VirtualCluster) -> Option<String> {
    let group = v.cluster_group.as_ref()?;
    Some(format!("group {}", name_or_uid(&group.name, &group.uid)))
}

/// `virtual (group dev-group)`, or `virtual` when Palette names no group: what the row of a
/// virtual cluster ends with. None for each other cluster.
pub(crate) fn virtual_note(c: &crate::ops::ListedCluster) -> Option<String> {
    let v = c.virtual_cluster.as_ref()?;
    Some(match virtual_group(v) {
        Some(group) => format!("virtual ({group})"),
        None => "virtual".to_string(),
    })
}

/// `the clusters with env=prod and the saved filter prod (region=us), from the search of
/// Palette`, for a listing with a query.
pub(crate) fn query_line(l: &Listing) -> Option<String> {
    let q = l.query.as_ref()?;
    let mut parts: Vec<String> = q.tags.clone();
    if let Some(name) = &q.filter {
        let expr = l
            .query_filter
            .as_ref()
            .map(|f| format!(" ({})", f.expression()))
            .unwrap_or_default();
        parts.push(format!("the saved filter {name}{expr}"));
    }
    let how = match l.resolved {
        Some(r @ Resolved::Search) if l.project_uid.is_empty() => {
            format!("from the {}, at tenant scope", r.noun())
        }
        Some(r @ Resolved::Search) => format!("from the {}, in this project", r.noun()),
        Some(r @ Resolved::Listing) => {
            format!("from the {}, labels matched by strata", r.noun())
        }
        None => String::new(),
    };
    Some(format!("the clusters with {}, {how}", and_list(&parts)))
}

/// The words of a report for the scope of the tenant, which has no project.
const TENANT_SCOPE_TEXT: &str = "tenant scope";

/// `project lab (uid p1)`, `project p1` when the name is unknown, or `tenant scope`.
pub(crate) fn list_scope(l: &Listing) -> String {
    if l.project_uid.is_empty() {
        TENANT_SCOPE_TEXT.to_string()
    } else {
        format!("project {}", project_label(&l.project_uid, &l.project_name))
    }
}

/// The projects of two sides, by uid, when the two differ, such as the two records of a
/// comparison. A side with no project is `tenant scope`.
///
/// A record names its project by uid alone, so a comparison of two files names no project by
/// name. `strata list projects` names each uid.
pub(crate) fn side_projects<'a>(a: &'a str, b: &'a str) -> Option<(&'a str, &'a str)> {
    let shown = |uid: &'a str| {
        if uid.is_empty() {
            TENANT_SCOPE_TEXT
        } else {
            uid
        }
    };
    (a != b).then(|| (shown(a), shown(b)))
}

/// A cluster's project, in the shape the scope line uses: `dev (uid 64f2...)`, or the uid alone
/// when the name could not be read. A uid names no project to a reader.
pub(crate) fn project_label(uid: &str, name: &str) -> String {
    match (uid, name) {
        ("", _) => dash("").to_string(),
        (uid, "") => uid.to_string(),
        (uid, name) => format!("{name} (uid {uid})"),
    }
}

/// What a packs heading adds for a registry. It names the state that all its versions share.
/// It says `no tags` when Palette answered 404 for the tags, and `no digests` when no version
/// has a digest.
fn registry_note(r: &crate::ops::PackRegistry) -> Option<String> {
    let tags = match (&r.state, r.tags_unavailable) {
        (_, false) => None,
        (Some(_), true) => Some("no tags"),
        (None, true) => Some("no tags: the registry answered 404"),
    };
    joined_note([
        r.state.as_ref().map(Open::as_str),
        tags,
        r.no_digests.then_some("no digests"),
    ])
}

/// `registry Public Repo, pack csi-aws-ebs: 2 of 12 versions, deprecated`: the heading of the
/// versions that one registry offers.
///
/// The heading names the kind of each name, so the rows below it give a version alone. It states
/// what the registry holds. A flag that cuts the list says so, so that a reader never takes the
/// count for the inventory of the registry. `named` puts each name in the form of the report, and
/// `text` puts the note in it. The note can hold a state of the registry that Palette gives.
pub(crate) fn registry_heading(
    l: &PackListing,
    r: &crate::ops::PackRegistry,
    named: impl Fn(Kind, &str) -> String,
    text: fn(&str) -> String,
) -> String {
    let offered = count_of(r.versions_offered, "version");
    let count = if r.versions.len() == r.versions_offered {
        offered
    } else {
        format!("{} of {offered}", r.versions.len())
    };
    let note = registry_note(r)
        .map(|n| format!(", {}", text(&n)))
        .unwrap_or_default();
    format!(
        "registry {}, pack {}: {count}{note}",
        named(Kind::Registry, &r.registry),
        named(Kind::Pack, &l.name)
    )
}

/// What a packs row adds for a version. It names the state, and says `no digest` when the
/// registry reports none. It says `latest in Palette` when Palette calls the version the latest
/// and strata does not. A version that both call the latest needs no mark.
pub(crate) fn version_note(v: &crate::ops::PackBuild) -> Option<String> {
    joined_note([
        v.state.as_ref().map(Open::as_str),
        v.digest.is_empty().then_some("no digest"),
        (v.palette_latest && !v.latest).then_some("latest in Palette"),
    ])
}

/// The one line of a listing that keeps no registry, or None when a registry has the pack.
///
/// `no version of pack csi-aws-ebs supports edge-native` when `--cloud` left the listing empty.
/// `Palette serves no version of pack csi-aws-ebs` with no `--cloud`: the registry gives no
/// version a tag, so strata shows none.
pub(crate) fn no_version_sentence(l: &PackListing) -> Option<String> {
    if !l.registries.is_empty() {
        return None;
    }
    Some(match &l.cloud {
        Some(cloud) => format!("no version of pack {} supports {cloud}", l.name),
        None => format!("Palette serves no version of pack {}", l.name),
    })
}

/// `2 profiles`, or, with the `--pack` filter, `2 profiles with a pack matching 'cilium'`.
pub(crate) fn profile_count(n: usize, pack: Option<&str>) -> String {
    let count = count_of(n, "profile");
    match pack {
        Some(text) => format!("{count} with a pack matching '{text}'"),
        None => count,
    }
}

/// `2 projects`, `1 project`, or `no projects`: the heading of the projects of a listing.
pub(crate) fn project_count(n: usize) -> String {
    count_of(n, "project")
}

/// `2 saved tag filters`, `1 saved tag filter`, or `no saved tag filters`: the heading of the
/// saved tag filters of a listing.
pub(crate) fn filter_count(n: usize) -> String {
    count_of(n, "saved tag filter")
}

/// `2 registries`, `1 registry`, or `no registries`: the heading of the registries of a listing.
pub(crate) fn registry_count(n: usize) -> String {
    count_of_noun(n, "registry", "registries")
}

/// The kind of a listed registry as a cell of a report: `pack`, `helm`, or `oci`, and `-` when
/// the listing names no kind.
pub(crate) fn registry_kind_cell(r: &crate::ops::ListedRegistry) -> &str {
    dash(r.kind.as_ref().map_or("", Open::as_str))
}

/// `2 clusters`, or, with the `--cluster` filter, `2 clusters matching 'payments'`.
pub(crate) fn cluster_count(n: usize, text: Option<&str>) -> String {
    let count = count_of(n, "cluster");
    match text {
        Some(text) => format!("{count} matching '{text}'"),
        None => count,
    }
}

/// A listed pack's version, with the tag when the profile pins another name for it:
/// `24.04 (tag LTS__24.x)`.
pub(crate) fn pack_version(pk: &crate::ops::ListedPack) -> String {
    match tag_note(pk) {
        Some(tag) => format!("{} {tag}", pk.version),
        None => pk.version.clone(),
    }
}

/// `(tag LTS__24.x)`, when the profile pins a listed pack under another name than its version.
pub(crate) fn tag_note(pk: &crate::ops::ListedPack) -> Option<String> {
    (!pk.tag.is_empty() && pk.tag != pk.version).then(|| format!("(tag {})", pk.tag))
}

/// The ref of a listed pack, as a row of the terminal names it: see [`listed_registry`]. `None`
/// for a pack with no registry, such as a pack of manifests: no `pack:` ref can read it.
pub(crate) fn listed_pack_ref(pk: &crate::ops::ListedPack) -> Option<Ref> {
    listed_registry(pk).map(|registry| Ref::pack(Some(registry), &pk.name, &pk.version))
}

/// What a row of the terminal says of a pack with no registry: `pack namespace-labels 1.0.0 (no
/// registry)`. The kind is in the text, and no ref claims to read the pack.
pub(crate) fn unregistered_pack(pk: &crate::ops::ListedPack) -> String {
    format!("pack {} {} (no registry)", pk.name, pk.version)
}

/// The registry that a profile takes a listed pack from, as a pack ref names it: see
/// [`registry_in_ref`]. `None` for a pack with no registry.
///
/// The row gives the uid when the key cannot see the registry, and when its name holds a `/`. The
/// error `pack-in-several-registries` sends the person to this row for the registry of a ref.
pub(crate) fn listed_registry(pk: &crate::ops::ListedPack) -> Option<&str> {
    registry_in_ref(&pk.registry, &pk.registry_uid)
}

/// `2 of 3 clusters recorded, 1 removed; found by the search of Palette`: the counts of a set.
pub fn set_counts_line(r: &SetReport) -> String {
    let c = &r.summary;
    format!(
        "{} of {} clusters recorded, {} removed; found by the {}",
        c.recorded,
        c.clusters,
        c.removed,
        r.resolved.noun()
    )
}

/// One warning for each pack of `snap` that Palette marks invalid, with the reason when Palette
/// gives one. The root does not cover the flag, so the record alone does not show it to a person.
pub fn invalid_pack_warnings(snap: &Snapshot) -> Vec<String> {
    invalid_packs(snap)
        .iter()
        .map(|p| {
            format!(
                "{}. The record keeps the flag, outside the root",
                marks_invalid(p, "")
            )
        })
        .collect()
}

/// One note for each variable of `variables`, which a record holds in clear and whose name reads
/// as a secret: see [`Snapshot::secret_like_variables`].
///
/// The note names the variable as `<profile>.<name>`, and never gives its value. `record` is the
/// file of a record of a set. It is `None` for the one record of the command, which the note
/// calls "this record". A name is only a guess, so the note says so and blocks nothing.
pub fn secret_like_notes(variables: &[SecretLikeVariable], record: Option<&Path>) -> Vec<String> {
    let place = record.map_or_else(|| "this record".to_string(), |p| p.display().to_string());
    variables
        .iter()
        .map(|v| {
            format!(
                "note: variable {} has a value in clear in {place} \
                 (its name reads as a secret, which is a guess)",
                variable_path(&v.profile, &v.name)
            )
        })
        .collect()
}

/// Why strata could not record a cluster of a set: the message of its error.
pub(crate) fn set_error(r: &SetRecord) -> &str {
    error_text(r.error.as_ref())
}

/// The mark of a listed version that nobody published: `draft`, or nothing.
fn draft_mark(p: &crate::ops::ListedProfile) -> Option<&'static str> {
    p.is_draft().then_some("draft")
}

/// The note of a cluster of `list --detail` that has no profile, when the listing says why.
///
/// A person imported the cluster, and Palette applies no add-on profile to an imported cluster
/// in read-only mode. `None` for a cluster with a profile, one that strata did not read, or one
/// that Palette built.
pub(crate) fn imported_note(c: &crate::ops::ListedCluster) -> Option<&'static str> {
    let no_profile = c.profiles.as_ref().is_some_and(Vec::is_empty);
    (no_profile && c.is_imported())
        .then_some("imported: Palette applies no add-on profile in read-only mode")
}

/// The marks of a listed version, joined with commas: its scope when it is not the scope of the
/// listing, for example `tenant` in a project, and `draft` for a version that nobody published.
/// None when the row needs no mark.
pub(crate) fn profile_marks(
    p: &crate::ops::ListedProfile,
    l: &crate::ops::Listing,
) -> Option<String> {
    let scope = p
        .scope
        .filter(|scope| *scope != l.scope())
        .map(crate::model::scope::ProfileScope::as_str);
    joined_note([scope, draft_mark(p)])
}

/// `<name>@<version>` of a profile a cluster applies, as `list` and the reports print it.
pub(crate) fn applied_ref(a: &crate::snapshot::AppliedProfile) -> String {
    record_label(&a.name, &a.version)
}

/// The message of the error document `error`, or `see the error` when it holds none.
pub(crate) fn error_text(error: Option<&serde_json::Value>) -> &str {
    entry_error(error).unwrap_or("see the error")
}
