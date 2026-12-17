//! The targets of the mask: the values of a draft pack, and the documents of a raw directory of a
//! cluster and of a profile. The documents of a profile hold the values of a pack and the content
//! of a manifest.
//!
//! The mask is not public. The draft target reaches it as a program does: through the read of a
//! profile that has a draft, and of a published version. The raw directory targets reach it through the save of a cluster and
//! of a profile. Each target checks the answer against a second way to say the same rule, in a few
//! lines. The rule is that no secret stays in clear, and nothing else changes.

use std::collections::BTreeSet;
use std::fs;

use serde::Deserialize;
use serde_json::{Value, json};
use serde_yaml::Value as Yaml;
use strata::api::{MemoryApi, Palette, RawCluster, RawProfile, ReadErrors};
use strata::term::progress::Progress;

use crate::routes::{
    PackFixture, manifests_answer, no_manifests, no_template, no_variables, pack_route,
    profile_document, serve_profile, template,
};
use crate::support::{AT, UID, answer, fingerprint, raw_profile, scratch, utf8};

/// The text that Palette writes over a secret.
///
/// This is a second text of [`strata::api::MASKED`], on purpose. The check states the rule on its
/// own, and it fails when strata changes the text that a record and a raw directory hold.
const MASKED: &str = "********";

/// The format that marks a field of a pack schema as a secret.
const PASSWORD_FORMAT: &str = "${password}";

/// The fields that no document holds, in the forms that a schema can write. The forms are a path
/// that is not there, an empty path, and a path with an escape.
const ODD_FIELDS: [&str; 4] = ["no.such.field", "", ".", "a\\.b"];

/// A Palette that serves a profile with one pack, which holds `values`: in the draft, or with
/// `published` in the published template. It also serves the schema of that pack, which marks
/// each of `fields` as a secret.
fn profile_api(values: &str, fields: &[String], published: bool) -> MemoryApi {
    let schema: Vec<Value> = fields
        .iter()
        .map(|name| json!({"name": name, "format": PASSWORD_FORMAT}))
        .collect();
    let pack = PackFixture::new("pack", "addon", "1.0.0", "p1", "r1", "", values);
    let packs = template("aws", "add-on", json!([pack.pack_ref(&[])]));
    let document = if published {
        profile_document(UID, "demo", "1.0.0", packs, None)
    } else {
        profile_document(UID, "demo", "1.0.0", no_template(), Some(packs))
    };
    serve_profile(
        MemoryApi::new(),
        UID,
        document,
        manifests_answer(vec![pack.pack_manifests(Vec::new())]),
        no_variables(),
    )
    .with(
        pack_route("p1"),
        json!({"packValues": [{"packUid": "p1", "schema": schema}]}),
    )
}

/// The values of the draft pack of the profile that [`profile_api`] serves, after the read of the
/// profile masked `fields`. The profile document and the manifests answer hold the same values, so
/// they must be the same text. The read of a published version gives the same mask too.
pub(crate) fn mask_draft(values: &str, fields: &[String]) -> Option<String> {
    let masked = mask_template(values, fields, false);
    assert_eq!(
        masked,
        mask_template(values, fields, true),
        "the draft and the published version mask {values:?} two ways"
    );
    masked
}

/// The values of the pack of the profile that [`profile_api`] serves with `published`, after the
/// read of the profile masked `fields`, as [`mask_draft`] gives them.
fn mask_template(values: &str, fields: &[String], published: bool) -> Option<String> {
    let api = profile_api(values, fields, published);
    let raw = answer(Palette::new(&api).fetch_profile(UID, &Progress::silent()))?;
    let at = if published { "published" } else { "draft" };
    let in_profile = raw
        .profile
        .pointer(&format!("/spec/{at}/packs/0/values"))
        .and_then(Value::as_str)
        .expect("the pack keeps its values");
    let in_manifests = raw
        .manifests
        .pointer("/spec/packs/0/spec/values")
        .and_then(Value::as_str)
        .expect("the manifests answer keeps its values");
    assert_eq!(
        in_profile, in_manifests,
        "the {at} and the manifests mask {values:?} two ways"
    );
    Some(in_profile.to_string())
}

/// The documents of `text`, as serde_yaml reads them, with each tag. `None` when serde_yaml cannot
/// read a document. Each check of this file reads a text with it.
fn tagged_documents(text: &str) -> Option<Vec<Yaml>> {
    serde_yaml::Deserializer::from_str(text)
        .map(Yaml::deserialize)
        .collect::<Result<_, _>>()
        .ok()
}

/// The documents of `text`, each one with no tag, as the canonical form reads them. `None` when
/// serde_yaml cannot read a document.
fn documents(text: &str) -> Option<Vec<Yaml>> {
    tagged_documents(text).map(|docs| docs.into_iter().map(no_tag).collect())
}

/// `doc` with no tag on a value or on a key. A map must keep each entry. So when two keys of a
/// map differ only in a tag, each key of that map keeps its tag.
///
/// It is a second statement of `untagged` of the mask of strata, on purpose: see "Tests" in
/// `docs/src/development/code.md`.
fn no_tag(doc: Yaml) -> Yaml {
    match doc {
        Yaml::Tagged(tagged) => no_tag(tagged.value),
        Yaml::Sequence(items) => Yaml::Sequence(items.into_iter().map(no_tag).collect()),
        Yaml::Mapping(map) => {
            let bare: Vec<Yaml> = map.keys().cloned().map(no_tag).collect();
            let distinct = bare
                .iter()
                .enumerate()
                .all(|(i, key)| !bare[..i].contains(key));
            Yaml::Mapping(
                map.into_iter()
                    .zip(bare)
                    .map(|((key, value), bare)| (if distinct { bare } else { key }, no_tag(value)))
                    .collect(),
            )
        }
        other => other,
    }
}

/// The path of each value of `doc` that a dotted field can reach, with the value, in the order of
/// the document. A dotted field goes through mappings only, so a sequence is one value. A key of
/// text with a tag is its text, so two keys that differ only in a tag give two values at one path.
/// A key that is not text gets a name that no text key has.
fn leaves(doc: &Yaml) -> Vec<(Vec<String>, Yaml)> {
    fn walk(doc: &Yaml, path: &mut Vec<String>, out: &mut Vec<(Vec<String>, Yaml)>) {
        match doc {
            Yaml::Mapping(map) if !map.is_empty() => {
                for (key, value) in map {
                    // `as_str` reads a key through its tag
                    path.push(match key.as_str() {
                        Some(s) => s.to_string(),
                        None => format!("\0{key:?}"),
                    });
                    walk(value, path, out);
                    path.pop();
                }
            }
            leaf => out.push((path.clone(), leaf.clone())),
        }
    }
    let mut out = Vec::new();
    walk(doc, &mut Vec::new(), &mut out);
    out
}

/// The text of a scalar that a mask covers: a string, a number, or a boolean.
fn scalar_text(value: &Yaml) -> Option<String> {
    match value {
        Yaml::String(s) => Some(s.clone()),
        Yaml::Number(n) => Some(n.to_string()),
        Yaml::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Make sure that `masked` is `values` with the mask over each secret of `fields` and no other
/// change, in each document. The mask reads the values as the canonical form reads them: each
/// document, with no tag. The read of a draft also writes the mask of a record over each password:
/// see [`mask_by_key`].
///
/// Strata reads an integer of 65 to 128 bits, and serde_yaml does not, so the check reads no
/// values that hold one. Strata refuses each other text that it cannot read, because the schema
/// has a secret field. So such a text gives no `masked`.
#[track_caller]
fn check_draft(values: &str, fields: &[String], masked: &str) {
    let Some(before) = documents(values) else {
        return;
    };
    let after =
        documents(masked).unwrap_or_else(|| panic!("the mask broke the YAML of {values:?}"));
    assert_eq!(
        before.len(),
        after.len(),
        "the mask changes the count of documents of {values:?}"
    );
    // A schema field with no name is no field: Palette omits it from the list of secrets.
    let secret: BTreeSet<Vec<String>> = fields
        .iter()
        .filter(|field| !field.is_empty())
        .map(|field| {
            field
                .replace('\\', "")
                .split('.')
                .map(String::from)
                .collect()
        })
        .collect();
    for (before, after) in before.iter().zip(&after) {
        let mut by_key = ByKey::default();
        let before = mask_by_key(before, &mut by_key);
        check_document(&leaves(&before), &leaves(after), &secret, &by_key, values);
    }
}

/// The texts of the values of a document that [`mask_by_key`] finds by the name of their key.
#[derive(Default)]
struct ByKey {
    /// The text of each password that the mask covers.
    masked: BTreeSet<String>,
    /// The text of each password with `{{`. It can be a variable or a macro, which keeps its text,
    /// so the mask can cover it or not.
    either: BTreeSet<String>,
}

/// `doc` with the mask of a record over each password. A password is a scalar with text under a key
/// that ends with `password`, in capitals or not, at each depth. The walk goes into each other
/// value. `found` gets the text of each password.
fn mask_by_key(doc: &Yaml, found: &mut ByKey) -> Yaml {
    match doc {
        Yaml::Mapping(map) => Yaml::Mapping(
            map.iter()
                .map(|(key, value)| {
                    let names =
                        text_of(key).is_some_and(|k| k.to_ascii_lowercase().ends_with("password"));
                    let value = match scalar_text(value).filter(|t| names && !t.is_empty()) {
                        Some(t) if t.contains("{{") => {
                            found.either.insert(t);
                            value.clone()
                        }
                        Some(t) => {
                            found.masked.insert(t);
                            Yaml::String(MASKED.to_string())
                        }
                        None => mask_by_key(value, found),
                    };
                    (key.clone(), value)
                })
                .collect(),
        ),
        Yaml::Sequence(items) => {
            Yaml::Sequence(items.iter().map(|v| mask_by_key(v, found)).collect())
        }
        other => other.clone(),
    }
}

/// Make sure that `after`, the leaves of a masked document, are `before` with the mask over each
/// secret and no other change. A secret is a scalar with text at a path of `secret`. A scalar with
/// a `{{` can be a variable of the profile, which Palette leaves in clear, so the check allows
/// both. The messages name `values` and the path, and not the masked values.
///
/// A merge key `<<` gives its map the entries of the maps under it. So a field with no merge key
/// reaches a value under one, and the mask can change a list under a merge key. In a text with a
/// `*`, an alias can copy a secret. So the mask can also cover a value that is the same as a
/// masked value. `by_key` gives the values that `before` holds with the mask by the name of a key,
/// and the values that that mask can cover.
#[track_caller]
fn check_document(
    before: &[(Vec<String>, Yaml)],
    after: &[(Vec<String>, Yaml)],
    secret: &BTreeSet<Vec<String>>,
    by_key: &ByKey,
    values: &str,
) {
    let paths = |leaves: &[(Vec<String>, Yaml)]| -> Vec<Vec<String>> {
        leaves.iter().map(|(path, _)| path.clone()).collect()
    };
    assert_eq!(
        paths(before),
        paths(after),
        "the mask changes the shape of {values:?}"
    );
    let mask = Yaml::String(MASKED.to_string());
    let merged = |path: &[String]| path.iter().any(|key| key == "<<");
    // a field is text, so it cannot name a value under a key that is not text
    let reachable = |path: &[String]| {
        let unmerged: Vec<String> = path.iter().filter(|k| *k != "<<").cloned().collect();
        (secret.contains(path) || secret.contains(&unmerged))
            && path.iter().all(|key| !key.starts_with('\0'))
    };
    let mut covered = by_key.masked.clone();
    for ((path, was), (_, now)) in before.iter().zip(after) {
        if reachable(path) || merged(path) {
            masked_texts(was, now, &mut covered);
        }
    }
    let copies = values.contains('*');
    for ((path, was), (_, now)) in before.iter().zip(after) {
        let text = scalar_text(was).filter(|t| !t.is_empty());
        match text {
            Some(t) if reachable(path) && t.contains("{{") => assert!(
                now == was || *now == mask,
                "the mask changes {path:?} of {values:?} to a text that is not the mask"
            ),
            Some(_) if reachable(path) => assert_eq!(
                *now, mask,
                "the secret at {path:?} of {values:?} stays in clear"
            ),
            _ => assert!(
                masks_only(was, now, &|t| merged(path)
                    || by_key.either.contains(t)
                    || (copies && covered.contains(t))),
                "the mask changes {path:?} of {values:?}, which is no secret"
            ),
        }
    }
}

/// Put the text of each scalar of `was` that has the mask in `now` into `out`.
fn masked_texts(was: &Yaml, now: &Yaml, out: &mut BTreeSet<String>) {
    match (was, now) {
        (Yaml::Mapping(a), Yaml::Mapping(b)) => {
            for ((_, x), (_, y)) in a.iter().zip(b) {
                masked_texts(x, y, out);
            }
        }
        (Yaml::Sequence(a), Yaml::Sequence(b)) => {
            for (x, y) in a.iter().zip(b) {
                masked_texts(x, y, out);
            }
        }
        (was, now) if now.as_str() == Some(MASKED) => out.extend(scalar_text(was)),
        _ => {}
    }
}

/// True when `now` is `was`, or `was` with the mask over scalars whose text `takes` takes.
fn masks_only(was: &Yaml, now: &Yaml, takes: &dyn Fn(&str) -> bool) -> bool {
    match (was, now) {
        (Yaml::Mapping(a), Yaml::Mapping(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|((ka, x), (kb, y))| ka == kb && masks_only(x, y, takes))
        }
        (Yaml::Sequence(a), Yaml::Sequence(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| masks_only(x, y, takes))
        }
        (was, now) => {
            was == now
                || (now.as_str() == Some(MASKED) && scalar_text(was).is_some_and(|t| takes(&t)))
        }
    }
}

/// The fields that `values` gives a schema. They are the path of about two values in three, each
/// value whose key names a password, and the fields that no document holds. A path of any
/// document of the values counts, once.
pub(crate) fn fields_of(values: &str) -> Vec<String> {
    let mut fields: Vec<String> = ODD_FIELDS.iter().map(|f| f.to_string()).collect();
    // a text that serde_yaml cannot read has no path, so it gets the odd fields alone
    let paths: BTreeSet<Vec<String>> = documents(values)
        .unwrap_or_default()
        .iter()
        .flat_map(|doc| leaves(doc).into_iter().map(|(path, _)| path))
        .collect();
    for path in paths {
        let field = path.join(".");
        let named = path
            .last()
            .is_some_and(|key| key.to_ascii_lowercase().contains("password"));
        // a fixed rule, so that a corpus file always chooses the same fields
        if named || !fingerprint(field.as_bytes()).is_multiple_of(3) {
            fields.push(field);
        }
    }
    fields
}

/// Mask the values of a draft pack at `fields`, and check the answer. Return true when the mask
/// changed the values.
pub(crate) fn mask_and_check(values: &str, fields: &[String]) -> bool {
    let Some(masked) = mask_draft(values, fields) else {
        return false;
    };
    check_draft(values, fields, &masked);
    let twice = mask_draft(&masked, fields).expect("masked values mask again");
    assert_eq!(twice, masked, "the mask of {values:?} is not idempotent");
    masked != values
}

/// Mask the text of `bytes` as the values of a draft pack. Return true when the text is UTF-8 and
/// the mask changed it.
pub(crate) fn draft(bytes: &[u8]) -> bool {
    utf8(bytes).is_some_and(|values| mask_and_check(values, &fields_of(values)))
}

#[test]
fn a_draft_pack_keeps_no_secret_in_clear_and_nothing_else_changes() {
    bolero::check!().for_each(|bytes| {
        draft(bytes);
    });
}

/// The directory that `save_dir` writes for a cluster whose group values are `values`, and the
/// documents `notifications` and `repave`.
fn save_cluster(values: &str, other: Option<Value>) -> Option<std::path::PathBuf> {
    let out = scratch().join("raw");
    let raw = RawCluster {
        cluster: json!({
            "metadata": {"uid": UID, "name": "demo"},
            "spec": {"clustersConfig": {"values": values}},
        }),
        manifests: no_manifests(),
        variables: json!([]),
        variables_unavailable: false,
        project_uid: None,
        fetched_at: None,
        notifications: other.clone(),
        repave: other,
        resolved_values: None,
        cloud_config: None,
        rbacs: None,
        namespaces: None,
        errors: ReadErrors::default(),
    };
    answer(raw.save_dir(&out, AT))?;
    Some(out)
}

/// The group values that `save_cluster` kept in `dir`.
fn saved_values(dir: &std::path::Path) -> String {
    let text = fs::read_to_string(dir.join(RawCluster::MARKER)).expect("the cluster file is there");
    let cluster: Value = serde_json::from_str(&text).expect("the cluster file is JSON");
    cluster
        .pointer("/spec/clustersConfig/values")
        .and_then(Value::as_str)
        .expect("the cluster file keeps the group values")
        .to_string()
}

/// The path of each secret that stays in clear in `doc`. It is a key that ends with `password`,
/// in capitals or not, with a scalar that has text and no `{{`. A key with a tag is its text. The
/// walk goes into a value under a key that is not text too.
fn clear_passwords(doc: &Yaml, path: &str, out: &mut Vec<String>) {
    match doc {
        Yaml::Mapping(map) => {
            for (key, value) in map {
                let name = match key {
                    Yaml::Tagged(tagged) => tagged.value.as_str(),
                    key => key.as_str(),
                };
                let at = format!("{path}/{}", name.unwrap_or("?"));
                let secret = name.is_some_and(|k| k.to_ascii_lowercase().ends_with("password"));
                match scalar_text(value) {
                    Some(t) if secret && !t.is_empty() && !t.contains("{{") && t != MASKED => {
                        out.push(at);
                    }
                    _ if !secret => clear_passwords(value, &at, out),
                    _ => {}
                }
            }
        }
        Yaml::Sequence(items) => {
            for (i, item) in items.iter().enumerate() {
                clear_passwords(item, &format!("{path}/{i}"), out);
            }
        }
        _ => {}
    }
}

/// The paths that `find` puts into its list for each document of `text`. `None` when serde_yaml
/// cannot read a document.
fn paths_in(text: &str, find: impl Fn(&Yaml, &mut Vec<String>)) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for doc in tagged_documents(text)? {
        find(&doc, &mut out);
    }
    Some(out)
}

/// Make sure that `saved` keeps no password of `values` in clear, when the parser reads `saved`.
/// The values are the values of a cluster group or of a pack. The check holds for each key, also
/// for a key that is not text. Such a key is a map or a list, such as a template with no quotes.
///
/// The message names `values` and the path of each password of `values`, and not `saved`.
#[track_caller]
fn check_group(values: &str, saved: &str) {
    let find = |doc: &Yaml, out: &mut Vec<String>| clear_passwords(doc, "", out);
    let Some(clear) = paths_in(saved, find) else {
        return;
    };
    // a text that serde_yaml cannot read has no path to name
    assert!(
        clear.is_empty(),
        "the save of {values:?} keeps a password of {:?} in clear",
        paths_in(values, find).unwrap_or_default()
    );
}

/// Save a cluster whose group values are `values`, and check the file. `other` is a JSON document
/// that the save also reads as the notifications and as the repave of the cluster. Return true
/// when the save wrote the directory.
fn save_and_check(values: &str, other: Option<Value>) -> bool {
    let Some(dir) = save_cluster(values, other) else {
        return false;
    };
    let saved = saved_values(&dir);
    check_group(values, &saved);
    // the directory reads back, and the second save is the first
    answer(RawCluster::load_dir(&dir)).expect("a directory that strata wrote loads");
    let second = save_cluster(&saved, None).expect("saved values save again");
    assert_eq!(
        saved_values(&second),
        saved,
        "the save of {values:?} is not idempotent"
    );
    true
}

/// Save a cluster whose group values are the text of `bytes`. When the text is JSON, the save reads
/// it as the other documents too. Return true when the save wrote the directory.
pub(crate) fn group(bytes: &[u8]) -> bool {
    utf8(bytes).is_some_and(|values| save_and_check(values, serde_json::from_str(values).ok()))
}

#[test]
fn a_saved_cluster_keeps_no_password_of_its_group_values_in_clear() {
    bolero::check!().for_each(|bytes| {
        group(bytes);
    });
}

/// The values of the pack in a saved directory of the profile of [`raw_profile`] with `values`.
/// The directory keeps them in the profile and in the answer of `packs/manifests`. `None` when the
/// save refused the values with a kind.
fn save_profile(values: &str) -> Option<Vec<String>> {
    let out = scratch().join("raw");
    answer(raw_profile(values, "").save_dir(&out, AT))?;
    let saved = answer(RawProfile::load_dir(&out)).expect("a directory that strata wrote loads");
    let at = |doc: &Value, pointer: &str| {
        doc.pointer(pointer)
            .and_then(Value::as_str)
            .expect("the saved directory keeps the values of the pack")
            .to_string()
    };
    Some(vec![
        at(&saved.profile, "/spec/published/packs/0/values"),
        at(&saved.manifests, "/spec/packs/0/spec/values"),
    ])
}

/// Save a profile whose one pack has the values `values`, and check each copy of the values.
/// Return true when the save wrote the directory.
fn save_profile_and_check(values: &str) -> bool {
    let Some(saved) = save_profile(values) else {
        return false;
    };
    for copy in &saved {
        check_group(values, copy);
    }
    let again = save_profile(&saved[0]).expect("saved values save again");
    assert_eq!(again, saved, "the save of {values:?} is not idempotent");
    true
}

/// Save a profile whose one pack has the text of `bytes` as its values. Return true when the save
/// wrote the directory.
pub(crate) fn pack(bytes: &[u8]) -> bool {
    utf8(bytes).is_some_and(save_profile_and_check)
}

#[test]
fn a_saved_profile_keeps_no_password_of_its_pack_values_in_clear() {
    bolero::check!().for_each(|bytes| {
        pack(bytes);
    });
}

/// The one manifest of a saved directory of the profile of [`raw_profile`].
struct SavedManifest {
    /// Its entry in the answer of `packs/manifests`, with its content and its `digest`.
    entry: Value,
    /// Its reference in the pack of the published template, with its `resourceVersion`.
    reference: Value,
}

/// The one manifest of a saved directory of the profile of [`raw_profile`] whose manifest holds
/// `content`. `None` when the save refused the content with a kind.
fn save_manifest(content: &str) -> Option<SavedManifest> {
    let out = scratch().join("raw");
    answer(raw_profile("", content).save_dir(&out, AT))?;
    let saved = answer(RawProfile::load_dir(&out)).expect("a directory that strata wrote loads");
    let at = |doc: &Value, pointer: &str| {
        doc.pointer(pointer)
            .expect("the saved directory keeps the manifest")
            .clone()
    };
    Some(SavedManifest {
        entry: at(&saved.manifests, "/spec/packs/0/spec/manifests/0"),
        reference: at(&saved.profile, "/spec/published/packs/0/manifests/0"),
    })
}

/// The text of a key or of a value with no tag.
fn text_of(node: &Yaml) -> Option<&str> {
    match node {
        Yaml::Tagged(tagged) => text_of(&tagged.value),
        node => node.as_str(),
    }
}

/// True when `node` is a map whose `kind` is `Secret`. A map also has the entries of each map under
/// its merge key `<<`, at each depth, so their `kind` counts too.
fn names_secret(node: &Yaml) -> bool {
    match node {
        Yaml::Tagged(tagged) => names_secret(&tagged.value),
        Yaml::Mapping(map) => map.iter().any(|(k, v)| match text_of(k) {
            Some("kind") => text_of(v) == Some("Secret"),
            Some("<<") => match v {
                Yaml::Sequence(maps) => maps.iter().any(names_secret),
                map => names_secret(map),
            },
            _ => false,
        }),
        _ => false,
    }
}

/// The path of each value of a Secret that stays in clear in `doc`. A Secret is a map whose `kind`
/// is `Secret`, at each depth: see [`names_secret`]. Its values are the scalars under `data` and
/// `stringData`, at each depth, of the map and of each map under its merge key. `merged` is true
/// for a map under the merge key of a Secret. A value stays in clear when it has text, no `{{`,
/// and no mask.
fn unmasked_data(doc: &Yaml, path: &str, merged: bool, under_data: bool, out: &mut Vec<String>) {
    match doc {
        Yaml::Tagged(tagged) => unmasked_data(&tagged.value, path, merged, under_data, out),
        Yaml::Mapping(map) => {
            let secret = merged || names_secret(doc);
            for (key, value) in map {
                let name = text_of(key);
                let data = under_data || (secret && matches!(name, Some("data" | "stringData")));
                let path = format!("{path}/{}", name.unwrap_or("?"));
                unmasked_data(value, &path, secret && name == Some("<<"), data, out);
            }
        }
        Yaml::Sequence(items) => {
            for (i, item) in items.iter().enumerate() {
                unmasked_data(item, &format!("{path}/{i}"), merged, under_data, out);
            }
        }
        value => {
            let clear = scalar_text(value)
                .is_some_and(|t| !t.is_empty() && !t.contains("{{") && t != MASKED);
            if under_data && clear {
                out.push(path.to_string());
            }
        }
    }
}

/// Make sure that `saved`, a saved manifest whose content was `content`, keeps no value of a
/// Secret in clear. serde_yaml reads it, and the check reads each merge key. Its digest stays only
/// with its content: in its entry, and in its reference.
///
/// The message names `content` and the path of each value of a Secret of `content`, and not the
/// saved content.
#[track_caller]
fn check_manifest(content: &str, saved: &SavedManifest) {
    let text = saved.entry["content"]
        .as_str()
        .expect("the manifest keeps its content");
    let want = if text == content { "d" } else { MASKED };
    assert_eq!(
        saved.entry["digest"], want,
        "the save of {content:?} keeps the wrong digest"
    );
    assert_eq!(
        saved.reference["resourceVersion"], want,
        "the save of {content:?} keeps the wrong digest in the reference of the template"
    );
    let find = |doc: &Yaml, out: &mut Vec<String>| unmasked_data(doc, "", false, false, out);
    let Some(clear) = paths_in(text, find) else {
        return;
    };
    // a text that serde_yaml cannot read has no path to name
    assert!(
        clear.is_empty(),
        "the save of {content:?} keeps a value of a Secret of {:?} in clear",
        paths_in(content, find).unwrap_or_default()
    );
}

/// Save a profile whose one manifest holds `content`, and check the saved manifest. Return true
/// when the save wrote the directory.
fn save_manifest_and_check(content: &str) -> bool {
    let Some(saved) = save_manifest(content) else {
        return false;
    };
    check_manifest(content, &saved);
    let text = saved.entry["content"]
        .as_str()
        .expect("the manifest keeps its content");
    let again = save_manifest(text).expect("a saved content saves again");
    assert_eq!(
        again.entry["content"], saved.entry["content"],
        "the save of {content:?} is not idempotent"
    );
    true
}

/// Save a profile whose one manifest holds the text of `bytes`. Return true when the save wrote
/// the directory.
pub(crate) fn manifest(bytes: &[u8]) -> bool {
    utf8(bytes).is_some_and(save_manifest_and_check)
}

#[test]
fn a_saved_profile_keeps_no_value_of_a_secret_of_its_manifests_in_clear() {
    bolero::check!().for_each(|bytes| {
        manifest(bytes);
    });
}

/// The panic of Wave 3. The mask sliced the values of a user at a byte that was not a `char`
/// boundary. This happened for a value that holds the text `.spectroévar` where a variable of a
/// profile has `.spectro.var`. The file in `crashes/` of the target holds the same values.
#[test]
fn a_draft_value_with_a_non_ascii_variable_name_is_masked_and_does_not_panic() {
    let values = "adminPassword: \"{{ .spectroévar.x }}\"\nsync:\n  password: s3cr3t\n";
    let fields: Vec<String> = ["adminPassword", "sync.password"]
        .map(String::from)
        .to_vec();
    let masked = mask_draft(values, &fields).expect("the draft masks");
    // the text is no variable of the profile, so it is a secret as any other text
    assert_eq!(
        masked,
        "adminPassword: '********'\nsync:\n  password: '********'\n"
    );
    // a real variable stays in clear
    let variable = "adminPassword: \"{{ .spectro.var.admin }}\"\n";
    assert_eq!(mask_draft(variable, &fields).as_deref(), Some(variable));
}
