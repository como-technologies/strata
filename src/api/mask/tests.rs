//! The tests of the masks: the values of a pack and of a cluster group, an answer, and the
//! content of a manifest.

use super::console::ConsolePack;
use super::packs::{self, mask_cluster, question_values};
use super::schema::{
    PasswordFields, cluster_pack_uids, is_password_format, mask_cluster_fields,
    mask_profile_fields, password_fields, profile_pack_uids,
};
use super::*;
use crate::api::raw::RawProfile;
use crate::api::routes as palette;
use crate::api::{RawCluster, ReadErrors};
use crate::content::canon::hash_yaml;
use crate::reference::CLUSTER_PREFIX;
use crate::snapshot::Snapshot;
use serde_json::json;

fn fields(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

/// The path of each scalar of `sample` whose text holds a value of `clears`, in each document,
/// such as `sync.adminPassword`. A key that is not text is `?`, and an item of a list is its index.
fn keys_with(sample: &str, clears: &[&str]) -> Vec<String> {
    fn walk(node: &Yaml, path: &mut Vec<String>, clears: &[&str], out: &mut Vec<String>) {
        match node {
            Yaml::Tagged(tagged) => walk(&tagged.value, path, clears, out),
            Yaml::Mapping(map) => {
                for (key, value) in map {
                    // `as_str` reads a key through its tag
                    path.push(key.as_str().unwrap_or("?").to_string());
                    walk(value, path, clears, out);
                    path.pop();
                }
            }
            Yaml::Sequence(items) => {
                for (i, item) in items.iter().enumerate() {
                    path.push(i.to_string());
                    walk(item, path, clears, out);
                    path.pop();
                }
            }
            scalar => {
                let text = scalar.scalar_text();
                if text.is_some_and(|text| clears.iter().any(|clear| text.contains(clear))) {
                    out.push(path.join("."));
                }
            }
        }
    }
    let mut out = Vec::new();
    // a document that the parser cannot read has no key to name. The parser then gives the same
    // error for each later read, so the read stops there.
    for doc in yaml_documents(sample).map_while(std::result::Result::ok) {
        walk(&doc, &mut Vec::new(), clears, &mut out);
    }
    out
}

/// The message of a check that `what`, a text that a mask wrote from `sample`, holds no value of
/// `clears`. It names the sample and each key of the sample that holds such a value.
///
/// The message does not print the text that the mask wrote. CodeQL reads such a message as a log
/// of a secret: see "The rule rust/cleartext-logging" of `docs/src/development/build-test.md`.
fn kept_in_clear(what: &str, sample: &str, clears: &[&str]) -> String {
    let keys = keys_with(sample, clears);
    format!("{what} of {sample:?} keeps the value of {keys:?} in clear")
}

#[test]
fn the_message_of_a_check_of_a_mask_names_the_sample_and_each_key_that_holds_the_value() {
    let sample = "sync:\n  adminPassword: s3cr3t\n---\n? [a]\n: {token: !!str s3cr3t}\n\
                  users:\n- name: fred\n  password: s3cr3t-2\n";
    let keys = ["sync.adminPassword", "?.token", "users.0.password"];
    assert_eq!(keys_with(sample, &["s3cr3t"]), keys);
    assert_eq!(
        keys_with(sample, &["fred", "not-in-the-sample"]),
        ["users.0.name"]
    );
    // a text that the parser cannot read has no key to name
    assert!(keys_with("password: [s3cr3t\n", &["s3cr3t"]).is_empty());
    assert_eq!(
        kept_in_clear("the mask", sample, &["s3cr3t"]),
        format!("the mask of {sample:?} keeps the value of {keys:?} in clear")
    );
}

#[test]
fn each_value_whose_key_names_a_password_gets_the_mask_at_each_depth() {
    let mut values = json!({
        "password": "plain",
        "sync": {"adminPassword": "s3cr3t", "user": "barney", "pin": 1234},
        "users": [{"name": "fred", "PASSWORD": "pebbles"}],
        "passwordSecretName": "vc-admin",
        "rootPassword": "",
        "dbPassword": "{{ .spectro.var.db_password }}",
        "tlsPassword": {"from": "secret"},
        "keyPassword": ["a"],
    });
    mask_password_keys(&mut values);
    assert_eq!(
        values,
        json!({
            "password": MASKED,
            "sync": {"adminPassword": MASKED, "user": "barney", "pin": 1234},
            "users": [{"name": "fred", "PASSWORD": MASKED}],
            "passwordSecretName": "vc-admin",
            "rootPassword": "",
            "dbPassword": "{{ .spectro.var.db_password }}",
            "tlsPassword": {"from": "secret"},
            "keyPassword": ["a"],
        })
    );
    // a second mask changes nothing
    let once = values.clone();
    mask_password_keys(&mut values);
    assert_eq!(values, once);
}

#[test]
fn the_values_of_a_group_get_the_mask_of_the_record_and_keep_each_other_value() {
    let values = "# the admin\nsync:\n  adminPassword: s3cr3t\n  replicas: 1\n\
                  users:\n- name: fred\n  password: pebbles\n";
    let masked = mask_group_values(values).unwrap();
    assert!(
        !masked.contains("s3cr3t") && !masked.contains("pebbles"),
        "{}",
        kept_in_clear("the mask", values, &["s3cr3t", "pebbles"])
    );
    let Canon::Parsed(got) = canon_yaml(&masked) else {
        panic!("the mask of {values:?} gives a text that is no YAML");
    };
    let Canon::Parsed(mut want) = canon_yaml(values) else {
        panic!("the values are YAML");
    };
    mask_password_keys(&mut want);
    assert_eq!(got, want);
    // a second mask changes nothing
    assert_eq!(mask_group_values(&masked).unwrap(), masked);
    // values with no password, and values that are not YAML, keep their text
    let plain = "# a comment\nsync:\n  replicas: 1\n";
    assert_eq!(mask_group_values(plain).unwrap(), plain);
    let broken = "password: [s3cr3t\n";
    assert_eq!(mask_group_values(broken).unwrap(), broken);
    assert_eq!(mask_group_values("").unwrap(), "");
}

/// The parsed YAML of `text`: each document, and each key as the parser reads it.
///
/// `text` can be a text that a mask wrote. So the message of the panic prints neither the text nor
/// the error of the parser, which can quote it.
fn documents(text: &str) -> Vec<Yaml> {
    yaml_documents(text)
        .collect::<std::result::Result<_, _>>()
        .unwrap_or_else(|_| panic!("the parser cannot read a text of the test"))
}

#[test]
fn a_template_with_no_quotes_does_not_keep_a_password_in_clear() {
    // the template is a map in a key, so the values have no canonical form
    let values = "# the host\npassword: s3cr3t # keep it\nhost: {{ .spectro.var.host }}\n";
    assert!(matches!(canon_yaml(values), Canon::Unparseable(_)));
    let masked = mask_group_values(values).unwrap();
    // only the line of the password changes
    assert_eq!(
        masked,
        "# the host\npassword: '********'\nhost: {{ .spectro.var.host }}\n"
    );
    let mut want = documents(values);
    want.iter_mut().for_each(mask_password_keys);
    assert_eq!(documents(&masked), want);
    // the key stays a map, so a second mask changes nothing
    assert!(
        matches!(canon_yaml(&masked), Canon::Unparseable(_)),
        "the mask of {values:?} changes the template of host"
    );
    assert_eq!(mask_group_values(&masked).unwrap(), masked);
}

#[test]
fn values_with_an_integer_of_65_to_128_bits_do_not_keep_a_password_in_clear() {
    let big = "11111111111111111111111";
    for values in [
        format!("password: s3cr3t\nsize: {big}\n"),
        // the template is a map in a key, so the values have no canonical form
        format!("password: s3cr3t\nsize: {big}\nhost: {{{{ .spectro.var.host }}}}\n"),
    ] {
        let masked = mask_group_values(&values).unwrap();
        assert!(
            !masked.contains("s3cr3t"),
            "{}",
            kept_in_clear("the mask", &values, &["s3cr3t"])
        );
        assert!(
            masked.contains(big),
            "the mask of {values:?} changes the value of size"
        );
    }
}

#[test]
fn a_password_that_strata_cannot_mask_in_values_with_no_canonical_form_is_an_error() {
    // a block scalar has no line to change, and a parser cannot write a key that is a map
    let values = "adminPassword: |\n  s3cr3t\nhost: {{ .spectro.var.host }}\n";
    assert!(matches!(
        mask_group_values(values),
        Err(Error::Serialize(_))
    ));
    // a key that is a list is written again
    let values = "adminPassword: |\n  s3cr3t\n? [a]\n: b\n";
    let masked = mask_group_values(values).unwrap();
    assert!(
        !masked.contains("s3cr3t"),
        "{}",
        kept_in_clear("the mask", values, &["s3cr3t"])
    );
    assert_eq!(
        documents(&masked)[0]["adminPassword"],
        Yaml::String(MASKED.into())
    );
}

#[test]
fn a_key_that_is_not_text_does_not_hide_a_password() {
    let values = "? [a]\n: {adminPassword: pw}\nPASSWORD: pw\n";
    let masked = mask_group_values(values).unwrap();
    assert!(
        !masked.contains("pw"),
        "{}",
        kept_in_clear("the mask", values, &["pw"])
    );
    let want = "? - a\n: adminPassword: '********'\nPASSWORD: '********'\n";
    assert_eq!(masked, want);
    // the tag of a key or of a value does not hide it, as in the canonical form
    let tagged = "? [a]\n: b\n!!str password: pw\ntoken: x\nsecretPassword: !!str pw\n";
    let masked = mask_group_values(tagged).unwrap();
    assert!(
        !masked.contains("pw"),
        "{}",
        kept_in_clear("the mask", tagged, &["pw"])
    );
    assert!(
        masked.contains("token: x"),
        "the mask of {tagged:?} changes the value of token"
    );
}

#[test]
fn each_document_of_values_that_have_no_canonical_form_gets_the_mask() {
    let values = "password: a\n---\n? [b]\n: c\nadminPassword: d\n---\nname: e\n";
    let masked = mask_group_values(values).unwrap();
    assert!(
        !masked.contains(": a") && !masked.contains(": d"),
        "{}",
        kept_in_clear("the mask", values, &["a", "d"])
    );
    let docs = documents(&masked);
    assert_eq!(docs.len(), 3);
    assert_eq!(docs[0]["password"], Yaml::String(MASKED.into()));
    assert_eq!(docs[2]["name"], Yaml::String("e".into()));
}

#[test]
fn values_that_have_no_canonical_form_and_no_password_keep_their_text() {
    // a variable, an empty value, a map, and a list are no secret
    let values = "# a comment\nhost: {{ .spectro.var.host }}\nadminPassword: \"{{ .spectro.var.p }}\"\n\
                  password: ''\ntlsPassword:\n  from: secret\n";
    assert_eq!(mask_group_values(values).unwrap(), values);
    let no_key = "host: {{ .spectro.var.host }}\nreplicas: 1\n";
    assert_eq!(mask_group_values(no_key).unwrap(), no_key);
    // text that is no YAML stays, with its password
    let broken = "password: [s3cr3t\nhost: {{ .spectro.var.host }}\n";
    assert_eq!(mask_group_values(broken).unwrap(), broken);
}

#[test]
fn a_password_under_each_kind_of_key_gets_the_mask_in_a_json_and_in_a_yaml_document() {
    let yaml: Yaml =
        serde_yaml::from_str("a:\n  - password: x\n  - n: {adminPassword: y}\nb: z\n").unwrap();
    let json = json!({"a": [{"password": "x"}, {"n": {"adminPassword": "y"}}], "b": "z"});
    let (mut yaml, mut json) = (yaml, json);
    mask_password_keys(&mut yaml);
    mask_password_keys(&mut json);
    assert_eq!(serde_yaml::to_value(&json).unwrap(), yaml);
    assert_eq!(json["a"][1]["n"]["adminPassword"], MASKED);
}

#[test]
fn a_password_format_is_a_secret() {
    assert!(is_password_format("${password}"));
    assert!(is_password_format("${password:/^.{8,}$/}"));
    assert!(is_password_format("${string} ${password}"));
    assert!(!is_password_format("${string}"));
    assert!(!is_password_format("${passwords}"));
    assert!(!is_password_format(PASSWORD));
    assert!(!is_password_format(""));
}

#[test]
fn the_fields_come_from_the_schema_of_the_pack() {
    let pack = json!({"packValues": [
        {"packUid": "p1", "schema": [
            {"name": "charts.app.adminPassword", "format": "${password}"},
            {"name": "charts.app.user", "format": "${string}"}]},
        {"packUid": "p2", "schema": [{"name": "other", "format": "${password}"}]}]});
    assert_eq!(
        password_fields(&pack, "p1"),
        fields(&["charts.app.adminPassword"])
    );
    assert!(password_fields(&pack, "p3").is_empty());
    assert!(password_fields(&json!({}), "p1").is_empty());
}

#[test]
fn only_the_line_of_the_secret_changes() {
    let values = "# the app\ncharts:\n  app:\n    user: admin # the login\n    \
                  adminPassword: s3cret # keep it safe\n    replicas: 2\n";
    let got = mask_values(values, &fields(&["charts.app.adminPassword"]), "a test").unwrap();
    assert_eq!(
        got,
        "# the app\ncharts:\n  app:\n    user: admin # the login\n    \
         adminPassword: '********'\n    replicas: 2\n"
    );
    assert!(
        !got.contains("s3cret"),
        "{}",
        kept_in_clear("the mask", values, &["s3cret"])
    );
}

#[test]
fn a_key_with_the_same_name_in_another_map_stays() {
    let values = "other:\n  password: plain\ncharts:\n  password: s3cret\n";
    let got = mask_values(values, &fields(&["charts.password"]), "a test").unwrap();
    assert_eq!(
        got,
        "other:\n  password: plain\ncharts:\n  password: '********'\n"
    );
}

#[test]
fn palette_masks_no_empty_value_no_variable_and_no_map() {
    let values = "a: ''\nb: '{{ .spectro.var.db_password }}'\nc:\n  d: 1\ne: null\n";
    let names = fields(&["a", "b", "c", "e", "missing.key"]);
    assert_eq!(mask_values(values, &names, "a test").unwrap(), values);
}

#[test]
fn a_number_or_a_quoted_key_is_masked() {
    let got = mask_values(
        "\"pin\": 1234\nflag: true\n",
        &fields(&["pin", "flag"]),
        "a test",
    )
    .unwrap();
    assert_eq!(got, "\"pin\": '********'\nflag: '********'\n");
}

#[test]
fn a_block_scalar_is_masked_through_the_parsed_yaml() {
    let values = "# comment\nkey: |\n  line one\n  line two\nother: x\n";
    let got = mask_values(values, &fields(&["key"]), "a test").unwrap();
    assert!(
        !got.contains("line one"),
        "{}",
        kept_in_clear("the mask", values, &["line one"])
    );
    let doc: Yaml = serde_yaml::from_str(&got).unwrap();
    assert_eq!(doc["key"], Yaml::String(MASKED.into()));
    assert_eq!(doc["other"], Yaml::String("x".into()));
}

#[test]
fn the_mask_covers_the_same_scalars_of_a_yaml_and_of_a_json_document() {
    let yaml: Yaml = serde_yaml::from_str(
        "s: text\nn: 1234\nb: true\ne: ''\nv: '{{ .spectro.var.x }}'\nm:\n  k: v\nl: [a]\nz: null\n",
    )
    .unwrap();
    let json = json!({
        "s": "text", "n": 1234, "b": true, "e": "", "v": "{{ .spectro.var.x }}",
        "m": {"k": "v"}, "l": ["a"], "z": null
    });
    for (key, secret) in [
        ("s", true),
        ("n", true),
        ("b", true),
        ("e", false),
        ("v", false),
        ("m", false),
        ("l", false),
        ("z", false),
    ] {
        assert_eq!(holds_secret(&yaml[key]), secret, "yaml {key}");
        assert_eq!(holds_secret(&json[key]), secret, "json {key}");
    }
}

#[test]
fn only_a_variable_of_the_profile_stops_the_mask() {
    assert!(holds_variable("{{ .spectro.var.db_password }}"));
    assert!(holds_variable("x-{{.spectro.var.x}}-y"));
    assert!(!holds_variable("{{ .spectroXvar.x }}"));
    assert!(!holds_variable("{{ .spectro.varX }}"));
    assert!(!holds_variable("{{ .spectro.var }}"));
    assert!(!holds_variable("{{ .spectro.var.x"));
    assert!(!holds_variable(".spectro.var.x"));
}

#[test]
fn a_character_of_more_than_one_byte_after_spectro_does_not_panic() {
    assert!(!holds_variable("{{ .spectro\u{e9}var.x }}"));
    assert!(!holds_variable("{{ .spectro\u{1f600} }}"));
    let values = "password: '{{ .spectro\u{e9}var.x }}'\n";
    assert_eq!(
        mask_values(values, &fields(&[PASSWORD]), "a test").unwrap(),
        "password: '********'\n"
    );
}

#[test]
fn the_packs_of_each_template_and_the_served_packs_are_masked_by_uid() {
    let values = "password: s3cret\nuser: fred\n";
    let pack = |uid: &str, kind: &str| json!({"packUid": uid, "type": kind, "values": values});
    let mut profile = json!({"spec": {
        "published": {"packs": [pack("wilma", "spectro"), pack("barney+1", "spectro")]},
        "draft": {"packs": [pack("barney+1", "spectro"), pack("fred", "spectro"),
            pack("", "spectro"), pack("m1", "manifest")]}}});
    let mut manifests = json!({"spec": {"packs": [
        {"metadata": {"uid": "barney+1"}, "spec": {"values": values}},
        {"metadata": {"uid": "fred"}, "spec": {"values": values}}]}});
    assert_eq!(
        profile_pack_uids(&profile),
        fields(&["barney+1", "fred", "wilma"])
    );
    let secrets = PasswordFields::from([
        ("barney+1".to_string(), fields(&[PASSWORD])),
        ("wilma".to_string(), fields(&[PASSWORD])),
    ]);
    mask_profile_fields(&mut profile, &mut manifests, &secrets).unwrap();
    let masked = "password: '********'\nuser: fred\n";
    let published = &profile["spec"]["published"]["packs"];
    assert_eq!(published[0]["values"], masked);
    assert_eq!(published[1]["values"], masked);
    let draft = &profile["spec"]["draft"]["packs"];
    assert_eq!(draft[0]["values"], masked);
    assert_eq!(draft[1]["values"], values);
    assert_eq!(draft[2]["values"], values);
    assert_eq!(manifests["spec"]["packs"][0]["spec"]["values"], masked);
    assert_eq!(manifests["spec"]["packs"][1]["spec"]["values"], values);
}

#[test]
fn the_packs_of_each_template_of_a_cluster_and_their_manifests_are_masked_by_uid() {
    let values = "password: s3cret\nuser: fred\n";
    let pack = |uid: &str, kind: &str| json!({"packUid": uid, "type": kind, "values": values});
    let mut cluster = json!({"spec": {"clusterProfileTemplates": [
        {"packs": [pack("wilma", "spectro"), pack("m1", "manifest")]},
        {"packs": [pack("barney+1", "spectro"), pack("wilma", "spectro")]}]}});
    let entry = |uid: &str| json!({"metadata": {"uid": uid}, "spec": {"values": values}});
    let mut manifests = json!({"profiles": [
        {"spec": {"packs": [entry("wilma")]}},
        {"spec": {"packs": [entry("barney+1"), entry("wilma")]}}]});
    assert_eq!(cluster_pack_uids(&cluster), fields(&["barney+1", "wilma"]));
    let secrets = PasswordFields::from([("wilma".to_string(), fields(&[PASSWORD]))]);
    mask_cluster_fields(&mut cluster, &mut manifests, &secrets).unwrap();
    let masked = "password: '********'\nuser: fred\n";
    let templates = &cluster["spec"]["clusterProfileTemplates"];
    assert_eq!(templates[0]["packs"][0]["values"], masked);
    assert_eq!(templates[0]["packs"][1]["values"], values);
    assert_eq!(templates[1]["packs"][0]["values"], values);
    assert_eq!(templates[1]["packs"][1]["values"], masked);
    let profiles = &manifests["profiles"];
    assert_eq!(profiles[0]["spec"]["packs"][0]["spec"]["values"], masked);
    assert_eq!(profiles[1]["spec"]["packs"][0]["spec"]["values"], values);
    assert_eq!(profiles[1]["spec"]["packs"][1]["spec"]["values"], masked);
}
#[test]
fn a_value_that_holds_the_mask_keeps_its_text() {
    // Palette can write the mask in double quotes, with a comment after it
    let values = "password: \"********\" # the mask of Palette\nuser: fred\n";
    assert_eq!(
        mask_values(values, &fields(&[PASSWORD]), "a test").unwrap(),
        values
    );
}

#[test]
fn values_that_are_not_yaml_stay() {
    let values = "a: [unclosed\npassword: s3cret";
    assert_eq!(
        mask_values(values, &fields(&[PASSWORD]), "a test").unwrap(),
        values
    );
}

#[test]
fn the_mask_of_a_secret_takes_each_whole_copy_and_leaves_a_part_of_a_word() {
    let key = format!("strata-{}", "0123456789".repeat(40));
    let body = format!(
        r#"{{"code":"ResourceNotFound","message":"API Key '{key}' is not found","details":"{{\"identifier\":\"{key}\"}} {key}"}}"#
    );
    let masked = mask_secret(&body, &key);
    assert!(
        !masked.contains(&key),
        "{}",
        kept_in_clear("the mask", &body, &[&key])
    );
    assert_eq!(
        masked.matches(MASKED).count(),
        3,
        "the mask of {body:?} does not cover each copy at {:?}",
        keys_with(&body, &[&key])
    );
    assert!(
        masked.contains("API Key '********' is not found"),
        "the mask of {body:?} changes the text of message around the copy"
    );
    // a long key masks each copy, also after an escape or a URL code, and before a letter
    let touched = format!(r#"{{"message":"a\n{key}\t{key}","query":"k%3D{key}","x":"{key}s"}}"#);
    assert_eq!(
        mask_secret(&touched, &key),
        format!(r#"{{"message":"a\n{MASKED}\t{MASKED}","query":"k%3D{MASKED}","x":"{MASKED}s"}}"#)
    );
    // a key of LONG_SECRET characters is long, and a key with one character less is short
    let text = "0123456789abcdefg";
    assert_eq!(
        mask_secret(text, &text[..LONG_SECRET]),
        format!("{MASKED}{}", &text[LONG_SECRET..])
    );
    assert_eq!(mask_secret(text, &text[..LONG_SECRET - 1]), text);
    // a short key masks its whole copies only
    assert_eq!(
        mask_secret(&palette::error_body("PackNotFound", "key 'k'"), "k"),
        palette::error_body("PackNotFound", "key '********'")
    );
    // a copy next to a letter or a digit is a part of another word
    assert_eq!(
        mask_secret("ab abc 1ab ab", "ab"),
        "******** abc 1ab ********"
    );
    assert_eq!(mask_secret("no key here", ""), "no key here");
}

/// The mask as strata writes it as a value of YAML: in quotes.
fn quoted_mask() -> String {
    format!("'{MASKED}'")
}

#[test]
fn the_console_address_of_a_pack_of_virtual_machines_gets_the_mask_and_an_empty_value_or_a_variable_stays()
 {
    let vma = "vm-migration-assistant";
    let mask = quoted_mask();
    let other = "cert-manager";
    let values = |pack: &str, address: &str| palette::console_pack_values(pack, address, 2);
    // each pack: its name, the pack of the path of its values, the address, and the mask, if any
    let cases = [
        (
            vma,
            vma,
            "https://vma.invalid # the console",
            Some(mask.as_str()),
        ),
        (vma, vma, "''", None),
        (vma, vma, "'{{.spectro.var.console}}'", None),
        // the path of another pack is no console address of this pack
        ("spectro-vm-dashboard", vma, "https://other.invalid", None),
        (other, other, "https://cert.invalid", None),
    ];
    let packs: Vec<Value> = cases
        .iter()
        .map(|(name, of, address, _)| json!({"name": name, "values": values(of, address)}))
        .collect();
    let mut cluster = json!({"spec": {"clusterProfileTemplates": [{"packs": packs}]}});
    let mut manifests = json!({"profiles": [{"spec": {"packs": [
        {"metadata": {"name": vma}, "spec": {"values": values(vma, "https://vma.invalid")}},
    ]}}]});
    mask_cluster(&mut cluster, &mut manifests).unwrap();
    for (i, (name, of, address, masked)) in cases.iter().enumerate() {
        assert_eq!(
            cluster["spec"]["clusterProfileTemplates"][0]["packs"][i]["values"],
            values(of, masked.unwrap_or(address)),
            "{i}: {name}"
        );
    }
    assert_eq!(
        manifests["profiles"][0]["spec"]["packs"][0]["spec"]["values"],
        values(vma, &mask)
    );
    // a second mask changes nothing
    let (before, before_manifests) = (cluster.clone(), manifests.clone());
    mask_cluster(&mut cluster, &mut manifests).unwrap();
    assert_eq!((cluster, manifests), (before, before_manifests));
}

#[test]
fn a_question_sends_the_console_address_of_the_cluster_in_place_of_the_mask() {
    let vmo = "virtual-machine-orchestrator";
    let mask = quoted_mask();
    let masked = palette::console_pack_values(vmo, &mask, 2);
    let held = palette::console_pack_values(vmo, "https://vmo.invalid/it's # the console", 2);
    // the values of the cluster with the mask are the values of the record: they go as they are
    assert_eq!(
        question_values(vmo, &masked, Some(&held)).unwrap(),
        Some(held.clone())
    );
    // other values take the address of the cluster in place of the mask
    let more = palette::console_pack_values(vmo, &mask, 3);
    assert_eq!(
        question_values(vmo, &more, Some(&held)).unwrap(),
        Some(palette::console_pack_values(
            vmo,
            "'https://vmo.invalid/it''s'",
            3
        ))
    );
    // a cluster that does not run the pack gives an empty address
    assert_eq!(
        question_values(vmo, &masked, None).unwrap(),
        Some(palette::console_pack_values(vmo, "''", 2))
    );
    // values with no mask, and another pack, go as they are
    assert_eq!(question_values(vmo, &held, None).unwrap(), None);
    assert_eq!(
        question_values("cert-manager", &masked, None).unwrap(),
        None
    );
}

#[test]
fn the_console_address_in_values_with_an_integer_of_65_to_128_bits_gets_the_mask_and_goes_back() {
    let vmo = "virtual-machine-orchestrator";
    let address = "https://vmo.invalid";
    let values = |address: &str, more: &str| {
        let size = "size: 11111111111111111111111\n";
        format!(
            "{}{size}{more}",
            palette::console_pack_values(vmo, address, 2)
        )
    };
    let mut cluster = json!({"spec": {"clusterProfileTemplates": [
        {"packs": [{"name": vmo, "values": values(address, "")}]}]}});
    mask_cluster(&mut cluster, &mut json!({})).unwrap();
    let masked = values(&quoted_mask(), "");
    assert_eq!(
        cluster["spec"]["clusterProfileTemplates"][0]["packs"][0]["values"],
        masked
    );
    // a question with other values sends the address of the cluster in place of the mask
    let held = values(address, "");
    let other = values(&quoted_mask(), "extra: 1\n");
    assert_eq!(
        question_values(vmo, &other, Some(&held)).unwrap(),
        Some(values(&format!("'{address}'"), "extra: 1\n"))
    );
}

#[test]
fn the_mask_of_a_pack_goes_through_a_tag_and_into_each_document() {
    let names = fields(&["charts.app.password"]);
    let tagged = "charts:\n  app:\n    password: !custom s3cr3t # keep it\n";
    assert_eq!(
        mask_values(tagged, &names, "a test").unwrap(),
        "charts:\n  app:\n    password: '********'\n"
    );
    // each document gets the mask, so the parsed values are written again
    let two = "charts:\n  app:\n    password: a\n---\ncharts:\n  app:\n    password: b\n";
    let masked = mask_values(two, &names, "a test").unwrap();
    let docs = documents(&masked);
    assert_eq!(
        docs.len(),
        2,
        "the mask of {two:?} changes the count of documents"
    );
    for doc in &docs {
        assert_eq!(
            doc["charts"]["app"]["password"],
            Yaml::String(MASKED.into())
        );
    }
}

#[test]
fn two_keys_that_differ_only_in_a_tag_do_not_hide_a_password() {
    // the tag keeps the two keys apart for the parser, and the canonical form refuses the map. The
    // last key holds no secret in the first case, and a key is a list in the second.
    for values in [
        "!custom \"password\": s3cr3t\npassword: \"\"\n",
        "? [a]\n: b\n!custom \"password\": s3cr3t\npassword: hunter2\n",
        "!custom \"password\": s3cr3t\npassword: hunter2\n",
        "password: hunter2\n!custom \"password\": s3cr3t\n",
        "m: {!custom password: s3cr3t, password: hunter2}\n",
    ] {
        let masked = mask_group_values(values).unwrap();
        assert!(
            !masked.contains("s3cr3t") && !masked.contains("hunter2"),
            "{}",
            kept_in_clear("the mask", values, &["s3cr3t", "hunter2"])
        );
        // the masked values keep each key
        assert_eq!(mask_group_values(&masked).unwrap(), masked);
        assert!(
            matches!(canon_yaml(&masked), Canon::Unparseable(_)),
            "the mask of {values:?} drops a key password that differs only in a tag"
        );
    }
}

/// The password in each form of [`forms_of_values`].
const CLEAR: &str = "s3cr3t-of-a-form";

/// A password field of a schema whose key names no password.
const TOKEN_FIELD: &str = "charts.app.token";

/// Values with the password [`CLEAR`] in each form of YAML that the tests of the mask of a group
/// use. The parser reads each one.
fn forms_of_values() -> Vec<String> {
    let s = CLEAR;
    // an integer of 65 bits
    let big = u128::from(u64::MAX) + 1;
    vec![
        // block style, a comment, and an item of a list
        format!(
            "# the admin\nsync:\n  adminPassword: {s} # keep it\n  replicas: 1\n\
                 users:\n- name: fred\n  password: {s}\n"
        ),
        // a template with no quotes is a key that is a map, so the values have no canonical form
        format!("# the host\npassword: {s}\nhost: {{{{ .spectro.var.host }}}}\n"),
        format!("password: {s}\nsize: {big}\n"),
        format!("? [a]\n: {{adminPassword: {s}}}\nPASSWORD: {s}\n"),
        // a tag on a key and on a value
        format!("!!str password: {s}\ntoken: x\nsecretPassword: !!str {s}\n"),
        format!("password: {s}\n---\n? [b]\n: c\nadminPassword: {s}\n---\nname: e\n"),
        // two keys that differ only in a tag
        format!("!custom \"password\": {s}\npassword: {s}-2\n"),
        format!("m: {{!custom password: {s}, password: {s}-2}}\n"),
        format!("adminPassword: |\n  {s}\nother: x\n"),
    ]
}

/// True when `text` holds no value under a key that names a password, apart from the mask. The
/// mask of a group finds no more of them.
fn no_password_in_clear(text: &str) -> bool {
    matches!(mask_documents(text, "a test"), Ok(None))
}

#[test]
fn each_form_of_values_with_a_password_gets_the_mask_of_a_group_and_of_a_pack() {
    for values in forms_of_values() {
        let group = mask_group_values(&values).unwrap();
        let pack = packs::mask_pack("grafana", None, &values).unwrap();
        for (what, masked) in [
            ("the mask of a group", &group),
            ("the mask of a pack", &pack),
        ] {
            let message = || kept_in_clear(what, &values, &[CLEAR]);
            assert!(!masked.contains(CLEAR), "{}", message());
            assert!(no_password_in_clear(masked), "{}", message());
        }
        // a second mask changes nothing
        assert_eq!(packs::mask_pack("grafana", None, &pack).unwrap(), pack);
    }
    // only the line of the password changes, so a comment stays
    let values = &forms_of_values()[0];
    let pack = packs::mask_pack("grafana", None, values).unwrap();
    assert!(
        pack.contains("# the admin"),
        "the mask of a pack of {values:?} drops the comment of sync"
    );
}

/// A raw profile whose published template and answer of `packs/manifests` hold one pack, `name`,
/// with `values`.
fn published_profile(name: &str, values: &str) -> RawProfile {
    RawProfile {
        profile: json!({"metadata": {"uid": "u1", "name": "barney"}, "spec": {"version": "1.0.0",
            "published": {"type": "add-on", "cloudType": "all", "packs": [
                {"name": name, "layer": "addon", "type": "spectro", "tag": "1.0.0",
                 "version": "1.0.0", "packUid": "p1", "values": values}]}}}),
        manifests: json!({"spec": {"packs": [
            {"metadata": {"name": name, "uid": "p1"}, "spec": {"name": name, "values": values}}]}}),
        variables: json!({"variables": []}),
        variables_unavailable: false,
        project_uid: None,
        fetched_at: None,
        manifest_entities: None,
        resolved_values: None,
    }
}

/// The record of `raw`, of its published template or of its draft, as a read builds it.
fn record_of(raw: &RawProfile) -> Result<Snapshot> {
    Snapshot::from_raw(raw, "barney@1.0.0", "t0")
}

/// Save `raw` with `save_dir`. The text of each saved file, and the raw profile that the directory
/// loads as. A save that fails writes no file, and gives its error.
fn save_and_load(raw: &RawProfile) -> Result<(Vec<String>, RawProfile)> {
    save_in_scratch(|dir| raw.save_dir(dir, "t0"), RawProfile::load_dir)
}

/// Save with `save` into a new directory. The text of each saved file, and what `load` reads from
/// the directory. A save that fails writes no file, and gives its error.
fn save_in_scratch<T>(
    save: impl FnOnce(&Path) -> Result<()>,
    load: impl FnOnce(&Path) -> Result<T>,
) -> Result<(Vec<String>, T)> {
    let dir = tempfile::tempdir().unwrap();
    let saved = dir.path().join("raw");
    if let Err(e) = save(&saved) {
        // the error of a mask can quote the text, so the message does not print it
        assert!(!saved.exists(), "a save that fails writes a file");
        return Err(e);
    }
    let texts = std::fs::read_dir(&saved)
        .unwrap()
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    Ok((texts, load(&saved).unwrap()))
}

#[test]
fn a_record_and_a_saved_directory_of_a_published_profile_keep_no_password_of_a_pack_in_clear() {
    for values in forms_of_values() {
        let raw = published_profile("grafana", &values);
        let snap = record_of(&raw).unwrap();
        let record = snap.to_json(false).unwrap();
        let message = || kept_in_clear("the record", &values, &[CLEAR]);
        assert!(!record.contains(CLEAR), "{}", message());
        assert!(no_password_in_clear(&snap.packs[0].values), "{}", message());
        let (texts, saved) = save_and_load(&raw).unwrap();
        for text in texts {
            assert!(
                !text.contains(CLEAR),
                "{}",
                kept_in_clear("a saved file", &values, &[CLEAR])
            );
        }
        // the record of the saved directory is the record of the read
        assert_eq!(record_of(&saved).unwrap().root, snap.root, "{values}");
    }
}

#[test]
fn the_root_of_a_published_version_covers_the_mask_of_a_password_and_not_the_password() {
    let root = |value: &str| {
        let values = format!("charts:\n  app:\n    adminPassword: {value}\n    replicas: 2\n");
        record_of(&published_profile("grafana", &values))
            .unwrap()
            .root
    };
    assert_eq!(root(CLEAR), root(&quoted_mask()));
    assert_eq!(root(CLEAR), root("another-password"));
    // a variable is no secret, so it stays, and the root covers it
    assert_ne!(root(CLEAR), root("'{{ .spectro.var.admin }}'"));
}

#[test]
fn the_values_of_a_pack_that_the_parser_cannot_read_and_that_can_hold_a_secret_give_serialize() {
    let vmo = ConsolePack::Orchestrator.as_str();
    for (name, values) in [
        ("grafana", format!("adminPassword: {CLEAR}\nbroken: [\n")),
        // two equal keys, in YAML and in JSON
        ("grafana", format!("password: {CLEAR}\npassword: b\n")),
        (
            "grafana",
            format!("{{\"password\": \"{CLEAR}\", \"password\": \"b\"}}\n"),
        ),
        // a key with an escape, and a line that does not parse before it
        (
            "grafana",
            format!("broken: [\n\"admin\\x50assword\": {CLEAR}\n"),
        ),
        (
            vmo,
            format!("{}broken: [\n", palette::console_pack_values(vmo, CLEAR, 2)),
        ),
    ] {
        let raw = published_profile(name, &values);
        let err = record_of(&raw).unwrap_err();
        let message = err.to_string();
        assert!(
            matches!(err, Error::Serialize(_)),
            "the record of {values:?} gives no error serialize"
        );
        assert!(
            message.contains(&format!("the values of the pack {name}")),
            "the error of {values:?} does not name the values of the pack {name}"
        );
        assert!(
            !message.contains(CLEAR),
            "{}",
            kept_in_clear("the error", &values, &[CLEAR])
        );
        // the save stops at the same mask, and writes no file
        assert!(matches!(save_and_load(&raw), Err(Error::Serialize(_))));
        // the save of a cluster that runs the pack stops too
        let mut cluster = json!({"spec": {"clusterProfileTemplates": [
            {"packs": [{"name": name, "values": values}]}]}});
        assert!(matches!(
            mask_cluster(&mut cluster, &mut json!({})),
            Err(Error::Serialize(_))
        ));
    }
    // values that cannot hold a secret stay as they are
    let broken = "replicas: [\n";
    let snap = record_of(&published_profile("grafana", broken)).unwrap();
    assert_eq!(snap.packs[0].values, broken);
    assert!(snap.packs[0].values_parse_error.is_some());
}

#[test]
fn the_mask_of_a_draft_covers_each_key_of_the_field_that_differs_only_in_a_tag() {
    let names = fields(&[TOKEN_FIELD]);
    for values in [
        format!("charts:\n  app:\n    !custom token: {CLEAR}\n    token: {CLEAR}-2\n"),
        format!("charts:\n  !custom app:\n    token: {CLEAR}\n  app:\n    token: {CLEAR}-2\n"),
        format!("name: x\n---\ncharts:\n  app: {{!custom \"token\": {CLEAR}, token: {CLEAR}-2}}\n"),
    ] {
        let masked = mask_values(&values, &names, "a test").unwrap();
        assert!(
            !masked.contains(CLEAR),
            "{}",
            kept_in_clear("the mask", &values, &[CLEAR])
        );
        // the masked values keep each key, and a second mask changes nothing
        assert_eq!(
            documents(&masked).len(),
            documents(&values).len(),
            "the mask of {values:?} changes the count of documents"
        );
        assert!(
            masked.contains("!custom"),
            "the mask of {values:?} drops the tag of a key {TOKEN_FIELD}"
        );
        assert_eq!(mask_values(&masked, &names, "a test").unwrap(), masked);
    }
}

/// A raw profile that was never published, whose draft holds one pack, `name`, with `values`. The
/// read masked the draft with the schema field `field` of the pack, or gave its error.
fn masked_draft(name: &str, values: &str, field: &str) -> Result<RawProfile> {
    let mut raw = published_profile(name, values);
    raw.profile["spec"]["draft"] = raw.profile["spec"]["published"].take();
    let secrets = PasswordFields::from([("p1".to_string(), fields(&[field]))]);
    mask_profile_fields(&mut raw.profile, &mut raw.manifests, &secrets)?;
    Ok(raw)
}

#[test]
fn a_record_and_a_saved_directory_of_a_draft_keep_no_secret_of_two_keys_that_differ_only_in_a_tag()
{
    let values = format!("charts:\n  app:\n    !custom token: {CLEAR}\n    token: {CLEAR}-2\n");
    let raw = masked_draft("grafana", &values, TOKEN_FIELD).unwrap();
    let record = record_of(&raw).unwrap().to_json(false).unwrap();
    assert!(
        !record.contains(CLEAR),
        "{}",
        kept_in_clear("the record", &values, &[CLEAR])
    );
    for text in save_and_load(&raw).unwrap().0 {
        assert!(
            !text.contains(CLEAR),
            "{}",
            kept_in_clear("a saved file", &values, &[CLEAR])
        );
    }
}

/// Values with the secret [`CLEAR`] under `key`. The secret is also at an anchor or an alias under a
/// key that names no secret. The forms are an alias at the secret, an anchor at the secret, and
/// aliases in a list.
fn aliased_values(key: &str) -> [String; 3] {
    [
        format!("note: &value {CLEAR}\n{key}: *value\n"),
        format!("{key}: &value {CLEAR}\nnote: *value\n"),
        format!("{key}: &value {CLEAR}\nnotes:\n- *value\n- {{copy: *value}}\n"),
    ]
}

#[test]
fn a_record_and_a_saved_directory_of_a_pack_keep_no_anchor_of_a_password_in_clear() {
    for values in aliased_values("adminPassword") {
        let raw = published_profile("grafana", &values);
        let snap = record_of(&raw).unwrap();
        let record = snap.to_json(false).unwrap();
        assert!(
            !record.contains(CLEAR),
            "{}",
            kept_in_clear("the record", &values, &[CLEAR])
        );
        let (texts, saved) = save_and_load(&raw).unwrap();
        for text in texts {
            assert!(
                !text.contains(CLEAR),
                "{}",
                kept_in_clear("a saved file", &values, &[CLEAR])
            );
        }
        assert_eq!(record_of(&saved).unwrap().root, snap.root, "{values}");
    }
    // the mask of the password writes the values again, and then the mask of the console address
    let vmo = ConsolePack::Orchestrator.as_str();
    let values = format!(
        "site: &address https://vmo.invalid\n{}{}",
        aliased_values("adminPassword")[0],
        palette::console_pack_values(vmo, "*address", 2)
    );
    let masked = packs::mask_pack(vmo, Some(ConsolePack::Orchestrator), &values).unwrap();
    assert!(
        !masked.contains(CLEAR) && !masked.contains("vmo.invalid"),
        "{}",
        kept_in_clear("the mask", &values, &[CLEAR, "vmo.invalid"])
    );
    // strata cannot write the mask over a key that holds a copy
    let values = format!("adminPassword: &value {CLEAR}\nnotes:\n  *value : x\n");
    let err = record_of(&published_profile("grafana", &values)).unwrap_err();
    let message = err.to_string();
    assert!(
        matches!(err, Error::Serialize(_)),
        "the record of {values:?} gives no error serialize"
    );
    assert!(
        message.contains("the pack grafana"),
        "the error of {values:?} does not name the pack grafana"
    );
    assert!(
        !message.contains(CLEAR),
        "{}",
        kept_in_clear("the error", &values, &[CLEAR])
    );
}

#[test]
fn a_record_and_a_saved_file_of_a_cluster_group_keep_no_anchor_of_a_password_in_clear() {
    use crate::snapshot::policy::group_fields;
    let file = Path::new("cluster-group.json");
    for values in aliased_values("adminPassword") {
        let fields = group_fields(&json!({"values": values})).unwrap();
        assert!(
            !fields.to_string().contains(CLEAR),
            "{}",
            kept_in_clear("the record", &values, &[CLEAR])
        );
        let saved = saved_group_values(&values, file).unwrap();
        assert!(
            !saved.contains(CLEAR),
            "{}",
            kept_in_clear("the saved values", &values, &[CLEAR])
        );
        // the record of the saved values is the record of the fetch
        assert_eq!(group_fields(&json!({"values": saved})).unwrap(), fields);
    }
    // strata writes values with no canonical form again to mask a copy, and cannot write such a key
    for values in aliased_values("adminPassword") {
        let values = format!("{values}host: {{{{ .spectro.var.host }}}}\n");
        let err = saved_group_values(&values, file).unwrap_err();
        assert!(
            matches!(err, Error::Serialize(_)),
            "the save of {values:?} gives no error serialize"
        );
        assert!(
            !err.to_string().contains(CLEAR),
            "{}",
            kept_in_clear("the error", &values, &[CLEAR])
        );
    }
}

#[test]
fn a_record_and_a_saved_directory_of_a_draft_keep_no_anchor_of_a_field_of_the_schema_in_clear() {
    for values in aliased_values(SCHEMA_FIELD) {
        let raw = masked_draft("grafana", &values, SCHEMA_FIELD).unwrap();
        let record = record_of(&raw).unwrap().to_json(false).unwrap();
        assert!(
            !record.contains(CLEAR),
            "{}",
            kept_in_clear("the record", &values, &[CLEAR])
        );
        for text in save_and_load(&raw).unwrap().0 {
            assert!(
                !text.contains(CLEAR),
                "{}",
                kept_in_clear("a saved file", &values, &[CLEAR])
            );
        }
    }
    // a merge key gives a map the field
    let values = format!("charts:\n  app:\n    <<: {{token: {CLEAR}}}\n");
    let masked = mask_values(&values, &fields(&[TOKEN_FIELD]), "a test").unwrap();
    assert!(
        !masked.contains(CLEAR),
        "{}",
        kept_in_clear("the mask", &values, &[CLEAR])
    );
}

/// A field of the schema at the top of the values, whose key names no password.
const SCHEMA_FIELD: &str = "dbSecret";

#[test]
fn a_record_and_a_saved_directory_of_a_draft_keep_no_anchor_of_a_password_or_of_a_console_address_in_clear()
 {
    // the read writes the values again to mask the field: for a block scalar, and for an alias
    let fields = [
        format!("{SCHEMA_FIELD}: |\n  {CLEAR}-field\n"),
        format!("{SCHEMA_FIELD}: &field {CLEAR}-field\nalias: *field\n"),
    ];
    let vmo = ConsolePack::Orchestrator.as_str();
    let console = format!(
        "site: &address https://vmo.invalid\n{}",
        palette::console_pack_values(vmo, "*address", 2)
    );
    for field in &fields {
        let mut drafts: Vec<(&str, String)> = aliased_values("adminPassword")
            .into_iter()
            .map(|values| ("grafana", format!("{field}{values}")))
            .collect();
        drafts.push((vmo, format!("{field}{console}")));
        for (name, values) in drafts {
            let raw = masked_draft(name, &values, SCHEMA_FIELD).unwrap();
            let record = record_of(&raw).unwrap().to_json(false).unwrap();
            let (texts, saved) = save_and_load(&raw).unwrap();
            for text in texts.iter().chain([&record]) {
                assert!(
                    !text.contains(CLEAR) && !text.contains("vmo.invalid"),
                    "{}",
                    kept_in_clear(
                        "the record or a saved file",
                        &values,
                        &[CLEAR, "vmo.invalid"]
                    )
                );
            }
            // the record of the saved directory is the record of the read
            assert_eq!(record_of(&saved).unwrap().to_json(false).unwrap(), record);
        }
    }
}

#[test]
fn a_question_sends_the_values_of_the_cluster_in_place_of_each_mask_of_a_password() {
    let held = format!("password: {CLEAR}\nreplicas: 1\n");
    let masked = packs::mask_pack("grafana", None, &held).unwrap();
    // values that the cluster runs, with the mask or as they are
    assert_eq!(
        question_values("grafana", &masked, Some(&held)).unwrap(),
        Some(held.clone())
    );
    assert_eq!(
        question_values("grafana", &held, Some(&held)).unwrap(),
        None
    );
    // values that change take the value of the cluster in place of each mask, on its line
    let other = masked.replace("replicas: 1", "replicas: 2");
    assert_eq!(
        question_values("grafana", &other, Some(&held)).unwrap(),
        Some(format!("password: '{CLEAR}'\nreplicas: 2\n"))
    );
    // a mask with no value of the cluster stays, and so does a mask that the cluster holds too
    assert_eq!(question_values("grafana", &other, None).unwrap(), None);
    let both = format!("password: {}\nreplicas: 1\n", quoted_mask());
    assert_eq!(
        question_values("grafana", &other, Some(&both)).unwrap(),
        None
    );
    // a pack of virtual machines gets its password and its address back
    let vmo = ConsolePack::Orchestrator.as_str();
    let held = format!(
        "{}password: {CLEAR}\n",
        palette::console_pack_values(vmo, "https://vmo.invalid", 2)
    );
    let masked = packs::mask_pack(vmo, Some(ConsolePack::Orchestrator), &held).unwrap();
    assert!(
        !masked.contains(CLEAR) && !masked.contains("vmo.invalid"),
        "{}",
        kept_in_clear("the mask", &held, &[CLEAR, "vmo.invalid"])
    );
    assert_eq!(
        question_values(vmo, &masked, Some(&held)).unwrap(),
        Some(held)
    );
}

#[test]
fn the_value_of_the_cluster_in_a_question_keeps_its_type_and_its_place_in_a_list() {
    let held = format!(
        "dbPassword: 1234\nusers:\n- name: fred\n  password: {CLEAR}\nreplicas: 1\n---\n\
         password: {CLEAR}-2\n"
    );
    let masked = packs::mask_pack("grafana", None, &held).unwrap();
    assert!(
        !masked.contains(CLEAR) && !masked.contains("1234"),
        "{}",
        kept_in_clear("the mask", &held, &[CLEAR, "1234"])
    );
    let other = masked.replace("replicas: 1", "replicas: 2");
    let sent = question_values("grafana", &other, Some(&held))
        .unwrap()
        .unwrap();
    assert_eq!(
        documents(&sent),
        documents(&held.replace("replicas: 1", "replicas: 2")),
        "the question of {held:?} does not give back the value of each key {:?}",
        keys_with(&held, &[CLEAR, "1234"])
    );
}

#[test]
fn a_user_macro_under_a_key_that_names_a_password_keeps_its_text_and_the_digest_of_its_value() {
    let values = format!(
        "charts:\n  db:\n    adminPassword: '{{{{ .spectro.macro.db_admin }}}}'\n    \
         rootPassword: {CLEAR}\n"
    );
    let mut raw = published_profile("grafana", &values);
    raw.resolved_values = Some(json!({"resolved": {"{{.spectro.macro.db_admin}}": "a value"}}));
    let snap = record_of(&raw).unwrap();
    let pack = &snap.packs[0];
    assert!(
        pack.values.contains(".spectro.macro.db_admin"),
        "the record of {values:?} masks the macro of charts.db.adminPassword"
    );
    assert!(
        !pack.values.contains(CLEAR),
        "{}",
        kept_in_clear("the record", &values, &[CLEAR])
    );
    assert_eq!(snap.macros(), ["db_admin"]);
    let digests = snap.source.macro_values().unwrap();
    assert!(
        digests.contains_key("db_admin"),
        "the record of {values:?} keeps no digest of the macro db_admin"
    );
    // the mask of a group keeps the text of the macro too
    let group = mask_group_values(&values).unwrap();
    assert!(
        group.contains(".spectro.macro.db_admin"),
        "the mask of a group of {values:?} masks the macro of charts.db.adminPassword"
    );
    assert!(
        !group.contains(CLEAR),
        "{}",
        kept_in_clear("the mask of a group", &values, &[CLEAR])
    );
}

#[test]
fn a_param_of_a_pack_whose_name_names_a_password_gets_the_mask_in_a_record_and_a_saved_directory() {
    // the properties of a tier of an app profile are the params of its pack
    let mut raw = published_profile("app-tier", "replicas: 1\n");
    let params = json!({"dbPassword": CLEAR, "dbUser": "fred", "installOrder": 1});
    raw.profile["spec"]["published"]["packs"][0]["params"] = params.clone();
    let snap = record_of(&raw).unwrap();
    assert_eq!(
        snap.packs[0].params,
        json!({"dbPassword": MASKED, "dbUser": "fred", "installOrder": 1})
    );
    let params = params.to_string();
    assert!(
        !snap.to_json(false).unwrap().contains(CLEAR),
        "{}",
        kept_in_clear("the record of the params", &params, &[CLEAR])
    );
    let (texts, saved) = save_and_load(&raw).unwrap();
    for text in texts {
        assert!(
            !text.contains(CLEAR),
            "{}",
            kept_in_clear("a saved file of the params", &params, &[CLEAR])
        );
    }
    assert_eq!(record_of(&saved).unwrap().root, snap.root);
}

/// The base64 of [`CLEAR`], as `data` of a Secret holds it.
const CLEAR_BASE64: &str = "czNjcjN0LW9mLWEtZm9ybQ==";

/// The digest that a manifest with a value of a Secret has in the documents of a test.
const CLEAR_DIGEST: &str = "digest-of-a-secret";

/// The content of a manifest with no Secret. It keeps its digest, [`PLAIN_DIGEST`].
const PLAIN_MANIFEST: &str = "kind: ConfigMap\ndata:\n  password: plain\n";

/// The digest of [`PLAIN_MANIFEST`] in the documents of a test.
const PLAIN_DIGEST: &str = "digest-of-a-config";

/// The content of a manifest with the values [`CLEAR`] and [`CLEAR_BASE64`] in a Secret. Each
/// item is one form of YAML of the tests of the mask of a pack, and the parser reads each one.
fn forms_of_manifests() -> Vec<String> {
    let (s, b) = (CLEAR, CLEAR_BASE64);
    vec![
        // block style, comments, and a map that is no Secret before the Secret
        format!(
            "# the app\napiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: app\ndata:\n  \
             mode: open\n---\napiVersion: v1\nkind: Secret\nmetadata:\n  name: db # the database\n\
             type: Opaque\ndata:\n  password: {b}\nstringData:\n  token: \"{s}\" # keep it\n"
        ),
        // the kind after the values, in quotes, and a third document
        format!("data:\n  password: {b}\nkind: \"Secret\"\n---\nkind: Service\n"),
        format!("{{kind: Secret, data: {{password: {b}}}, stringData: {{token: {s}}}}}\n"),
        format!("{{\"kind\": \"Secret\", \"stringData\": {{\"token\": \"{s}\"}}}}\n"),
        // an item of a list of objects
        format!("apiVersion: v1\nkind: List\nitems:\n- kind: Secret\n  data:\n    password: {b}\n"),
        // a tag on the kind, on a field, and on a value
        format!(
            "kind: !!str Secret\n!!str data:\n  password: {b}\nstringData:\n  token: !!str {s}\n"
        ),
        // two keys that differ only in a tag
        format!("kind: Secret\nstringData:\n  !custom token: {s}\n  token: {s}-2\n"),
        // a block scalar, a map under a field, and a number
        format!(
            "kind: Secret\nstringData:\n  key.pem: |\n    {s}\n  nested:\n    token: {s}\n  pin: 1234\n"
        ),
        // the kind of an item through a merge key with an alias
        format!(
            "apiVersion: v1\nkind: List\nitems:\n- &base\n  kind: Secret\n  metadata: {{name: a}}\n  \
             stringData: {{token: '{{{{ .spectro.var.token }}}}'}}\n- <<: *base\n  \
             metadata: {{name: b}}\n  stringData: {{token: {s}}}\n"
        ),
        // the values through a merge key with a map, and the kind through one
        format!("kind: Secret\n<<: {{stringData: {{token: {s}}}}}\n"),
        format!("<<: {{kind: Secret}}\nstringData:\n  token: {s}\n"),
        // an alias of a value, and an alias as the value of a field
        format!(
            "metadata:\n  annotations:\n    note: &token {s}\nkind: Secret\nstringData:\n  token: *token\n"
        ),
        format!("values: &values\n  password: {b}\nkind: Secret\ndata: *values\n"),
        // the anchor of a value of a Secret, and its alias in a ConfigMap
        format!(
            "kind: List\nitems:\n- kind: Secret\n  stringData:\n    token: &token {s}\n\
             - kind: ConfigMap\n  data:\n    copy: *token\n"
        ),
        // an alias as the value of the kind, and an alias of a whole Secret
        format!(
            "kind: List\nitems:\n- kind: &kind Secret\n  metadata: {{name: a}}\n\
             - kind: *kind\n  stringData: {{token: {s}}}\n"
        ),
        format!(
            "kind: List\nitems:\n- &secret {{kind: Secret, data: {{password: {b}}}}}\n- *secret\n"
        ),
    ]
}

/// The content of a manifest whose Secret gets `field` through a merge key, or its kind when
/// `field` is `None`. The merge key holds the merged map, an alias of it, or a list of a map and
/// the alias. The Secret is the document, or an item of a `List`. The anchor is before the merge
/// key.
fn merged_secrets(field: Option<&str>) -> Vec<String> {
    let values = |f: &str| format!("{f}: {{token: {CLEAR}}}");
    let (merged, own) = match field {
        None => (
            "{kind: Secret}".to_string(),
            manifests::SECRET_FIELDS.map(values).join("\n"),
        ),
        Some(f) => (format!("{{{}}}", values(f)), "kind: Secret".to_string()),
    };
    let anchor = format!("&base {merged}");
    let alias = "*base";
    let forms = [
        (None, merged.clone()),
        (Some(&anchor), alias.to_string()),
        (Some(&anchor), format!("[{{note: a}}, {alias}]")),
    ];
    forms
        .into_iter()
        .flat_map(|(anchor, value)| {
            let entries = format!("<<: {value}\n{own}");
            let before =
                |prefix: &str| anchor.map(|a| format!("{prefix}{a}\n")).unwrap_or_default();
            [
                format!("{}{entries}\n", before("base: ")),
                format!(
                    "kind: List\nitems:\n{}- {}\n",
                    before("- "),
                    entries.replace('\n', "\n  ")
                ),
            ]
        })
        .collect()
}

#[test]
fn each_value_that_a_secret_gets_through_a_merge_key_gets_the_mask() {
    let fields = std::iter::once(None).chain(manifests::SECRET_FIELDS.map(Some));
    for content in fields.flat_map(merged_secrets) {
        let masked = manifests::mask_manifest(&content, "a test").unwrap();
        assert!(
            no_secret_in_clear(&masked),
            "{}",
            kept_in_clear("the mask", &content, &CLEAR_OF_A_MANIFEST)
        );
        assert_ne!(masked, content);
        assert_eq!(manifests::mask_manifest(&masked, "a test").unwrap(), masked);
    }
    // a merge key in the map of a merge key
    let content = format!("<<:\n  <<: {{kind: Secret}}\n  stringData:\n    token: {CLEAR}\n");
    let masked = manifests::mask_manifest(&content, "a test").unwrap();
    assert!(
        no_secret_in_clear(&masked),
        "{}",
        kept_in_clear("the mask", &content, &CLEAR_OF_A_MANIFEST)
    );
}

#[test]
fn an_equal_value_at_another_place_gets_the_mask_only_in_content_that_can_hold_an_alias() {
    let content = "kind: Secret\nmetadata:\n  name: db\nstringData:\n  host: db\n";
    // with no alias, the name is no copy of the value, so it stays
    assert_eq!(
        manifests::mask_manifest(content, "a test").unwrap(),
        content.replace("host: db", &format!("host: {}", quoted_mask()))
    );
    let content = format!("{content}  port: &port '5432'\n  copy: *port\n");
    let masked = manifests::mask_manifest(&content, "a test").unwrap();
    let doc = &documents(&masked)[0];
    assert_eq!(
        doc["metadata"]["name"],
        Yaml::masked(),
        "the mask of {content:?} keeps the copy of stringData.host at metadata.name in clear"
    );
}

#[test]
fn a_key_that_holds_a_copy_of_a_value_of_a_secret_gives_serialize() {
    let content = format!(
        "kind: Secret\nstringData:\n  token: &token {CLEAR}\nmetadata:\n  labels:\n    *token : x\n"
    );
    let raw = manifest_profile(&content);
    let err = record_of(&raw).unwrap_err();
    let message = err.to_string();
    assert!(
        matches!(err, Error::Serialize(_)),
        "the record of {content:?} gives no error serialize"
    );
    assert!(
        message.contains("the manifest db of the pack secrets"),
        "the error of {content:?} does not name the manifest db of the pack secrets"
    );
    assert!(
        !message.contains(CLEAR),
        "{}",
        kept_in_clear("the error", &content, &[CLEAR])
    );
    assert!(matches!(save_and_load(&raw), Err(Error::Serialize(_))));
}

#[test]
fn strata_reads_a_star_at_the_start_of_a_node_as_an_alias() {
    for (text, alias) in [
        ("a: *b\n", true),
        ("- *b\n", true),
        ("[a, *b]\n", true),
        ("{a: *b}\n", true),
        ("a:\n  *b : c\n", true),
        ("? *b\n", true),
        ("a: x\u{85}*b\n", true),
        ("a: b*c\n", false),
        ("a: \"*\"\n", false),
        ("schedule: '*/5 * * * *'\n", false),
        ("a: '********'\n", false),
    ] {
        assert_eq!(aliases::can_hold_alias(text), alias, "{text:?}");
    }
}

/// The values of a Secret of [`forms_of_manifests`], and the digest of a content that holds one.
const CLEAR_OF_A_MANIFEST: [&str; 3] = [CLEAR, CLEAR_BASE64, CLEAR_DIGEST];

/// True when `text` holds no value of [`CLEAR_OF_A_MANIFEST`] in clear.
fn no_secret_in_clear(text: &str) -> bool {
    CLEAR_OF_A_MANIFEST
        .iter()
        .all(|clear| !text.contains(clear))
}

/// A raw profile whose published template holds the manifest pack `secrets` with two manifests:
/// `db`, with `content` and [`CLEAR_DIGEST`], and `config`, with [`PLAIN_MANIFEST`]. The template
/// names each manifest as Palette does: its uid, and the digest of its content in
/// `resourceVersion`. The answer of `packs/manifests` gives each one with its content and its
/// `digest`.
fn manifest_profile(content: &str) -> RawProfile {
    let mut raw = published_profile("secrets", "");
    let reference = |name: &str, uid: &str, digest: &str| json!({"name": name, "uid": uid, "kind": "manifest", "resourceVersion": digest});
    let pack = &mut raw.profile["spec"]["published"]["packs"][0];
    pack["type"] = json!("manifest");
    pack["manifests"] = json!([
        reference("db", "mu1", CLEAR_DIGEST),
        reference("config", "mu2", PLAIN_DIGEST)
    ]);
    raw.manifests["spec"]["packs"][0]["spec"]["manifests"] = json!([
        {"name": "db", "uid": "mu1", "digest": CLEAR_DIGEST, "content": content},
        {"name": "config", "uid": "mu2", "digest": PLAIN_DIGEST, "content": PLAIN_MANIFEST}]);
    raw
}

/// The raw documents of a cluster that runs the profile of [`manifest_profile`] with `content`.
fn manifest_cluster(content: &str) -> RawCluster {
    let profile = manifest_profile(content);
    let published = &profile.profile["spec"]["published"];
    let mut entry = profile.manifests.clone();
    entry["metadata"] = json!({"uid": "u1", "name": "barney"});
    RawCluster {
        cluster: json!({"metadata": {"uid": "c1", "name": "wilma"}, "spec": {
            "clusterProfileTemplates": [{"uid": "u1", "name": "barney", "profileVersion": "1.0.0",
                "type": published["type"], "cloudType": published["cloudType"],
                "packs": published["packs"]}]}}),
        manifests: json!({"profiles": [entry]}),
        variables: json!([]),
        variables_unavailable: false,
        project_uid: None,
        fetched_at: None,
        notifications: None,
        repave: None,
        resolved_values: None,
        cloud_config: None,
        rbacs: None,
        namespaces: None,
        errors: ReadErrors::default(),
    }
}

#[test]
fn each_value_of_a_secret_in_each_form_of_the_content_of_a_manifest_gets_the_mask() {
    for content in forms_of_manifests() {
        let masked = manifests::mask_manifest(&content, "a test").unwrap();
        assert!(
            no_secret_in_clear(&masked),
            "{}",
            kept_in_clear("the mask", &content, &CLEAR_OF_A_MANIFEST)
        );
        assert_eq!(
            documents(&masked).len(),
            documents(&content).len(),
            "the mask of {content:?} changes the count of documents"
        );
        // a second mask changes nothing
        assert_eq!(manifests::mask_manifest(&masked, "a test").unwrap(), masked);
    }
    // only the line of each value changes, so each comment and the map that is no Secret stay
    let content = &forms_of_manifests()[0];
    assert_eq!(
        manifests::mask_manifest(content, "a test").unwrap(),
        content
            .replace(CLEAR_BASE64, &quoted_mask())
            .replace(&format!("\"{CLEAR}\" # keep it"), &quoted_mask())
    );
}

#[test]
fn a_value_of_a_secret_that_is_empty_or_holds_a_variable_or_a_macro_stays_and_so_does_a_map_that_is_no_secret()
 {
    for content in [
        "kind: Secret\nstringData:\n  empty: ''\n  none:\n  db: '{{ .spectro.var.db }}'\n  \
         admin: '{{ .spectro.macro.admin }}'\n",
        PLAIN_MANIFEST,
        "kind: Secret\nmetadata:\n  name: db\n  labels:\n    data: x\n",
        "",
    ] {
        assert_eq!(
            manifests::mask_manifest(content, "a test").unwrap(),
            content
        );
    }
}

#[test]
fn a_record_and_a_saved_directory_of_a_profile_keep_no_value_of_a_secret_of_a_manifest_in_clear() {
    for content in forms_of_manifests() {
        let mut raw = manifest_profile(&content);
        for app_tier in [false, true] {
            if app_tier {
                // the read of an app profile gives the manifests of a tier with no metadata
                raw.manifests["spec"]["packs"][0]["metadata"].take();
            }
            let snap = record_of(&raw).unwrap();
            let record = snap.to_json(false).unwrap();
            assert!(
                no_secret_in_clear(&record),
                "{}",
                kept_in_clear("the record", &content, &CLEAR_OF_A_MANIFEST)
            );
            let digests: Vec<&str> = snap.packs[0]
                .manifests
                .iter()
                .map(|m| m.digest.as_str())
                .collect();
            assert_eq!(
                digests,
                [PLAIN_DIGEST, MASKED],
                "the record of {content:?} keeps the wrong digest of a manifest"
            );
            let (texts, saved) = save_and_load(&raw).unwrap();
            for text in texts {
                assert!(
                    no_secret_in_clear(&text),
                    "{}",
                    kept_in_clear("a saved file", &content, &CLEAR_OF_A_MANIFEST)
                );
            }
            // the template names the manifest with the mask over its digest, and no other
            let refs = &saved.profile["spec"]["published"]["packs"][0]["manifests"];
            assert_eq!(refs[0]["resourceVersion"], MASKED);
            assert_eq!(refs[1]["resourceVersion"], PLAIN_DIGEST);
            // the record of the saved directory is the record of the read
            assert_eq!(record_of(&saved).unwrap().root, snap.root, "{content}");
        }
    }
}

#[test]
fn a_record_and_a_saved_directory_of_a_draft_keep_no_value_of_a_secret_of_a_manifest_in_clear() {
    let content = &forms_of_manifests()[0];
    let mut raw = manifest_profile(content);
    // a profile that was never published: the route of the manifest gives its two contents, and
    // `packs/manifests` gives the published content
    raw.profile["spec"]["draft"] = raw.profile["spec"]["published"].take();
    raw.manifest_entities = Some(json!({"mu1": {"metadata": {"name": "db", "uid": "mu1"},
        "spec": {"published": {"content": content, "digest": CLEAR_DIGEST},
            "draft": {"content": content.replace("name: db", "name: db-2"), "digest": CLEAR_DIGEST}}}}));
    let snap = record_of(&raw).unwrap();
    let record = snap.to_json(false).unwrap();
    assert!(
        no_secret_in_clear(&record),
        "{}",
        kept_in_clear("the record of the draft", content, &CLEAR_OF_A_MANIFEST)
    );
    assert!(
        record.contains("db-2"),
        "the record of the draft of {content:?} does not read metadata.name of the draft"
    );
    let (texts, saved) = save_and_load(&raw).unwrap();
    for text in texts {
        assert!(
            no_secret_in_clear(&text),
            "{}",
            kept_in_clear("a saved file of the draft", content, &CLEAR_OF_A_MANIFEST)
        );
    }
    assert_eq!(record_of(&saved).unwrap().root, snap.root);
}

#[test]
fn a_record_and_a_saved_directory_of_a_cluster_keep_no_value_of_a_secret_of_a_manifest_in_clear() {
    for content in forms_of_manifests() {
        let raw = manifest_cluster(&content);
        let reference = format!("{CLUSTER_PREFIX}c1");
        let record =
            |raw: &RawCluster| Snapshot::from_cluster(raw, None, &reference, "t0").unwrap();
        let snap = record(&raw);
        let text = snap.to_json(false).unwrap();
        assert!(
            no_secret_in_clear(&text),
            "{}",
            kept_in_clear("the record of a cluster", &content, &CLEAR_OF_A_MANIFEST)
        );
        // the copy of the cluster has the pack of the version
        let version = record_of(&manifest_profile(&content)).unwrap();
        assert_eq!(snap.packs[0].hash.node, version.packs[0].hash.node);
        let (texts, saved) =
            save_in_scratch(|dir| raw.save_dir(dir, "t0"), RawCluster::load_dir).unwrap();
        for text in texts {
            assert!(
                no_secret_in_clear(&text),
                "{}",
                kept_in_clear("a saved file of a cluster", &content, &CLEAR_OF_A_MANIFEST)
            );
        }
        assert_eq!(record(&saved).root, snap.root, "{content}");
    }
}

#[test]
fn the_content_of_a_manifest_that_the_parser_cannot_read_and_that_can_hold_a_secret_gives_serialize()
 {
    for content in [
        format!("kind: Secret\nstringData:\n  token: {CLEAR}\n  token: b\n"),
        format!("kind: Secret\nstringData:\n  token: {CLEAR}\nbroken: [\n"),
        // a kind with an escape, after a line that does not parse
        format!("broken: [\nkind: \"\\x53ecret\"\nstringData:\n  token: {CLEAR}\n"),
    ] {
        let raw = manifest_profile(&content);
        let err = record_of(&raw).unwrap_err();
        let message = err.to_string();
        assert!(
            matches!(err, Error::Serialize(_)),
            "the record of {content:?} gives no error serialize"
        );
        assert!(
            message.contains("the manifest db of the pack secrets"),
            "the error of {content:?} does not name the manifest db of the pack secrets"
        );
        assert!(
            !message.contains(CLEAR),
            "{}",
            kept_in_clear("the error", &content, &[CLEAR])
        );
        // the save stops at the same mask, and writes no file
        assert!(matches!(save_and_load(&raw), Err(Error::Serialize(_))));
        let raw = manifest_cluster(&content);
        assert!(matches!(
            mask_cluster(&mut raw.cluster.clone(), &mut raw.manifests.clone()),
            Err(Error::Serialize(_))
        ));
    }
    // content that cannot hold a Secret stays as it is
    let broken = "kind: ConfigMap\nbroken: [\n";
    let snap = record_of(&manifest_profile(broken)).unwrap();
    let manifest = &snap.packs[0].manifests[1];
    assert_eq!(manifest.content, broken);
    assert!(manifest.content_parse_error.is_some());
}

/// The base64 of `Secret`, as a value with the tag of binary data writes the kind.
const KIND_BASE64: &str = "U2VjcmV0";

/// The base64 of `stringData`, as a key with the tag of binary data writes the field.
const STRING_DATA_BASE64: &str = "c3RyaW5nRGF0YQ==";

/// The base64 of `adminPassword`, as a key with the tag of binary data writes the key.
const KEY_BASE64: &str = "YWRtaW5QYXNzd29yZA==";

/// The prefix of the tags of the core schema of YAML, which the handle `!!` names.
const YAML_TAG_PREFIX: &str = "tag:yaml.org,2002:";

/// Each spelling of the tag of binary data that a text can give with no `%TAG` directive.
fn binary_tags() -> Vec<String> {
    vec![
        binary::BINARY_TAG.to_string(),
        format!("!<{YAML_TAG_PREFIX}binary>"),
        // the short handle with an escape of a letter, in small letters or in capitals
        "!!bin%61ry".to_string(),
        "!!bi%6Eary".to_string(),
        // a local tag whose suffix starts with an escape of `!`
        "!%21binary".to_string(),
        "!%21bi%6eary".to_string(),
    ]
}

/// The content of a manifest whose Secret gets its kind or a field from a scalar with the tag of
/// binary data. Each spelling of [`binary_tags`] writes the tag of the kind and of a key, and a
/// `%TAG` directive writes it too. The last item does not parse.
fn binary_forms() -> Vec<String> {
    let data = format!("stringData:\n  token: {CLEAR}\n");
    let kind = |tag: &str| format!("kind: {tag} {KIND_BASE64}\n{data}");
    let key = |tag: &str| format!("kind: Secret\n{tag} {STRING_DATA_BASE64}:\n  token: {CLEAR}\n");
    let mut forms: Vec<String> = binary_tags()
        .iter()
        .flat_map(|tag| [kind(tag), key(tag)])
        .collect();
    forms.push(format!(
        "%TAG !e! {YAML_TAG_PREFIX}\n---\n{}",
        kind("!e!binary")
    ));
    forms.push(format!("{}broken: [\n", kind(binary::BINARY_TAG)));
    forms
}

/// Texts with no tag of binary data. They give a record.
const NO_BINARY_TAG: [&str; 5] = [
    // a `!!` in one token and a `%` in another token
    "# IMPORTANT!! read the notes\nreplicas: 2\nmaxUnavailable: 25%\n",
    "a: !!str x\nb: 50%\n",
    // a tag token whose escapes decode to another tag, such as a password that starts with `!`
    "token: \"!Qaz%123\"\n",
    "token: !Qaz%123\n",
    "a: !!str%20 x\n",
];

#[test]
fn strata_reads_each_text_that_can_hold_the_tag_of_binary_data() {
    let forms = binary_forms();
    for (i, content) in forms.iter().enumerate() {
        assert!(binary::can_hold_binary(content), "{content}");
        // the parser reads each form but the last, so the mask must refuse the tag itself
        let read = untagged_documents(content).is_some();
        assert_eq!(read, i + 1 < forms.len(), "{content}");
    }
    // a local tag whose suffix starts with an escape of `!` is the verbatim tag `!<!!binary>`
    let tag_of = |text: &str| match serde_yaml::from_str::<Yaml>(text).unwrap() {
        Yaml::Tagged(tagged) => tagged.tag,
        other => panic!("the parser gives no tag for {text:?}: {other:?}"),
    };
    assert_eq!(
        tag_of("!%21binary x"),
        tag_of(&format!("!<{}> x", binary::BINARY_TAG))
    );
    // the check decodes each escape of a tag token, so a tag token that decodes to another tag
    // gives false
    for text in NO_BINARY_TAG {
        assert!(!binary::can_hold_binary(text), "{text:?}");
    }
    let tag = binary::BINARY_TAG;
    for text in [
        "kind: ConfigMap\nbinaryData:\n  key: aGk=\n",
        "a: !custom x\nb: 50%\n",
        "a: Hello!\nb: 50%\n",
        "# keep this!!\nshare: 25%\n",
        "a: !!str 50%\n",
        &format!("a: x{tag}\n"),
        "a: x%TAG\n",
        // an escape needs two hex digits: the parser refuses such a tag itself
        &format!("a: {tag}% x\n"),
        "a: !!bin%6 x\n",
        "a: !!bin%6gry x\n",
        // no tag token starts with a `%`
        "a: \"%21%21binary\"\n",
    ] {
        assert!(!binary::can_hold_binary(text), "{text:?}");
    }
    let kind = format!("{tag} {KIND_BASE64}");
    for text in [
        // go-yaml reads a tag after each bound of a token, and after each line break
        &format!("{{a: 1,{kind}: x}}\n"),
        &format!("{{?{kind}: x}}\n"),
        &format!("[{kind}]\n"),
        &format!("{{\"a\":{kind}}}\n"),
        &format!("a: 1\r{kind}: x\n"),
        &format!("a: 1\u{2028}{kind}: x\n"),
        &format!("\u{feff}{kind}: x\n"),
        &format!("\u{feff}%TAG !e! {YAML_TAG_PREFIX}\n"),
    ] {
        assert!(binary::can_hold_binary(text), "{text:?}");
    }
}

#[test]
fn a_text_that_can_hold_the_tag_of_binary_data_gives_serialize_in_each_mask_that_reads_keys() {
    // `sample` is the text of the test, and `name` is what the error must name
    let refused = |result: Result<()>, sample: &str, name: &str| {
        let err = result.unwrap_err();
        let message = err.to_string();
        assert!(
            matches!(err, Error::Serialize(_)),
            "the mask of {sample:?} gives no error serialize"
        );
        assert!(
            message.contains(name),
            "the error of {sample:?} does not name {name}"
        );
        assert!(
            !message.contains(CLEAR),
            "{}",
            kept_in_clear("the error", sample, &[CLEAR])
        );
    };
    for content in binary_forms() {
        let raw = manifest_profile(&content);
        refused(
            record_of(&raw).map(|_| ()),
            &content,
            "the manifest db of the pack secrets",
        );
        assert!(matches!(save_and_load(&raw), Err(Error::Serialize(_))));
        let raw = manifest_cluster(&content);
        refused(
            mask_cluster(&mut raw.cluster.clone(), &mut raw.manifests.clone()),
            &content,
            "the manifest db",
        );
    }
    // a key of the values that names a password for Helm, in each spelling of the tag
    for tag in binary_tags() {
        let values = format!("{tag} {KEY_BASE64}: {CLEAR}\n");
        let raw = published_profile("grafana", &values);
        refused(record_of(&raw).map(|_| ()), &values, "the pack grafana");
        assert!(matches!(save_and_load(&raw), Err(Error::Serialize(_))));
        refused(
            masked_draft("grafana", &values, SCHEMA_FIELD).map(|_| ()),
            &values,
            "the pack grafana",
        );
        let file = Path::new("cluster-group.json");
        refused(
            saved_group_values(&values, file).map(|_| ()),
            &values,
            "cluster-group.json",
        );
        refused(
            crate::snapshot::policy::group_fields(&json!({"values": values})).map(|_| ()),
            &values,
            GROUP_VALUES,
        );
    }
}

#[test]
fn a_text_with_no_tag_of_binary_data_gives_no_error_in_each_mask_that_reads_keys() {
    for values in NO_BINARY_TAG {
        let raw = published_profile("grafana", values);
        assert_eq!(record_of(&raw).unwrap().packs[0].values, values);
        save_and_load(&raw).unwrap();
        masked_draft("grafana", values, SCHEMA_FIELD).unwrap();
        saved_group_values(values, Path::new("cluster-group.json")).unwrap();
        crate::snapshot::policy::group_fields(&json!({"values": values})).unwrap();
        let content = format!("kind: ConfigMap\n{values}");
        let raw = manifest_profile(&content);
        record_of(&raw).unwrap();
        save_and_load(&raw).unwrap();
        let raw = manifest_cluster(&content);
        mask_cluster(&mut raw.cluster.clone(), &mut raw.manifests.clone()).unwrap();
    }
    // a password can start with `!` and hold a `%`: the record holds its mask
    let values = "adminPassword: \"!Qaz%123\"\n";
    let record = record_of(&published_profile("grafana", values)).unwrap();
    assert!(
        !record.to_json(false).unwrap().contains("Qaz"),
        "{}",
        kept_in_clear("the record", values, &["Qaz"])
    );
}

/// A value with the tag of binary data stops the record, as a key with the tag does. The parser
/// reads the scalar with the tag as its text, and gives no tag. So strata cannot find the node that
/// has the tag. "The tag of binary data" in `profiles.md` states the trade-off.
#[test]
fn a_value_with_the_tag_of_binary_data_stops_the_record_because_the_parser_gives_no_tag() {
    let tag = binary::BINARY_TAG;
    let value = format!("config: {tag} {CLEAR_BASE64}\n");
    let key = format!("{tag} {KEY_BASE64}: {CLEAR}\n");
    let documents = |text: &str| yaml_documents(text).map(|d| d.unwrap()).collect::<Vec<_>>();
    for (tagged, plain) in [
        (&value, format!("config: {CLEAR_BASE64}\n")),
        (&key, format!("{KEY_BASE64}: {CLEAR}\n")),
    ] {
        assert_eq!(
            documents(tagged),
            documents(&plain),
            "the parser gives the tag of {tagged:?}"
        );
    }
    let refused = |result: Result<Snapshot>, sample: &str| {
        assert!(
            matches!(result, Err(Error::Serialize(_))),
            "the record of {sample:?} gives no error serialize"
        );
    };
    refused(record_of(&published_profile("grafana", &value)), &value);
    let content = |value: &str| format!("kind: ConfigMap\nbinaryData:\n  key: {value}\n");
    let tagged = content(&format!("{tag} {CLEAR_BASE64}"));
    refused(record_of(&manifest_profile(&tagged)), &tagged);
    assert!(
        matches!(
            saved_group_values(&value, Path::new("cluster-group.json")),
            Err(Error::Serialize(_))
        ),
        "the save of {value:?} gives no error serialize"
    );
    // base64 text with no tag gives a record
    record_of(&manifest_profile(&content(CLEAR_BASE64))).unwrap();
}

#[test]
fn the_root_of_a_version_covers_the_mask_of_a_secret_of_a_manifest_and_not_the_value() {
    let content = |value: &str| format!("kind: Secret\nstringData:\n  token: {value}\n");
    let record = |value: &str| record_of(&manifest_profile(&content(value))).unwrap();
    assert_eq!(record(CLEAR).root, record("another-secret").root);
    assert_eq!(record(CLEAR).root, record(&quoted_mask()).root);
    // the hash of the content covers the mask and not the value, as for the values of a pack
    let snap = record(CLEAR);
    let hash = &snap.packs[0].manifests[1].content_hash;
    assert_eq!(*hash, hash_yaml(&content(&quoted_mask())).0);
    assert_ne!(*hash, hash_yaml(&content(CLEAR)).0);
    // a variable is no secret, so it stays, and the root covers it
    assert_ne!(
        record(CLEAR).root,
        record("'{{ .spectro.var.token }}'").root
    );
}
