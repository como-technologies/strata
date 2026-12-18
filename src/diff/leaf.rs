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
    /// True when the leaf is a value of a pack that came with its new version. The default values
    /// of the two versions differ at the path in the same way: see
    /// [`VersionDefaults`](super::VersionDefaults).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_new_version: bool,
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
        from_new_version: false,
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
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn paths_of_text_gives_each_leaf_that_is_the_text_in_the_form_of_leaf_diff() {
        let v = json!({
            "auth": {"password": "********", "user": "fred"},
            "users": [{"name": "barney", "token": "********"}],
            "keys": ["********", "*********"],
            "count": 8
        });
        assert_eq!(
            paths_of_text(&v, "********"),
            ["auth.password", "keys[0]", "users[name=barney].token"]
        );
        assert!(paths_of_text(&json!("********"), "********").is_empty());
        assert!(paths_of_text(&Value::Null, "********").is_empty());
    }

    #[test]
    fn leaf_diff_reports_changed_added_removed_and_keeps_false_and_null() {
        let a = json!({"x": {"on": true, "n": null, "gone": 1}, "list": [1, 2]});
        let b = json!({"x": {"on": false, "n": null, "new": "v"}, "list": [1, 2, 3]});
        let d = leaf_diff(&a, &b);
        let paths: Vec<(Op, &str)> = d.iter().map(|l| (l.op, l.path.as_str())).collect();
        assert_eq!(
            paths,
            vec![
                (Op::Added, "list[2]"),
                (Op::Removed, "x.gone"),
                (Op::Added, "x.new"),
                (Op::Changed, "x.on"),
            ]
        );
    }

    #[test]
    fn arrays_of_named_objects_are_addressed_by_name() {
        let a = json!({"env": [{"name": "A", "value": "1"}, {"name": "B", "value": "2"}]});
        let b = json!({"env": [{"name": "Z", "value": "0"}, {"name": "A", "value": "1"}, {"name": "B", "value": "3"}]});
        let d = leaf_diff(&a, &b);
        let paths: Vec<(Op, &str)> = d.iter().map(|l| (l.op, l.path.as_str())).collect();
        assert_eq!(
            paths,
            vec![
                (Op::Changed, "env[name=B].value"),
                (Op::Added, "env[name=Z].name"),
                (Op::Added, "env[name=Z].value"),
            ]
        );
        assert_eq!(
            d[0].segments,
            vec![
                Segment::Key("env".into()),
                Segment::Named { name: "B".into() },
                Segment::Key("value".into())
            ]
        );
    }

    #[test]
    fn a_segment_is_text_for_a_key_an_integer_for_an_index_and_an_object_for_a_named_item() {
        let listed = leaf_diff(&json!({"a": [1, 2]}), &json!({"a": [1, 3]}));
        let named = leaf_diff(
            &json!({"e": [{"name": "A", "v": 1}]}),
            &json!({"e": [{"name": "A", "v": 2}]}),
        );
        assert_eq!(
            serde_json::to_value(&listed[0].segments).unwrap(),
            json!(["a", 1])
        );
        assert_eq!(
            serde_json::to_value(&named[0].segments).unwrap(),
            json!(["e", {"name": "A"}, "v"])
        );
        let read: Vec<Segment> = serde_json::from_value(json!(["e", 0, {"name": "A"}])).unwrap();
        assert_eq!(
            read,
            [
                Segment::Key("e".into()),
                Segment::Index(0),
                Segment::Named { name: "A".into() }
            ]
        );
    }

    #[test]
    fn empty_or_null_root_against_structure_shows_only_the_structure() {
        for empty in [json!({}), json!(null), json!([])] {
            let d = leaf_diff(&empty, &json!({"a": {"b": 1}}));
            assert_eq!(d.len(), 1, "from {empty}");
            assert_eq!((d[0].op, d[0].path.as_str()), (Op::Added, "a.b"));
            let d = leaf_diff(&json!({"a": {"b": 1}}), &empty);
            assert_eq!((d[0].op, d[0].path.as_str()), (Op::Removed, "a.b"));
        }
    }

    #[test]
    fn empty_containers_are_leaves() {
        let d = leaf_diff(&json!({"a": {}}), &json!({"a": []}));
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].op, Op::Changed);
    }

    /// The op and the path of each leaf of `d`, in order.
    fn ops(d: &[Leaf]) -> Vec<(Op, &str)> {
        d.iter().map(|l| (l.op, l.path.as_str())).collect()
    }

    /// The list `pack.content.images` of the values of a pack, with one item for each image.
    fn images(names: &[&str]) -> Value {
        let items: Vec<Value> = names.iter().map(|n| json!({ "image": n })).collect();
        json!({"pack": {"content": {"images": items}}})
    }

    #[test]
    fn an_image_removed_from_the_middle_of_the_list_is_one_removal_and_no_item_after_it_moves() {
        let seven = ["a:1", "b:1", "c:1", "d:1", "e:1", "f:1", "g:1"];
        let six = ["a:1", "b:1", "c:1", "e:1", "f:1", "g:1"];
        let d = leaf_diff(&images(&seven), &images(&six));
        assert_eq!(ops(&d), [(Op::Removed, "pack.content.images[3].image")]);
        assert_eq!(d[0].old, Some(json!("d:1")));
        // the other way, it is one addition at its index of side B
        let d = leaf_diff(&images(&six), &images(&seven));
        assert_eq!(ops(&d), [(Op::Added, "pack.content.images[3].image")]);
    }

    #[test]
    fn a_list_of_scalars_takes_an_insert_and_a_change_as_one_leaf_each() {
        let a = json!({"preKubeadmCommands": ["one", "two", "three", "four"]});
        let b = json!({"preKubeadmCommands": ["one", "new", "two", "three", "FOUR"]});
        let d = leaf_diff(&a, &b);
        assert_eq!(
            ops(&d),
            [
                (Op::Added, "preKubeadmCommands[1]"),
                (Op::Changed, "preKubeadmCommands[4]"),
            ],
            "a changed item has its index of side B"
        );
        assert_eq!(
            (d[1].old.clone(), d[1].new.clone()),
            (Some(json!("four")), Some(json!("FOUR")))
        );
    }

    #[test]
    fn a_file_inserted_in_the_middle_of_the_files_is_one_added_item_and_a_changed_file_is_one_change()
     {
        let file = |path: &str, content: &str| json!({"targetPath": path, "content": content});
        let a = json!({"kubeadmconfig": {"files": [
            file("/etc/a", "1"), file("/etc/b", "2"), file("/etc/c", "3")
        ]}});
        let b = json!({"kubeadmconfig": {"files": [
            file("/etc/a", "1"), file("/etc/new", "0"), file("/etc/b", "2"), file("/etc/c", "4")
        ]}});
        let d = leaf_diff(&a, &b);
        assert_eq!(
            ops(&d),
            [
                (Op::Added, "kubeadmconfig.files[1].content"),
                (Op::Added, "kubeadmconfig.files[1].targetPath"),
                (Op::Changed, "kubeadmconfig.files[3].content"),
            ]
        );
    }

    #[test]
    fn an_item_that_one_side_holds_has_its_index_on_that_side() {
        let a = json!({"l": ["x", "keep", "y"]});
        let b = json!({"l": ["keep", "y", "z"]});
        let d = leaf_diff(&a, &b);
        assert_eq!(ops(&d), [(Op::Removed, "l[0]"), (Op::Added, "l[2]")]);
    }

    #[test]
    fn each_index_of_a_path_sorts_as_a_number() {
        let names: Vec<String> = (0..12).map(|i| format!("i{i}:1")).collect();
        let moved: Vec<String> = (0..12).map(|i| format!("i{i}:2")).collect();
        let a: Vec<&str> = names.iter().map(String::as_str).collect();
        let b: Vec<&str> = moved.iter().map(String::as_str).collect();
        let d = leaf_diff(&images(&a), &images(&b));
        let paths: Vec<&str> = d.iter().map(|l| l.path.as_str()).collect();
        let want: Vec<String> = (0..12)
            .map(|i| format!("pack.content.images[{i}].image"))
            .collect();
        assert_eq!(paths, want, "images[4] comes before images[10]");
        // a key comes before an index, and an index before a named item
        let mut segments = [
            Segment::Named { name: "a".into() },
            Segment::Index(10),
            Segment::Key("z".into()),
            Segment::Index(4),
        ];
        segments.sort();
        assert_eq!(
            segments,
            [
                Segment::Key("z".into()),
                Segment::Index(4),
                Segment::Index(10),
                Segment::Named { name: "a".into() },
            ]
        );
    }

    #[test]
    fn an_empty_collection_that_gets_items_is_one_change_of_its_path() {
        let a = json!({"certgen": {"tolerations": [], "labels": {}, "x": null}});
        let b = json!({"certgen": {
            "tolerations": [{"operator": "Exists"}],
            "labels": {"app": "c"},
            "x": {"y": 1}
        }});
        let d = leaf_diff(&a, &b);
        assert_eq!(
            ops(&d),
            [
                (Op::Changed, "certgen.labels"),
                (Op::Changed, "certgen.tolerations"),
                (Op::Changed, "certgen.x"),
            ],
            "nothing was removed"
        );
        assert_eq!(d[1].old, Some(json!([])));
        assert_eq!(d[1].new, Some(json!([{"operator": "Exists"}])));
        // the other way, the items that go are one change too
        let d = leaf_diff(&b, &a);
        assert_eq!(d.len(), 3);
        assert!(d.iter().all(|l| l.op == Op::Changed));
    }

    #[test]
    fn a_map_against_a_list_gives_the_leaves_of_each_side() {
        let d = leaf_diff(&json!({"a": {"k": 1}}), &json!({"a": [1]}));
        assert_eq!(ops(&d), [(Op::Removed, "a.k"), (Op::Added, "a[0]")]);
    }

    #[test]
    fn two_lists_of_named_items_pair_by_name_and_a_list_with_one_name_twice_pairs_by_place() {
        let a = json!({"env": [{"name": "A", "v": 1}, {"name": "A", "v": 2}]});
        let b = json!({"env": [{"name": "A", "v": 1}, {"name": "A", "v": 3}]});
        let d = leaf_diff(&a, &b);
        assert_eq!(ops(&d), [(Op::Changed, "env[1].v")]);
    }
}
