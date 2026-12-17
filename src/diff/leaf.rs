//! The leaf comparison: each value of two JSON documents that differs, by its path.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use similar::{Algorithm, DiffTag, capture_diff_slices};

use super::zip_by_key;
use crate::closed_set::impl_closed_set;
use crate::closed_set::legend::Described;
use crate::content::canon::canonical_json;
use crate::json::value_at;

/// What happened to one leaf or manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    /// Present on both sides with different values.
    Changed,
    /// Present only in B.
    Added,
    /// Present only in A.
    Removed,
}

impl_closed_set!(Op {
    Changed => "changed",
    Added => "added",
    Removed => "removed",
});

impl Described for Op {
    fn describe(self) -> &'static str {
        match self {
            Self::Changed => "The leaf exists on both sides with different values.",
            Self::Added => "The leaf exists only in B.",
            Self::Removed => "The leaf exists only in A.",
        }
    }
}

/// One value that differs at one path.
///
/// Each side holds a scalar or an empty container. A scalar or an empty container against a list
/// or a map with items is one change too. Each side then holds its whole value.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Leaf {
    /// What happened.
    pub op: Op,
    /// Dotted path; array items as `[i]`, or `[name=<value>]` when every item has a unique name.
    /// An item that only A holds has its index in A, and each other item its index in B
    pub path: String,
    /// The same path as segments, in order
    pub segments: Vec<Segment>,
    /// Value in A, absent for additions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<Value>,
    /// Value in B, absent for removals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<Value>,
}

/// One step of the path of a leaf. JSON writes a key as text, an index as an integer, and a named
/// item as an object with its `name`.
///
/// The segments sort as the paths do. A key sorts by its text, an index by its number, and a
/// named item by its name. So `images[4]` comes before `images[10]`. A key comes
/// before an index, and an index before a named item, as in the text of a path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(inline)]
pub enum Segment {
    /// A key of an object.
    Key(String),
    /// The index of an item of a list.
    Index(usize),
    /// An item of a list that has a unique `name`, found by that name.
    Named {
        /// The name of the item.
        name: String,
    },
}

fn render_path(segs: &[Segment]) -> String {
    let mut out = String::new();
    for seg in segs {
        match seg {
            Segment::Key(k) => {
                if !out.is_empty() {
                    out.push('.');
                }
                out.push_str(k);
            }
            Segment::Index(i) => out.push_str(&format!("[{i}]")),
            Segment::Named { name } => out.push_str(&format!("[name={name}]")),
        }
    }
    out
}

/// When every item is an object with a unique string `name`, address items by name so that an
/// insertion shows as one addition rather than shifted neighbors.
fn name_keys(items: &[Value]) -> Option<Vec<String>> {
    let mut names = Vec::with_capacity(items.len());
    for it in items {
        let n = value_at(it, "/name").as_str()?;
        if names.iter().any(|x: &String| x == n) {
            return None;
        }
        names.push(n.to_string());
    }
    Some(names)
}

/// The segments of each leaf of one document, with its value.
type Leaves<'a> = Vec<(Vec<Segment>, &'a Value)>;

/// True when `v` is a list or a map with items. Each other value is a leaf.
fn has_items(v: &Value) -> bool {
    match v {
        Value::Object(m) => !m.is_empty(),
        Value::Array(a) => !a.is_empty(),
        _ => false,
    }
}

/// Put each leaf of `v` in `out`. `path` holds the segments down to `v`.
fn flatten<'a>(v: &'a Value, path: &mut Vec<Segment>, out: &mut Leaves<'a>) {
    match v {
        Value::Object(m) if !m.is_empty() => {
            for (k, x) in m {
                path.push(Segment::Key(k.clone()));
                flatten(x, path, out);
                path.pop();
            }
        }
        Value::Array(a) if !a.is_empty() => {
            if let Some(names) = name_keys(a) {
                for (x, n) in a.iter().zip(names) {
                    path.push(Segment::Named { name: n });
                    flatten(x, path, out);
                    path.pop();
                }
            } else {
                for (i, x) in a.iter().enumerate() {
                    path.push(Segment::Index(i));
                    flatten(x, path, out);
                    path.pop();
                }
            }
        }
        _ => out.push((path.clone(), v)),
    }
}

/// The path of each leaf of `v` that is the text `text`, sorted, in the form of [`leaf_diff`].
/// A document that is the text itself has no path, so it gives none.
pub(crate) fn paths_of_text(v: &Value, text: &str) -> Vec<String> {
    paths_of_text_under(Vec::new(), v, text)
}

/// [`paths_of_text`] of `v`, the content of the manifest `name`, each one under the item of the
/// manifest in the list `manifests`, such as `manifests[name=db].stringData.token`.
pub(crate) fn manifest_paths_of_text(name: &str, v: &Value, text: &str) -> Vec<String> {
    let under = vec![
        // the key of the manifests of a pack in a record
        Segment::Key("manifests".to_string()),
        Segment::Named {
            name: name.to_string(),
        },
    ];
    paths_of_text_under(under, v, text)
}

/// [`paths_of_text`] of `v`, each path after the segments `under`. A document that is the text
/// itself gives no path.
fn paths_of_text_under(mut under: Vec<Segment>, v: &Value, text: &str) -> Vec<String> {
    let depth = under.len();
    let mut leaves = Leaves::new();
    flatten(v, &mut under, &mut leaves);
    leaves.sort_by(|(p, _), (q, _)| p.cmp(q));
    leaves
        .into_iter()
        .filter(|(segments, x)| segments.len() > depth && x.as_str() == Some(text))
        .map(|(segments, _)| render_path(&segments))
        .collect()
}

/// The leaf of `op` at `segments`, with the value of each side that holds one.
fn leaf(op: Op, segments: Vec<Segment>, old: Option<&Value>, new: Option<&Value>) -> Leaf {
    Leaf {
        op,
        path: render_path(&segments),
        segments,
        old: old.cloned(),
        new: new.cloned(),
    }
}

/// Each leaf of `v`, the value at `path` that only one side holds. `removed` is true for a value
/// of side A, and false for a value of side B.
fn one_side(removed: bool, v: &Value, path: &mut Vec<Segment>, out: &mut Vec<Leaf>) {
    let mut leaves = Leaves::new();
    flatten(v, path, &mut leaves);
    out.extend(leaves.into_iter().map(|(segments, x)| {
        if removed {
            leaf(Op::Removed, segments, Some(x), None)
        } else {
            leaf(Op::Added, segments, None, Some(x))
        }
    }));
}

/// The leaves at `path` of the value of each side that holds one.
fn sides(a: Option<&Value>, b: Option<&Value>, path: &mut Vec<Segment>, out: &mut Vec<Leaf>) {
    match (a, b) {
        (Some(x), Some(y)) => walk(x, y, path, out),
        (Some(x), None) => one_side(true, x, path, out),
        (None, Some(y)) => one_side(false, y, path, out),
        (None, None) => {}
    }
}

/// Each leaf that differs between `a` and `b`, the values at `path`, into `out`: see
/// [`leaf_diff`].
fn walk(a: &Value, b: &Value, path: &mut Vec<Segment>, out: &mut Vec<Leaf>) {
    if a == b {
        return;
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) if has_items(a) && has_items(b) => {
            for (key, p, q) in zip_by_key(x, y) {
                path.push(Segment::Key(key.clone()));
                sides(p, q, path, out);
                path.pop();
            }
        }
        (Value::Array(x), Value::Array(y)) if has_items(a) && has_items(b) => {
            list_walk(x, y, path, out);
        }
        _ => match (has_items(a), has_items(b)) {
            // a map against a list: the leaves of each side
            (true, true) => {
                one_side(true, a, path, out);
                one_side(false, b, path, out);
            }
            // an empty document against a document with items: the items alone
            (true, false) if path.is_empty() => one_side(true, a, path, out),
            (false, true) if path.is_empty() => one_side(false, b, path, out),
            _ => out.push(leaf(Op::Changed, path.clone(), Some(a), Some(b))),
        },
    }
}

/// Each leaf that differs between the lists `x` and `y`, the lists at `path`, into `out`.
///
/// Two lists whose items each have a unique `name` pair the items by name. Two other lists pair
/// their equal items in order, by the longest common run of the Myers diff. Between two runs, the
/// items of each side pair by place, and the rest are removed or added.
fn list_walk(x: &[Value], y: &[Value], path: &mut Vec<Segment>, out: &mut Vec<Leaf>) {
    if let (Some(p), Some(q)) = (name_keys(x), name_keys(y)) {
        for (name, a, b) in zip_by_key(p.into_iter().zip(x), q.into_iter().zip(y)) {
            path.push(Segment::Named { name });
            sides(a, b, path, out);
            path.pop();
        }
        return;
    }
    // two equal items have one canonical text, also with their keys in another order
    let texts = |items: &[Value]| -> Vec<String> { items.iter().map(canonical_json).collect() };
    for op in capture_diff_slices(Algorithm::Myers, &texts(x), &texts(y)) {
        let (tag, old, new) = op.as_tag_tuple();
        if tag == DiffTag::Equal {
            continue;
        }
        // the diff gives ranges inside the two lists, so each get gives a slice
        let p = x.get(old.clone()).unwrap_or_default();
        let q = y.get(new.clone()).unwrap_or_default();
        for k in 0..p.len().max(q.len()) {
            let (a, b) = (p.get(k), q.get(k));
            let index = if b.is_none() {
                old.start + k
            } else {
                new.start + k
            };
            path.push(Segment::Index(index));
            sides(a, b, path, out);
            path.pop();
        }
    }
}

/// Every value that differs between two JSON documents, in the order of the paths.
///
/// The steps:
///
/// 1. Walk the two documents from the root, one path at a time. Two equal values give no leaf.
/// 2. Two maps pair their keys. A key that one side holds gives each leaf under it: `Removed` for
///    side A, or `Added` for side B.
/// 3. Two lists whose items each have a unique `name` pair the items by name. Two other lists pair
///    their equal items by the longest common run. Between two runs, the items pair by place, and
///    the rest are removed or added. An item that only side A holds has its index in A, and each
///    other item its index in B.
/// 4. Two scalars or empty containers are one `Changed` leaf. So is a scalar or an empty container
///    against a list or a map with items: an empty list that gets an item is one change.
/// 5. At the root, an empty document against a document with items gives the leaves of the items
///    alone. A map against a list gives the leaves of each side, at each path.
/// 6. The leaves sort by their segments, so an index sorts as a number.
///
/// The pairs of the lists are the rule that matters. An item inserted in a list is one `Added`
/// item. The items after it do not shift, and they do not show as changed.
pub fn leaf_diff(a: &Value, b: &Value) -> Vec<Leaf> {
    let mut out = Vec::new();
    walk(a, b, &mut Vec::new(), &mut out);
    out.sort_by(|p, q| p.segments.cmp(&q.segments));
    out
}

#[cfg(test)]
mod tests;
