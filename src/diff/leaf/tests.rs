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
fn a_file_inserted_in_the_middle_of_the_files_is_one_added_item_and_a_changed_file_is_one_change() {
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
