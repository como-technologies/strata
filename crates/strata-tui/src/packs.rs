//! The screen `:packs`. It lists the packs that the records and the profile versions of the scope
//! name. It also shows the versions of one pack, where each version runs, and a diff of two.
//!
//! `packs` is no catalog, so the screen lists no pack that nothing names. A row opens one pack,
//! and `:packs NAME` opens it by its name. The rows and the lines come from the documents of the
//! commands, and this module holds no rule of strata.

use std::collections::{BTreeMap, BTreeSet};

use strata::closed_set::ClosedSet;
use strata::diff::{Diff, Status};
use strata::ops::{BehindReport, Listing, PackConsumersReport, PackListing, PinningProfile};
use strata::reference::{Ref, version};
use strata::render::count_of;
use strata::text::{dash, name_or_uid};

use crate::consumers;
use crate::detail::{Line, Part, part_lines};
use crate::failure::Failure;
use crate::table::{REGISTRY_COLUMN, TableRow};

/// A place of the screen `:packs`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// The packs that the records and the profile versions of the scope name. With `registry`,
    /// the packs of the registry of that uid, as a row of `:registries` opens them.
    Named {
        /// The uid of the registry, or `None` for each registry.
        registry: Option<String>,
    },
    /// The versions of one pack, as `packs` gives them.
    Versions(PackName),
    /// Where one version runs: the pack ref of the version, for `consumers`.
    Version(String),
    /// The diff of two versions: their pack refs, the older first.
    Diff(String, String),
}

/// A pack, and the registry to read it in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackName {
    /// The pack name.
    pub name: String,
    /// The registry, by name or by uid, for `--registry`. `None` reads each registry.
    pub registry: Option<String>,
}

impl PackName {
    /// The pack `name` in its registry: `registry`, its name, or `registry_uid` when the key cannot
    /// see its name. With neither, the pack is in each registry.
    pub fn new(name: &str, registry: &str, registry_uid: &str) -> PackName {
        let registry = name_or_uid(registry, registry_uid);
        PackName {
            name: name.to_string(),
            registry: (!registry.is_empty()).then(|| registry.to_string()),
        }
    }
}

/// The headings of the columns of the packs that the scope names.
pub const NAMED_COLUMNS: [&str; 5] = ["PACK", REGISTRY_COLUMN, "LAYER", "VERSIONS", "NAMED BY"];

/// The headings of the columns of the versions of one pack.
pub const VERSION_COLUMNS: [&str; 5] = ["VERSION", REGISTRY_COLUMN, "TAGS", "STATE", "RUNS"];

/// A pack that a record or a profile version of the scope names, in one registry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NamedPack {
    /// The pack name.
    pub name: String,
    /// The name of the registry. Empty when the key cannot see the registry.
    pub registry: String,
    /// The uid of the registry.
    pub registry_uid: String,
    /// The layer of the pack, such as `k8s`.
    pub layer: String,
    /// Each version that a record or a profile version pins, the oldest first.
    pub versions: Vec<String>,
    /// The records that pin a version of the pack.
    pub records: usize,
    /// The profile versions that pin a version of the pack.
    pub profiles: usize,
}

impl NamedPack {
    /// The registry as a ref names it: its name, or its uid when the key cannot see it.
    fn registry_in_ref(&self) -> &str {
        name_or_uid(&self.registry, &self.registry_uid)
    }

    /// The key of the row: the registry and the name.
    pub fn key(&self) -> String {
        format!("{}/{}", self.registry_in_ref(), self.name)
    }

    /// The pack that the row opens: its versions in its registry.
    pub fn pack_name(&self) -> PackName {
        PackName::new(&self.name, &self.registry, &self.registry_uid)
    }

    /// The row of the table.
    pub fn table_row(&self) -> TableRow {
        let named = [
            (self.records > 0).then(|| count_of(self.records, "record")),
            (self.profiles > 0).then(|| count_of(self.profiles, "profile version")),
        ];
        let named: Vec<String> = named.into_iter().flatten().collect();
        TableRow {
            key: self.key(),
            cells: vec![
                self.name.clone(),
                dash(self.registry_in_ref()).to_string(),
                dash(&self.layer).to_string(),
                self.versions.join(", "),
                named.join(", "),
            ],
        }
    }
}

/// What the records and the profile versions say about one pack in one registry.
#[derive(Default)]
struct Names {
    pack: NamedPack,
    versions: BTreeSet<String>,
    records: BTreeSet<String>,
    profiles: BTreeSet<String>,
}

/// The packs that `behind`, the pins of the records, and `listing`, the profile versions of the
/// scope with their packs, name. With `registry`, only the packs of the registry of that uid. By
/// name, and then by registry.
pub(crate) fn named_packs(
    behind: Option<&BehindReport>,
    listing: Option<&Listing>,
    registry: Option<&str>,
) -> Vec<NamedPack> {
    let mut by_key: BTreeMap<(String, String), Names> = BTreeMap::new();
    for pin in behind.iter().flat_map(|b| &b.pins) {
        let pack = (
            pin.name.as_str(),
            pin.layer.as_str(),
            pin.registry.as_str(),
            pin.registry_uid.as_str(),
        );
        let names = names_of(&mut by_key, pack, &pin.version);
        names
            .records
            .extend(pin.pinned_by.iter().map(|by| by.path.clone()));
    }
    for profile in listing.iter().flat_map(|l| l.profiles.iter().flatten()) {
        for pk in profile.packs.iter().flatten() {
            let pack = (
                pk.name.as_str(),
                pk.layer.as_str(),
                pk.registry.as_str(),
                pk.registry_uid.as_str(),
            );
            let names = names_of(&mut by_key, pack, &pk.version);
            names.profiles.insert(profile.uid.clone());
        }
    }
    by_key
        .into_values()
        .filter(|n| registry.is_none_or(|r| n.pack.registry_uid == r || n.pack.registry == r))
        .map(|n| {
            let mut versions: Vec<String> = n.versions.into_iter().collect();
            versions.sort_by(|a, b| version::compare(a, b));
            NamedPack {
                versions,
                records: n.records.len(),
                profiles: n.profiles.len(),
                ..n.pack
            }
        })
        .collect()
}

/// One version of the pack in one registry, as `packs` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VersionRow {
    /// The pack ref of the version, with its registry: the key of the row.
    pub reference: String,
    /// The cells of the row, apart from `RUNS`.
    pub cells: [String; 4],
}

/// The versions of `listing`, newest first in each registry, as `packs` gives them.
pub(crate) fn version_rows(listing: &PackListing) -> Vec<VersionRow> {
    listing
        .registries
        .iter()
        .flat_map(|r| {
            r.versions.iter().map(|v| VersionRow {
                reference: Ref::pack(Some(&r.registry), &listing.name, &v.version).to_string(),
                cells: [
                    v.version.clone(),
                    r.registry.clone(),
                    v.tags.join(" "),
                    v.state
                        .as_ref()
                        .map(|s| s.as_str().to_string())
                        .unwrap_or_default(),
                ],
            })
        })
        .collect()
}

impl VersionRow {
    /// The row of the table, with `runs`, where the version runs: see [`runs_cell`].
    pub fn table_row(&self, runs: Part<'_, PackConsumersReport>) -> TableRow {
        let mut cells = self.cells.to_vec();
        cells.push(runs_cell(runs));
        TableRow {
            key: self.reference.clone(),
            cells,
        }
    }
}

/// Where a version runs, as the column `RUNS` gives it: the count of the profile versions that pin
/// it and of their consumers. Empty before Enter asks for the read.
pub(crate) fn runs_cell(runs: Part<'_, PackConsumersReport>) -> String {
    let lines = part_lines(runs, |r| {
        vec![Line::Text(format!(
            "{}, {}",
            count_of(r.profiles.len(), "profile version"),
            count_of(r.count, "consumer")
        ))]
    });
    match lines.into_iter().next() {
        Some(Line::Text(text) | Line::Failed(text) | Line::Heading(text) | Line::Pack(text)) => {
            text
        }
        None => String::new(),
    }
}

/// The lines of the version `reference`: each profile version that pins it, and the consumers of
/// each one.
pub(crate) fn version_lines(reference: &str, runs: Part<'_, PackConsumersReport>) -> Vec<Line> {
    let mut lines = vec![Line::Heading(format!(
        "where it runs: strata consumers {reference}"
    ))];
    lines.extend(part_lines(runs, |r| {
        if r.profiles.is_empty() {
            return vec![Line::Text(
                "no profile version in the scope pins it".to_string(),
            )];
        }
        r.profiles.iter().flat_map(pinning_lines).collect()
    }));
    lines
}

/// The line of one profile version that pins the pack version, and a line for each consumer. Then
/// a line for each search of its consumers that failed.
fn pinning_lines(p: &PinningProfile) -> Vec<Line> {
    if let Some(error) = &p.error {
        let words = Failure::of_document(error).words;
        return vec![Line::Failed(format!("{}: {words}", p.reference))];
    }
    let mut lines = vec![Line::Text(format!(
        "{}  layer {}  {}",
        p.reference,
        dash(&p.layer),
        count_of(p.count(), "consumer")
    ))];
    for c in p.consumers.iter().flat_map(|r| &r.consumers) {
        let project = name_or_uid(&c.project_name, &c.project_uid);
        let line = format!(
            "  {} {}  project {}  {}",
            c.kind.noun(),
            dash(&c.name),
            dash(project),
            c.state
        );
        lines.push(match &c.error {
            Some(error) => Line::Failed(format!("{line}: {}", Failure::of_document(error).words)),
            None => Line::Text(line.trim_end().to_string()),
        });
    }
    let searches = p.consumers.iter().flat_map(consumers::failed_search_texts);
    lines.extend(searches.map(|text| Line::Failed(format!("  {text}"))));
    lines
}

/// The lines of the diff of the versions `a` and `b`: the summary, and each pack that changed.
pub(crate) fn diff_lines(a: &str, b: &str, diff: Part<'_, Diff>) -> Vec<Line> {
    let mut lines = vec![Line::Heading(format!("diff: strata compare {a} {b}"))];
    lines.extend(part_lines(diff, |d| {
        if d.same {
            return vec![Line::Text(
                "the two versions hold the same content".to_string(),
            )];
        }
        let s = &d.summary;
        let mut lines = vec![Line::Text(format!(
            "impact {}  packs changed {}  added {}  removed {}",
            s.max_impact.as_str(),
            s.packs_changed,
            s.packs_added,
            s.packs_removed
        ))];
        for p in d.packs.iter().filter(|p| p.status != Status::Unchanged) {
            let side = |s: Option<&strata::diff::PackSide>| {
                s.map(|s| s.version.clone()).unwrap_or_default()
            };
            lines.push(Line::Text(format!(
                "{} {} {}  {} -> {}",
                dash(&p.layer),
                p.name,
                p.status.as_str(),
                dash(&side(p.a.as_ref())),
                dash(&side(p.b.as_ref()))
            )));
        }
        lines
    }));
    lines
}

/// The names of `pack` in `by_key`, with `version` added. `pack` is the name, the layer, the
/// registry, and the uid of the registry.
fn names_of<'a>(
    by_key: &'a mut BTreeMap<(String, String), Names>,
    (name, layer, registry, uid): (&str, &str, &str, &str),
    version: &str,
) -> &'a mut Names {
    let names = by_key
        .entry((name.to_string(), name_or_uid(registry, uid).to_string()))
        .or_default();
    names.pack = NamedPack {
        name: name.to_string(),
        registry: registry.to_string(),
        registry_uid: uid.to_string(),
        layer: layer.to_string(),
        ..NamedPack::default()
    };
    names.versions.insert(version.to_string());
    names
}
