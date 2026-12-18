//! The readings of a document of `consumers` that failed.
//!
//! `:profiles` holds this document for a profile version. `:packs` holds one in each profile
//! version that pins a pack version. Each screen counts and draws the failed readings of the
//! document with this module. So a read with a failed reading fails on each screen, as the exit of
//! `consumers` says.

use serde_json::Value;
use strata::ops::ConsumersReport;

use crate::failure::Failure;

/// The failure of each reading of `report` that failed. The consumers that strata could not read
/// come first, then the searches, in the order of the document.
pub fn failures(report: &ConsumersReport) -> Vec<Failure> {
    let consumers = report.consumers.iter().filter_map(|c| c.error.as_ref());
    let searches = failed_searches(report).into_iter().map(|(_, error)| error);
    consumers
        .chain(searches)
        .map(Failure::of_document)
        .collect()
}

/// The text of each search of `report` that failed: what the search reads, and the error code of
/// Palette. A consumer that strata could not read has its error on its own line.
pub fn failed_search_texts(report: &ConsumersReport) -> Vec<String> {
    failed_searches(report)
        .into_iter()
        .map(|(what, error)| format!("{what}: {}", Failure::of_document(error).words))
        .collect()
}

/// The error document of each search of `report` that failed, with what the search reads, in the
/// order of the document.
fn failed_searches(report: &ConsumersReport) -> Vec<(String, &Value)> {
    let clusters = &report.clusters_read;
    let projects = report.projects_read.as_ref();
    let searches = [
        ("the cluster search", clusters.error.as_ref()),
        ("the cluster groups", clusters.groups_error.as_ref()),
        ("the edge hosts", report.edge_hosts_read.error.as_ref()),
        (
            "the search of the tenant",
            projects.and_then(|p| p.tenant_error.as_ref()),
        ),
        (
            "the project listing",
            projects.and_then(|p| p.error.as_ref()),
        ),
    ]
    .into_iter()
    .filter_map(|(what, error)| Some((what.to_string(), error?)));
    let unread = projects.into_iter().flat_map(|p| &p.unread).map(|u| {
        let name = if u.name.is_empty() { &u.uid } else { &u.name };
        (format!("project {name}"), &u.error)
    });
    searches.chain(unread).collect()
}
