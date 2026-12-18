//! The lines of a change: a leaf, a pack, a variable, and the values.

use serde_json::Value;

use super::notes::{FROM_VARIABLE, same_build_text, tier_path};
use super::{count_of, short_digest, show, shown};
use crate::api::mask::holds_variable;
use crate::closed_set::ClosedSet;
use crate::diff::{
    ChangeFlag, ClusterValueChange, Diff, Full, Leaf, ManifestChange, Op, PackDiff, Status,
    Summary, ValuesDiff, VariableSummary, VariablesByName, VersionDefaults,
};
use crate::ops::is_floating;
use crate::term::color::Paint;
use crate::text::terminal_text;

/// The mark of an operation, as the text reports print it: `~` for a change, `+` for an addition,
/// and `-` for a removal.
///
/// Each line of a change starts with this mark, and the terminal paints it.
pub(crate) fn op_mark(op: Op) -> &'static str {
    match op {
        Op::Changed => "~",
        Op::Added => "+",
        Op::Removed => "-",
    }
}

/// `4 changed, 0 added, 0 removed, 1 unchanged`: the packs of a diff by status, in the words of
/// each report.
pub(crate) fn pack_counts(s: &Summary) -> String {
    format!(
        "{} changed, {} added, {} removed, {} unchanged",
        s.packs_changed, s.packs_added, s.packs_removed, s.packs_unchanged
    )
}

/// `5 packs: 4 changed, 0 added, 0 removed, 1 unchanged`: the heading of the packs of a diff in
/// the terminal report. It names the kind, so each row below it gives its layer and its name alone.
pub(crate) fn packs_heading(d: &Diff) -> String {
    format!(
        "{}: {}",
        count_of(d.packs.len(), "pack"),
        pack_counts(&d.summary)
    )
}

/// The mark of a pack in a comparison, as the text reports print it.
///
/// `+` is a pack only in B, `-` a pack only in A, `~` a change, and a space no change.
pub(crate) fn status_mark(status: Status) -> &'static str {
    match status {
        Status::Unchanged => " ",
        Status::Changed => op_mark(Op::Changed),
        Status::Added => op_mark(Op::Added),
        Status::Removed => op_mark(Op::Removed),
    }
}

/// The lines of the leaves that differ in the tiers of `d`, each with the path inside its tier.
/// `full` gives the length of a value: see [`show`].
pub(crate) fn tier_op_lines(d: &Diff, full: Full) -> Vec<OpLine> {
    d.cluster_tiers
        .iter()
        .filter(|t| !t.same)
        .flat_map(|t| {
            t.diff
                .iter()
                .map(move |l| OpLine::leaf(&tier_path(&t.tier, &l.path), l, full))
        })
        .collect()
}

/// The word of a pack in a comparison, as the text reports print it.
///
/// The line of a changed pack names its change flags, and not this word.
pub(crate) fn status_word(status: Status) -> &'static str {
    match status {
        Status::Unchanged => "unchanged",
        Status::Changed => "CHANGED",
        Status::Added => "ADDED",
        Status::Removed => "REMOVED",
    }
}

/// The status of a part of a comparison that has no status of its own, such as the variables.
/// The part moved or it did not.
pub(crate) fn moved(changed: bool) -> Status {
    if changed {
        Status::Changed
    } else {
        Status::Unchanged
    }
}

/// The word of [`moved`] for the terminal: `CHANGED` in yellow, or `unchanged` dimmed.
pub(crate) fn moved_word(changed: bool, p: &Paint) -> String {
    let word = status_word(moved(changed));
    if changed {
        p.byellow(word)
    } else {
        p.dim(word)
    }
}

/// One line of a diff of values: a leaf, or a value that a cluster gives a variable.
///
/// It holds the path and the two sides as the reports show them. Each one is [`terminal_text`].
/// So a line break in a key or a value starts no line on the terminal or in a `diff` block.
pub(crate) struct OpLine {
    pub(crate) op: Op,
    pub(crate) path: String,
    /// The value on side A, or `null`.
    pub(crate) old: String,
    /// The value on side B, or `null`.
    pub(crate) new: String,
}

impl OpLine {
    fn new(op: Op, path: &str, old: &str, new: &str) -> Self {
        let text = |s: &str| terminal_text(s).into_owned();
        Self {
            op,
            path: text(path),
            old: text(old),
            new: text(new),
        }
    }

    /// The line of a leaf at `path`: the path of the leaf alone, or inside its variable or its
    /// tier. `full` gives the length of a value: see [`show`].
    ///
    /// A value that reads a profile variable on side B, and not on side A, has [`FROM_VARIABLE`]
    /// after it. An example:
    /// `~ cluster.id: 0 -> "{{.spectro.var.cluster_id}}" (from a variable)`.
    ///
    /// With `--full`, a leaf that came with the new version of its pack ends its line with
    /// [`FROM_NEW_VERSION`]. The mark comes after the new value, or after the old value of a
    /// removed leaf.
    pub(crate) fn leaf(path: &str, l: &Leaf, full: Full) -> Self {
        let mut old = shown(l.old.as_ref(), full);
        let mut new = shown(l.new.as_ref(), full);
        if l.op == Op::Changed && reads_variable(l.new.as_ref()) && !reads_variable(l.old.as_ref())
        {
            new.push_str(&format!(" ({FROM_VARIABLE})"));
        }
        if full.is_on() && l.from_new_version {
            let last = if l.op == Op::Removed {
                &mut old
            } else {
                &mut new
            };
            last.push_str(&format!(" ({FROM_NEW_VERSION})"));
        }
        Self::new(l.op, path, &old, &new)
    }

    /// The line of a value that a cluster gives a variable, at `<profile>.<name>`. `full` gives
    /// the length of a value: see [`show`].
    pub(crate) fn cluster_value(c: &ClusterValueChange, full: Full) -> Self {
        Self::new(
            c.op,
            &variable_path(&c.profile, &c.name),
            &cluster_value(&c.old, c.sensitive, full),
            &cluster_value(&c.new, c.sensitive, full),
        )
    }
}

/// True when the leaf value `v` reads a profile variable, `{{.spectro.var.NAME}}`. A list or a
/// map reads one when a text in it does.
fn reads_variable(v: Option<&Value>) -> bool {
    v.is_some_and(|v| match v {
        Value::String(s) => holds_variable(s),
        other => holds_variable(&other.to_string()),
    })
}

/// `IDENTITY UPSTREAM AUTHORED`, only the flags that are set, uncolored; a renamed tag in place of
/// `IDENTITY`.
pub(crate) fn plain_flags(pd: &PackDiff) -> String {
    let rename = same_build_text(pd);
    pd.flags()
        .into_iter()
        .map(|f| match (f, &rename) {
            (ChangeFlag::Identity, Some(t)) => t.as_str(),
            _ => f.as_str(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `upstream digest: sha256:ff3df77ebc9c -> sha256:c4f7f20f40c7 (packRef.digest)`: the digest of
/// the archive of a pack on each side, and the field that gives it. None when the digest did not
/// move.
///
/// Each report cuts the hash of a digest to twelve characters, as it cuts the root, and keeps the
/// name of the algorithm: see [`short_digest`]. The JSON document holds the full digest. `p`
/// paints side A red and side B green, and `code` puts each digest in the form of the report.
pub(crate) fn upstream_line(pd: &PackDiff, p: &Paint, code: fn(&str) -> String) -> Option<String> {
    let (Some(a), Some(b)) = (&pd.a, &pd.b) else {
        return None;
    };
    pd.digest_moved().then(|| {
        format!(
            "upstream digest: {} -> {} {}",
            p.red(&code(&short_digest(&a.upstream))),
            p.green(&code(&short_digest(&b.upstream))),
            p.dim(&format!("({})", b.upstream_source))
        )
    })
}

/// One line for each image, chart, or param that moved: `~ image <repo>: <old> -> <new>`, `+
/// chart <name> <version>`, `~ param <name>: <old> -> <new>`.
pub(crate) fn artifact_lines(pd: &PackDiff) -> Vec<String> {
    let line = |kind: &str, c: &crate::diff::ArtifactChange| -> String {
        let old = c.old.as_deref().unwrap_or_default();
        let new = c.new.as_deref().unwrap_or_default();
        let at = |v: &str| {
            if kind == "image" {
                format!(":{v}")
            } else {
                format!(" {v}")
            }
        };
        let mark = op_mark(c.op);
        match c.op {
            Op::Changed => format!("{mark} {kind} {}: {old} -> {new}", c.name),
            Op::Added => format!("{mark} {kind} {}{}", c.name, at(new)),
            Op::Removed => format!("{mark} {kind} {}{}", c.name, at(old)),
        }
    };
    // a param value is JSON: a string reads as it is, and anything else as compact JSON
    let value = |v: &Option<Value>| match v {
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
        None => String::new(),
    };
    let param = |c: &crate::diff::ParamChange| -> String {
        let mark = op_mark(c.op);
        match c.op {
            Op::Changed => format!(
                "{mark} param {}: {} -> {}",
                c.name,
                value(&c.old),
                value(&c.new)
            ),
            Op::Added => format!("{mark} param {}: {}", c.name, value(&c.new)),
            Op::Removed => format!("{mark} param {}: {}", c.name, value(&c.old)),
        }
    };
    pd.image_changes
        .iter()
        .map(|c| line("image", c))
        .chain(pd.chart_changes.iter().map(|c| line("chart", c)))
        .chain(pd.param_changes.iter().map(param))
        .collect()
}

/// The line of the images and the charts that changed across the packs: `4 images changed in 2
/// packs`. None when none changed.
pub(crate) fn artifacts_summary(d: &Diff) -> Option<String> {
    let s = &d.summary;
    if s.images_changed == 0 && s.charts_changed == 0 {
        return None;
    }
    let packs = d.packs.iter().filter(|p| p.images || p.charts).count();
    Some(format!(
        "{}, {} changed in {}",
        count_of(s.images_changed, "image"),
        count_of(s.charts_changed, "chart"),
        count_of(packs, "pack")
    ))
}

/// The version column: `a -> b` when the identity moved and the versions differ. A floating tag
/// of the two sides comes first, such as `1.65.x: 1.65.0 -> 1.65.1`.
pub(crate) fn version_display(pd: &PackDiff) -> String {
    let av = pd.a.as_ref().map(|s| s.version.as_str()).unwrap_or("");
    let bv = pd.b.as_ref().map(|s| s.version.as_str()).unwrap_or("");
    match pd.status {
        Status::Added => bv.to_string(),
        Status::Removed => av.to_string(),
        _ if pd.identity && av != bv => match floating_tag(pd) {
            Some(tag) => format!("{tag}: {av} -> {bv}"),
            None => format!("{av} -> {bv}"),
        },
        _ => av.to_string(),
    }
}

/// The floating tag that the two sides pin, such as `1.65.x`, when it names another version now.
/// The profile did not change the pin: the registry moved the tag.
fn floating_tag(pd: &PackDiff) -> Option<&str> {
    match (&pd.a, &pd.b) {
        (Some(a), Some(b)) if a.tag == b.tag && a.version != b.version && is_floating(&a.tag) => {
            Some(a.tag.as_str())
        }
        _ => None,
    }
}

/// One printable variable change: a whole variable added or removed, or one changed field.
pub(crate) enum VarLine<'a> {
    /// The variable exists only in B.
    Added(&'a VariableSummary),
    /// The variable exists only in A.
    Removed(&'a VariableSummary),
    /// One field of a variable present on both sides; the leaf path is relative to the variable.
    Field(&'a str, &'a Leaf),
}

/// The variable changes in name order, one entry per line the text reports print.
pub(crate) fn variable_lines(g: &VariablesByName) -> Vec<VarLine<'_>> {
    let mut lines: Vec<(&str, VarLine<'_>)> = Vec::new();
    lines.extend(g.added.iter().map(|v| (v.name.as_str(), VarLine::Added(v))));
    lines.extend(
        g.removed
            .iter()
            .map(|v| (v.name.as_str(), VarLine::Removed(v))),
    );
    for c in &g.changed {
        lines.extend(
            c.fields
                .iter()
                .map(|l| (c.name.as_str(), VarLine::Field(&c.name, l))),
        );
    }
    lines.sort_by_key(|(name, _)| *name);
    lines.into_iter().map(|(_, l)| l).collect()
}

/// `values: 2 changed, 1 added, 0 removed`: the counts of the leaves of the values of a pack.
///
/// For a pack whose version moves, the line ends with what strata read of the default values. That
/// is `(2 from the new version)`, or why strata did not read them.
pub(crate) fn values_summary(v: &ValuesDiff) -> String {
    let counts = format!(
        "values: {} changed, {} added, {} removed",
        v.changed_count, v.added_count, v.removed_count
    );
    let defaults = match v.version_defaults {
        None => return counts,
        Some(VersionDefaults::Read) => format!("{} {FROM_NEW_VERSION}", v.from_new_version()),
        Some(VersionDefaults::NoConnection) => {
            format!("{DEFAULTS_NOT_READ}: no connection to Palette")
        }
        Some(VersionDefaults::NotServed) => {
            format!("{DEFAULTS_NOT_READ}: Palette gives none for a version")
        }
    };
    format!("{counts} ({defaults})")
}

/// The words after a value that came with the new version of its pack, and after the count of such
/// values.
const FROM_NEW_VERSION: &str = "from the new version";

/// The start of the words that say why strata did not read the default values of the versions.
const DEFAULTS_NOT_READ: &str = "default values not read";

/// What a report says when the values of a pack changed and one side does not parse as YAML.
pub(crate) const VALUES_UNPARSED: &str = "values changed (not parseable as YAML on one side)";

/// [`VALUES_UNPARSED`], with the flag that shows the change: `...; use --full for a unified
/// diff`.
///
/// `code` puts the flag in the form of the report.
pub(crate) fn values_unparsed_sentence(code: fn(&str) -> String) -> String {
    format!(
        "{VALUES_UNPARSED}; use {} for a unified diff",
        code("--full")
    )
}

/// `manifest MyRules changed`: a manifest of a pack that changed, with its name as the pack
/// names it.
///
/// `code` puts the name in the form of the report.
pub(crate) fn manifest_change(m: &ManifestChange, code: fn(&str) -> String) -> String {
    format!("manifest {} {}", code(&m.name), m.op.as_str())
}

/// `1 variable value changed`, `2 variable values changed`.
pub(crate) fn values_changed(n: usize) -> String {
    format!(
        "{n} variable {} changed",
        crate::text::plural(n, "value", "values")
    )
}

/// `<profile>.<name>`: a variable of a cluster, as the reports and the notes name it. A cluster
/// can run more than one profile, so the name of the variable alone does not identify it.
pub(crate) fn variable_path(profile: &str, name: &str) -> String {
    format!("{profile}.{name}")
}

/// A cluster value as the reports print it: quoted, or `(sensitive)`. `full` gives the length of
/// a value: see [`show`].
fn cluster_value(value: &Option<String>, sensitive: bool, full: Full) -> String {
    match value {
        Some(v) => show(&Value::from(v.as_str()), full),
        None if sensitive => "(sensitive)".to_string(),
        None => "null".to_string(),
    }
}

/// ` (required, sensitive)`, or nothing when no trait is set.
pub(crate) fn traits_suffix(v: &VariableSummary) -> String {
    let t = v.traits();
    if t.is_empty() {
        String::new()
    } else {
        format!(" ({})", t.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::diff::leaf_diff;
    use crate::diff::pack::compared_pack_diff;
    use crate::snapshot::Pack;

    #[test]
    fn the_version_column_names_a_floating_tag_that_names_another_version_now() {
        let side = |tag: &str, version: &str, uid: &str| {
            let doc = json!({
                "name": "csi-aws-ebs", "layer": "csi", "type": "spectro", "tag": tag,
                "version": version, "packUid": uid, "registryUid": "reg-1",
                "digest": format!("sha256:{uid}"), "values": "a: 1\n",
            });
            Pack::from_api(&doc, &[])
        };
        let column =
            |a: &Pack, b: &Pack| version_display(&compared_pack_diff("csi/csi-aws-ebs", a, b));
        let pin = side("1.65.x", "1.65.0", "uid-1");
        let moved = side("1.65.x", "1.65.1", "uid-2");
        assert_eq!(column(&pin, &moved), "1.65.x: 1.65.0 -> 1.65.1");
        // a pin of an exact version, and a pin that moves to another tag, name no tag
        let exact = (
            side("1.65.0", "1.65.0", "uid-1"),
            side("1.65.1", "1.65.1", "uid-2"),
        );
        assert_eq!(column(&exact.0, &exact.1), "1.65.0 -> 1.65.1");
        assert_eq!(
            column(&pin, &side("1.x", "1.66.0", "uid-3")),
            "1.65.0 -> 1.66.0"
        );
    }

    #[test]
    fn a_value_that_becomes_a_variable_ends_with_the_mark_of_a_variable() {
        let (variable, other) = (
            json!("{{.spectro.var.cluster_id}}"),
            json!("{{.spectro.var.x}}"),
        );
        let d = leaf_diff(
            &json!({"cluster": {"id": 0, "name": "{{ .spectro.var.name }}", "x": 1}}),
            &json!({"cluster": {"id": variable, "name": other, "y": variable}}),
        );
        let lines: Vec<(String, String)> = d
            .iter()
            .map(|l| {
                let line = OpLine::leaf(&l.path, l, Full::Off);
                (line.path, line.new)
            })
            .collect();
        assert_eq!(
            lines,
            [
                (
                    "cluster.id".to_string(),
                    format!("{variable} ({FROM_VARIABLE})")
                ),
                // a variable before and after, an added value, and a removed value have no mark
                ("cluster.name".to_string(), other.to_string()),
                ("cluster.x".to_string(), "null".to_string()),
                ("cluster.y".to_string(), variable.to_string()),
            ]
        );
    }

    #[test]
    fn the_values_line_ends_with_the_count_from_the_new_version_or_why_strata_did_not_read_it() {
        let mut v = ValuesDiff {
            changed: true,
            parseable: true,
            changed_count: 2,
            diff: leaf_diff(&json!({"a": 1, "b": 1}), &json!({"a": 2, "b": 2})),
            ..ValuesDiff::default()
        };
        v.diff[0].from_new_version = true;
        let counts = "values: 2 changed, 0 added, 0 removed";
        for (read, end) in [
            (None, String::new()),
            (
                Some(VersionDefaults::Read),
                " (1 from the new version)".to_string(),
            ),
            (
                Some(VersionDefaults::NoConnection),
                " (default values not read: no connection to Palette)".to_string(),
            ),
            (
                Some(VersionDefaults::NotServed),
                " (default values not read: Palette gives none for a version)".to_string(),
            ),
        ] {
            v.version_defaults = read;
            assert_eq!(values_summary(&v), format!("{counts}{end}"), "{read:?}");
        }
    }

    #[test]
    fn with_full_a_value_from_the_new_version_ends_its_line_with_the_mark() {
        let d = leaf_diff(&json!({"a": 1, "b": 1}), &json!({"a": 2, "c": 3}));
        let marked: Vec<Leaf> = d
            .into_iter()
            .map(|l| Leaf {
                from_new_version: true,
                ..l
            })
            .collect();
        let sides = |full: Full| -> Vec<(Op, String, String)> {
            marked
                .iter()
                .map(|l| {
                    let line = OpLine::leaf(&l.path, l, full);
                    (line.op, line.old, line.new)
                })
                .collect()
        };
        let mark = format!(" ({FROM_NEW_VERSION})");
        assert_eq!(
            sides(Full::Lines),
            [
                (Op::Changed, "1".to_string(), format!("2{mark}")),
                // a removed value has no new side, so the mark ends its old side
                (Op::Removed, format!("1{mark}"), "null".to_string()),
                (Op::Added, "null".to_string(), format!("3{mark}")),
            ]
        );
        assert!(
            sides(Full::Off)
                .iter()
                .all(|(_, old, new)| !old.contains(&mark) && !new.contains(&mark)),
            "without --full, only the count shows"
        );
    }

    #[test]
    fn a_part_that_moved_is_changed_and_one_that_did_not_is_unchanged() {
        assert_eq!(moved(true), Status::Changed);
        assert_eq!(moved(false), Status::Unchanged);
        let off = Paint::off();
        assert_eq!(moved_word(true, &off), "CHANGED");
        assert_eq!(moved_word(false, &off), "unchanged");
        for status in Status::ALL {
            assert_eq!(
                status_word(*status).to_lowercase(),
                status.as_str(),
                "the word of a status is its name in the documents"
            );
        }
    }
}
