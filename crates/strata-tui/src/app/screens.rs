//! What each screen gives the frame. It gives the rows of its table, and the reads and the lines of
//! the detail of a row.

use strata::ops::Listing;

use super::held::{behind_of, chains_of, diff_of, listing_of, packs_of, runs_of};
use super::{App, Got, Typed, View, detail_reads};
use crate::clusters::Cluster;
use crate::detail::{Line, Part};
use crate::packs::{self, PackName, Place};
use crate::read::Read;
use crate::screen::Screen;
use crate::table::{Table, TableRow};
use crate::{clusters, compare, profiles, records, registries};

impl App {
    /// The reads of `view`: the reads that its table or its detail draws. A session with no record
    /// makes no read of the glob: see [`App::readable`]. A key that names no row of `:clusters` has
    /// no read.
    pub(super) fn reads_of(&self, view: &View) -> Vec<Read> {
        let mut reads = self.drawn_reads(view);
        reads.retain(|read| self.readable(read));
        reads
    }

    /// False for a read of the glob in a session whose glob holds no record file: see
    /// [`Read::of_glob`]. Such a read can only fail, so no screen asks for it.
    pub(super) fn readable(&self, read: &Read) -> bool {
        !read.of_glob() || !self.paths.is_empty()
    }

    /// Each read that the table or the detail of `view` draws.
    fn drawn_reads(&self, view: &View) -> Vec<Read> {
        match view {
            View::Table(Screen::Records) => vec![Read::Records],
            View::Table(Screen::Profiles) => vec![Read::Profiles],
            View::Table(Screen::Clusters) => vec![Read::Clusters],
            View::Table(Screen::Registries) => vec![Read::Registries],
            View::Table(Screen::Packs) => self.drawn_reads(&View::of(Screen::Packs)),
            View::Row(Screen::Records, path) => detail_reads(path).to_vec(),
            View::Row(Screen::Profiles, uid) => vec![Read::BehindAll, Read::Consumers(uid.clone())],
            View::Row(Screen::Clusters, key) => self
                .cluster_row(key)
                .map(|row| row.reads())
                .unwrap_or_default(),
            View::Row(..) => Vec::new(),
            View::Packs(Place::Named { .. }) => vec![Read::Profiles, Read::BehindAll],
            View::Packs(Place::Versions(pack)) => vec![Read::Packs {
                name: pack.name.clone(),
                registry: pack.registry.clone(),
            }],
            View::Packs(Place::Version(reference)) => vec![Read::PackConsumers(reference.clone())],
            View::Diff(compared) => compared.reads(),
            View::Release(records) => vec![Read::OneRelease(records.clone())],
        }
    }

    /// The table of `view` with each row, before the filter. `None` for a view that is no table.
    pub(super) fn table_of(&self, view: &View) -> Option<Table> {
        let (columns, rows): (&'static [&'static str], Vec<TableRow>) = match view {
            View::Table(Screen::Records) => {
                let waiting = self.waiting_on(view);
                let rows = self.records();
                let rows = rows.iter().map(|r| r.table_row(waiting));
                (&records::COLUMNS, rows.collect())
            }
            View::Table(Screen::Profiles) => {
                let listing = self.listing(&Read::Profiles).into_iter();
                let rows = listing.flat_map(|l| l.profiles.iter().flatten());
                (&profiles::COLUMNS, rows.map(profiles::table_row).collect())
            }
            View::Table(Screen::Clusters) => {
                let waiting = self.waiting_on(view);
                let rows = clusters::rows(self.listing(&Read::Clusters));
                let rows = rows.iter().map(|r| r.table_row(waiting));
                (&clusters::COLUMNS, rows.collect())
            }
            View::Table(Screen::Registries) => {
                let listing = self.listing(&Read::Registries);
                (
                    &registries::COLUMNS,
                    listing.map(registries::rows).unwrap_or_default(),
                )
            }
            View::Packs(Place::Named { registry }) => {
                let named = self.named_packs(registry.as_deref());
                (
                    &packs::NAMED_COLUMNS,
                    named.iter().map(packs::NamedPack::table_row).collect(),
                )
            }
            View::Packs(Place::Versions(pack)) => {
                (&packs::VERSION_COLUMNS, self.version_rows(pack))
            }
            _ => return None,
        };
        Some(Table { columns, rows })
    }

    /// True when Space marks the row `key` of the view: a row that can be a side of `compare`.
    /// That is a record, a profile version, a cluster, or a version of a pack. `compare` reads one
    /// cluster, so a saved tag filter, which selects a set of clusters, is no side.
    pub(super) fn markable(&self, key: &str) -> bool {
        match &self.view {
            View::Table(Screen::Records | Screen::Profiles) | View::Packs(Place::Versions(_)) => {
                true
            }
            View::Table(Screen::Clusters) => clusters::rows(self.listing(&Read::Clusters))
                .iter()
                .any(|r| matches!(r, clusters::Row::Cluster { .. }) && r.key() == key),
            _ => false,
        }
    }

    /// The first cell of the row `key` of the table of `screen`: it names the row for a person.
    /// The key when the table holds no such row.
    pub(crate) fn row_name(&self, screen: Screen, key: &str) -> String {
        self.table_of(&View::Table(screen))
            .and_then(|t| t.rows.into_iter().find(|r| r.key == key))
            .and_then(|r| r.cells.into_iter().next())
            .unwrap_or_else(|| key.to_string())
    }

    /// The packs that the records and the profile versions name, in the registry of the uid
    /// `registry` when it names one.
    pub(super) fn named_packs(&self, registry: Option<&str>) -> Vec<packs::NamedPack> {
        let behind = self.typed_of(&Read::BehindAll, behind_of);
        packs::named_packs(behind, self.listing(&Read::Profiles), registry)
    }

    /// The rows of the versions of `pack`, each with where it runs when a read gave it.
    fn version_rows(&self, pack: &PackName) -> Vec<TableRow> {
        let read = Read::Packs {
            name: pack.name.clone(),
            registry: pack.registry.clone(),
        };
        let Some(listing) = self.typed_of(&read, packs_of) else {
            return Vec::new();
        };
        packs::version_rows(listing)
            .iter()
            .map(|v| v.table_row(self.part(&Read::PackConsumers(v.reference.clone()), runs_of)))
            .collect()
    }

    /// The lines of a view that is no table: the detail of a row, where a pack version runs, or
    /// the diff of two versions.
    pub fn lines(&self) -> Vec<Line> {
        match &self.view {
            View::Row(screen, key) => {
                let lines = match screen {
                    Screen::Records => self.record_detail(key).map(|d| d.lines()),
                    Screen::Profiles => self.profile_detail(key).map(|d| d.lines()),
                    Screen::Clusters => self.cluster_detail(key).map(|d| d.lines()),
                    Screen::Packs | Screen::Registries => None,
                };
                lines.unwrap_or_else(|| {
                    vec![Line::Text(format!(
                        "the screen {} no longer holds this row",
                        screen.command()
                    ))]
                })
            }
            View::Packs(Place::Version(reference)) => {
                let read = Read::PackConsumers(reference.clone());
                packs::version_lines(reference, self.part(&read, runs_of))
            }
            View::Diff(compared) => {
                let [diff, repave] = compared.both_reads().map(|r| self.part(&r, diff_of));
                compare::diff_lines(compared, diff, repave)
            }
            View::Release(records) => {
                let read = Read::OneRelease(records.clone());
                compare::release_lines(records, self.part(&read, chains_of))
            }
            _ => Vec::new(),
        }
    }

    /// The pack of each pack line of the detail of a row, in the order of the lines. Empty for a
    /// view that is no detail of a row.
    pub(super) fn detail_packs(&self) -> Vec<PackName> {
        let View::Row(screen, key) = &self.view else {
            return Vec::new();
        };
        let packs = match screen {
            Screen::Records => self.record_detail(key).map(|d| d.packs()),
            Screen::Profiles => self.profile_detail(key).map(|d| d.packs()),
            Screen::Clusters => self.cluster_detail(key).map(|d| d.packs()),
            Screen::Packs | Screen::Registries => None,
        };
        packs.unwrap_or_default()
    }

    /// The detail of the row of the record `path`. `None` when the glob holds no such record.
    fn record_detail(&self, path: &str) -> Option<records::Detail<'_>> {
        let row = self.records().into_iter().find(|r| r.path == path)?;
        Some(records::Detail {
            row,
            who: self.part(&Read::Who(path.to_string()), |g| match &g.typed {
                Typed::Verify(s) => Some(s.as_ref()),
                _ => None,
            }),
            behind: self.part(&Read::Behind(path.to_string()), behind_of),
            same: self.part(&Read::SameRelease(path.to_string()), chains_of),
        })
    }

    /// The detail of the row of the profile version `uid`. `None` when the listing holds no such
    /// version.
    fn profile_detail(&self, uid: &str) -> Option<profiles::Detail<'_>> {
        let profile = profiles::profile(self.listing(&Read::Profiles)?, uid)?;
        Some(profiles::Detail {
            profile,
            glob: &self.header.records,
            records: !self.paths.is_empty(),
            behind: self.part(&Read::BehindAll, behind_of),
            impact: self.part(&Read::Impact, behind_of),
            consumers: self.part(&Read::Consumers(uid.to_string()), |g| match &g.typed {
                Typed::Consumers(c) => Some(c.as_ref()),
                _ => None,
            }),
        })
    }

    /// The row `key` of `:clusters`. `None` when the listing holds no such row.
    fn cluster_row(&self, key: &str) -> Option<clusters::Row<'_>> {
        clusters::rows(self.listing(&Read::Clusters))
            .into_iter()
            .find(|row| row.key() == key)
    }

    /// The cluster of `view`, the detail of a cluster of `:clusters`. `None` for another view,
    /// such as the detail of a saved tag filter.
    pub(super) fn detail_cluster(&self, view: &View) -> Option<Cluster> {
        let View::Row(Screen::Clusters, key) = view else {
            return None;
        };
        match self.cluster_row(key)? {
            clusters::Row::Cluster { cluster, .. } => Some(cluster),
            clusters::Row::Set(_) => None,
        }
    }

    /// The detail of the row `key` of `:clusters`: a cluster, or a saved tag filter. `None` when
    /// the listing holds no such row.
    fn cluster_detail(&self, key: &str) -> Option<clusters::Detail<'_>> {
        Some(match self.cluster_row(key)? {
            clusters::Row::Cluster { listed, cluster } => clusters::Detail::Cluster {
                pending: self.part(
                    &Read::Compare(cluster.reference(), cluster.pending()),
                    whole,
                ),
                records: !self.paths.is_empty(),
                releases: self.part(&Read::Releases(cluster.clone()), whole),
                repave: self.part(&Read::Repave(cluster.clone()), whole),
                listed,
                cluster,
            },
            clusters::Row::Set(filter) => clusters::Detail::Set {
                filter,
                selects: self.part(&Read::Selects(filter.name.clone()), listing_of),
            },
        })
    }

    /// Each row of the screen `:records`, with no filter.
    fn records(&self) -> Vec<records::Row<'_>> {
        let summary = self.typed_of(&Read::Records, |g| match &g.typed {
            Typed::Verify(s) => Some(s.as_ref()),
            _ => None,
        });
        records::rows(&self.paths, summary)
    }

    /// The document of `list` that `read` gave, the read of `:profiles`, of `:clusters`, or of
    /// `:registries`.
    fn listing(&self, read: &Read) -> Option<&Listing> {
        self.typed_of(read, listing_of)
    }

    /// The document of `read` through `pick`, when the read gave it.
    fn typed_of<T: ?Sized>(&self, read: &Read, pick: fn(&Got) -> Option<&T>) -> Option<&T> {
        match self.part(read, pick) {
            Part::Got(document) => Some(document),
            _ => None,
        }
    }
}

/// The whole answer of a read of compares, which the detail of a cluster draws.
fn whole(got: &Got) -> Option<&Got> {
    Some(got)
}
