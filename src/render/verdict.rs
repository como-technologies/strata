//! The word that starts the line of a verdict, such as `SAME RELEASE:`.

use crate::closed_set::impl_texts;

/// The word that starts the verdict of `same-release`, and the line of `consumers` that names
/// each project that strata could not search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Each pair or each label holds one release.
    SameRelease,
    /// A pair or a label holds two releases.
    NotSameRelease,
    /// Strata could not read a part of what the command checks.
    NotChecked,
}

impl_texts!(pub Verdict {
    SameRelease => "SAME RELEASE",
    NotSameRelease => "NOT THE SAME RELEASE",
    NotChecked => "NOT CHECKED",
});

impl Verdict {
    /// The line of the verdict: the word, a colon, and `detail`. An example is
    /// `SAME RELEASE: 2 pairs passed`.
    pub fn line(self, detail: &str) -> String {
        format!("{}: {detail}", self.as_str())
    }
}
