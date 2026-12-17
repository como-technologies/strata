//! A published version whose values hold a value of the schema format `password` in clear, under
//! a key that names no password. Palette masks such a value only where its own read of the values
//! finds it. A record of the version, and the answers that `--raw-dir` saves, hold `********` in
//! place of each such value, as for a draft.

use serde_json::{Value, json};

use strata::api::{MemoryApi, Palette};
use strata::error::Error;
use strata::snapshot::Template;
use strata::term::progress::Progress;

use crate::common;
use common::{
    assert_no_saved_file_holds, manifests_answer, no_variables, pack_route, profile_document,
    serve_profile, snapshot_of, template,
};

const PROFILE: &str = "64f0000000000000000000d9";
const PACK: &str = "64f0000000000000000000e9";
const SECRET: &str = "s3cret-wilma";

/// The values of the pack `grafana`: the field of the schema `charts.grafana.dbSecret` in clear,
/// in each form that the code of Palette does not mask. Its key names no password.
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

/// Palette with one published version of [`PROFILE`], with no draft. Its pack `grafana` has
/// `values`, in the template and in the answer of `packs/manifests`. With `schema`, Palette also
/// gives the schema of the pack. Else it answers 404.
fn published(values: &str, schema: bool) -> MemoryApi {
    let packs = json!([
        {"name": "grafana", "layer": "addon", "type": "spectro", "tag": "1.0.0",
         "version": "1.0.0", "packUid": PACK, "registryUid": "r1", "values": values}]);
    let served = manifests_answer(vec![json!({"metadata": {"name": "grafana", "uid": PACK},
        "spec": {"name": "grafana", "version": "1.0.0", "values": values}})]);
    let document = profile_document(
        PROFILE,
        "wilma",
        "1.0.0",
        template("all", "add-on", packs),
        None,
    );
    let api = serve_profile(MemoryApi::new(), PROFILE, document, served, no_variables());
    if schema {
        api.with(pack_route(PACK), pack_doc())
    } else {
        api
    }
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
