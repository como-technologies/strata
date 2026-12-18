//! The tests of the read of the default values. They cover two live sides, a pack version that
//! Palette no longer has, two record files with no connection, and `verify`.

use std::cell::Cell;
use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::api::{MemoryApi, routes};
use crate::ops::{SnapshotOptions, compare, snapshot_for, verify};
use crate::snapshot::Snapshot;

/// The time of each record and of each diff.
const AT: &str = "2026-09-17T06:00:00Z";

/// The default values of the two versions of the pack. The registry moves `image.tag`, and keeps
/// `replicas`.
const DEFAULTS_1: &str = "image:\n  tag: v1\nreplicas: 1\n";
const DEFAULTS_2: &str = "image:\n  tag: v2\nreplicas: 1\n";

/// The pack uid of each version.
const PACK_1: &str = "64f00000000000000000c1c1";
const PACK_2: &str = "64f00000000000000000c1c2";

/// The uid of each profile version.
const PROFILE_1: &str = "64f00000000000000000a1a1";
const PROFILE_2: &str = "64f00000000000000000a1a2";

/// `api` with the profile version `uid`, which pins the pack `pack` at `version` with `values`.
fn with_profile(api: MemoryApi, uid: &str, version: &str, pack: &str, values: &str) -> MemoryApi {
    let pin = json!({
        "name": "cilium", "layer": "cni", "type": "spectro", "tag": version, "version": version,
        "packUid": pack, "registryUid": "r1", "digest": format!("sha256:{pack}"), "values": values,
    });
    api.with(
        routes::profile_route(uid),
        json!({
            "metadata": {"uid": uid, "name": "demo"},
            "spec": {"version": version, "published": {
                "cloudType": "aws", "type": "cluster", "packs": [pin],
            }},
        }),
    )
    .with(routes::manifests_route(uid), json!({"spec": {"packs": []}}))
    .with(routes::variables_route(uid), json!({"variables": []}))
}

/// The answer of `GET /v1/packs/{uid}` for the pack `uid` with the default values `values`.
fn pack_answer(uid: &str, values: &str) -> serde_json::Value {
    json!({"name": "cilium", "packValues": [{"packUid": uid, "values": values, "schema": []}]})
}

/// Two profile versions that move the pack from version 1.0.0 to 2.0.0. The record keeps the
/// default of `image.tag`, and a person sets `replicas` to 3 at version 2.0.0.
fn profiles() -> MemoryApi {
    let api = with_profile(MemoryApi::new(), PROFILE_1, "1.0.0", PACK_1, DEFAULTS_1);
    with_profile(
        api,
        PROFILE_2,
        "2.0.0",
        PACK_2,
        "image:\n  tag: v2\nreplicas: 3\n",
    )
}

/// The record of the profile version `uid` that `api` serves.
fn record_of(api: &MemoryApi, uid: &str) -> Snapshot {
    snapshot_for(
        &Ref::Uid(uid.to_string()),
        &SnapshotOptions::default(),
        || Ok(Palette::new(api.clone())),
        AT,
        &Progress::silent(),
    )
    .unwrap()
}

/// The diff of the two profile versions that `api` serves.
fn diff_of(api: &MemoryApi) -> Diff {
    compare(&record_of(api, PROFILE_1), &record_of(api, PROFILE_2), AT)
}

/// The path of each leaf of the one pack of `d`, with its mark.
fn marks(d: &Diff) -> Vec<(String, bool)> {
    d.packs[0]
        .values
        .diff
        .iter()
        .map(|l| (l.path.clone(), l.from_new_version))
        .collect()
}

#[test]
fn two_live_sides_mark_the_value_that_came_with_the_new_version_and_not_the_value_of_a_person() {
    let api = profiles()
        .with(routes::pack_route(PACK_1), pack_answer(PACK_1, DEFAULTS_1))
        .with(routes::pack_route(PACK_2), pack_answer(PACK_2, DEFAULTS_2));
    let mut d = diff_of(&api);
    let (a, b) = (Ref::Uid(PROFILE_1.into()), Ref::Uid(PROFILE_2.into()));
    let side = Cell::new(None);
    read_version_defaults(
        &mut d,
        &a,
        &b,
        |s| {
            side.set(Some(s));
            Ok(Palette::new(api.clone()))
        },
        &Progress::silent(),
    )
    .unwrap();
    assert_eq!(side.get(), Some(Side::B), "the read goes through side B");
    let values = &d.packs[0].values;
    assert_eq!(values.version_defaults, Some(VersionDefaults::Read));
    assert_eq!(
        marks(&d),
        [
            ("image.tag".to_string(), true),
            ("replicas".to_string(), false)
        ]
    );
    assert_eq!(values.from_new_version(), 1);
}

#[test]
fn a_pack_version_that_palette_no_longer_has_gives_no_default_values() {
    // Palette answers 404 for the pack of version 1.0.0
    let api = profiles().with(routes::pack_route(PACK_2), pack_answer(PACK_2, DEFAULTS_2));
    let mut d = diff_of(&api);
    add_version_defaults(
        &mut d,
        Some(&Palette::new(api.clone())),
        &Progress::silent(),
    )
    .unwrap();
    assert_eq!(
        d.packs[0].values.version_defaults,
        Some(VersionDefaults::NotServed)
    );
    assert_eq!(d.packs[0].values.from_new_version(), 0);
}

#[test]
fn two_record_files_connect_to_nothing_and_say_that_strata_did_not_read_the_default_values() {
    let api = profiles();
    let mut d = diff_of(&api);
    let (a, b) = (
        Ref::Snapshot(PathBuf::from("a.json")),
        Ref::Snapshot(PathBuf::from("b.json")),
    );
    read_version_defaults(
        &mut d,
        &a,
        &b,
        |_| -> Result<Palette<MemoryApi>> { panic!("a record file connects to nothing") },
        &Progress::silent(),
    )
    .unwrap();
    assert_eq!(
        d.packs[0].values.version_defaults,
        Some(VersionDefaults::NoConnection)
    );
    assert_eq!(d.packs[0].values.from_new_version(), 0);
}

#[test]
fn a_record_file_beside_a_live_side_reads_through_the_connection_of_the_live_side() {
    let api = profiles()
        .with(routes::pack_route(PACK_1), pack_answer(PACK_1, DEFAULTS_1))
        .with(routes::pack_route(PACK_2), pack_answer(PACK_2, DEFAULTS_2));
    let mut d = diff_of(&api);
    let (a, b) = (
        Ref::Uid(PROFILE_1.into()),
        Ref::Snapshot(PathBuf::from("b.json")),
    );
    let side = Cell::new(None);
    read_version_defaults(
        &mut d,
        &a,
        &b,
        |s| {
            side.set(Some(s));
            Ok(Palette::new(api.clone()))
        },
        &Progress::silent(),
    )
    .unwrap();
    assert_eq!(side.get(), Some(Side::A));
    assert_eq!(
        d.packs[0].values.version_defaults,
        Some(VersionDefaults::Read)
    );
}

#[test]
fn a_diff_with_no_new_version_connects_to_nothing() {
    let api = with_profile(MemoryApi::new(), PROFILE_1, "1.0.0", PACK_1, DEFAULTS_1);
    let api = with_profile(api, PROFILE_2, "1.0.0", PACK_1, DEFAULTS_2);
    let mut d = diff_of(&api);
    let (a, b) = (Ref::Uid(PROFILE_1.into()), Ref::Uid(PROFILE_2.into()));
    read_version_defaults(
        &mut d,
        &a,
        &b,
        |_| -> Result<Palette<MemoryApi>> { panic!("no pack needs the default values") },
        &Progress::silent(),
    )
    .unwrap();
    assert_eq!(d.packs[0].values.version_defaults, None);
}

#[test]
fn verify_marks_the_value_that_came_with_the_new_version_of_a_pack_edited_in_place() {
    let recorded = record_of(
        &with_profile(MemoryApi::new(), PROFILE_1, "1.0.0", PACK_1, DEFAULTS_1),
        PROFILE_1,
    );
    // an edit in place moves the pack to version 2.0.0, and a person sets `replicas`
    let live = with_profile(
        MemoryApi::new(),
        PROFILE_1,
        "2.0.0",
        PACK_2,
        "image:\n  tag: v2\nreplicas: 3\n",
    )
    .with(routes::pack_route(PACK_1), pack_answer(PACK_1, DEFAULTS_1))
    .with(routes::pack_route(PACK_2), pack_answer(PACK_2, DEFAULTS_2));
    let v = verify(&recorded, &Palette::new(live), AT, &Progress::silent()).unwrap();
    assert!(!v.unchanged);
    assert_eq!(
        v.diff.packs[0].values.version_defaults,
        Some(VersionDefaults::Read)
    );
    assert_eq!(
        marks(&v.diff),
        [
            ("image.tag".to_string(), true),
            ("replicas".to_string(), false)
        ]
    );
}
