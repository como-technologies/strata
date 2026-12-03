//! The mask of the values of a Secret in the content of a manifest, as a record and a saved
//! directory keep it.
//!
//! Palette serves the content of a manifest as the profile holds it, with no mask. A Kubernetes
//! Secret holds its values in `data` and `stringData`. So strata writes `********` over each such
//! value, in each document of the content. It masks the values of a pack in the same way: see
//! [`packs`](super::packs). A record and a saved directory then hold no such value in clear.
//!
//! The digest of a manifest is a digest of its content. So strata also writes `********` over the
//! digest of each manifest whose content the mask changed.
//!
//! Kubernetes reads a manifest with go-yaml, which applies a merge key and an alias. So the mask
//! reads both: see [`is_secret`] and [`mask_copies`].

use std::collections::BTreeSet;

use serde_json::Value;
use serde_yaml::Value as Yaml;

use super::{
    Tree, is_secret_value, mask_field, masked_documents, masked_line, readable, serialize_error,
    split_key, untagged_documents,
};
use crate::error::Result;
use crate::json::str_at;
use crate::snapshot::Template;

/// The kind of a Kubernetes object that holds a secret.
const SECRET_KIND: &str = "Secret";

/// The fields of a Secret that hold its values: `data`, in base64, and `stringData`, as text.
pub(super) const SECRET_FIELDS: [&str; 2] = ["data", "stringData"];

/// The merge key of YAML. go-yaml puts each entry of the map under this key into the map that
/// holds the key. When a list is under the key, each map of the list gives its entries.
const MERGE_KEY: &str = "<<";

/// True when `content` can hold a Secret. Its text then holds the kind `Secret`. A scalar in double
/// quotes can also write a letter with an escape, such as `\x53`, so a backslash can hide the
/// kind.
fn can_hold_secret(content: &str) -> bool {
    content.contains(SECRET_KIND) || content.contains('\\')
}

/// The characters after which a `*` starts a node, with spaces or tabs between. They are each line
/// break of YAML, and each indicator of YAML that a node can follow.
const BEFORE_NODE: [char; 11] = [
    '\n', '\r', '\u{85}', '\u{2028}', '\u{2029}', '-', '?', ':', '[', '{', ',',
];

/// True when `text` can hold an alias, `*name`, which is a copy of the node of the anchor `&name`.
///
/// An alias starts a node. So strata reads each `*` at the start of the text, or after a character
/// of [`BEFORE_NODE`], as an alias. A byte order mark counts as a space. A scalar can hold a `*`
/// there too, so the result can be true for text with no alias.
pub(super) fn can_hold_alias(text: &str) -> bool {
    text.match_indices('*').any(|(at, _)| {
        let before = text[..at].trim_end_matches([' ', '\t', '\u{feff}']);
        before
            .chars()
            .next_back()
            .is_none_or(|c| BEFORE_NODE.contains(&c))
    })
}

/// `content`, the content of a manifest that `what` names, with `********` over each value of
/// `data` and `stringData` of each Secret.
///
/// A Secret is a map whose `kind` is `Secret`, at each depth of each document, such as an item of
/// a `List`. A value is a secret by the rule of the mask of a pack. So an empty value stays, and so
/// does a value that holds a variable or a user macro. The mask goes into a map or a list under the
/// two fields. Strata changes only the line of each value when it can: see [`mask_data_lines`].
///
/// A Secret also gets the entries of the maps of its merge key: see [`is_secret`]. When the content
/// can hold an alias, the mask also goes over each copy of a masked value: see [`mask_copies`].
///
/// Strata finds a Secret only in content that the parser reads. When the parser cannot read
/// content that can hold a Secret, strata cannot make sure that it holds no secret in clear. Then
/// the result is an error, and strata writes no record and saves no file of it. Content that cannot
/// hold a Secret stays as it is: see [`can_hold_secret`].
///
/// # Errors
///
/// [`Error::Serialize`](crate::Error::Serialize), which names the manifest, when the parser cannot
/// read content that can hold a Secret, or when strata cannot write the masked content. A key that
/// holds a copy of a masked value gives it too: see [`mask_copies`].
pub(super) fn mask_manifest(content: &str, what: &str) -> Result<String> {
    if can_hold_secret(content) {
        readable(content, what)?;
    }
    let aliases = can_hold_alias(content);
    let masked = masked_documents(
        content,
        what,
        |docs| {
            docs.iter_mut().try_for_each(|doc| {
                let mut values = Vec::new();
                mask_secrets(doc, &mut values);
                if aliases {
                    mask_copies(doc, &values, what)?;
                }
                Ok(())
            })
        },
        mask_data_lines,
    )?;
    Ok(masked.unwrap_or_else(|| content.to_string()))
}

/// Write the mask of [`mask_manifest`] over the content of each manifest of `manifests`, the
/// manifests of the pack `pack`. Write `********` over the digest of each manifest whose content
/// the mask changed, because the digest is a digest of the content.
///
/// `masked` gets the uid of each such manifest. A manifest of the pack of a template has no
/// content. It gets the mask over its digest when `masked` holds its uid. So a caller masks the
/// manifests with content first. True when the mask changed a content.
pub(super) fn mask_manifests(
    manifests: Option<&mut Value>,
    pack: &str,
    masked: &mut BTreeSet<String>,
) -> Result<bool> {
    let mut changed = false;
    let manifests = manifests.and_then(Value::as_array_mut);
    for m in manifests.into_iter().flatten() {
        let uid = str_at(m, "/uid").to_string();
        if m.get("content").is_none_or(|c| !c.is_string()) {
            if masked.contains(&uid) {
                mask_field(m, "digest");
            }
            continue;
        }
        let what = format!(
            "the documents of the manifest {} of the pack {pack}",
            str_at(m, "/name")
        );
        if mask_content(m.get_mut("content"), &what)? {
            mask_field(m, "digest");
            if !uid.is_empty() {
                masked.insert(uid);
            }
            changed = true;
        }
    }
    Ok(changed)
}

/// Write the mask of [`mask_manifests`] over the draft content and the published content of each
/// manifest of `entities`. They are the answers of the route of each manifest, by its uid.
/// `masked` gets the uid of each manifest whose content the mask changed. True when the mask
/// changed a content.
pub(super) fn mask_entities(
    entities: Option<&mut Value>,
    masked: &mut BTreeSet<String>,
) -> Result<bool> {
    let mut changed = false;
    let entities = entities.and_then(Value::as_object_mut);
    for (uid, entity) in entities.into_iter().flatten() {
        let what = format!(
            "the documents of the manifest {}",
            str_at(entity, "/metadata/name")
        );
        for t in [Template::Published, Template::Draft] {
            let Some(side) = entity.pointer_mut(&format!("/spec/{t}")) else {
                continue;
            };
            if mask_content(side.get_mut("content"), &what)? {
                mask_field(side, "digest");
                masked.insert(uid.clone());
                changed = true;
            }
        }
    }
    Ok(changed)
}

/// Write the mask of [`mask_manifest`] over `content` when it is text. True when the mask changed
/// it.
fn mask_content(content: Option<&mut Value>, what: &str) -> Result<bool> {
    let Some(v) = content else {
        return Ok(false);
    };
    let Some(text) = v.as_str() else {
        return Ok(false);
    };
    let masked = mask_manifest(text, what)?;
    if masked == text {
        return Ok(false);
    }
    *v = Value::String(masked);
    Ok(true)
}

/// True when `doc` is a map whose `kind` is `Secret`. A key with a tag is its text.
///
/// The map also gets the entries of the maps of its merge key, at each depth: see [`MERGE_KEY`].
/// When the map and a merged map both have a `kind`, the readers of YAML do not all give the same
/// one. So strata reads each `kind`, and the map is a Secret when one of them is `Secret`.
fn is_secret(doc: &Yaml) -> bool {
    let Yaml::Mapping(map) = doc else {
        return false;
    };
    map.iter().any(|(k, v)| match k.as_str() {
        Some("kind") => v.as_str() == Some(SECRET_KIND),
        Some(MERGE_KEY) => match v {
            Yaml::Sequence(maps) => maps.iter().any(is_secret),
            map => is_secret(map),
        },
        _ => false,
    })
}

/// Write `********` over each value of `data` and `stringData` of each Secret in `doc`, at each
/// depth. `values` gets each value in clear that the mask covered.
fn mask_secrets(doc: &mut Yaml, values: &mut Vec<Yaml>) {
    if is_secret(doc) {
        mask_secret(doc, values);
    } else {
        doc.each_child(&mut |_, child| mask_secrets(child, values));
    }
}

/// Write `********` over each value of `data` and `stringData` of `secret`, the map of a Secret.
/// Each map of its merge key gives the Secret its entries, so the mask goes into each one too, at
/// each depth. `values` gets each value in clear that the mask covered.
fn mask_secret(secret: &mut Yaml, values: &mut Vec<Yaml>) {
    secret.each_child(&mut |key, child| match key {
        Some(MERGE_KEY) => match child {
            Yaml::Sequence(maps) => maps.iter_mut().for_each(|map| mask_secret(map, values)),
            map => mask_secret(map, values),
        },
        Some(k) if SECRET_FIELDS.contains(&k) => mask_each_value(child, values),
        _ => mask_secrets(child, values),
    });
}

/// Write `********` over `value` when it is a secret, and else over each secret in it, at each
/// depth. `values` gets each value in clear that the mask covered.
fn mask_each_value(value: &mut Yaml, values: &mut Vec<Yaml>) {
    if is_secret_value(&*value) {
        let clear = std::mem::replace(value, Yaml::masked());
        if clear != *value {
            values.push(clear);
        }
    } else {
        value.each_child(&mut |_, child| mask_each_value(child, values));
    }
}

/// Write `********` over each scalar of `doc` that is one of `values`, the values in clear that
/// the mask of a Secret covered in `doc`.
///
/// An anchor, `&name`, gives a node a name, and an alias, `*name`, is a copy of that node. The
/// parser gives each copy as a node of its own. So a value that a Secret gets through an alias is
/// also at its anchor, and the reverse. Strata does not know if an equal value is a copy, so the
/// mask goes over each one.
///
/// # Errors
///
/// [`Error::Serialize`](crate::Error::Serialize), which names the manifest, when a key holds one of
/// `values`. Strata cannot write the mask over a key.
fn mask_copies(doc: &mut Yaml, values: &[Yaml], what: &str) -> Result<()> {
    if values.contains(doc) {
        *doc = Yaml::masked();
        return Ok(());
    }
    match doc {
        Yaml::Mapping(map) => {
            if map.keys().any(|k| holds_copy(k, values)) {
                return Err(serialize_error(format!(
                    "{what}: a key holds a copy of a value of a Secret, and strata cannot write \
                     the mask over a key"
                )));
            }
            map.values_mut()
                .try_for_each(|v| mask_copies(v, values, what))
        }
        Yaml::Sequence(items) => items
            .iter_mut()
            .try_for_each(|v| mask_copies(v, values, what)),
        _ => Ok(()),
    }
}

/// True when `node` is one of `values`, or holds one at each depth. A tag is no part of a node.
fn holds_copy(node: &Yaml, values: &[Yaml]) -> bool {
    match node {
        Yaml::Tagged(tagged) => holds_copy(&tagged.value, values),
        Yaml::Mapping(map) => map
            .iter()
            .any(|(k, v)| holds_copy(k, values) || holds_copy(v, values)),
        Yaml::Sequence(items) => items.iter().any(|v| holds_copy(v, values)),
        scalar => values.contains(scalar),
    }
}

/// `text` with `'********'` in place of each value on a line `key: value` of `data` or
/// `stringData` of a Secret. A line of the top level of the document gives its `kind`. The change
/// applies to the lines of the first indent under such a field. The caller reads the result again
/// to check it.
fn mask_data_lines(text: &str) -> String {
    let mut out = Vec::new();
    let mut document = Vec::new();
    for line in text.split('\n') {
        // a marker of a document starts the next document
        if line.starts_with("---") {
            out.extend(mask_document_lines(&document));
            document.clear();
        }
        document.push(line);
    }
    out.extend(mask_document_lines(&document));
    out.join("\n")
}

/// `lines`, the lines of one document, with the mask of [`mask_data_lines`].
fn mask_document_lines(lines: &[&str]) -> Vec<String> {
    let secret = lines.iter().any(|line| {
        top_level_key(line).is_some_and(|(key, rest)| key == "kind" && names_secret(rest))
    });
    // `None` on a line under no field of the values. Else the indent of the lines of the field,
    // which its first line gives.
    let mut values_indent: Option<Option<usize>> = None;
    lines
        .iter()
        .map(|&line| {
            let body = line.trim_start_matches(' ');
            if !secret || body.trim().is_empty() || body.starts_with('#') {
                return line.to_string();
            }
            let indent = line.len() - body.len();
            if indent == 0 {
                values_indent = top_level_key(line)
                    .filter(|(key, rest)| SECRET_FIELDS.contains(key) && opens_block(rest))
                    .map(|_| None);
                return line.to_string();
            }
            let under = match &mut values_indent {
                Some(at) => *at.get_or_insert(indent) == indent,
                None => false,
            };
            under
                .then(|| masked_line(line, |_, v| is_secret_value(v)))
                .flatten()
                .unwrap_or_else(|| line.to_string())
        })
        .collect()
}

/// The key of `line` and the text after its colon, when the line is a key of the top level of a
/// document.
fn top_level_key(line: &str) -> Option<(&str, &str)> {
    split_key(line).filter(|_| !line.starts_with([' ', '#']))
}

/// True when `rest`, the text after the colon of a key, is the scalar `Secret`.
fn names_secret(rest: &str) -> bool {
    untagged_documents(rest.trim())
        .is_some_and(|docs| matches!(docs.as_slice(), [doc] if doc.as_str() == Some(SECRET_KIND)))
}

/// True when `rest`, the text after the colon of a key, opens a block: it holds no value, or only
/// a comment.
fn opens_block(rest: &str) -> bool {
    let rest = rest.trim();
    rest.is_empty() || rest.starts_with('#')
}
