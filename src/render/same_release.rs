//! The lines of `same-release`: the word and the detail of each pair, and the verdict of the
//! chain.

use std::collections::BTreeSet;

use super::changes::status_word;
use super::list::{error_text, side_projects};
use super::notes::{macros_changed_note, macros_not_compared_note, masked_sentence};
use super::verdict::Verdict;
use super::{count_of, short};
use crate::closed_set::impl_texts;
use crate::diff::{Diff, Status};
use crate::ops::{Chain, Label, LabelVersion, Pair, PairStatus, RecordStatus};
use crate::text::{and_list, name_or_uid};

/// The status word of a pair, as the text reports print it.
pub(crate) fn pair_word(status: PairStatus) -> &'static str {
    match status {
        PairStatus::Identical => "IDENTICAL",
        PairStatus::SameContent => "SAME CONTENT",
        PairStatus::RegistryMove => "REGISTRY MOVE",
        PairStatus::Renumber => "RENUMBER",
        PairStatus::Different => "DIFFERENT",
        PairStatus::UnknownUpstream => "NO DIGEST",
    }
}

/// The status word of a record, as the text reports print it: on the line of its verdict, and in
/// the row of the summary.
pub(crate) fn record_word(status: RecordStatus) -> &'static str {
    match status {
        RecordStatus::Unchanged => "OK",
        RecordStatus::Drifted => "DRIFT",
        RecordStatus::Unverified => "UNVERIFIED",
        RecordStatus::Error => "ERROR",
    }
}

/// The word of a diff: `IDENTICAL`, `SAME CONTENT`, or `CHANGED`.
///
/// The roots of the same content differ only by the tag name of a pack, or by the uid that
/// Palette mints.
pub(crate) fn diff_word(d: &Diff) -> &'static str {
    if d.same {
        pair_word(PairStatus::Identical)
    } else if d.same_content {
        pair_word(PairStatus::SameContent)
    } else {
        status_word(Status::Changed)
    }
}

/// The short sentence after a pair's status.
pub(crate) fn pair_detail(p: &Pair) -> String {
    match p.status {
        PairStatus::Identical => format!("root {}", short(&p.root_a)),
        PairStatus::SameContent if p.packs_retagged > 0 => format!(
            "root {} -> {}, {} pinned under another tag name, the same build",
            short(&p.root_a),
            short(&p.root_b),
            count_of(p.packs_retagged, "pack")
        ),
        PairStatus::SameContent => format!(
            "root {} -> {}, only the packUid that Palette mints differs",
            short(&p.root_a),
            short(&p.root_b)
        ),
        PairStatus::RegistryMove => {
            format!(
                "{} re-pinned, same configuration",
                count_of(p.packs_repinned, "pack")
            )
        }
        PairStatus::Renumber if p.packs_repinned > 0 => format!(
            "{} renumbered, {} re-pinned, same configuration",
            count_of(p.renumbers.len(), "pack"),
            count_of(p.packs_repinned, "pack")
        ),
        PairStatus::Renumber => format!(
            "{} renumbered, same configuration",
            count_of(p.renumbers.len(), "pack")
        ),
        PairStatus::Different | PairStatus::UnknownUpstream => {
            format!("root {} -> {}", short(&p.root_a), short(&p.root_b))
        }
    }
}

/// The fact of a renumber whose two archives hold the same files, but for the version in
/// `pack.json` or in `Chart.yaml`.
const ARCHIVE_SAME: &str = "archive: same files";

/// The fact of a renumber whose two archives differ in another file. A reason names the file.
const ARCHIVE_CHANGED: &str = "archive: other files";

/// The fact of a renumber whose file in a download is no archive, or is not in the download. A
/// reason names the version and what the file holds.
const ARCHIVE_NOT_READABLE: &str = "archive: not readable";

/// The fact of a renumber whose two archives strata did not compare.
const ARCHIVE_NOT_COMPARED: &str = "archive: not compared";

/// `project <a> -> <b>`: the projects of the two records of the pair at `index` of `c`, when
/// the two differ. See [`side_projects`]. The pair at `index` compares the record at `index`
/// with the record after it.
pub(crate) fn pair_projects(c: &Chain, index: usize) -> Option<String> {
    let (a, b) = (c.records.get(index)?, c.records.get(index + 1)?);
    side_projects(&a.project_uid, &b.project_uid).map(|(a, b)| format!("project {a} -> {b}"))
}

/// One line for each renumber of a pair: `<name>  <old> -> <new>`, with its facts in brackets.
///
/// The facts are a move from a pre-release to its final version, and what strata found in the two
/// archives. That is the same files, another file, a file that is no archive, or no compare. See
/// [`Pair::archives_compared`], [`Pair::archives_changed`], [`Pair::archives_not_readable`], and
/// [`Pair::archives_not_compared`].
pub(crate) fn renumber_lines(p: &Pair) -> Vec<String> {
    let compared: BTreeSet<&str> = p.archives_compared.iter().map(String::as_str).collect();
    let changed: BTreeSet<&str> = p.archives_changed.iter().map(|c| c.key.as_str()).collect();
    let not_readable: BTreeSet<&str> = p
        .archives_not_readable
        .iter()
        .map(|n| n.key.as_str())
        .collect();
    let not_compared: BTreeSet<&str> = p.archives_not_compared.iter().map(String::as_str).collect();
    p.renumbers
        .iter()
        .map(|r| {
            let mut facts = Vec::new();
            if r.pre_release_to_final {
                facts.push("pre-release to final");
            }
            if compared.contains(r.key.as_str()) {
                facts.push(ARCHIVE_SAME);
            } else if changed.contains(r.key.as_str()) {
                facts.push(ARCHIVE_CHANGED);
            } else if not_readable.contains(r.key.as_str()) {
                facts.push(ARCHIVE_NOT_READABLE);
            } else if not_compared.contains(r.key.as_str()) {
                facts.push(ARCHIVE_NOT_COMPARED);
            }
            let line = format!("{}  {} -> {}", r.name, r.old, r.new);
            if facts.is_empty() {
                line
            } else {
                format!("{line} ({})", facts.join("; "))
            }
        })
        .collect()
}

/// The notes under a pair that do not change its status.
///
/// A note names a macro with another value on each side, a macro that strata does not compare, or
/// a pack with a masked value.
pub(crate) fn pair_notes(p: &Pair) -> Vec<String> {
    macros_changed_note(&p.macros_changed)
        .into_iter()
        .chain(macros_not_compared_note(&p.macros_not_compared))
        .chain(p.masked.iter().map(|m| masked_sentence(&m.key, &m.paths)))
        .collect()
}

/// `SAME RELEASE: 2 pairs passed`, or `NOT THE SAME RELEASE: 1 of 2 pairs failed`. One pair is
/// a pair, not `1 pairs`: the reports count in the singular for one.
pub(crate) fn chain_verdict(c: &Chain) -> String {
    if c.same {
        let passed = count_of(c.summary.passed, "pair");
        Verdict::SameRelease.line(&format!("{passed} passed"))
    } else {
        let pairs = count_of(c.summary.pairs, "pair");
        Verdict::NotSameRelease.line(&format!("{} of {pairs} failed", c.summary.failed))
    }
}

/// The word of a label of `same-release --labels`, after the versions of the label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelWord {
    /// Each version is the same release as the first.
    Same,
    /// A version is not the same release as the first.
    Different,
    /// Strata could not read a version.
    NotChecked,
}

// A label with a version that differs has the word of a pair that differs. A label with a version
// that strata could not read has the word of the verdict.
impl_texts!(pub LabelWord {
    Same => "SAME",
    Different => pair_word(PairStatus::Different),
    NotChecked => Verdict::NotChecked.as_str(),
});

impl LabelWord {
    /// The word of the label `l`: [`LabelWord::Same`] when each version is the same release as
    /// the first, and [`LabelWord::Different`] when a version is not. Else strata could not read a
    /// version.
    pub(crate) fn of(l: &Label) -> LabelWord {
        if l.same {
            LabelWord::Same
        } else if l.versions.iter().any(LabelVersion::differs) {
            LabelWord::Different
        } else {
            LabelWord::NotChecked
        }
    }
}

/// `<uid> (tenant)` or `<uid> (project <name>)`: a version of a label with its scope, or with
/// its project for a version of a project.
pub(crate) fn label_version(v: &LabelVersion) -> String {
    match (&v.project, v.scope) {
        (Some(p), _) => format!("{} (project {})", v.uid, name_or_uid(&p.name, &p.uid)),
        (None, Some(scope)) => format!("{} ({scope})", v.uid),
        (None, None) => v.uid.clone(),
    }
}

/// Each fact of a label, with the uid of its version. A fact is a reason of a version that differs
/// from the first, or the error of a version that strata could not read. The reasons come first.
/// A label that is `SAME` has no fact.
pub(crate) fn label_facts(l: &Label) -> Vec<(&str, String)> {
    let reasons = l
        .versions
        .iter()
        .flat_map(|v| v.reasons.iter().map(|r| (v.uid.as_str(), r.clone())));
    let errors = l.versions.iter().filter_map(|v| {
        let error = v.error.as_ref()?;
        let message = error_text(Some(error));
        Some((v.uid.as_str(), format!("not read: {message}")))
    });
    reasons.chain(errors).collect()
}

/// `project <name> not read: <message>`, for each project whose profile versions strata could
/// not read.
pub(crate) fn unread_project_lines(c: &Chain) -> Vec<String> {
    c.unread
        .iter()
        .map(|p| {
            let message = error_text(Some(&p.error));
            format!(
                "project {} not read: {message}",
                name_or_uid(&p.name, &p.uid)
            )
        })
        .collect()
}

/// The verdict of `--labels`, such as `NOT THE SAME RELEASE: 1 of 1 label failed, in dev and prod`.
///
/// It names each project that strata searched. When strata could not read a project or a version,
/// it starts with `NOT CHECKED: strata could not read`.
pub(crate) fn labels_verdict(c: &Chain, labels: &[Label]) -> String {
    let names = |projects: Vec<(&String, &String)>| {
        let names: Vec<&str> = projects
            .into_iter()
            .map(|(name, uid)| name_or_uid(name, uid))
            .collect();
        and_list(&names)
    };
    let searched = names(c.projects.iter().map(|p| (&p.name, &p.uid)).collect());
    let place = if searched.is_empty() {
        String::new()
    } else {
        format!(", in {searched}")
    };
    let failed = labels
        .iter()
        .filter(|l| l.versions.iter().any(LabelVersion::differs))
        .count();
    let failed_part = format!("{failed} of {} failed", count_of(labels.len(), "label"));
    if c.unread_any() {
        let versions = labels
            .iter()
            .flat_map(|l| &l.versions)
            .filter(|v| v.error.is_some())
            .count();
        let mut unread = Vec::new();
        if !c.unread.is_empty() {
            let projects = names(c.unread.iter().map(|p| (&p.name, &p.uid)).collect());
            unread.push(format!("the profiles of {projects}"));
        }
        if versions > 0 {
            unread.push(count_of(versions, "version"));
        }
        let mut detail = format!("strata could not read {}", and_list(&unread));
        if failed > 0 {
            detail.push_str(&format!(", and {failed_part}"));
        }
        Verdict::NotChecked.line(&detail)
    } else if failed > 0 {
        Verdict::NotSameRelease.line(&format!("{failed_part}{place}"))
    } else if labels.is_empty() {
        Verdict::SameRelease.line(&format!("no label names two versions{place}"))
    } else {
        let passed = count_of(labels.len(), "label");
        Verdict::SameRelease.line(&format!("{passed} passed{place}"))
    }
}
