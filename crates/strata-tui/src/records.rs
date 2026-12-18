//! The screen `:records`: one row for each record of the glob, with the answer of `verify`, and
//! the detail of a row.
//!
//! The rows and the detail come from the documents of the commands, as `--json` prints them. This
//! module reads those documents, and holds no rule of strata. The one rule is [`Finding::of`],
//! the kind of a change, as the observer names it.

use serde_json::Value;
use strata::closed_set::ClosedSet;
use strata::diff::Verify;
use strata::ops::{BehindReport, Chain, Pin, RecordStatus, VerifiedRecord, VerifySummary};
use strata::render;

use crate::detail::{Line, Part, READING, part_lines};
use crate::failure::Failure;
use crate::packs::{self, PackName};
use crate::table::TableRow;

/// The kind of a change that `verify` finds for a record, as the findings of the observer name it.
///
/// The kinds answer the question "Does Palette still have the version that I recorded?".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    /// The version holds other content than the record.
    PublishedChanged,
    /// Another version replaced the recorded version under its uid.
    Overwritten,
    /// The recorded version has another name now.
    Renamed,
    /// Palette no longer holds the object of the record.
    Gone,
}

strata::impl_texts!(pub Finding {
    PublishedChanged => "published-changed",
    Overwritten => "overwritten",
    Renamed => "renamed",
    Gone => "gone",
});

impl Finding {
    /// The kind of the change that `record` shows. `None` when the record did not drift.
    pub fn of(record: &VerifiedRecord) -> Option<Finding> {
        let verify = record.diff.as_ref().and_then(|d| d.verify.as_ref());
        Finding::of_verify(record.status, verify)
    }

    /// The kind of the change of a record with `status`, from `verify`, the verdict in its diff.
    ///
    /// The rule is the one of the findings of the observer: `overwrittenBy`, then `renamedTo`,
    /// then `gone`, and each other drift is `published-changed`.
    pub fn of_verify(status: RecordStatus, verify: Option<&Verify>) -> Option<Finding> {
        if status != RecordStatus::Drifted {
            return None;
        }
        Some(match verify {
            Some(v) if v.overwritten_by.is_some() => Finding::Overwritten,
            Some(v) if v.renamed_to.is_some() => Finding::Renamed,
            Some(v) if v.gone => Finding::Gone,
            _ => Finding::PublishedChanged,
        })
    }
}

/// The headings of the columns of the table.
pub const COLUMNS: [&str; 4] = ["RECORD", "SUBJECT", "STATUS", "FINDING"];

/// One row of the screen: a record file, and the answer of `verify` for it.
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    /// The record file, as the glob gives it.
    pub path: &'a str,
    /// The row of the document of `verify` for the file, when a read gave it.
    pub record: Option<&'a VerifiedRecord>,
}

impl Row<'_> {
    /// The row of the table, with the path as its key. `waiting` is true while the read of the
    /// screen runs.
    pub fn table_row(&self, waiting: bool) -> TableRow {
        TableRow {
            key: self.path.to_string(),
            cells: self.cells(waiting).to_vec(),
        }
    }

    /// The text of each column.
    fn cells(&self, waiting: bool) -> [String; 4] {
        let Some(record) = self.record else {
            let status = if waiting { READING } else { "" };
            return [
                self.path.to_string(),
                String::new(),
                status.to_string(),
                String::new(),
            ];
        };
        let finding = match (&record.error, Finding::of(record)) {
            (Some(error), _) => Failure::of_document(error).words,
            (None, Some(finding)) => finding.as_str().to_string(),
            (None, None) => String::new(),
        };
        let status = if waiting {
            READING
        } else {
            record.status.as_str()
        };
        [
            self.path.to_string(),
            record.subject.clone(),
            status.to_string(),
            finding,
        ]
    }
}

/// The rows of `paths`, the files of the glob, with their rows of `summary` when a read gave it.
pub fn rows<'a>(paths: &'a [String], summary: Option<&'a VerifySummary>) -> Vec<Row<'a>> {
    paths
        .iter()
        .map(|path| Row {
            path,
            record: summary.and_then(|s| s.records.iter().find(|r| &r.path == path)),
        })
        .collect()
}

/// The parts of the detail of one row: the documents of its reads.
#[derive(Debug, Clone, Copy)]
pub struct Detail<'a> {
    /// The row.
    pub row: Row<'a>,
    /// `verify RECORD --who`.
    pub who: Part<'a, VerifySummary>,
    /// `behind RECORD`.
    pub behind: Part<'a, BehindReport>,
    /// `same-release RECORD OTHER` for each other record.
    pub same: Part<'a, [Chain]>,
    /// `behind RECORD --pin LAYER/NAME`, after `a` on the pack line of the key `LAYER/NAME`: the
    /// key, and the answer of Palette about the move. `None` before `a`.
    pub moved: Option<(&'a str, Part<'a, BehindReport>)>,
}

impl<'a> Detail<'a> {
    /// The lines of the detail, part by part.
    pub fn lines(&self) -> Vec<Line> {
        let mut lines = self.findings();
        lines.push(Line::Heading(format!(
            "who changed it: strata verify {} --who",
            self.row.path
        )));
        lines.extend(part_lines(self.who, who_lines));
        lines.push(Line::Heading(format!(
            "newer versions: strata behind {} --no-impact",
            self.row.path
        )));
        lines.extend(part_lines(self.behind, behind_lines));
        if let Some((pin, answer)) = self.moved {
            lines.push(Line::Heading(format!(
                "the answer of Palette about the move: strata behind {} --pin {pin}",
                self.row.path
            )));
            lines.extend(part_lines(answer, asked_lines));
        }
        lines.push(Line::Heading(format!(
            "one release with it: strata same-release {} OTHER",
            self.row.path
        )));
        lines.extend(part_lines(self.same, same_lines));
        lines
    }

    /// The pack of each pack line of the detail, in the order of the lines: each pin of the record.
    /// Enter opens the pack that `j` and `k` select.
    pub fn packs(&self) -> Vec<PackName> {
        let pins = self.pins().into_iter();
        pins.filter_map(|p| PackName::new(&p.name, &p.registry, &p.registry_uid))
            .collect()
    }

    /// The pin of each pack line of the detail, in the order of the lines. `a` asks Palette about
    /// the move of the pin that `j` and `k` select.
    pub fn pins(&self) -> Vec<&'a Pin> {
        match self.behind {
            Part::Got(report) => report.pins.iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The findings of `verify` for the row.
    fn findings(&self) -> Vec<Line> {
        let mut lines = vec![Line::Heading(format!(
            "findings: strata verify {}",
            self.row.path
        ))];
        let Some(record) = self.row.record else {
            lines.push(Line::Text(READING.to_string()));
            return lines;
        };
        if let Some(error) = &record.error {
            lines.push(Line::Failed(Failure::of_document(error).words));
            return lines;
        }
        let mut head = format!("{}  {}", record.subject, record.status.as_str());
        if let Some(finding) = Finding::of(record) {
            head.push_str(&format!("  {}", finding.as_str()));
        }
        if let (Some(impact), Some(packs)) = (record.max_impact, record.packs_changed) {
            head.push_str(&format!(
                "  impact {}  packs changed {packs}",
                impact.as_str()
            ));
        }
        lines.push(Line::Text(head));
        let verify = record.diff.as_ref().and_then(|d| d.verify.as_ref());
        if let Some(v) = verify {
            let facts = [
                v.overwritten_by
                    .as_ref()
                    .map(|to| format!("overwritten by {to}")),
                v.renamed_to.as_ref().map(|to| format!("renamed to {to}")),
                v.deleted_at.as_ref().map(|at| format!("deleted at {at}")),
            ];
            lines.extend(facts.into_iter().flatten().map(Line::Text));
        }
        if let Some(at) = &record.last_modified {
            lines.push(Line::Text(format!("last modified at {at}")));
        }
        lines
    }
}

/// Each write of the audit log since the record, oldest first.
fn who_lines(summary: &VerifySummary) -> Vec<Line> {
    let verify = summary
        .records
        .first()
        .and_then(|r| r.diff.as_ref())
        .and_then(|d| d.verify.as_ref());
    let Some(verify) = verify else {
        return vec![Line::Text(
            "the record did not drift, so strata reads no write".to_string(),
        )];
    };
    if let Some(reason) = &verify.who_error {
        return vec![Line::Failed(Failure::of_reason(reason).words)];
    }
    let writes = verify.who.as_deref().unwrap_or_default();
    if writes.is_empty() {
        return vec![Line::Text(
            "the audit log holds no write since the record".to_string(),
        )];
    }
    writes
        .iter()
        .map(|w| {
            Line::Text(format!(
                "{}  {}  {}  {}",
                w.time, w.actor, w.action, w.summary
            ))
        })
        .collect()
}

/// Each pin of the record, as a pack line that opens the screen `:packs`, with its newest version
/// when it is behind. Then each profile version that is behind. Also each one that strata could
/// not check, with the error code of Palette.
fn behind_lines(report: &BehindReport) -> Vec<Line> {
    // `behind` reads only a pin of a registry, so each pin is a pack line
    let pins = report.pins.iter().map(|p| {
        let opens = PackName::new(&p.name, &p.registry, &p.registry_uid);
        packs::line(opens.as_ref(), pin_text(p))
    });
    let profiles = report.profiles.iter().filter_map(|p| {
        let newest = p.newer.first().filter(|_| p.behind);
        let head = format!("profile {} {}", p.name, p.version);
        behind_line(head, newest.map(|n| n.version.as_str()), p.error.as_ref())
    });
    let mut lines: Vec<Line> = pins.chain(profiles).collect();
    let newer = report.pins.iter().any(|p| p.behind || p.error.is_some())
        || report
            .profiles
            .iter()
            .any(|p| p.behind || p.error.is_some());
    if !newer {
        lines.push(Line::Text("no newer version".to_string()));
    }
    lines
}

/// The text of the pack line of `pin`: its name and its version. Then the reason that strata could
/// not check it, or its newest version when it is behind.
fn pin_text(pin: &Pin) -> String {
    let head = format!("pack {} {}", pin.name, pin.version);
    match (&pin.error, pin.newer.first().filter(|_| pin.behind)) {
        (Some(error), _) => format!("{head}: {}", Failure::of_document(error).words),
        (None, Some(newest)) => format!("{head} -> {}", newest.version),
        (None, None) => head,
    }
}

/// The line of a pin or a profile version of `behind`, which `head` names. It gives `error`, the
/// reason that strata could not check it, or `newest`, its newest version. `None` for a version
/// that is current.
fn behind_line(head: String, newest: Option<&str>, error: Option<&Value>) -> Option<Line> {
    match (error, newest) {
        (Some(error), _) => Some(Line::Failed(format!(
            "{head}: {}",
            Failure::of_document(error).words
        ))),
        (None, Some(newest)) => Some(Line::Text(format!("{head} -> {newest}"))),
        (None, None) => None,
    }
}

/// The answer of `behind --pin` about the move of each pin of the pack. Each pin comes first, with
/// its newest version or the reason that strata could not check it. Then the lines of its move, as `behind`
/// writes them: the bump, what strata checks, and the answer of Palette. A pin that is current
/// has no move, so strata asks Palette nothing about it.
fn asked_lines(report: &BehindReport) -> Vec<Line> {
    let lines: Vec<Line> = report
        .pins
        .iter()
        .flat_map(|pin| {
            let head = match &pin.error {
                Some(_) => Line::Failed(pin_text(pin)),
                None => Line::Text(pin_text(pin)),
            };
            let answer = render::move_lines(pin).into_iter();
            std::iter::once(head).chain(answer.map(|line| Line::Text(format!("  {line}"))))
        })
        .collect();
    if lines.is_empty() {
        vec![Line::Text(
            "the record pins no version of the pack".to_string(),
        )]
    } else {
        lines
    }
}

/// Each other record, with the status of its pair with the row.
fn same_lines(chains: &[Chain]) -> Vec<Line> {
    let lines: Vec<Line> = chains
        .iter()
        .flat_map(|c| &c.pairs)
        .map(|p| Line::Text(format!("{}  {}", p.b, p.status.as_str())))
        .collect();
    if lines.is_empty() {
        vec![Line::Text("the glob holds no other record".to_string())]
    } else {
        lines
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The verdict of a drift, with the fields of `fields`.
    fn verdict(fields: serde_json::Value) -> Verify {
        let mut verify = json!({
            "status": "drifted",
            "uid": "64f0000000000000000000a1",
            "recordedAt": "2026-09-17T09:30:00Z",
            "checkedAt": "2026-09-17T09:30:00Z",
        });
        for (key, value) in fields.as_object().unwrap() {
            verify[key] = value.clone();
        }
        serde_json::from_value(verify).unwrap()
    }

    #[test]
    fn a_drift_names_its_kind_as_the_observer_names_it_and_no_drift_names_none() {
        let cases = [
            (
                json!({"overwrittenBy": "aws-stack@1.1.2", "gone": true}),
                Finding::Overwritten,
            ),
            (
                json!({"renamedTo": "aws-main@1.1.1", "gone": true}),
                Finding::Renamed,
            ),
            (json!({"gone": true}), Finding::Gone),
            (json!({}), Finding::PublishedChanged),
        ];
        for (fields, want) in cases {
            let v = verdict(fields.clone());
            assert_eq!(
                Finding::of_verify(RecordStatus::Drifted, Some(&v)),
                Some(want),
                "{fields}"
            );
        }
        assert_eq!(
            Finding::of_verify(RecordStatus::Drifted, None),
            Some(Finding::PublishedChanged)
        );
        for status in [
            RecordStatus::Unchanged,
            RecordStatus::Unverified,
            RecordStatus::Error,
        ] {
            let gone = verdict(json!({"gone": true}));
            assert_eq!(Finding::of_verify(status, Some(&gone)), None, "{status:?}");
        }
    }
}
