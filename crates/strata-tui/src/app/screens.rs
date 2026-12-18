//! What each screen gives the frame. It gives the rows of its table, and the reads and the lines of
//! the detail of a row.

use strata::ops::Listing;

use super::{App, Got, Held, Typed, detail_reads};
use crate::detail::Line;
use crate::read::Read;
use crate::screen::Screen;
use crate::table::TableRow;
use crate::{clusters, profiles, records};

impl App {
    /// The reads of the detail of the row `key` of `screen`. A key that names no row of
    /// `:clusters` has no read.
    pub(super) fn row_reads(&self, screen: Screen, key: &str) -> Vec<Read> {
        match screen {
            Screen::Records => detail_reads(key).to_vec(),
            Screen::Profiles if self.paths.is_empty() => vec![Read::Consumers(key.to_string())],
            Screen::Profiles => vec![Read::BehindAll, Read::Consumers(key.to_string())],
            Screen::Clusters => clusters::rows(self.listing(&Read::Clusters))
                .into_iter()
                .find(|row| row.key() == key)
                .map(|row| row.reads())
                .unwrap_or_default(),
        }
    }

    /// Each row of the table of `screen`, with no filter.
    pub fn rows_of(&self, screen: Screen) -> Vec<TableRow> {
        let waiting = self.waiting(screen);
        match screen {
            Screen::Records => self
                .records()
                .iter()
                .map(|row| row.table_row(waiting))
                .collect(),
            Screen::Profiles => self
                .listing(&Read::Profiles)
                .into_iter()
                .flat_map(|l| l.profiles.iter().flatten())
                .map(profiles::table_row)
                .collect(),
            Screen::Clusters => clusters::rows(self.listing(&Read::Clusters))
                .iter()
                .map(|row| row.table_row(waiting))
                .collect(),
        }
    }

    /// The lines of the detail of the row `key` of `screen`. `None` when the screen holds no such
    /// row.
    pub fn detail(&self, screen: Screen, key: &str) -> Option<Vec<Line>> {
        match screen {
            Screen::Records => Some(self.record_detail(key)?.lines()),
            Screen::Profiles => Some(self.profile_detail(key)?.lines()),
            Screen::Clusters => Some(self.cluster_detail(key)?.lines()),
        }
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
            behind: self.part(&Read::Behind(path.to_string()), |g| match &g.typed {
                Typed::Behind(b) => Some(b.as_ref()),
                _ => None,
            }),
            same: self.part(&Read::SameRelease(path.to_string()), |g| match &g.typed {
                Typed::Chains(c) => Some(c.as_slice()),
                _ => None,
            }),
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
            behind: self.part(&Read::BehindAll, |g| match &g.typed {
                Typed::Behind(b) => Some(b.as_ref()),
                _ => None,
            }),
            consumers: self.part(&Read::Consumers(uid.to_string()), |g| match &g.typed {
                Typed::Consumers(c) => Some(c.as_ref()),
                _ => None,
            }),
        })
    }

    /// The detail of the row `key` of `:clusters`: a cluster, or a saved tag filter. `None` when
    /// the listing holds no such row.
    fn cluster_detail(&self, key: &str) -> Option<clusters::Detail<'_>> {
        let row = clusters::rows(self.listing(&Read::Clusters))
            .into_iter()
            .find(|r| r.key() == key)?;
        Some(match row {
            clusters::Row::Cluster { listed, cluster } => clusters::Detail::Cluster {
                pending: self.part(
                    &Read::Compare(cluster.reference(), cluster.pending()),
                    |got| Some(got),
                ),
                releases: self.part(&Read::Releases(cluster.clone()), |got| Some(got)),
                listed,
                cluster,
            },
            clusters::Row::Set(filter) => clusters::Detail::Set {
                filter,
                selects: self.part(&Read::Selects(filter.name.clone()), |g| match &g.typed {
                    Typed::List(listing) => Some(listing.as_ref()),
                    _ => None,
                }),
            },
        })
    }

    /// Each row of the screen `:records`, with no filter.
    fn records(&self) -> Vec<records::Row<'_>> {
        let summary = match self.answers.get(&Read::Records) {
            Some(Held::Got(Got {
                typed: Typed::Verify(summary),
                ..
            })) => Some(summary.as_ref()),
            _ => None,
        };
        records::rows(&self.paths, summary)
    }

    /// The document of `list` that `read` gave, the read of `:profiles` or of `:clusters`.
    fn listing(&self, read: &Read) -> Option<&Listing> {
        match self.answers.get(read) {
            Some(Held::Got(Got {
                typed: Typed::List(listing),
                ..
            })) => Some(listing.as_ref()),
            _ => None,
        }
    }
}
