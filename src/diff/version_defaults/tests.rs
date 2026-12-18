use serde_json::{Value, json};

use super::*;
use crate::closed_set::ClosedSet;
use crate::diff::Op;
use crate::diff::pack::compared_pack_diff;
use crate::snapshot::Pack;

/// A pack of the layer `cni` at `version`, with the pack uid `uid`, the registry `registry`, and
/// the values `values`.
fn cni(version: &str, uid: &str, registry: &str, values: &str) -> Pack {
    let doc = json!({
        "name": "cilium", "layer": "cni", "type": "spectro", "tag": version,
        "version": version, "packUid": uid, "registryUid": registry,
        "digest": format!("sha256:{uid}"), "values": values,
    });
    Pack::from_api(&doc, &[])
}

/// The default values of version 1.0.0 and of version 2.0.0. The registry moves `image.tag`, adds
/// `image.pull`, removes `legacy`, and keeps `replicas`.
const DEFAULTS_1: &str = "image:\n  tag: v1\nlegacy: true\nreplicas: 1\n";
const DEFAULTS_2: &str = "image:\n  tag: v2\n  pull: Always\nreplicas: 1\n";

/// A record that keeps the defaults of each version, apart from `replicas`, which a person sets to
/// 3 at version 2.0.0.
fn moved() -> PackDiff {
    compared_pack_diff(
        "cni/cilium",
        &cni("1.0.0", "uid-1", "reg-1", DEFAULTS_1),
        &cni(
            "2.0.0",
            "uid-2",
            "reg-1",
            "image:\n  tag: v2\n  pull: Always\nreplicas: 3\n",
        ),
    )
}

/// The path and the mark of each leaf of the values of `p`.
fn marks(p: &PackDiff) -> Vec<(String, Op, bool)> {
    p.values
        .diff
        .iter()
        .map(|l| (l.path.clone(), l.op, l.from_new_version))
        .collect()
}

#[test]
fn a_value_that_came_with_the_new_version_has_the_mark_and_a_value_that_a_person_changed_has_none()
{
    let mut p = moved();
    assert_eq!(
        p.version_uids(),
        Some(("uid-1".to_string(), "uid-2".to_string()))
    );
    let read = p
        .values
        .mark_new_version(Some(DEFAULTS_1), Some(DEFAULTS_2));
    assert_eq!(read, VersionDefaults::Read);
    assert_eq!(
        marks(&p),
        [
            ("image.pull".to_string(), Op::Added, true),
            ("image.tag".to_string(), Op::Changed, true),
            ("legacy".to_string(), Op::Removed, true),
            // the default is 1 on each side, so a person set 3
            ("replicas".to_string(), Op::Changed, false),
        ]
    );
    assert_eq!(p.values.from_new_version(), 3);
}

#[test]
fn a_value_that_differs_from_the_new_default_has_no_mark() {
    // the registry moves the tag to v2, and the record pins v3: a person chose the value
    let mut p = compared_pack_diff(
        "cni/cilium",
        &cni("1.0.0", "uid-1", "reg-1", "image:\n  tag: v1\n"),
        &cni("2.0.0", "uid-2", "reg-1", "image:\n  tag: v3\n"),
    );
    let read = p
        .values
        .mark_new_version(Some("image:\n  tag: v1\n"), Some("image:\n  tag: v2\n"));
    assert_eq!(read, VersionDefaults::Read);
    assert_eq!(p.values.from_new_version(), 0);
}

#[test]
fn default_values_that_palette_does_not_give_or_that_do_not_parse_mark_no_value() {
    for (name, a, b) in [
        ("no values of side A", None, Some(DEFAULTS_2)),
        ("no values of side B", Some(DEFAULTS_1), None),
        ("values that are not YAML", Some("a: [1"), Some(DEFAULTS_2)),
    ] {
        let mut p = moved();
        assert_eq!(
            p.values.mark_new_version(a, b),
            VersionDefaults::NotServed,
            "{name}"
        );
        assert_eq!(p.values.from_new_version(), 0, "{name}");
    }
}

#[test]
fn only_a_pack_from_a_registry_whose_version_moves_and_whose_values_changed_needs_the_defaults() {
    let same_version = compared_pack_diff(
        "cni/cilium",
        &cni("1.0.0", "uid-1", "reg-1", "a: 1\n"),
        &cni("1.0.0", "uid-1", "reg-1", "a: 2\n"),
    );
    assert_eq!(same_version.version_uids(), None, "a value of one version");
    let same_values = compared_pack_diff(
        "cni/cilium",
        &cni("1.0.0", "uid-1", "reg-1", "a: 1\n"),
        &cni("2.0.0", "uid-2", "reg-1", "a: 1\n"),
    );
    assert_eq!(same_values.version_uids(), None, "no value changed");
    let manifest = compared_pack_diff(
        "cni/cilium",
        &cni("1.0.0", "uid-1", "", "a: 1\n"),
        &cni("2.0.0", "uid-2", "", "a: 2\n"),
    );
    assert_eq!(manifest.version_uids(), None, "a pack of no registry");
    // a pack that Palette makes at the create has no uid, and still needs the defaults
    let made = compared_pack_diff(
        "cni/cilium",
        &cni("1.0.0", "uid-1", "reg-1", "a: 1\n"),
        &cni("2.0.0", "", "reg-1", "a: 2\n"),
    );
    assert_eq!(
        made.version_uids(),
        Some(("uid-1".to_string(), String::new()))
    );
}

#[test]
fn the_document_writes_the_mark_and_the_state_only_when_they_are_there() {
    let mut p = moved();
    let before = serde_json::to_value(&p).unwrap();
    assert!(before["values"].get("versionDefaults").is_none());
    assert!(
        before["values"]["diff"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l.get("fromNewVersion").is_none())
    );
    p.values.version_defaults = Some(
        p.values
            .mark_new_version(Some(DEFAULTS_1), Some(DEFAULTS_2)),
    );
    let after = serde_json::to_value(&p).unwrap();
    assert_eq!(
        after["values"]["versionDefaults"],
        VersionDefaults::Read.as_str()
    );
    let marked: Vec<&Value> = after["values"]["diff"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["fromNewVersion"] == true)
        .collect();
    assert_eq!(marked.len(), 3);
}
