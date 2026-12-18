//! The screen `:clusters`: a row for each cluster and each saved tag filter, and the detail of a
//! row.
//!
//! The rows and the detail come from the documents of the commands, as `--json` prints them. This
//! module reads those documents. Its two rules choose the reads of a row. [`Cluster::named_by`]
//! gives the records of the glob that name a cluster. [`asks_repave`] gives the moves that
//! `--repave` asks Palette about. Enter only reads: the key `R` asks that question.

use strata::closed_set::ClosedSet;
use strata::diff::{Diff, PackDiff, Status, VersionMove};
use strata::model::scope::ProfileScope;
use strata::ops::{ListKind, ListedCluster, Listing, SavedFilter};
use strata::reference::Ref;
use strata::snapshot::Snapshot;

use crate::app::{Got, Typed};
use crate::compare::{diff_word, repave_check, repave_words};
use crate::detail::{Line, Part, READING, no_record, not_asked, part_lines};
use crate::failure::Failure;
use crate::packs::{self, PackName};
use crate::read::{Document, Read};
use crate::table::TableRow;

/// The headings of the columns of the table.
pub const COLUMNS: [&str; 4] = ["REF", "PROJECT", "UPDATE", "PROFILES OR LABELS"];

/// The words of a cluster for which Palette says that an update waits, as `list --detail` gives it
/// in `updatesPending`.
pub const UPDATE_WAITS: &str = "an update waits";

/// The kinds that the read of the screen lists: `list clusters filters --detail`.
pub const KINDS: [ListKind; 2] = [ListKind::Clusters, ListKind::Filters];

/// The question that the key `R` asks Palette about a cluster, as `compare --repave` asks it.
pub const REPAVE_QUESTION: &str = "does the move to a newer version replace the nodes?";

/// The command that asks Palette [`REPAVE_QUESTION`] about the cluster `reference`. It asks for
/// each record of the glob that moves the cluster to a newer version.
pub fn repave_command(reference: &str) -> String {
    format!("strata compare FILE {reference} --repave")
}

/// A cluster of the screen, as the reads of its row name it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cluster {
    /// The name of the cluster. The refs of the commands name the cluster by it.
    pub name: String,
    /// The uid of the cluster.
    pub uid: String,
    /// The project of the cluster. Empty for a cluster of the tenant.
    pub project_uid: String,
    /// The project that the refs name, for a cluster of another project than the listing, as a
    /// listing at tenant scope gives it. `None` for a cluster in the scope of the listing.
    pub ref_project: Option<String>,
    /// The name of each profile that the cluster runs, as `list --detail` gives them.
    pub profiles: Vec<String>,
}

impl Cluster {
    /// The cluster of `listed`, a cluster of `listing`.
    pub fn of(listed: &ListedCluster, listing: &Listing) -> Cluster {
        let in_scope = listed.project_uid.is_empty() || listed.project_uid == listing.project_uid;
        Cluster {
            name: listed.name.clone(),
            uid: listed.uid.clone(),
            project_uid: listed.project_uid.clone(),
            ref_project: (!in_scope).then(|| listed.project_uid.clone()),
            profiles: listed
                .profiles
                .iter()
                .flatten()
                .map(|p| p.name.clone())
                .collect(),
        }
    }

    /// The ref of the cluster, `cluster:NAME`, or of the update that waits for it when `pending`
    /// is true, `cluster:NAME@pending`. A cluster of another project gets `project:UID/` first.
    fn ref_of(&self, pending: bool) -> String {
        let cluster = Ref::Cluster {
            uid: self.name.clone(),
            profile: None,
            pending,
        };
        match &self.ref_project {
            Some(project) => Ref::InProject {
                project: project.clone(),
                reference: Box::new(cluster),
            }
            .to_string(),
            None => cluster.to_string(),
        }
    }

    /// The ref of the cluster, such as `cluster:payments`. It is the key of the row too.
    pub fn reference(&self) -> String {
        self.ref_of(false)
    }

    /// The ref of the update that waits for the cluster, such as `cluster:payments@pending`.
    pub fn pending(&self) -> String {
        self.ref_of(true)
    }

    /// True when `record` names the cluster. It is a record of the cluster, or a record of a
    /// profile version whose profile the cluster runs, by its name. The profile is in the project
    /// of the cluster, or each project can use it: a profile of the tenant or of the system.
    pub fn named_by(&self, record: &Snapshot) -> bool {
        let source = &record.source;
        if let Some(cluster) = &source.cluster {
            return cluster.uid == self.uid;
        }
        if source.pack.is_some() {
            return false;
        }
        let reaches = source.project_uid.is_empty()
            || source.project_uid == self.project_uid
            || matches!(
                source.scope,
                Some(ProfileScope::Tenant | ProfileScope::System)
            );
        reaches && self.profiles.contains(&source.name)
    }
}

/// True when `diff`, the compare of the record at `path` and `cluster`, is a move to a newer
/// version that `compare --repave` takes.
///
/// `versionMove` from the record to the cluster is `back`. So the version of the record is above
/// the version on the cluster. The rule of `--repave` in the library takes the pair: see
/// [`repave_check`]. Then `compare RECORD cluster:NAME --repave` asks Palette whether the move
/// replaces the nodes.
pub fn asks_repave(path: &str, cluster: &str, diff: &Diff) -> bool {
    diff.version_move == Some(VersionMove::Back) && repave_check(path, cluster).is_ok()
}

/// One row of the screen: a cluster, or a saved tag filter, which selects a set of clusters.
#[derive(Debug, Clone)]
pub enum Row<'a> {
    /// A cluster of the listing.
    Cluster {
        /// The row of the cluster in the document of `list`.
        listed: &'a ListedCluster,
        /// The cluster, as the reads of the row name it.
        cluster: Cluster,
    },
    /// A saved tag filter of the tenant.
    Set(&'a SavedFilter),
}

impl Row<'_> {
    /// The key of the row: the ref of the cluster, or `filter:NAME`.
    pub fn key(&self) -> String {
        match self {
            Row::Cluster { cluster, .. } => cluster.reference(),
            Row::Set(filter) => set_ref(filter),
        }
    }

    /// The text of each column. `waiting` is true while the read of the screen runs.
    pub fn cells(&self, waiting: bool) -> [String; 4] {
        match self {
            Row::Cluster { listed, .. } => {
                let project = if listed.project_name.is_empty() {
                    listed.project_uid.clone()
                } else {
                    listed.project_name.clone()
                };
                let update = match (waiting, listed.updates_pending) {
                    (true, _) => READING,
                    (false, Some(true)) => UPDATE_WAITS,
                    (false, _) => "",
                };
                [
                    self.key(),
                    project,
                    update.to_string(),
                    profiles_text(listed),
                ]
            }
            Row::Set(filter) => [
                self.key(),
                String::new(),
                String::new(),
                filter.expression(),
            ],
        }
    }

    /// The row of the table. `waiting` is true while the read of the screen runs.
    pub fn table_row(&self, waiting: bool) -> TableRow {
        TableRow {
            key: self.key(),
            cells: self.cells(waiting).to_vec(),
        }
    }

    /// The reads of the detail of the row. A cluster reads the update that waits, and the records
    /// of the glob that name it. A saved tag filter reads the clusters that it selects.
    pub fn reads(&self) -> Vec<Read> {
        match self {
            Row::Cluster { cluster, .. } => vec![
                Read::Compare(cluster.reference(), cluster.pending()),
                Read::Releases(cluster.clone()),
            ],
            Row::Set(filter) => vec![Read::Selects(filter.name.clone())],
        }
    }
}

/// `filter:NAME`, the ref of the clusters that `filter` selects.
fn set_ref(filter: &SavedFilter) -> String {
    Ref::ClusterSet {
        tags: Vec::new(),
        filter: Some(filter.name.clone()),
    }
    .to_string()
}

/// Each profile that the cluster runs, as `name@version`, or the error of the read of the cluster.
fn profiles_text(listed: &ListedCluster) -> String {
    if let Some(error) = &listed.error {
        return Failure::of_document(error).words;
    }
    let profiles: Vec<String> = listed
        .profiles
        .iter()
        .flatten()
        .map(|p| format!("{}@{}", p.name, p.version))
        .collect();
    profiles.join(", ")
}

/// The rows of `listing`, the document of the screen: each cluster, then each saved tag filter.
pub fn rows(listing: Option<&Listing>) -> Vec<Row<'_>> {
    let Some(listing) = listing else {
        return Vec::new();
    };
    let clusters = listing
        .clusters
        .iter()
        .flatten()
        .map(|listed| Row::Cluster {
            listed,
            cluster: Cluster::of(listed, listing),
        });
    let sets = listing.filters.iter().flatten().map(Row::Set);
    clusters.chain(sets).collect()
}

/// The parts of the detail of one row: the documents of its reads.
#[derive(Debug)]
pub enum Detail<'a> {
    /// The detail of a cluster.
    Cluster {
        /// The row of the cluster in the document of `list`.
        listed: &'a ListedCluster,
        /// The cluster, as its reads name it.
        cluster: Cluster,
        /// `compare cluster:NAME cluster:NAME@pending`.
        pending: Part<'a, Got>,
        /// False when the glob matches no file: then the row asks for no compare of a record. A
        /// glob that strata cannot read is true, and its compares fail.
        records: bool,
        /// `compare RECORD cluster:NAME` for each record that names the cluster.
        releases: Part<'a, Got>,
        /// `compare RECORD cluster:NAME --repave` for each move to a newer version, after `R`.
        repave: Part<'a, Got>,
    },
    /// The detail of a saved tag filter.
    Set {
        /// The filter.
        filter: &'a SavedFilter,
        /// `list clusters --filter NAME`.
        selects: Part<'a, Listing>,
    },
}

impl Detail<'_> {
    /// The lines of the detail, part by part.
    pub fn lines(&self) -> Vec<Line> {
        match self {
            Detail::Cluster {
                listed,
                cluster,
                pending,
                records,
                releases,
                repave,
            } => {
                let reference = cluster.reference();
                let mut lines = vec![Line::Heading(
                    "the profiles that it runs: strata list clusters --detail".to_string(),
                )];
                lines.extend(profile_lines(listed));
                lines.push(Line::Heading(format!(
                    "the update that waits: strata compare {reference} {}",
                    cluster.pending()
                )));
                lines.extend(part_lines(*pending, |got| {
                    compared(got)
                        .iter()
                        .flat_map(|(_, d)| pending_lines(d))
                        .collect()
                }));
                lines.push(Line::Heading(format!(
                    "the records that name it: strata compare FILE {reference}"
                )));
                if !records {
                    lines.push(no_record(&reference));
                    return lines;
                }
                lines.extend(part_lines(*releases, release_lines));
                lines.push(Line::Heading(format!(
                    "{REPAVE_QUESTION} R asks Palette: {}",
                    repave_command(&reference)
                )));
                lines.extend(match repave {
                    Part::NotRead => vec![not_asked('R')],
                    part => part_lines(*part, repave_lines),
                });
                lines
            }
            Detail::Set { filter, selects } => {
                let mut lines = vec![Line::Heading(format!(
                    "the clusters that it selects: strata list clusters --filter {}",
                    filter.name
                ))];
                lines.extend(part_lines(*selects, selected_lines));
                lines
            }
        }
    }

    /// The pack of each pack line of the detail, in the order of the lines: each pack that the
    /// update that waits changes. Enter opens the pack that `j` and `k` select.
    pub fn packs(&self) -> Vec<PackName> {
        let Detail::Cluster {
            pending: Part::Got(got),
            ..
        } = self
        else {
            return Vec::new();
        };
        let diffs = compared(got).into_iter().map(|(_, diff)| diff);
        diffs
            .flat_map(changed_packs)
            .filter_map(pack_name)
            .collect()
    }
}

/// Each profile that the cluster runs, with its type and its uid, or the error of the read.
fn profile_lines(listed: &ListedCluster) -> Vec<Line> {
    if let Some(error) = &listed.error {
        return vec![Line::Failed(Failure::of_document(error).words)];
    }
    let lines: Vec<Line> = listed
        .profiles
        .iter()
        .flatten()
        .map(|p| Line::Text(format!("{}@{}  {}  {}", p.name, p.version, p.kind, p.uid)))
        .collect();
    if lines.is_empty() {
        vec![Line::Text("the cluster runs no profile".to_string())]
    } else {
        lines
    }
}

/// Each document of `got` with its diff, in the order of the read.
fn compared(got: &Got) -> Vec<(&Document, &Diff)> {
    match &got.typed {
        Typed::Diffs(diffs) => got.documents.iter().zip(diffs).collect(),
        _ => Vec::new(),
    }
}

/// What the update that waits changes: each pack that it changes, adds, or removes, with its
/// impact. Each pack of a registry is a pack line, which Enter opens on the screen `:packs`.
fn pending_lines(diff: &Diff) -> Vec<Line> {
    if diff.same {
        return vec![Line::Text(
            "no update waits: the update has the root of the cluster".to_string(),
        )];
    }
    let mut lines = vec![Line::Text(format!(
        "{}  impact {}",
        diff_word(diff),
        diff.summary.max_impact.as_str()
    ))];
    lines.extend(changed_packs(diff).into_iter().map(|p| {
        let text = format!(
            "{}  {}  impact {}",
            p.key,
            p.status.as_str(),
            p.impact.level.as_str()
        );
        packs::line(pack_name(p).as_ref(), text)
    }));
    lines
}

/// Each pack that the update `diff` changes, adds, or removes. None when the update has the root
/// of the cluster.
fn changed_packs(diff: &Diff) -> Vec<&PackDiff> {
    if diff.same {
        return Vec::new();
    }
    let changed = diff.packs.iter().filter(|p| p.status != Status::Unchanged);
    changed.collect()
}

/// The pack of `pack`, in the registry of the update, or of the cluster for a pack that the
/// update removes. `None` for a pack that no registry offers, such as a manifest.
fn pack_name(pack: &PackDiff) -> Option<PackName> {
    let side = pack.b.as_ref().or(pack.a.as_ref());
    PackName::new(&pack.name, "", side.map_or("", |s| s.registry_uid.as_str()))
}

/// The record of `document`, a document of `compare RECORD CLUSTER`: its second argument.
fn record_of(document: &Document) -> &str {
    document.args.get(1).map_or("", String::as_str)
}

/// The line of each compare of a record and the cluster.
fn release_lines(got: &Got) -> Vec<Line> {
    let lines: Vec<Line> = compared(got)
        .into_iter()
        .map(|(document, diff)| {
            Line::Text(format!(
                "{}  {}  {} -> {}",
                record_of(document),
                diff_word(diff),
                diff.a.title(),
                diff.b.title()
            ))
        })
        .collect();
    if lines.is_empty() {
        vec![Line::Text(
            "no record of the glob names the cluster".to_string(),
        )]
    } else {
        lines
    }
}

/// The line of the answer of Palette to each `--repave`: one for each record that moves the
/// cluster to a newer version.
fn repave_lines(got: &Got) -> Vec<Line> {
    let lines: Vec<Line> = compared(got)
        .into_iter()
        .filter_map(|(document, diff)| {
            let repave = diff.palette_repave.as_ref()?;
            let record = record_of(document);
            Some(Line::Text(format!(
                "{record}  palette: {}",
                repave_words(repave)
            )))
        })
        .collect();
    if lines.is_empty() {
        vec![Line::Text(
            "no record of the glob moves the cluster to a newer version".to_string(),
        )]
    } else {
        lines
    }
}

/// Each cluster that the saved tag filter selects, with its project and its labels.
fn selected_lines(listing: &Listing) -> Vec<Line> {
    let lines: Vec<Line> = listing
        .clusters
        .iter()
        .flatten()
        .map(|c| {
            let labels: Vec<String> = c.labels.iter().map(|(k, v)| format!("{k}={v}")).collect();
            let project = if c.project_name.is_empty() {
                &c.project_uid
            } else {
                &c.project_name
            };
            Line::Text(format!(
                "{}  project {project}  {}",
                c.name,
                labels.join(", ")
            ))
        })
        .collect();
    if lines.is_empty() {
        vec![Line::Text("the filter selects no cluster".to_string())]
    } else {
        lines
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use strata::api::RawProfile;
    use strata::snapshot::{ClusterSource, PackSource};

    use super::*;

    /// The uid of the project of the listing, and of the cluster `payments`.
    const DEV: &str = "p-dev";
    /// The uid of another project.
    const PROD: &str = "p-prod";
    /// The uid of the cluster `payments`.
    const PAYMENTS: &str = "c-payments";

    /// A record of `aws-stack@VERSION` in the project `project`.
    fn record(version: &str, project: &str) -> Snapshot {
        let raw = RawProfile {
            profile: json!({
                "metadata": {"uid": "64e0000000000000000000c3", "name": "aws-stack"},
                "spec": {"version": version, "published": {"packs": []}},
            }),
            manifests: json!({"items": []}),
            variables: json!({"variables": []}),
            variables_unavailable: false,
            project_uid: None,
            fetched_at: None,
            manifest_entities: None,
            resolved_values: None,
        };
        let reference = format!("aws-stack@{version}");
        let mut snap = Snapshot::from_raw(&raw, &reference, "2026-09-17T09:30:00Z").unwrap();
        snap.source.project_uid = project.to_string();
        snap
    }

    /// A record of the cluster `uid`, which runs `aws-stack@VERSION`.
    fn cluster_record(version: &str, uid: &str) -> Snapshot {
        let mut snap = record(version, DEV);
        snap.source.cluster = Some(ClusterSource {
            uid: uid.to_string(),
            name: "payments".to_string(),
            ..ClusterSource::default()
        });
        snap
    }

    /// The document of `list clusters filters --detail` in dev. It holds payments in dev, which
    /// runs aws-stack@1.1.0 and waits for an update, checkout in prod, and the filter production.
    fn listing() -> Listing {
        let cluster = |name: &str, uid: &str, project: &str, pending: bool| {
            json!({
                "ref": format!("cluster:{uid}"), "name": name, "uid": uid, "state": "Running",
                "cloudType": "aws", "projectUid": project, "projectName": "",
                "profiles": [{"uid": "64e0000000000000000000b2", "name": "aws-stack",
                    "version": "1.1.0", "type": "cluster"}],
                "updatesPending": pending,
            })
        };
        serde_json::from_value(json!({
            "schema": "strata-list/1",
            "tool": {"name": "strata", "version": "0.41.0"},
            "generatedAt": "2026-09-17T09:30:00Z",
            "projectUid": DEV, "projectName": "dev",
            "clusters": [
                cluster("payments", PAYMENTS, DEV, true),
                cluster("checkout", "c-checkout", PROD, false),
            ],
            "filters": [{"name": "production", "uid": "64f7000000000000000000a2",
                "conjunction": "and", "conditions": [{"key": "env", "values": ["prod"]}]}],
        }))
        .unwrap()
    }

    /// The cluster `payments` of [`listing`].
    fn payments() -> Cluster {
        let listing = listing();
        let listed = &listing.clusters.as_ref().unwrap()[0];
        Cluster::of(listed, &listing)
    }

    #[test]
    fn a_record_of_the_profile_of_the_cluster_in_its_project_or_the_tenant_names_it() {
        let cluster = payments();
        let mut tenant_profile = record("1.1.1", PROD);
        tenant_profile.source.scope = Some(ProfileScope::Tenant);
        let mut other_profile = record("1.1.1", DEV);
        other_profile.source.name = "platform-addons".to_string();
        let mut pack = record("1.1.1", DEV);
        pack.source.pack = Some(PackSource::default());
        let cases = [
            (
                "a version of its profile in its project",
                record("1.0.0", DEV),
                true,
            ),
            (
                "a version of its profile in the tenant",
                record("1.1.1", ""),
                true,
            ),
            (
                "a profile of the tenant, recorded in prod",
                tenant_profile,
                true,
            ),
            (
                "a version of its profile in another project",
                record("1.1.1", PROD),
                false,
            ),
            ("another profile", other_profile, false),
            ("a pack", pack, false),
            (
                "a record of the cluster",
                cluster_record("1.1.0", PAYMENTS),
                true,
            ),
            (
                "a record of another cluster",
                cluster_record("1.1.0", "c-search"),
                false,
            ),
        ];
        for (case, record, want) in cases {
            assert_eq!(cluster.named_by(&record), want, "{case}");
        }
    }

    #[test]
    fn repave_asks_about_a_move_of_the_cluster_to_a_newer_version_that_the_rule_of_repave_takes() {
        let on_cluster = cluster_record("1.1.0", PAYMENTS);
        let mut no_uid = record("1.1.1", DEV);
        no_uid.source.uid.clear();
        let cases = [
            ("a newer version", record("1.1.1", DEV), true),
            ("an older version", record("1.0.0", DEV), false),
            ("the same version", record("1.1.0", DEV), false),
            (
                "a record of the cluster",
                cluster_record("1.1.1", PAYMENTS),
                false,
            ),
            // the rule of --repave in the library: Palette holds no version with no uid
            ("a newer version with no uid", no_uid, false),
        ];
        let dir = tempfile::tempdir().unwrap();
        let cluster = Ref::cluster(PAYMENTS).to_string();
        for (case, record, want) in cases {
            let path = dir.path().join("record.json");
            std::fs::write(&path, record.to_json(false).unwrap()).unwrap();
            let path = path.display().to_string();
            let diff = strata::ops::compare(&record, &on_cluster, "2026-09-17T09:30:00Z");
            assert_eq!(asks_repave(&path, &cluster, &diff), want, "{case}");
        }
    }

    #[test]
    fn the_rows_are_each_cluster_by_its_ref_in_the_scope_and_then_each_saved_tag_filter() {
        let listing = listing();
        let rows: Vec<TableRow> = rows(Some(&listing))
            .iter()
            .map(|row| row.table_row(false))
            .collect();
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "cluster:payments",
                &format!("project:{PROD}/cluster:checkout"),
                "filter:production"
            ]
        );
        assert_eq!(
            rows[0].cells,
            ["cluster:payments", DEV, UPDATE_WAITS, "aws-stack@1.1.0"]
        );
        assert_eq!(rows[2].cells[3], "env=prod");
        assert_eq!(payments().pending(), "cluster:payments@pending");
        let waiting = rows_of_waiting(&listing);
        assert_eq!(waiting[0].cells[2], READING, "the read of the screen runs");
    }

    /// The rows of `listing` while the read of the screen runs.
    fn rows_of_waiting(listing: &Listing) -> Vec<TableRow> {
        rows(Some(listing))
            .iter()
            .map(|row| row.table_row(true))
            .collect()
    }
}
