//! The readings of a document of `consumers` that failed.
//!
//! `:profiles` holds this document for a profile version. `:packs` holds one in each profile
//! version that pins a pack version. Each screen counts and draws the failed readings of the
//! document with this module. A read with a failed reading fails when `consumers` exits 2 on its
//! document: strata found no consumer, so a consumer can be missing.

use serde_json::Value;
use strata::ops::ConsumersReport;
use strata::render::count_of;

use crate::failure::Failure;

/// The failure of each reading of `report` that failed.
///
/// The consumers that strata could not read come first, then the searches, in the order of the
/// document. Then come the clusters that strata could not read, which the document only counts.
pub fn failures(report: &ConsumersReport) -> Vec<Failure> {
    let consumers = report.consumers.iter().filter_map(|c| c.error.as_ref());
    let searches = failed_searches(report).into_iter().map(|(_, error)| error);
    let errors = consumers.chain(searches).map(Failure::of_document);
    errors.chain(unread_clusters(report)).collect()
}

/// The text of each search of `report` that failed: what the search reads, and the error code of
/// Palette.
///
/// The count of the clusters that strata could not read comes last. A consumer that strata could
/// not read has its error on its own line.
pub fn failed_search_texts(report: &ConsumersReport) -> Vec<String> {
    let searches = failed_searches(report)
        .into_iter()
        .map(|(what, error)| format!("{what}: {}", Failure::of_document(error).words));
    searches
        .chain(unread_clusters(report).map(|f| f.words))
        .collect()
}

/// The failure of the clusters that strata could not read for the profiles that they apply:
/// `clustersRead.unread`. The document gives no error for them. `None` when strata read each one.
fn unread_clusters(report: &ConsumersReport) -> Option<Failure> {
    let unread = report.clusters_read.unread;
    (unread > 0).then(|| Failure {
        words: format!("strata could not read {}", count_of(unread, "cluster")),
        refusal: None,
    })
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
