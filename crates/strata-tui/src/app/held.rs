//! The answer of each read, as the UI keeps it: the documents, and the same documents read into
//! the types of strata.

use serde::de::DeserializeOwned;
use strata::diff::Diff;
use strata::ops::{
    BehindReport, Chain, ConsumersReport, Listing, PackConsumersReport, PackListing, VerifySummary,
};
use strata::render::Renderer;

use crate::consumers;
use crate::failure::Failure;
use crate::read::{Document, Read};

/// The answer of one read, as the UI keeps it.
#[derive(Debug, Clone)]
pub enum Held {
    /// The read runs.
    Waiting,
    /// The read gave its documents.
    Got(Got),
    /// The read failed.
    Failed(Failure),
}

impl Held {
    /// Each failure of the read, in order. A read that gave no document has one failure. A read
    /// that gave its documents fails as its command exits: see [`Typed::failures`]. Empty while the
    /// read runs, and for a read that works.
    pub(super) fn failures(&self) -> Vec<Failure> {
        match self {
            Held::Waiting => Vec::new(),
            Held::Got(got) => got.typed.failures(),
            Held::Failed(failure) => vec![failure.clone()],
        }
    }
}

/// The documents of a read, and the same documents as the types of strata, which the UI draws.
#[derive(Debug, Clone)]
pub struct Got {
    /// The documents, as `--json` prints them.
    pub documents: Vec<Document>,
    /// The same documents, read into their types.
    pub typed: Typed,
}

/// The documents of a read, read into the types of strata.
#[derive(Debug, Clone)]
pub enum Typed {
    /// The document of `verify`.
    Verify(Box<VerifySummary>),
    /// The document of `behind`.
    Behind(Box<BehindReport>),
    /// The documents of `same-release`, one for each other record.
    Chains(Vec<Chain>),
    /// The document of `list`.
    List(Box<Listing>),
    /// The document of `consumers` for a profile version.
    Consumers(Box<ConsumersReport>),
    /// The documents of `compare`, one for each compare of the read.
    Diffs(Vec<Diff>),
    /// The document of `packs`.
    Packs(Box<PackListing>),
    /// The document of `consumers pack:<name>@<version>`.
    PackConsumers(Box<PackConsumersReport>),
}

/// The exit status of a command of strata that could not make a read, so that its answer can miss
/// a part.
const INCOMPLETE: u8 = 2;

/// The words of a document whose command exits 2, when no part of it gives an error.
pub const NO_ERROR_GIVEN: &str = "the document says that a read failed, and gives no error";

impl Typed {
    /// The failures of the documents, when the command of one of them exits 2 on it: each part
    /// that makes it exit 2, in order. Empty when each command exits 0 or 1.
    ///
    /// The rule is the exit of the command, so the UI judges a read as the command does. A
    /// document that says with a count that a read failed, and gives no error, fails with
    /// [`NO_ERROR_GIVEN`].
    pub(super) fn failures(&self) -> Vec<Failure> {
        if !self.incomplete() {
            return Vec::new();
        }
        let failures = self.errors();
        if failures.is_empty() {
            return vec![Failure {
                words: NO_ERROR_GIVEN.to_string(),
                refusal: None,
            }];
        }
        failures
    }

    /// True when the command of a document exits 2 on it. `packs` and `compare` exit 2 only when
    /// they give no document.
    fn incomplete(&self) -> bool {
        match self {
            Typed::Verify(summary) => summary.exit_code() == INCOMPLETE,
            Typed::Behind(report) => report.exit_code() == INCOMPLETE,
            Typed::Chains(chains) => chains.iter().any(|c| c.exit_code() == INCOMPLETE),
            Typed::List(listing) => listing.exit_code() == INCOMPLETE,
            Typed::Consumers(report) => report.exit_code() == INCOMPLETE,
            Typed::PackConsumers(report) => report.exit_code() == INCOMPLETE,
            Typed::Packs(_) | Typed::Diffs(_) => false,
        }
    }

    /// The failure of each part that can make the command exit 2, in the order of the documents.
    /// Such a part is a record of `verify`, or a pin or a profile version of `behind`. It is also
    /// a project or a version of a label of `same-release`, or a kind of `list`. For `consumers`,
    /// it is a reading: see [`consumers::failures`]. For a pack version, it is a profile version
    /// whose `consumers` exits 2, or that strata could not read.
    fn errors(&self) -> Vec<Failure> {
        match self {
            Typed::Verify(summary) => summary
                .records
                .iter()
                .filter_map(|r| r.error.as_ref())
                .map(Failure::of_document)
                .collect(),
            Typed::Behind(report) => report
                .pins
                .iter()
                .filter_map(|p| p.error.as_ref())
                .chain(report.profiles.iter().filter_map(|p| p.error.as_ref()))
                .map(Failure::of_document)
                .collect(),
            Typed::Chains(chains) => chains
                .iter()
                .flat_map(|c| {
                    let labels = c.labels.iter().flatten().flat_map(|l| &l.versions);
                    let unread = c.unread.iter().map(|u| &u.error);
                    unread.chain(labels.filter_map(|v| v.error.as_ref()))
                })
                .map(Failure::of_document)
                .collect(),
            Typed::List(listing) => listing.errors.values().map(Failure::of_document).collect(),
            Typed::Consumers(report) => consumers::failures(report),
            Typed::PackConsumers(report) => report
                .profiles
                .iter()
                .filter(|p| p.exit_code() == INCOMPLETE)
                .flat_map(|p| {
                    let error = p.error.iter().map(Failure::of_document);
                    error.chain(p.consumers.iter().flat_map(consumers::failures))
                })
                .collect(),
            Typed::Packs(_) | Typed::Diffs(_) => Vec::new(),
        }
    }
}

impl Typed {
    /// The report of the document, as its command writes it in the format of `renderer`. `None`
    /// for the documents that no one command writes: `same-release` for each other record, and
    /// `compare`, whose report reads the two sides too.
    pub(super) fn report(&self, renderer: &dyn Renderer) -> Option<strata::Result<String>> {
        Some(match self {
            Typed::Verify(summary) => renderer.render_verify_summary(summary),
            Typed::Behind(report) => renderer.render_behind(report, false),
            Typed::List(listing) => renderer.render_list(listing),
            Typed::Consumers(report) => renderer.render_consumers(report),
            Typed::Packs(listing) => renderer.render_packs(listing),
            Typed::PackConsumers(report) => renderer.render_pack_consumers(report),
            Typed::Chains(_) | Typed::Diffs(_) => return None,
        })
    }
}

/// The documents of `read`, with their types. A document that does not read as its type is a
/// failure of the read.
pub(super) fn typed(read: &Read, documents: Vec<Document>) -> Result<Got, Failure> {
    let typed = match read {
        Read::Records | Read::Who(_) => Typed::Verify(Box::new(one(&documents)?)),
        Read::Behind(_) | Read::BehindAll | Read::Impact | Read::Move { .. } => {
            Typed::Behind(Box::new(one(&documents)?))
        }
        Read::Profiles | Read::Clusters | Read::Selects(_) | Read::Registries => {
            Typed::List(Box::new(one(&documents)?))
        }
        Read::Consumers(_) => Typed::Consumers(Box::new(one(&documents)?)),
        Read::Packs { .. } => Typed::Packs(Box::new(one(&documents)?)),
        Read::PackConsumers(_) => Typed::PackConsumers(Box::new(one(&documents)?)),
        Read::SameRelease(_) | Read::OneRelease(_) => Typed::Chains(each(&documents)?),
        Read::Compare(..) | Read::CompareRepave(..) | Read::Releases(_) | Read::Repave(_) => {
            Typed::Diffs(each(&documents)?)
        }
    };
    Ok(Got { documents, typed })
}

/// Each document of `documents`, read into its type.
fn each<T: DeserializeOwned>(documents: &[Document]) -> Result<Vec<T>, Failure> {
    documents.iter().map(|d| of_document(&d.document)).collect()
}

/// The one document of `documents`, read into its type.
fn one<T: DeserializeOwned>(documents: &[Document]) -> Result<T, Failure> {
    match documents {
        [only] => of_document(&only.document),
        _ => Err(Failure {
            words: format!("{} documents, and the read gives one", documents.len()),
            refusal: None,
        }),
    }
}

/// `document`, read into its type.
fn of_document<T: DeserializeOwned>(document: &serde_json::Value) -> Result<T, Failure> {
    T::deserialize(document).map_err(|e| Failure {
        words: format!("the document does not read: {e}"),
        refusal: None,
    })
}

/// The document of `list` in `got`.
pub(super) fn listing_of(got: &Got) -> Option<&Listing> {
    match &got.typed {
        Typed::List(l) => Some(l),
        _ => None,
    }
}

/// The document of `behind` in `got`.
pub(super) fn behind_of(got: &Got) -> Option<&BehindReport> {
    match &got.typed {
        Typed::Behind(b) => Some(b),
        _ => None,
    }
}

/// The document of `packs` in `got`.
pub(super) fn packs_of(got: &Got) -> Option<&PackListing> {
    match &got.typed {
        Typed::Packs(l) => Some(l),
        _ => None,
    }
}

/// The document of `consumers pack:<name>@<version>` in `got`.
pub(super) fn runs_of(got: &Got) -> Option<&PackConsumersReport> {
    match &got.typed {
        Typed::PackConsumers(r) => Some(r),
        _ => None,
    }
}

/// The document of `compare A B` in `got`: the one compare of the read.
pub(super) fn diff_of(got: &Got) -> Option<&Diff> {
    match &got.typed {
        Typed::Diffs(diffs) => diffs.first(),
        _ => None,
    }
}

/// The documents of `same-release` in `got`.
pub(super) fn chains_of(got: &Got) -> Option<&[Chain]> {
    match &got.typed {
        Typed::Chains(c) => Some(c.as_slice()),
        _ => None,
    }
}
