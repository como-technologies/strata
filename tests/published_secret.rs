//! A published version, a cluster that runs it, and a candidate of the same pack. Their values hold
//! a value of the schema format `password` in clear, under a key that names no password. A record
//! of each, and the answers that `--raw-dir` saves, hold `********` in place of each such value, as
//! for a draft. So no record keeps a field of the schema with the format `password` in clear. The
//! record of a pack of a registry holds the defaults that the registry publishes, so it gets no
//! mask by the schema.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use strata::api::{HttpApi, MemoryApi, Palette};
use strata::closed_set::ClosedSet;
use strata::error::Error;
use strata::model::cloud::CLOUD_ALL;
use strata::model::profile_type::ProfileType;
use strata::ops;
use strata::reference::{CLUSTER_PREFIX, PACK_PREFIX};
use strata::snapshot::{SubjectKind, Template};
use strata::term::progress::Progress;

use crate::common;
use common::{
    PackFixture, REGISTRY_LISTING, assert_no_saved_file_holds, candidate_snapshot,
    cluster_manifests_route, cluster_route, cluster_template, cluster_variables_route,
    manifests_answer, no_variables, pack_entity_answer, pack_route, profile_document,
    serve_profile, serve_registry_pack, snapshot_of, template, write_yaml,
};

const PROFILE: &str = "64f0000000000000000000d9";
const PACK: &str = "64f0000000000000000000e9";
const CLUSTER: &str = "c1a5000000000000000000e9";
const REGISTRY: &str = "r1";
const SECRET: &str = "s3cret-wilma";

/// The values of the pack `grafana`: the field of the schema `charts.grafana.dbSecret` in clear,
/// in some forms of YAML. Its key names no password.
fn samples() -> Vec<String> {
    let field = |key: &str| format!("charts:\n  grafana:\n    {key}: {SECRET}\n    replicas: 2\n");
    vec![
        // a plain key
        field("dbSecret"),
        // a key in quotes
        field("\"dbSecret\""),
        // a second document
        format!("replicas: 2\n---\n{}", field("dbSecret")),
    ]
}

/// The document of the published version [`PROFILE`], with no draft. Its pack `grafana` has
/// `values`.
fn document(values: &str) -> Value {
    let packs = json!([
        {"name": "grafana", "layer": "addon", "type": "spectro", "tag": "1.0.0",
         "version": "1.0.0", "packUid": PACK, "registryUid": REGISTRY, "values": values}]);
    profile_document(
        PROFILE,
        "wilma",
        "1.0.0",
        template(CLOUD_ALL, ProfileType::AddOn.as_str(), packs),
        None,
    )
}

/// The entry of the pack `grafana` with `values` in an answer of `packs/manifests`.
fn served_pack(values: &str) -> Value {
    json!({"metadata": {"name": "grafana", "uid": PACK},
           "spec": {"name": "grafana", "version": "1.0.0", "values": values}})
}

/// Palette with the published version of [`document`]. Its pack has `values`, in the template and
/// in the answer of `packs/manifests`. With `schema`, Palette also gives the schema of the pack.
/// Else it answers 404.
fn published(values: &str, schema: bool) -> MemoryApi {
    let served = manifests_answer(vec![served_pack(values)]);
    let api = serve_profile(
        MemoryApi::new(),
        PROFILE,
        document(values),
        served,
        no_variables(),
    );
    if schema {
        api.with(pack_route(PACK), pack_doc())
    } else {
        api
    }
}

/// [`published`] with the schema, and the cluster [`CLUSTER`] that runs the version. The copy of
/// the cluster holds the same `values`.
fn running(values: &str) -> MemoryApi {
    let cluster = json!({"metadata": {"uid": CLUSTER, "name": "wilma-lab"},
        "spec": {"cloudType": "all", "clusterProfileTemplates": [cluster_template(&document(values))]}});
    let manifests = json!({"profiles": [{"metadata": {"uid": PROFILE, "name": "wilma"},
        "spec": {"packs": [served_pack(values)]}}]});
    published(values, true)
        .with(cluster_route(CLUSTER), cluster)
        .with(cluster_manifests_route(CLUSTER), manifests)
        .with(cluster_variables_route(CLUSTER), json!([]))
}

/// The answer of `GET /v1/packs/{uid}`: the schema marks `dbSecret` as a password.
fn pack_doc() -> Value {
    json!({"name": "grafana", "packValues": [{"packUid": PACK, "values": "", "schema": [
        {"name": "charts.grafana.dbSecret", "format": "${password}"},
        {"name": "charts.grafana.replicas", "format": "${int}"}]}]})
}

#[test]
fn a_record_of_a_published_version_masks_each_field_of_the_schema_under_a_key_that_names_no_password()
 {
    for values in samples() {
        let api = published(&values, true);
        let snap = snapshot_of(&api, PROFILE).unwrap();
        assert_eq!(snap.source.template, Template::Published);
        // each message names the sample and the field, and not the record: see "The rule
        // rust/cleartext-logging" of `docs/src/development/build-test.md`
        assert!(
            !snap.to_json(false).unwrap().contains(SECRET),
            "the record of {values:?} keeps charts.grafana.dbSecret in clear"
        );
        assert!(
            snap.packs[0].values.contains("dbSecret\": '********'")
                || snap.packs[0].values.contains("dbSecret: '********'"),
            "the record of {values:?} holds no mask at charts.grafana.dbSecret"
        );
        assert_eq!(snap.packs[0].values_parse_error, None, "{values}");
        assert_eq!(api.calls(&pack_route(PACK)), 1);
        // the saved answers hold no clear secret either
        let raw = Palette::new(&api)
            .fetch_profile(PROFILE, &Progress::silent())
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        raw.save_dir(dir.path(), "t0").unwrap();
        assert_no_saved_file_holds(dir.path(), &[SECRET]);
        // with no schema, the key names no password, so the value stays
        let snap = snapshot_of(&published(&values, false), PROFILE).unwrap();
        assert!(
            snap.to_json(false).unwrap().contains(SECRET),
            "the record of {values:?} with no schema masks charts.grafana.dbSecret"
        );
    }
}

#[test]
fn a_published_pack_with_a_secret_field_and_values_that_the_parser_cannot_read_gives_serialize() {
    for sample in samples() {
        let values = format!("{sample}---\nbroken: [\n");
        let err = snapshot_of(&published(&values, true), PROFILE).unwrap_err();
        assert!(
            matches!(err, Error::Serialize(_)),
            "the record of {values:?} gives no error serialize"
        );
        let message = err.to_string();
        assert!(
            message.contains("published pack grafana"),
            "the error of {values:?} does not name the published pack grafana"
        );
        assert!(
            !message.contains(SECRET),
            "the error of {values:?} keeps charts.grafana.dbSecret in clear"
        );
    }
}

#[test]
fn a_profile_record_and_a_cluster_record_mask_the_field_at_the_same_path_and_verify_shows_no_change()
 {
    for values in samples() {
        let api = running(&values);
        let profile = snapshot_of(&api, PROFILE).unwrap();
        let cluster = snapshot_of(&api, &format!("{CLUSTER_PREFIX}{CLUSTER}")).unwrap();
        for (what, snap) in [("profile", &profile), ("cluster", &cluster)] {
            assert!(
                !snap.to_json(false).unwrap().contains(SECRET),
                "the {what} record of {values:?} keeps charts.grafana.dbSecret in clear"
            );
        }
        let grafana = cluster.packs.iter().find(|p| p.name == "grafana").unwrap();
        assert!(!grafana.masked_paths().is_empty(), "{values}");
        assert_eq!(grafana.masked_paths(), profile.packs[0].masked_paths());
        assert_eq!(grafana.values_hash, profile.packs[0].values_hash);
        // a new read of each gives the same mask, so verify shows no change
        for (what, snap) in [("profile", &profile), ("cluster", &cluster)] {
            let v = ops::verify(snap, &Palette::new(&api), "t1", &Progress::silent()).unwrap();
            assert!(
                v.unchanged,
                "verify of the {what} record of {values:?} shows a change"
            );
        }
    }
}

#[test]
fn a_run_reads_the_schema_of_each_pack_one_time() {
    let api = running(&samples()[0]);
    let palette = Palette::new(&api);
    let quiet = Progress::silent();
    palette.fetch_profile(PROFILE, &quiet).unwrap();
    let raw = palette
        .fetch_subject(SubjectKind::Cluster, CLUSTER, &quiet)
        .unwrap();
    assert!(
        !raw.cluster.to_string().contains(SECRET) && !raw.manifests.to_string().contains(SECRET),
        "the read of the cluster keeps charts.grafana.dbSecret in clear"
    );
    assert_eq!(api.calls(&pack_route(PACK)), 1);
}

/// The registry routes of the pack `grafana` 1.0.0 [`PACK`] in [`REGISTRY`], with `defaults` as
/// its default values. With `schema`, Palette also gives the schema of the pack. Else it answers
/// 404.
fn registry(defaults: &str, schema: bool) -> MemoryApi {
    let summary =
        PackFixture::new("grafana", "addon", "1.0.0", PACK, REGISTRY, "", defaults).summary(&[]);
    let api = serve_registry_pack(
        MemoryApi::new(),
        "grafana",
        json!([summary]),
        pack_entity_answer(&[("1.0.0", PACK)]),
        REGISTRY,
    );
    if schema {
        api.with(pack_route(PACK), pack_doc())
    } else {
        api
    }
}

/// Write the candidate `wilma` 1.0.0 to `dir`, with its one layer `grafana` 1.0.0 from
/// [`REGISTRY`], and give its file. With `values`, the layer gives its own values. Else it takes
/// the defaults of the registry.
fn candidate(dir: &Path, values: Option<&str>) -> PathBuf {
    let mut layer = json!({"name": "grafana", "version": "1.0.0"});
    if let Some(v) = values {
        layer["values"] = json!(v);
    }
    let file = dir.join("wilma.yaml");
    let doc = json!({"name": "wilma", "version": "1.0.0", "type": ProfileType::AddOn.as_str(),
        "cloudType": CLOUD_ALL, "registryUid": REGISTRY, "layers": [layer]});
    write_yaml(&file, &doc);
    file
}

#[test]
fn a_candidate_record_masks_each_field_of_the_schema_under_a_key_that_names_no_password() {
    let dir = tempfile::tempdir().unwrap();
    for values in samples() {
        let api = registry("", true);
        let snap = candidate_snapshot(&candidate(dir.path(), Some(&values)), &api).unwrap();
        assert_eq!(snap.source.template, Template::Candidate);
        assert!(
            !snap.to_json(false).unwrap().contains(SECRET),
            "the candidate record of {values:?} keeps charts.grafana.dbSecret in clear"
        );
        assert!(
            !snap.packs[0].masked_paths().is_empty(),
            "the candidate record of {values:?} holds no mask at charts.grafana.dbSecret"
        );
        assert_eq!(api.calls(&pack_route(PACK)), 1);
        // the candidate has the root of the version that it publishes, as strata records it
        let published = snapshot_of(&published(&values, true), PROFILE).unwrap();
        assert_eq!(snap.root, published.root, "{values}");
        // with no schema, the key names no password, so the value stays
        let snap = candidate_snapshot(&candidate(dir.path(), Some(&values)), &registry("", false))
            .unwrap();
        assert!(
            snap.to_json(false).unwrap().contains(SECRET),
            "the candidate record of {values:?} with no schema masks charts.grafana.dbSecret"
        );
    }
}

#[test]
fn a_candidate_that_takes_the_defaults_masks_each_field_of_the_schema_and_the_pack_record_does_not()
{
    let defaults = &samples()[0];
    let dir = tempfile::tempdir().unwrap();
    let api = registry(defaults, true);
    let snap = candidate_snapshot(&candidate(dir.path(), None), &api).unwrap();
    assert!(
        !snap.to_json(false).unwrap().contains(SECRET),
        "the candidate record of the defaults keeps charts.grafana.dbSecret in clear"
    );
    // the record of the pack holds the defaults that the registry publishes, with no read of the
    // schema
    let api = registry(defaults, true).with(
        REGISTRY_LISTING,
        json!({"items": [{"name": "Public Repo", "uid": REGISTRY, "kind": "pack"}]}),
    );
    let pack = snapshot_of(&api, &format!("{PACK_PREFIX}grafana@1.0.0")).unwrap();
    assert_eq!(pack.source.template, Template::Registry);
    assert_eq!(pack.packs[0].values, *defaults);
    assert_eq!(api.calls(&pack_route(PACK)), 0);
}

#[test]
fn a_candidate_with_a_secret_field_and_values_that_the_parser_cannot_read_gives_serialize() {
    let dir = tempfile::tempdir().unwrap();
    for sample in samples() {
        let values = format!("{sample}---\nbroken: [\n");
        let file = candidate(dir.path(), Some(&values));
        let err = candidate_snapshot(&file, &registry("", true)).unwrap_err();
        assert!(
            matches!(err, Error::Serialize(_)),
            "the candidate record of {values:?} gives no error serialize"
        );
        assert!(
            !err.to_string().contains(SECRET),
            "the error of {values:?} keeps charts.grafana.dbSecret in clear"
        );
    }
}

#[test]
fn a_palette_over_http_can_be_shared_between_threads() {
    // the cache of the schemas is behind a lock, so `Palette` stays `Sync`, as in release 0.40.0
    fn shared<T: Send + Sync>() {}
    shared::<Palette<HttpApi>>();
}
