//! The screen `:profiles`: one row for each profile version in the scope, with the answer of
//! `list`, and the detail of a row.
//!
//! The detail of a row gives its packs, with the registry of each pack, from the same `list`. It
//! gives its newer versions from `behind --no-impact` on the records of the glob, and what uses it
//! from `consumers`. The key `a` asks `behind` for the impact of each move. The rows and the detail come from the documents of the commands, as `--json`
//! prints them. This module reads those documents, and holds no rule of strata.

use strata::closed_set::{ClosedSet, Open};
use strata::ops::{
    BehindReport, Consumer, ConsumersReport, ListedPack, ListedProfile, Listing, ProfilePin,
};

use crate::consumers;
use crate::detail::{Line, Part, no_record, not_asked, part_lines};
use crate::failure::Failure;
use crate::packs::{self, PackName};
use crate::table::TableRow;

/// The headings of the columns of the table.
pub const COLUMNS: [&str; 5] = ["PROFILE", "SCOPE", "TYPE", "CONSUMERS", "NOTE"];

/// The note of a version that nobody published, as `list` marks it.
const DRAFT: &str = "draft";

/// The question that the key `a` asks Palette about a profile version, as `behind` asks it.
pub const IMPACT_QUESTION: &str = "what is the impact of the move to the newest version?";

/// The line of a version that no record of the glob holds.
const NOT_HELD: &str = "no record of the glob holds this version";

/// The command that asks Palette [`IMPACT_QUESTION`] for each version that the records of `glob`
/// hold.
pub fn impact_command(glob: &str) -> String {
    format!("strata behind '{glob}'")
}

/// The row of the table of `profile`, with its uid as its key. The note gives the error of a
/// version that strata could not read, or `draft`.
pub fn table_row(profile: &ListedProfile) -> TableRow {
    let note = match &profile.error {
        Some(error) => Failure::of_document(error).words,
        None if profile.is_draft() => DRAFT.to_string(),
        None => String::new(),
    };
    TableRow {
        key: profile.uid.clone(),
        cells: vec![
            profile.reference.clone(),
            profile
                .scope
                .map(|s| s.as_str())
                .unwrap_or_default()
                .to_string(),
            profile
                .profile_type
                .as_ref()
                .map(Open::as_str)
                .unwrap_or_default()
                .to_string(),
            profile.consumers.map(|n| n.to_string()).unwrap_or_default(),
            note,
        ],
    }
}

/// The profile version of `listing` with the uid `uid`.
pub fn profile<'a>(listing: &'a Listing, uid: &str) -> Option<&'a ListedProfile> {
    listing.profiles.iter().flatten().find(|p| p.uid == uid)
}

/// The parts of the detail of one row: the documents of its reads.
#[derive(Debug, Clone, Copy)]
pub struct Detail<'a> {
    /// The row: the profile version, as `list` gives it.
    pub profile: &'a ListedProfile,
    /// The glob of the records, which `behind` reads.
    pub glob: &'a str,
    /// False when the glob matches no file: then the row asks for no `behind`. A glob that strata
    /// cannot read is true, and its `behind` fails.
    pub records: bool,
    /// `behind GLOB --no-impact`.
    pub behind: Part<'a, BehindReport>,
    /// `behind GLOB`, with the impact of each move, after `a`.
    pub impact: Part<'a, BehindReport>,
    /// `consumers UID`.
    pub consumers: Part<'a, ConsumersReport>,
}

impl Detail<'_> {
    /// The lines of the detail, part by part.
    pub fn lines(&self) -> Vec<Line> {
        let profile = self.profile;
        let mut lines = vec![Line::Heading(format!(
            "packs: strata list {} --detail",
            strata::ops::ListKind::Profiles.as_str()
        ))];
        lines.extend(version_lines(profile));
        lines.push(Line::Heading(format!(
            "newer versions: strata behind '{}' --no-impact",
            self.glob
        )));
        if self.records {
            lines.extend(part_lines(self.behind, |report| {
                newer_lines(report, &profile.uid)
            }));
            lines.push(Line::Heading(format!(
                "{IMPACT_QUESTION} a asks Palette: {}",
                impact_command(self.glob)
            )));
            lines.extend(match self.impact {
                Part::NotRead => vec![not_asked('a')],
                part => part_lines(part, |report| impact_lines(report, &profile.uid)),
            });
        } else {
            lines.push(no_record(&profile.reference));
        }
        lines.push(Line::Heading(format!(
            "consumers: strata consumers {}",
            profile.uid
        )));
        lines.extend(part_lines(self.consumers, consumer_lines));
        lines
    }

    /// The pack of each pack line of the detail, in the order of the lines. Enter opens the pack
    /// that `j` and `k` select.
    pub fn packs(&self) -> Vec<PackName> {
        let packs = self.profile.packs.iter().flatten();
        packs
            .filter_map(|p| PackName::new(&p.name, &p.registry, &p.registry_uid))
            .collect()
    }
}

/// The version as `list` gives it, then each pack with its registry. A version that strata could
/// not read gives the error code of Palette.
fn version_lines(profile: &ListedProfile) -> Vec<Line> {
    let mut head = format!(
        "{}  uid {}  cloud {}",
        profile.reference, profile.uid, profile.cloud_type
    );
    if profile.is_draft() {
        head.push_str(&format!("  {DRAFT}"));
    }
    let mut lines = vec![Line::Text(head)];
    if let Some(error) = &profile.error {
        lines.push(Line::Failed(Failure::of_document(error).words));
    }
    lines.extend(profile.packs.iter().flatten().map(pack_line));
    lines
}

/// The pack line of one pack, which Enter opens on the screen `:packs`. It gives the layer, the
/// name, the version with the tag that the profile pins, and the registry. A registry that the key
/// cannot see has no name, so the line gives its uid. A pack with no registry is a line of text.
fn pack_line(pack: &ListedPack) -> Line {
    let mut text = format!("{}  {} {}", pack.layer, pack.name, pack.version);
    if !pack.tag.is_empty() && pack.tag != pack.version {
        text.push_str(&format!(" (tag {})", pack.tag));
    }
    let registry = match (pack.registry.as_str(), pack.registry_uid.as_str()) {
        ("", "") => "no registry".to_string(),
        ("", uid) => format!("registry uid {uid}"),
        (name, _) => format!("registry {name}"),
    };
    let opens = PackName::new(&pack.name, &pack.registry, &pack.registry_uid);
    packs::line(opens.as_ref(), format!("{text}  {registry}"))
}

/// The newer versions of the version `uid`, from each profile version of `report` with that uid.
fn newer_lines(report: &BehindReport, uid: &str) -> Vec<Line> {
    let held: Vec<&ProfilePin> = report.profiles.iter().filter(|p| p.uid == uid).collect();
    if held.is_empty() {
        return vec![Line::Text(NOT_HELD.to_string())];
    }
    held.into_iter().flat_map(held_lines).collect()
}

/// The impact of the move of the version `uid` to its newest version, from `report`. It is the bump
/// that `behind` compares, or why strata could not check the version.
fn impact_lines(report: &BehindReport, uid: &str) -> Vec<Line> {
    let held: Vec<&ProfilePin> = report.profiles.iter().filter(|p| p.uid == uid).collect();
    if held.is_empty() {
        return vec![Line::Text(NOT_HELD.to_string())];
    }
    let line = |held: &ProfilePin| match (&held.error, &held.bump) {
        (Some(error), _) => Line::Failed(Failure::of_document(error).words),
        (None, Some(bump)) => Line::Text(format!(
            "bump to {}: impact {}",
            bump.to,
            bump.impact.as_str()
        )),
        (None, None) => Line::Text("no move that strata compared".to_string()),
    };
    held.into_iter().map(line).collect()
}

/// The lines of one profile version of `behind`: its newer versions, or why strata could not check
/// it. Then the records that hold it.
fn held_lines(held: &ProfilePin) -> Vec<Line> {
    let mut lines = Vec::new();
    if let Some(error) = &held.error {
        lines.push(Line::Failed(Failure::of_document(error).words));
    } else if held.gone {
        lines.push(Line::Text(
            "gone: Palette no longer holds the version".to_string(),
        ));
    } else if held.behind {
        let newer: Vec<&str> = held.newer.iter().map(|n| n.version.as_str()).collect();
        lines.push(Line::Text(format!(
            "{} -> {}",
            held.version,
            newer.join(", ")
        )));
    } else {
        lines.push(Line::Text("no newer version".to_string()));
    }
    lines.extend(
        held.pinned_by
            .iter()
            .map(|by| Line::Text(format!("held by {}  {}", by.path, by.subject))),
    );
    lines
}

/// Each consumer, then each reading that failed. With no consumer, a line says whether each
/// reading worked.
fn consumer_lines(report: &ConsumersReport) -> Vec<Line> {
    let mut lines: Vec<Line> = report.consumers.iter().map(consumer_line).collect();
    if report.consumers.is_empty() {
        let none = if report.incomplete() {
            "no consumer found, and a reading failed"
        } else {
            "nothing uses the version"
        };
        lines.push(Line::Text(none.to_string()));
    }
    lines.extend(
        consumers::failed_search_texts(report)
            .into_iter()
            .map(Line::Failed),
    );
    lines
}

/// One consumer: its kind, its name, its project, and its state. A cluster that strata could not
/// read gives the error code of Palette.
fn consumer_line(consumer: &Consumer) -> Line {
    let name = if consumer.name.is_empty() {
        &consumer.uid
    } else {
        &consumer.name
    };
    let project = if consumer.project_name.is_empty() {
        &consumer.project_uid
    } else {
        &consumer.project_name
    };
    let mut text = format!("{} {name}", consumer.kind.noun());
    if !project.is_empty() {
        text.push_str(&format!("  project {project}"));
    }
    if !consumer.state.is_empty() {
        text.push_str(&format!("  {}", consumer.state));
    }
    match &consumer.error {
        Some(error) => Line::Failed(format!("{text}: {}", Failure::of_document(error).words)),
        None => Line::Text(text),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use strata::ops::{BEHIND_SCHEMA, CONSUMERS_SCHEMA, LIST_SCHEMA};
    use strata::{TOOL_NAME, TOOL_VERSION};

    use super::*;

    /// The uid of the version of the tests.
    const UID: &str = "64e0000000000000000000d4";

    /// The fields of each document of strata: its schema, its tool, and its time.
    fn head(schema: &str) -> serde_json::Value {
        json!({
            "schema": schema,
            "tool": {"name": TOOL_NAME, "version": TOOL_VERSION},
            "generatedAt": "2026-09-17T09:30:00Z",
        })
    }

    /// `fields` beside the fields of [`head`], read into a document of strata.
    fn document<T: serde::de::DeserializeOwned>(schema: &str, fields: serde_json::Value) -> T {
        let mut document = head(schema);
        for (key, value) in fields.as_object().unwrap() {
            document[key] = value.clone();
        }
        serde_json::from_value(document).unwrap()
    }

    /// A version of `list --detail` with two packs. The key can see the registry of the first pack,
    /// and not the registry of the second.
    fn listed() -> ListedProfile {
        serde_json::from_value(json!({
            "ref": "aws-stack@1.1.0", "name": "aws-stack", "version": "1.1.0", "uid": UID,
            "cloudType": "aws", "scope": "project", "type": "cluster", "consumers": 2,
            "published": false,
            "packs": [
                {"layer": "os", "name": "ubuntu-aws", "tag": "LTS__24.x", "version": "24.04",
                 "registryUid": "r1", "registry": "Public Repo"},
                {"layer": "k8s", "name": "kubernetes", "tag": "1.36.2", "version": "1.36.2",
                 "registryUid": "r2"},
            ],
        }))
        .unwrap()
    }

    /// The text of each line of `lines`, with `!` before a line of a read that failed.
    fn texts(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|line| match line {
                Line::Heading(text) | Line::Text(text) | Line::Pack(text) => text.clone(),
                Line::Failed(text) => format!("!{text}"),
                Line::Sides { a, b, .. } => format!("{a} | {b}"),
            })
            .collect()
    }

    #[test]
    fn a_row_gives_the_ref_the_scope_the_type_the_count_of_list_and_the_draft() {
        let row = table_row(&listed());
        assert_eq!(row.key, UID);
        assert_eq!(
            row.cells,
            ["aws-stack@1.1.0", "project", "cluster", "2", DRAFT]
        );
        assert_eq!(row.cells.len(), COLUMNS.len());
    }

    #[test]
    fn the_detail_gives_each_pack_with_its_registry_or_the_uid_of_a_registry_that_the_key_cannot_see()
     {
        let profile = listed();
        let detail = Detail {
            profile: &profile,
            glob: "releases/*.json",
            records: false,
            behind: Part::NotRead,
            impact: Part::NotRead,
            consumers: Part::NotRead,
        };
        let lines = texts(&detail.lines());
        for want in [
            format!("aws-stack@1.1.0  uid {UID}  cloud aws  draft"),
            "os  ubuntu-aws 24.04 (tag LTS__24.x)  registry Public Repo".to_string(),
            "k8s  kubernetes 1.36.2  registry uid r2".to_string(),
            "the glob holds no record: strata snapshot aws-stack@1.1.0 -o FILE writes one"
                .to_string(),
            format!("consumers: strata consumers {UID}"),
        ] {
            assert!(lines.contains(&want), "{want}: {lines:#?}");
        }
    }

    #[test]
    fn the_newer_versions_and_the_impact_are_those_of_the_version_of_the_row_and_another_has_none()
    {
        let held = |uid: &str, newer: serde_json::Value| {
            json!({
                "name": "aws-stack", "version": "1.0.0", "uid": uid,
                "pinnedBy": [{"path": "releases/dev.json", "subject": "aws-stack@1.0.0"}],
                "newer": newer, "behind": newer.as_array().is_some_and(|n| !n.is_empty()),
                "bump": {"to": "1.1.1", "impact": "repave", "flags": []},
            })
        };
        let report: BehindReport = document(
            BEHIND_SCHEMA,
            json!({
                "records": ["releases/dev.json"],
                "pins": [],
                "profiles": [
                    held(UID, json!([{"version": "1.1.1", "uid": "u2"}, {"version": "1.1.0", "uid": "u3"}])),
                    held("64e0000000000000000000ff", json!([])),
                ],
                "summary": {"pins": 0, "behind": 0, "floating": 0, "errors": 0, "arrived": 0},
            }),
        );
        assert_eq!(
            texts(&newer_lines(&report, UID)),
            [
                "1.0.0 -> 1.1.1, 1.1.0",
                "held by releases/dev.json  aws-stack@1.0.0",
            ]
        );
        // the impact comes from `behind` with the impact, which `a` asks
        assert_eq!(
            texts(&impact_lines(&report, UID)),
            ["bump to 1.1.1: impact repave"]
        );
        for lines in [newer_lines, impact_lines] {
            assert_eq!(
                texts(&lines(&report, "64e0000000000000000000aa")),
                [NOT_HELD]
            );
        }
    }

    #[test]
    fn each_kind_of_consumer_has_a_line_and_a_reading_that_failed_gives_the_error_code() {
        let consumer = |kind: &str, name: &str, state: &str| {
            json!({"kind": kind, "uid": format!("{name}-uid"), "name": name,
                   "projectUid": "p1", "projectName": "dev", "state": state})
        };
        let denied = json!({"kind": "api", "message": "GET failed", "status": 403,
                            "body": r#"{"code":"AccessDenied","message":"no"}"#});
        let mut unread = consumer("cluster", "search", "unknown");
        unread["error"] = denied.clone();
        let report: ConsumersReport = document(
            CONSUMERS_SCHEMA,
            json!({
                "profile": {"uid": UID, "name": "aws-stack", "version": "1.1.0"},
                "count": 5,
                "consumers": [
                    consumer("cluster", "payments", "Running"),
                    consumer("edgehost", "store-1", "ready"),
                    consumer("template", "aws-standard", ""),
                    consumer("app", "shop-dev", "Deployed"),
                    unread,
                ],
                "edgeHostsRead": {"read": 0, "error": denied},
            }),
        );
        assert_eq!(
            texts(&consumer_lines(&report)),
            [
                "cluster payments  project dev  Running",
                "edge host store-1  project dev  ready",
                "cluster template aws-standard  project dev",
                "app deployment shop-dev  project dev  Deployed",
                "!cluster search  project dev  unknown: HTTP 403: AccessDenied: no",
                "!the edge hosts: HTTP 403: AccessDenied: no",
            ]
        );
        let failed: Vec<String> = consumers::failures(&report)
            .into_iter()
            .map(|f| f.words)
            .collect();
        assert_eq!(failed, ["HTTP 403: AccessDenied: no"; 2]);
    }

    #[test]
    fn no_consumer_says_whether_each_reading_worked_and_names_the_clusters_that_strata_could_not_read()
     {
        let report = |fields: serde_json::Value| -> ConsumersReport {
            let mut all = json!({
                "profile": {"uid": UID, "name": "aws-stack", "version": "1.1.0"},
                "count": 0,
                "consumers": [],
            });
            for (key, value) in fields.as_object().unwrap() {
                all[key] = value.clone();
            }
            document(CONSUMERS_SCHEMA, all)
        };
        assert_eq!(
            texts(&consumer_lines(&report(json!({})))),
            ["nothing uses the version"]
        );
        let failed = report(json!({"clustersRead": {"read": 0, "unread": 1}}));
        assert_eq!(
            texts(&consumer_lines(&failed)),
            [
                "no consumer found, and a reading failed",
                "!strata could not read 1 cluster"
            ]
        );
    }

    #[test]
    fn a_listing_gives_the_version_of_a_uid_and_no_other() {
        let listing: Listing = document(
            LIST_SCHEMA,
            json!({"projectUid": "p1", "projectName": "dev", "profiles": [listed()]}),
        );
        assert_eq!(
            profile(&listing, UID).map(|p| p.version.as_str()),
            Some("1.1.0")
        );
        assert!(profile(&listing, "64e0000000000000000000ff").is_none());
    }
}
