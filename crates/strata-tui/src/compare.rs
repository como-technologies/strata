//! The diff of two marked rows, side by side, and the answer of `same-release` for the marked
//! records.
//!
//! Space marks a row of `:records`, `:profiles`, or `:clusters`, or a version of a pack. `d` opens
//! `compare A B` on two marked rows, `R` adds the answer of Palette to `--repave`, and `S` opens
//! `same-release` on the marked records. The lines come from the documents of the commands, as
//! `--json` prints them. [`repave_check`] calls the rule of the library that `compare --repave`
//! uses, so this module holds no rule of strata.

use strata::closed_set::ClosedSet;
use strata::diff::{Diff, Leaf, PackDiff, PackSide, PaletteRepave, Status, VariablesDiff};
use strata::ops::{Chain, PairStatus, PaletteQuestions};
use strata::reference::Ref;
use strata::render::{count_of, short};

use crate::detail::{Line, Part, part_lines};
use crate::read::Read;

/// A command of strata that `:` opens on the refs after its name, beside the screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefCommand {
    /// `:compare A B`: the diff of two refs, as `d` opens it.
    Compare,
    /// `:same-release A B ...`: whether the records are one release, as `S` opens it.
    SameRelease,
}

strata::impl_texts!(pub RefCommand {
    Compare => "compare",
    SameRelease => "same-release",
});

/// The option of `compare` that asks Palette whether the change replaces the nodes of a cluster.
pub const REPAVE: &str = "--repave";

/// The question that `R` asks Palette about a diff, as `compare --repave` asks it.
pub const DIFF_QUESTION: &str = "does the change replace the nodes of the cluster?";

/// The text of a side that has no such part, such as a pack that only the other side holds.
const NONE: &str = "-";

/// Two refs that `compare` reads, A first, and whether `R` asked Palette about the repave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    /// The ref of side A: the path of a record, a uid, or a ref such as `cluster:NAME`.
    pub a: String,
    /// The ref of side B.
    pub b: String,
    /// True after `R`: the view also holds `compare A B --repave`.
    pub repave: bool,
}

impl Compared {
    /// The diff of `a` and `b`, with no question to Palette.
    pub fn new(a: &str, b: &str) -> Compared {
        Compared {
            a: a.to_string(),
            b: b.to_string(),
            repave: false,
        }
    }

    /// The reads of the view: `compare A B`, and `compare A B --repave` after `R`.
    pub(crate) fn reads(&self) -> Vec<Read> {
        let [compare, repave] = self.both_reads();
        if self.repave {
            vec![compare, repave]
        } else {
            vec![compare]
        }
    }

    /// The read of `compare A B`, and the read of `compare A B --repave`, which `R` asks for.
    pub(crate) fn both_reads(&self) -> [Read; 2] {
        let (a, b) = (self.a.clone(), self.b.clone());
        [
            Read::Compare(a.clone(), b.clone()),
            Read::CompareRepave(a, b),
        ]
    }

    /// The name of the view, as `:` opens it, such as `:compare A B --repave`.
    pub fn command(&self) -> String {
        let repave = if self.repave {
            format!(" {REPAVE}")
        } else {
            String::new()
        };
        format!(
            ":{} {} {}{repave}",
            RefCommand::Compare.as_str(),
            self.a,
            self.b
        )
    }

    /// The command that asks Palette [`DIFF_QUESTION`] about the two sides:
    /// `strata compare A B --repave`.
    pub fn repave_command(&self) -> String {
        format!(
            "strata {} {} {} {REPAVE}",
            RefCommand::Compare.as_str(),
            self.a,
            self.b
        )
    }

    /// `Ok` when `compare A B --repave` takes the two sides: see [`repave_check`]. Then `R` asks
    /// Palette whether the change replaces the nodes of the cluster.
    ///
    /// # Errors
    ///
    /// The errors of [`repave_check`].
    pub fn repave_check(&self) -> strata::error::Result<()> {
        repave_check(&self.a, &self.b)
    }
}

/// `Ok` when `compare A B --repave` takes the refs `a` and `b`, by the rule of the library.
///
/// One side is a cluster, such as `cluster:NAME` or a record of a cluster. The other side is a
/// profile version that Palette holds, or the update that waits for the cluster. It reads a record
/// file, and sends no request.
///
/// # Errors
///
/// The errors of [`PaletteQuestions::check`], such as the usage error that says why
/// `compare --repave` does not take the pair.
pub fn repave_check(a: &str, b: &str) -> strata::error::Result<()> {
    PaletteQuestions {
        repave: true,
        validate: false,
    }
    .check(&Ref::parse(a), &Ref::parse(b))
}

/// The name of the view of `same-release` on `records`, as `:` opens it.
pub(crate) fn release_command(records: &[String]) -> String {
    format!(
        ":{} {}",
        RefCommand::SameRelease.as_str(),
        records.join(" ")
    )
}

/// The lines of the diff of `compared`, side by side, from `diff`, the document of `compare`.
/// After `R`, the answer of Palette in `repave`, the document of `compare --repave`, follows.
pub(crate) fn diff_lines(
    compared: &Compared,
    diff: Part<'_, Diff>,
    repave: Part<'_, Diff>,
) -> Vec<Line> {
    let (a, b) = (&compared.a, &compared.b);
    let mut lines = vec![Line::Heading(format!("diff: strata compare {a} {b}"))];
    lines.extend(part_lines(diff, side_lines));
    if compared.repave {
        lines.push(Line::Heading(format!(
            "does it repave: {}",
            compared.repave_command()
        )));
        lines.extend(part_lines(repave, |d| match &d.palette_repave {
            Some(answer) => palette_lines(answer, d),
            None => vec![Line::Text("Palette gave no answer".to_string())],
        }));
    }
    lines
}

/// The two sides of `diff`: the summary, the subjects and the roots, the variables, and each
/// pack. A run of packs with no change folds into one line.
fn side_lines(diff: &Diff) -> Vec<Line> {
    let s = &diff.summary;
    let mut lines = vec![Line::Text(format!(
        "{}  impact {}  packs changed {}  added {}  removed {}",
        diff_word(diff),
        s.max_impact.as_str(),
        s.packs_changed,
        s.packs_added,
        s.packs_removed
    ))];
    lines.push(sides(diff.a.title(), diff.b.title()));
    let root = |r: &str| format!("root {}", short(r));
    lines.push(sides(root(&diff.root_a), root(&diff.root_b)));
    let (pa, pb) = (&diff.a.project_uid, &diff.b.project_uid);
    if pa != pb {
        let project = |p: &str| format!("project {}", if p.is_empty() { NONE } else { p });
        lines.push(sides(project(pa), project(pb)));
    }
    lines.extend(variable_lines(&diff.variables));
    lines.extend(pack_lines(&diff.packs));
    lines
}

/// A line of the two sides: `a` on side A and `b` on side B. It differs when the texts differ.
fn sides(a: String, b: String) -> Line {
    Line::Sides {
        differs: a != b,
        a,
        b,
    }
}

/// The variables of the two sides: each variable that one side adds, and each field that changes.
fn variable_lines(variables: &VariablesDiff) -> Vec<Line> {
    if !variables.changed {
        return vec![Line::Text("variables: no change".to_string())];
    }
    let named = |name: &str| format!("variable {name}");
    let g = &variables.by_name;
    let mut lines: Vec<Line> = g
        .removed
        .iter()
        .map(|v| sides(named(&v.name), NONE.to_string()))
        .chain(
            g.added
                .iter()
                .map(|v| sides(NONE.to_string(), named(&v.name))),
        )
        .collect();
    for change in &g.changed {
        for field in &change.fields {
            lines.extend(leaf_lines(
                &format!("{}.{}", named(&change.name), field.path),
                field,
            ));
        }
    }
    lines
}

/// The lines of each pack. A changed, added, or removed pack gives its version on each side, then
/// each value and each manifest that changes. A run of packs with no change folds into one line.
fn pack_lines(packs: &[PackDiff]) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut folded: Vec<&str> = Vec::new();
    for pack in packs {
        if pack.status == Status::Unchanged {
            folded.push(&pack.key);
            continue;
        }
        lines.extend(fold(&mut folded));
        lines.extend(changed_pack_lines(pack));
    }
    lines.extend(fold(&mut folded));
    lines
}

/// The one line of the packs of `folded`, which have no change, and an empty `folded` after it.
/// `None` when `folded` is empty.
fn fold(folded: &mut Vec<&str>) -> Option<Line> {
    if folded.is_empty() {
        return None;
    }
    let line = Line::Text(format!(
        "{} with no change: {}",
        count_of(folded.len(), "layer"),
        folded.join(", ")
    ));
    folded.clear();
    Some(line)
}

/// The lines of one pack that changed: its status and its impact, its version on each side, and
/// each value and each manifest that changes.
fn changed_pack_lines(pack: &PackDiff) -> Vec<Line> {
    let flags: Vec<&str> = pack.flags().into_iter().map(|f| f.as_str()).collect();
    let mut head = format!("{}  {}", pack.key, pack.status.as_str());
    if !flags.is_empty() {
        head.push_str(&format!("  {}", flags.join(" ")));
    }
    head.push_str(&format!("  impact {}", pack.impact.level.as_str()));
    let version = |side: Option<&PackSide>| side.map_or_else(|| NONE.to_string(), version_text);
    let mut lines = vec![
        Line::Text(head),
        sides(version(pack.a.as_ref()), version(pack.b.as_ref())),
    ];
    for leaf in &pack.values.diff {
        lines.extend(leaf_lines(&leaf.path, leaf));
    }
    for m in &pack.manifests {
        let manifest = |hash: Option<&String>| {
            hash.map_or_else(
                || NONE.to_string(),
                |h| format!("manifest {} {}", m.name, short(h)),
            )
        };
        lines.push(sides(
            manifest(m.hash_a.as_ref()),
            manifest(m.hash_b.as_ref()),
        ));
    }
    lines
}

/// The version of one side of a pack, with the tag that the profile pins when it is another text.
fn version_text(side: &PackSide) -> String {
    if side.tag.is_empty() || side.tag == side.version {
        format!("version {}", side.version)
    } else {
        format!("version {} (tag {})", side.version, side.tag)
    }
}

/// The two lines of `leaf`, a value that changes at `path`: the path, then the value of each side
/// as JSON. A side with no value gives `-`.
fn leaf_lines(path: &str, leaf: &Leaf) -> [Line; 2] {
    let value =
        |v: Option<&serde_json::Value>| v.map_or_else(|| NONE.to_string(), |v| v.to_string());
    [
        Line::Text(format!("  {path}")),
        sides(value(leaf.old.as_ref()), value(leaf.new.as_ref())),
    ]
}

/// The answer of Palette to `--repave`, and whether the impact table of strata agrees.
fn palette_lines(answer: &PaletteRepave, diff: &Diff) -> Vec<Line> {
    let agrees = if answer.agrees {
        "agrees"
    } else {
        "does not agree"
    };
    vec![
        Line::Text(format!("palette: {}", repave_words(answer))),
        Line::Text(format!(
            "the impact table {agrees}: impact {}",
            diff.summary.max_impact.as_str()
        )),
    ]
}

/// The answer of Palette to `--repave`: `no repave`, or `repave` with the code and the pack of
/// each reason.
pub(crate) fn repave_words(repave: &PaletteRepave) -> String {
    if !repave.required {
        return "no repave".to_string();
    }
    let reasons: Vec<String> = repave
        .reasons
        .iter()
        .map(|r| format!("{} {}", r.code, r.pack))
        .collect();
    if reasons.is_empty() {
        "repave".to_string()
    } else {
        format!("repave: {}", reasons.join(", "))
    }
}

/// The word of `diff`: `identical`, `same-content`, or `changed`.
pub(crate) fn diff_word(diff: &Diff) -> &'static str {
    if diff.same {
        PairStatus::Identical.as_str()
    } else if diff.same_content {
        PairStatus::SameContent.as_str()
    } else {
        Status::Changed.as_str()
    }
}

/// The lines of `same-release` on `records`, from `chains`, its documents: each pair of records
/// with its status and its reasons, then the answer.
pub(crate) fn release_lines(records: &[String], chains: Part<'_, [Chain]>) -> Vec<Line> {
    let mut lines = vec![Line::Heading(format!(
        "one release: strata {} {}",
        RefCommand::SameRelease.as_str(),
        records.join(" ")
    ))];
    lines.extend(part_lines(chains, |chains| {
        chains.iter().flat_map(chain_lines).collect()
    }));
    lines
}

/// Each pair of `chain` with its status and the reason of each difference, then the answer.
fn chain_lines(chain: &Chain) -> Vec<Line> {
    let mut lines = Vec::new();
    for pair in &chain.pairs {
        lines.push(Line::Text(format!(
            "{}  {} -> {}",
            pair.status.as_str(),
            pair.a,
            pair.b
        )));
        lines.extend(pair.reasons.iter().map(|r| Line::Text(format!("  {r}"))));
    }
    let s = &chain.summary;
    lines.push(Line::Text(if chain.same {
        format!("one release: {} passed", count_of(s.passed, "pair"))
    } else {
        format!(
            "not one release: {} of {} failed",
            s.failed,
            count_of(s.pairs, "pair")
        )
    }));
    lines
}
