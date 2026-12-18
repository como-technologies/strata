//! The answer of each read, as the UI keeps it: the documents, and the same documents read into
//! the types of strata.

use serde::de::DeserializeOwned;
use strata::diff::Diff;
use strata::ops::{BehindReport, Chain, ConsumersReport, Listing, VerifySummary};

use crate::failure::Failure;
use crate::profiles;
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
    /// that gave its documents has the failure of each row of them that is an error. Empty while
    /// the read runs, and for a read that works.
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
    /// The document of `consumers`.
    Consumers(Box<ConsumersReport>),
    /// The documents of `compare`, one for each compare of the read.
    Diffs(Vec<Diff>),
}

impl Typed {
    /// The failure of each row that strata could not check, in the order of the rows. Such a row
    /// is a record of `verify`, or the audit log of `--who`. It is also a pin or a profile version
    /// of `behind`, or a project of `same-release`. It is also a kind, a cluster, or a profile
    /// version of `list`, or a consumer or a search of `consumers`. A document of `compare` has no
    /// such row.
    pub(super) fn failures(&self) -> Vec<Failure> {
        match self {
            Typed::Verify(summary) => summary
                .records
                .iter()
                .filter_map(|record| {
                    if let Some(error) = &record.error {
                        return Some(Failure::of_document(error));
                    }
                    let verify = record.diff.as_ref().and_then(|d| d.verify.as_ref())?;
                    verify.who_error.as_deref().map(Failure::of_reason)
                })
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
                .flat_map(|c| &c.unread)
                .map(|u| Failure::of_document(&u.error))
                .collect(),
            Typed::List(listing) => listing
                .errors
                .values()
                .chain(
                    listing
                        .clusters
                        .iter()
                        .flatten()
                        .filter_map(|c| c.error.as_ref()),
                )
                .chain(
                    listing
                        .profiles
                        .iter()
                        .flatten()
                        .filter_map(|p| p.error.as_ref()),
                )
                .map(Failure::of_document)
                .collect(),
            Typed::Consumers(report) => profiles::failed_readings(report)
                .into_iter()
                .map(|(_, error)| Failure::of_document(error))
                .collect(),
            Typed::Diffs(_) => Vec::new(),
        }
    }
}

/// The documents of `read`, with their types. A document that does not read as its type is a
/// failure of the read.
pub(super) fn typed(read: &Read, documents: Vec<Document>) -> Result<Got, Failure> {
    let typed = match read {
        Read::Records | Read::Who(_) => Typed::Verify(Box::new(one(&documents)?)),
        Read::Behind(_) | Read::BehindAll => Typed::Behind(Box::new(one(&documents)?)),
        Read::Profiles | Read::Clusters | Read::Selects(_) => {
            Typed::List(Box::new(one(&documents)?))
        }
        Read::Consumers(_) => Typed::Consumers(Box::new(one(&documents)?)),
        Read::SameRelease(_) => Typed::Chains(each(&documents)?),
        Read::Compare(..) | Read::Releases(_) => Typed::Diffs(each(&documents)?),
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
