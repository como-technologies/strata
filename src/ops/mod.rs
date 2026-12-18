//! The operations the CLI exposes, without argument parsing, printing, or exit codes.
//!
//! Each command has a module of its own: `snapshot`, `compare`, `verify`, `same_release`,
//! `consumers`, `list`, `packs`, and `report`. `holder` makes the record of a cluster, an edge
//! host, or a cluster group. `sides` gives the project of each side of `compare` and
//! `same-release`. `scope` gives the client of each project that an operation reads, and
//! `in_project` reads a ref that names its project. `version_defaults` reads the default values of
//! the versions of a pack for `compare` and `verify`.

use crate::error::Error;
use crate::reference::Ref;

mod behind;
mod compare;
mod consumer_list;
mod consumers;
mod fleet;
mod holder;
mod in_project;
mod list;
mod live;
mod packs;
mod repave;
mod report;
mod same_release;
mod scope;
mod sides;
mod snapshot;
mod source;
mod unread_project;
mod validate;
mod verify;
mod version_defaults;

pub use behind::*;
pub use compare::*;
pub use consumer_list::*;
pub use consumers::*;
pub use fleet::*;
pub use holder::*;
pub use list::*;
pub use packs::*;
pub use repave::*;
pub use report::*;
pub use same_release::*;
pub use scope::scope_of;
use scope::{client_for, connected};
pub use sides::*;
pub use snapshot::*;
pub use source::*;
pub use unread_project::UnreadProject;
pub use validate::*;
pub use verify::*;
pub use version_defaults::read_version_defaults;

// the command line writes each record through this public path, and names the records of its
// arguments through the others. The terminal UI reads its glob with `record_files`.
pub use crate::file::{expand_records, is_pattern, record_files, write_file};

/// The refusal of a command that reads one object, for a ref that names a set of clusters.
fn names_a_set(reference: &Ref) -> Error {
    Error::Usage {
        message: format!(
            "{reference} names a set of clusters, and this command reads one: \
             `strata snapshot {reference} --dir DIR` records each cluster, and \
             `strata list clusters` lists them"
        ),
    }
}
