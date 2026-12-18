//! The screen `:registries`: one row for each registry in the scope, from `list registries`.
//!
//! A row opens the packs of the registry that the records and the profile versions of the scope
//! name, on the screen `:packs`.

use strata::ops::Listing;

use crate::table::{REGISTRY_COLUMN, TableRow};

/// The headings of the columns of the table.
pub const COLUMNS: [&str; 3] = [REGISTRY_COLUMN, "KIND", "UID"];

/// The rows of `listing`, by name, with the uid of each registry as its key.
pub(crate) fn rows(listing: &Listing) -> Vec<TableRow> {
    listing
        .registries
        .iter()
        .flatten()
        .map(|r| TableRow {
            key: r.uid.clone(),
            cells: vec![
                r.name.clone(),
                r.kind
                    .as_ref()
                    .map(|k| k.as_str().to_string())
                    .unwrap_or_default(),
                r.uid.clone(),
            ],
        })
        .collect()
}
