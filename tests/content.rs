//! The content digest, the pins, a snapshot for each applied profile, and the failure class.
//! These are what a caller needs to pin a profile version by digest. They need no network.

use crate::common;

use std::path::Path;

use serde_json::json;
use strata::api::{Method, RawCluster, RawProfile};
use strata::error::{Error, FailureClass};
use strata::snapshot::{Snapshot, Tier};

fn fixtures() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    common::make_fixtures(dir.path());
    dir
}

fn profile(root: &Path, name: &str) -> Snapshot {
    let raw = RawProfile::load_dir(&root.join(name)).unwrap();
    Snapshot::from_raw(&raw, name, "t").unwrap()
}

#[test]
fn one_profile_has_one_content_digest() {
    let dir = fixtures();
    let first = profile(dir.path(), "a");
    let second = profile(dir.path(), "a");
    assert_eq!(first.content_digest(), second.content_digest());
    assert_eq!(first.content_digest().len(), 64);
    assert_ne!(
        first.content_digest(),
        first.root,
        "the two digests answer different questions"
    );
}

#[test]
fn a_rewrite_of_the_values_keeps_the_content_digest() {
    let dir = fixtures();
    // a2 is a with the keys of the kubernetes values in another order and with another indent.
    // Palette rewrites values in this way when it returns them. The digest reads the canonical
    // form, so it does not move.
    let (a, a2) = (profile(dir.path(), "a"), profile(dir.path(), "a2"));
    assert_eq!(a.content_digest(), a2.content_digest());
}

#[test]
fn an_edit_of_the_values_changes_both_digests() {
    let dir = fixtures();
    // a4 is a3 with another pod subnet in the kubernetes values.
    let (a3, a4) = (profile(dir.path(), "a3"), profile(dir.path(), "a4"));
    assert_ne!(a3.root, a4.root);
    assert_ne!(a3.content_digest(), a4.content_digest());
}

/// Two numbers of 42 digits that differ only in the last digit. An `f64` holds about 17
/// significant digits, so the two have one float.
const NUMBERS_OF_42_DIGITS: [&str; 2] = [
    "333333333333333333333333333333333333333333",
    "333333333333333333333333333333333333333334",
];

/// Two integers of 27 digits that differ only in the last digit. 128 bits hold each one and 64
/// bits do not, and the two have one float.
const INTEGERS_OF_27_DIGITS: [&str; 2] =
    ["765432109876543210987654321", "765432109876543210987654322"];

/// The record of the fixture a, with `line` added. The line goes at the end of the values of the
/// first pack, `ubuntu-aws`, and of the content of the one manifest.
fn a_with_line(root: &Path, line: &str) -> Snapshot {
    let mut raw = RawProfile::load_dir(&root.join("a")).unwrap();
    let line = format!("\n{line}\n");
    let values = &mut raw.profile["spec"]["published"]["packs"][0]["values"];
    *values = json!(format!("{}{line}", values.as_str().unwrap()));
    // the fifth pack, prometheus-operator, holds the one manifest of a
    let content = &mut raw.manifests["spec"]["packs"][4]["spec"]["manifests"][0]["content"];
    *content = json!(format!("{}{line}", content.as_str().unwrap()));
    Snapshot::from_raw(&raw, "a", "t").unwrap()
}

/// The record of the fixture a, with the line `bigNumber: <number>` added: see [`a_with_line`].
fn a_with_number(root: &Path, number: &str) -> Snapshot {
    a_with_line(root, &format!("bigNumber: {number}"))
}

/// Two records of the fixture a for each key that the canonical form writes as its text. The keys
/// are a number, a boolean, null, and a number that a float does not hold. Each record has a map
/// with the key, and with a string of the text of the key. The two records differ only in the
/// value of the key.
fn a_with_keys_of_one_text(root: &Path) -> [(&'static str, [Snapshot; 2]); 4] {
    ["1.5", "true", "null", NUMBERS_OF_42_DIGITS[1]].map(|key| {
        let line = |first: &str| format!("sameText: {{{key}: {first}, \"{key}\": b}}");
        (key, ["a", "c"].map(|first| a_with_line(root, &line(first))))
    })
}

#[test]
fn two_values_that_differ_after_the_17th_digit_of_a_number_give_two_values_hashes_and_two_roots() {
    let dir = fixtures();
    let [a, b] = NUMBERS_OF_42_DIGITS.map(|n| a_with_number(dir.path(), n));
    assert_ne!(a.packs[0].values_hash, b.packs[0].values_hash);
    assert_ne!(a.root, b.root);
}

#[test]
fn two_manifests_that_differ_after_the_17th_digit_of_a_number_give_two_content_hashes() {
    let dir = fixtures();
    let [a, b] = NUMBERS_OF_42_DIGITS.map(|n| a_with_number(dir.path(), n));
    let content_hash = |s: &Snapshot| s.packs[4].manifests[0].content_hash.clone();
    assert_eq!(a.packs[4].name, "prometheus-operator");
    assert_ne!(content_hash(&a), content_hash(&b));
}

#[test]
fn values_with_an_integer_of_65_to_128_bits_parse_and_two_such_integers_give_two_values_hashes() {
    let dir = fixtures();
    let [a, b] = INTEGERS_OF_27_DIGITS.map(|n| a_with_number(dir.path(), n));
    let quoted = a_with_number(dir.path(), &format!("\"{}\"", INTEGERS_OF_27_DIGITS[0]));
    assert_eq!(a.packs[0].values_parse_error, None);
    assert_eq!(
        a.packs[0].values_canon["bigNumber"],
        INTEGERS_OF_27_DIGITS[0]
    );
    assert_eq!(a.packs[0].values_hash, quoted.packs[0].values_hash);
    assert_ne!(a.packs[0].values_hash, b.packs[0].values_hash);
    assert_ne!(a.root, b.root);
}

#[test]
fn a_manifest_with_an_integer_of_65_to_128_bits_parses_and_two_such_integers_give_two_content_hashes()
 {
    let dir = fixtures();
    let [a, b] = INTEGERS_OF_27_DIGITS.map(|n| a_with_number(dir.path(), n));
    let quoted = a_with_number(dir.path(), &format!("\"{}\"", INTEGERS_OF_27_DIGITS[0]));
    let manifest = |s: &Snapshot| s.packs[4].manifests[0].clone();
    assert_eq!(manifest(&a).content_parse_error, None);
    assert_eq!(manifest(&a).content_hash, manifest(&quoted).content_hash);
    assert_ne!(manifest(&a).content_hash, manifest(&b).content_hash);
}

/// The record of the saved cluster `cluster-merged`, with a cloud config whose pool has the root
/// device size `size`. The cloud config is JSON text, as Palette gives it.
fn cluster_with_device_size(root: &Path, size: &str) -> Snapshot {
    let dir = root.join("cluster-merged");
    let pool = format!(r#"{{"name": "worker-pool", "rootDeviceSize": {size}}}"#);
    let config = format!(r#"{{"spec": {{"machinePoolConfig": [{pool}]}}}}"#);
    std::fs::write(dir.join(RawCluster::CLOUD_CONFIG), config).unwrap();
    let raw = RawCluster::load_dir(&dir).unwrap();
    Snapshot::from_cluster(&raw, None, "lab-cluster", "t").unwrap()
}

#[test]
fn two_cloud_configs_that_differ_after_the_17th_digit_of_a_number_give_two_hashes_of_the_shape() {
    let dir = fixtures();
    for numbers in [INTEGERS_OF_27_DIGITS, NUMBERS_OF_42_DIGITS] {
        let [a, b] = numbers.map(|n| {
            let record = cluster_with_device_size(dir.path(), n);
            let cluster = record.source.cluster.unwrap();
            cluster.tier(Tier::Shape).unwrap().clone()
        });
        assert_eq!(a.fields["pools"][0]["rootDeviceSize"], numbers[0]);
        assert_ne!(a.hash, b.hash, "{numbers:?}");
    }
}

#[test]
fn two_values_that_differ_only_in_the_first_of_two_keys_of_one_text_give_two_values_hashes_and_two_roots()
 {
    let dir = fixtures();
    for (key, [a, b]) in a_with_keys_of_one_text(dir.path()) {
        assert_ne!(a.packs[0].values_hash, b.packs[0].values_hash, "{key}");
        assert_ne!(a.root, b.root, "{key}");
        assert!(a.packs[0].values_parse_error.is_some(), "{key}");
    }
}

#[test]
fn two_manifests_that_differ_only_in_the_first_of_two_keys_of_one_text_give_two_content_hashes() {
    let dir = fixtures();
    for (key, [a, b]) in a_with_keys_of_one_text(dir.path()) {
        let manifest = |s: &Snapshot| s.packs[4].manifests[0].clone();
        assert_ne!(
            manifest(&a).content_hash,
            manifest(&b).content_hash,
            "{key}"
        );
        assert!(manifest(&a).content_parse_error.is_some(), "{key}");
    }
}

#[test]
fn another_tag_name_is_another_root_and_the_same_content() {
    let dir = fixtures();
    // a7 is a with the OS pack pinned under another tag name for the same version. The tag is
    // a name a registry gives a build, and not the build.
    let (a, a7) = (profile(dir.path(), "a"), profile(dir.path(), "a7"));
    assert_ne!(a.root, a7.root);
    assert_eq!(a.content_digest(), a7.content_digest());
}

#[test]
fn another_pack_type_is_another_root_and_the_same_content() {
    let dir = fixtures();
    // a5 is a3 with the pack type `oci` in place of `spectro`. The type is identity, not content.
    let (a3, a5) = (profile(dir.path(), "a3"), profile(dir.path(), "a5"));
    assert_ne!(a3.root, a5.root);
    assert_eq!(a3.content_digest(), a5.content_digest());
}

#[test]
fn a_pack_with_no_registry_is_another_root_and_the_same_content() {
    let dir = fixtures();
    // a6 is a with the type `manifest` and no registry uid: only ids that Palette gives differ.
    let (a, a6) = (profile(dir.path(), "a"), profile(dir.path(), "a6"));
    assert_ne!(a.root, a6.root);
    assert_eq!(a.content_digest(), a6.content_digest());
}

#[test]
fn another_archive_is_another_content_digest() {
    let dir = fixtures();
    // a3 has each pack digest rewritten: the registry holds other bytes for the same version.
    assert_ne!(
        profile(dir.path(), "a").content_digest(),
        profile(dir.path(), "a3").content_digest()
    );
}

/// The content digest is a contract with every tool that pins a version by it. This test holds
/// the digest of one fixture. It fails when the encoding changes, whether by its tag or by the
/// fields it covers, so the change is a decision and not an accident. A new encoding is a new
/// tag, `content/2`, and a new value here; an edit to the fixture `a` is a new value here too.
#[test]
fn the_content_digest_encoding_is_pinned() {
    assert_eq!(strata::snapshot::CONTENT_DIGEST, "content/1");
    let dir = fixtures();
    assert_eq!(
        profile(dir.path(), "a").content_digest(),
        "44680519d410b0a10413a10c3668323d9b30e991529eae3d4b0a0464b50a15ea"
    );
}

#[test]
fn a_record_carries_the_content_digest_and_an_old_record_still_loads() {
    let dir = fixtures();
    let snapshot = profile(dir.path(), "a");
    let mut json = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(json["contentDigest"], snapshot.content_digest());

    // A record from before this field has no `contentDigest`. It loads, and the digest is
    // calculated from the pack hashes that every record holds.
    json.as_object_mut().unwrap().remove("contentDigest");
    let old: Snapshot = serde_json::from_value(json).unwrap();
    assert_eq!(old.content_digest(), snapshot.content_digest());
}

#[test]
fn the_pins_are_the_packs_that_come_from_a_registry() {
    let dir = fixtures();
    let pins = profile(dir.path(), "a").pins();
    let kubernetes = pins
        .iter()
        .find(|pin| pin.name == "kubernetes")
        .expect("a pins kubernetes");
    assert_eq!(kubernetes.version, "1.29.4");
    assert!(
        kubernetes.digest.starts_with("sha256:"),
        "the digest is the one the registry gives"
    );

    // In a6 every pack has the type `manifest`, so it comes from no registry and is not a pin.
    assert!(profile(dir.path(), "a6").pins().is_empty());
}

#[test]
fn one_read_of_a_cluster_gives_a_snapshot_for_each_profile_it_applies() {
    let dir = fixtures();
    let raw = RawCluster::load_dir(&dir.path().join("cluster-merged")).unwrap();
    let each = Snapshot::each_from_cluster(&raw, "cluster:lab-cluster", "t").unwrap();
    assert_eq!(each.len(), 2, "cluster-merged applies b and addons");

    // Each one is the snapshot that `cluster:<x>/<profile>` gives.
    for snapshot in &each {
        let name = &snapshot.source.name;
        let alone = Snapshot::from_cluster(&raw, Some(name), "cluster:lab-cluster", "t").unwrap();
        assert_eq!(snapshot.root, alone.root, "{name}");
    }
    // A cluster that runs a recorded version has the digests of that record.
    let b = each
        .iter()
        .find(|s| s.source.name == profile(dir.path(), "b").source.name)
        .unwrap();
    assert_eq!(
        b.content_digest(),
        profile(dir.path(), "b").content_digest()
    );
}

#[test]
fn a_merged_record_has_one_root_whatever_order_palette_lists_the_profiles() {
    let dir = fixtures();
    // cluster-merged-reversed is cluster-merged with the two templates the other way round, as
    // Palette lists them for another cluster built from the same definition.
    let listed = RawCluster::load_dir(&dir.path().join("cluster-merged")).unwrap();
    let reversed = RawCluster::load_dir(&dir.path().join("cluster-merged-reversed")).unwrap();
    let one = Snapshot::from_cluster(&listed, None, "cluster:lab-cluster", "t").unwrap();
    let other = Snapshot::from_cluster(&reversed, None, "cluster:lab-cluster", "t").unwrap();
    assert_eq!(one.root, other.root);
    assert_eq!(one.content_digest(), other.content_digest());

    // The cluster profile comes first, then the add-on profile, in both records.
    assert_eq!(one.source.name, "lab-profile+lab-addons");
    assert_eq!(other.source.name, "lab-profile+lab-addons");
    let names = |snapshot: &Snapshot| -> Vec<String> {
        let cluster = snapshot.source.cluster.as_ref().unwrap();
        cluster.profiles.iter().map(|p| p.name.clone()).collect()
    };
    assert_eq!(names(&one), ["lab-profile", "lab-addons"]);
    assert_eq!(names(&other), ["lab-profile", "lab-addons"]);

    // One snapshot for each profile comes in the same order.
    let each = Snapshot::each_from_cluster(&reversed, "cluster:lab-cluster", "t").unwrap();
    let each: Vec<&str> = each.iter().map(|s| s.source.name.as_str()).collect();
    assert_eq!(each, ["lab-profile", "lab-addons"]);
}

#[test]
fn an_error_has_a_failure_class() {
    let api = |status| Error::Api {
        method: Method::Get,
        status,
        path: "/v1/x".into(),
        body: String::new(),
        retry_after: None,
        key_proved: false,
    };
    assert_eq!(api(503).class(), FailureClass::Transient);
    assert_eq!(api(429).class(), FailureClass::Transient);
    assert_eq!(api(403).class(), FailureClass::Terminal);
    assert_eq!(api(404).class(), FailureClass::Terminal);
    let missing = Error::ClusterNotFound {
        cluster: "x".into(),
        available: vec![],
    };
    assert_eq!(missing.class(), FailureClass::Terminal);
    assert_eq!(Error::NoUid.class(), FailureClass::Unknown);
}
