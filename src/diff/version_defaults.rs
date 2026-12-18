//! The values of a pack that came with its new version.
//!
//! A value came with the new version when its default changed in the registry between the two
//! versions, and the record does not set it. So its leaf is also a leaf of the diff of the default
//! values of the two versions. The two leaves have the same path, the same old value, and the same
//! new value. A person changed each other leaf. The ops read the default values from Palette: see
//! [`ops::read_version_defaults`](crate::ops::read_version_defaults).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::leaf::{Leaf, leaf_diff};
use super::pack::{PackDiff, ValuesDiff};
use crate::closed_set::impl_closed_set;
use crate::content::canon::{Canon, canon_yaml};

/// Whether strata read the default values of the two versions of a pack whose version moves: see
/// [`ValuesDiff::version_defaults`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum VersionDefaults {
    /// Strata read them. Each leaf that came with the new version has `fromNewVersion`.
    Read,
    /// Strata did not read them, because no side of the command connects to Palette: each side is
    /// a record file.
    NoConnection,
    /// Strata did not read them, because Palette gives no default values for a version that parse
    /// as YAML. A pack that Palette makes at the create has no pack uid. Palette answers 404 for a
    /// pack version that it no longer has.
    NotServed,
}

impl_closed_set!(VersionDefaults {
    Read => "read",
    NoConnection => "no-connection",
    NotServed => "not-served",
});

impl ValuesDiff {
    /// The count of the leaves that came with the new version: see [`Leaf::from_new_version`].
    pub fn from_new_version(&self) -> usize {
        self.diff.iter().filter(|l| l.from_new_version).count()
    }

    /// Mark each leaf that came with the new version. `a` and `b` are the default values of the
    /// two versions, as YAML text, or `None` when Palette gives none.
    ///
    /// The result is [`VersionDefaults::Read`] when both sides parse. Else it is
    /// [`VersionDefaults::NotServed`], and no leaf has the mark.
    pub(crate) fn mark_new_version(&mut self, a: Option<&str>, b: Option<&str>) -> VersionDefaults {
        let (Some(a), Some(b)) = (a.and_then(parsed), b.and_then(parsed)) else {
            return VersionDefaults::NotServed;
        };
        let moved = leaf_diff(&a, &b);
        for l in &mut self.diff {
            l.from_new_version = moved.iter().any(|m| same_change(m, l));
        }
        VersionDefaults::Read
    }
}

impl PackDiff {
    /// The pack uid of side A and of side B, when strata reads the default values of the two
    /// versions. The version moves, and the values changed and parse.
    ///
    /// A manifest pack comes from no registry, so its versions have no default values, and the
    /// result is `None`. A uid is empty for a pack that Palette makes at the create.
    pub(crate) fn version_uids(&self) -> Option<(String, String)> {
        let (Some(a), Some(b)) = (&self.a, &self.b) else {
            return None;
        };
        let v = &self.values;
        let from_registries = !a.registry_uid.is_empty() && !b.registry_uid.is_empty();
        (a.version != b.version
            && from_registries
            && v.changed
            && v.parseable
            && !v.diff.is_empty())
        .then(|| (a.pack_uid.clone(), b.pack_uid.clone()))
    }
}

/// The canonical form of the default values `text`, as a record holds the values of a pack. None
/// when the text does not parse as YAML.
fn parsed(text: &str) -> Option<Value> {
    match canon_yaml(text) {
        Canon::Parsed(v) => Some(v),
        Canon::Unparseable(_) => None,
    }
}

/// True when the leaves `x` and `y` are one change: the same op, the same path, and the same value
/// on each side.
fn same_change(x: &Leaf, y: &Leaf) -> bool {
    x.op == y.op && x.segments == y.segments && x.old == y.old && x.new == y.new
}

#[cfg(test)]
mod tests;
