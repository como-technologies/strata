//! The mask of a secret in the values of a pack or of a cluster group, and in an answer.
//!
//! Palette writes `********` over each pack value whose schema format is `password` when it
//! serves the published packs of a profile. It serves the draft packs with no mask. Strata writes
//! the same mask over the draft, so that a record and a saved answer hold no clear secret. Strata
//! also writes the mask over each password in the values of a cluster group that a record or a
//! saved answer keeps. It writes the same mask over each password in the values of each pack: see
//! [`packs`]. It also writes it over the console address of a pack of virtual machines: see
//! [`console`]. It writes it over each value of a Secret in the content of a manifest too: see
//! [`manifests`]. When a YAML text can hold an alias, each mask also covers each copy of a masked
//! value: see [`aliases`]. Each mask that reads keys refuses a text that can hold the tag of
//! binary data: see [`binary`].
//!
//! The body of an error of an answer holds no copy of the API key: see [`mask_secret`].

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use serde_yaml::Value as Yaml;

use crate::api::has_draft;
use crate::closed_set::ClosedSet;
use crate::content::canon::{Canon, canon_yaml, yaml_documents};
use crate::error::{Error, Result};
use crate::json::{arr, opt_text, str_at};
use crate::model::pack_type::PackType;
use crate::snapshot::{Template, macro_names};

mod aliases;
mod binary;
pub(crate) mod console;
pub(crate) mod manifests;
pub(crate) mod packs;

/// The text that Palette writes over a secret, such as the value of a sensitive variable.
pub const MASKED: &str = "********";

/// The end of a key that names a password, in small letters, as in `adminPassword`. It is also the
/// name of the schema format of a secret, `${password}`.
pub(crate) const PASSWORD: &str = "password";

/// The two templates of a profile document. Each one holds packs with values and manifests.
const PROFILE_TEMPLATES: [Template; 2] = [Template::Published, Template::Draft];

/// The merge key of YAML. go-yaml puts each entry of the map under this key into the map that
/// holds the key. When a list is under the key, each map of the list gives its entries.
const MERGE_KEY: &str = "<<";

/// The line breaks of go-yaml: a line feed, a carriage return, and the Unicode breaks NEL, LS, and
/// PS. [`binary`] and [`aliases`] read a text with them, as go-yaml reads it.
const LINE_BREAKS: [char; 5] = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];

/// The byte order mark. go-yaml skips it at the start of a line, so a mask reads it as a blank.
const BOM: char = '\u{feff}';

/// The length of a long secret, in characters. A shorter secret can be a part of a word.
const LONG_SECRET: usize = 16;

/// `text` with [`MASKED`] in place of each copy of `secret`, such as the API key in the body of an
/// answer.
///
/// A secret of [`LONG_SECRET`] characters or more is no part of a word. So each copy gets the
/// mask, also when a letter or a digit touches it, as after the escape `\n` or the URL code
/// `%3D`. A shorter secret gets the mask over each whole copy only: no letter or digit touches it
/// on either side. So a short key such as `k` masks `'k'`, and not the `k` of `Pack`. An empty
/// `secret` changes nothing.
pub(crate) fn mask_secret(text: &str, secret: &str) -> String {
    let Some(first) = secret.chars().next() else {
        return text.to_string();
    };
    if secret.chars().count() >= LONG_SECRET {
        return text.replace(secret, MASKED);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // the last character of `text` before `rest`
    let mut before: Option<char> = None;
    while let Some(at) = rest.find(secret) {
        let (head, copy) = rest.split_at(at);
        let prev = head.chars().next_back().or(before);
        let next = copy[secret.len()..].chars().next();
        out.push_str(head);
        if prev.is_some_and(char::is_alphanumeric) || next.is_some_and(char::is_alphanumeric) {
            // a part of a longer word: keep its first character, and look again after it
            out.push(first);
            before = Some(first);
            rest = &copy[first.len_utf8()..];
        } else {
            out.push_str(MASKED);
            before = secret.chars().next_back();
            rest = &copy[secret.len()..];
        }
    }
    out.push_str(rest);
    out
}

/// True when a format of the pack schema marks a secret: one of its `${...}` parts starts with
/// `password`, as Palette finds it. `${password}` and `${password:/.{8,}/}` are
/// secrets; `${string}` is not.
pub(super) fn is_password_format(format: &str) -> bool {
    format.split("${").skip(1).any(|part| {
        let end = part.find([':', '}']).unwrap_or(part.len());
        &part[..end] == PASSWORD
    })
}

/// Put the mask over `field` of `object`, when the field holds a value. A null or empty value
/// stays as it is, so a saved directory still says that it held none.
pub(crate) fn mask_field(object: &mut Value, field: &str) {
    if let Some(v) = object
        .get_mut(field)
        .filter(|v| !v.is_null() && v.as_str() != Some(""))
    {
        *v = Value::String(MASKED.to_string());
    }
}

/// The names of the secret fields of the pack `uid`, from the answer of `GET /v1/packs/{uid}`:
/// each `packValues[].schema[]` of that pack whose format is a password.
pub(super) fn password_fields(pack: &Value, uid: &str) -> Vec<String> {
    arr(pack, "/packValues")
        .iter()
        .filter(|v| str_at(v, "/packUid") == uid)
        .flat_map(|v| arr(v, "/schema"))
        .filter(|s| is_password_format(str_at(s, "/format")))
        .filter_map(|s| opt_text(s, "/name"))
        .collect()
}

/// The uids of the packs of the two templates of `profile` that can have a schema, sorted, each
/// one time. A manifest pack has no schema, so this list does not have it.
pub(super) fn schema_pack_uids(profile: &Value) -> Vec<String> {
    let mut uids: Vec<String> = PROFILE_TEMPLATES
        .iter()
        .flat_map(|t| arr(profile, &format!("/spec/{t}/packs")))
        .filter(|pk| PackType::parse(str_at(pk, "/type")) != Some(PackType::Manifest))
        .filter_map(|pk| opt_text(pk, "/packUid"))
        .collect();
    uids.sort();
    uids.dedup();
    uids
}

/// Write `********` over each secret field of the packs of a profile, by the schema of each pack.
/// `secrets` gives the secret fields of each pack, by pack uid.
///
/// The values of a pack are in `spec.published.packs` and `spec.draft.packs` of `profile`, and in
/// `spec.packs` of `manifests`, the answer of `packs/manifests`. That answer holds the packs of the
/// draft when the profile has one, and else the published packs. Such values also get the mask of
/// a record: see [`schema_values`].
///
/// Palette writes the same mask over the published packs, but strata does not depend on it: see
/// "Secrets in the values" in `profiles.md`. A value that holds the mask stays as it is.
///
/// Strata finds a secret field only in values that the parser reads. When the parser cannot read
/// the values of a pack with a secret field, strata cannot make sure that they hold no secret in
/// clear. Then the result is an error: see [`readable`].
pub(super) fn mask_schema_packs(
    profile: &mut Value,
    manifests: &mut Value,
    secrets: &BTreeMap<String, Vec<String>>,
) -> Result<()> {
    if secrets.is_empty() {
        return Ok(());
    }
    let served = if has_draft(profile) {
        Template::Draft
    } else {
        Template::Published
    };
    let mask_at = |v: &mut Value, fields: &[String], template: Template, name: &str| {
        if let Some(text) = v.as_str().filter(|t| !t.is_empty()) {
            let what = format!("the values of the {template} pack {name}");
            readable(text, &what)?;
            *v = Value::String(schema_values(text, fields, name, &what)?);
        }
        Ok::<(), Error>(())
    };
    for template in PROFILE_TEMPLATES {
        let packs = profile
            .pointer_mut(&format!("/spec/{template}/packs"))
            .and_then(Value::as_array_mut);
        for pk in packs.into_iter().flatten() {
            let name = str_at(pk, "/name").to_string();
            if let Some(fields) = opt_text(pk, "/packUid").and_then(|u| secrets.get(&u))
                && let Some(v) = pk.get_mut("values")
            {
                mask_at(v, fields, template, &name)?;
            }
        }
    }
    let packs = manifests
        .pointer_mut("/spec/packs")
        .and_then(Value::as_array_mut);
    for pk in packs.into_iter().flatten() {
        let name = str_at(pk, "/metadata/name").to_string();
        if let Some(fields) = opt_text(pk, "/metadata/uid").and_then(|u| secrets.get(&u))
            && let Some(v) = pk.pointer_mut("/spec/values")
        {
            mask_at(v, fields, served, &name)?;
        }
    }
    Ok(())
}

/// `values`, the values of the pack `name`, with `********` over each field of `fields`. They also
/// get the mask of a record: see [`packs::mask_pack`].
///
/// The mask of the fields can write the values again from the parsed YAML, with no alias. Then the
/// mask of a record cannot find the copies of its values. So this read writes the mask of a record
/// too. It then finds each copy of a masked value in `values`, as Palette gives them: see
/// [`aliases::mask_text_copies`]. A record later finds no value that it must mask. `what` names the
/// values in the error.
fn schema_values(values: &str, fields: &[String], name: &str, what: &str) -> Result<String> {
    let masked = mask_values(values, fields, what)?;
    let masked = packs::mask_pack(name, console::ConsolePack::from_text(name), &masked)?;
    aliases::mask_text_copies(values, &masked, what)
}

/// An error when the parser cannot read `values`, which `what` names: then strata cannot find
/// each secret in them.
///
/// Such a text can hold a secret in clear, for example under two equal keys, or after a line that
/// does not parse. Strata cannot read a masked text again to make sure of the mask either. So a
/// mask that needs to read such values gives this error, and strata writes no record and saves no
/// file of them.
///
/// # Errors
///
/// [`Error::Serialize`] with the first error of the parser, when the parser cannot read `values`.
fn readable(values: &str, what: &str) -> Result<()> {
    match yaml_documents(values).find_map(std::result::Result::err) {
        Some(e) => Err(serialize_error(format!(
            "{what}: the parser cannot read them, so strata cannot find each secret in them: {e}"
        ))),
        None => Ok(()),
    }
}

/// `values` with `********` over each field of `fields`, as Palette masks a published pack. A
/// field is a path of keys with dots, such as `charts.app.adminPassword`. Palette does not mask a
/// field that the values do not have, an empty value, a map or a list, or a value that holds a
/// variable, `{{.spectro.var.NAME}}`. Strata does the same. Values that are not YAML stay as they
/// are, as in Palette. A value that holds the mask stays as it is too, so the text of the values
/// that Palette masks does not change.
///
/// Strata writes the mask as [`put_values`] writes a value. `what` names the values in the error.
pub(super) fn mask_values(values: &str, fields: &[String], what: &str) -> Result<String> {
    let takes = |v: &Yaml| holds_secret(v) && v.as_str() != Some(MASKED);
    put_values(values, fields, MASKED, takes, what)
}

/// `values` with the text `value` at each field of `fields` whose value `takes` accepts. A field
/// is a path of keys with dots, such as `charts.app.adminPassword`. Values that are not YAML stay
/// as they are, and so do values with no such field.
///
/// Strata reads the values as the canonical form reads them: see [`untagged_documents`]. So the
/// record of the values gets the value at each field that its canonical form holds. Each document
/// of the values gets it. A key with a tag is its text: see [`each_at`]. So when two keys of a map
/// differ only in a tag, the value of each key gets it. A merge key gives a map the entries of the
/// maps under it, so a field can be in such a map too.
///
/// When `value` is the mask and the values can hold an alias, the mask also goes over each copy of
/// a masked value: see [`aliases`]. A key that holds such a copy gives an error.
///
/// Strata changes only the line of each field, so the rest of the text stays. When it cannot
/// change one line alone, for example for a block scalar, it writes the values again from the
/// parsed YAML, with no comments. When that write fails, the result is an error, and never values
/// with no text. `what` names the values in the error.
fn put_values(
    values: &str,
    fields: &[String],
    value: &str,
    takes: impl Fn(&Yaml) -> bool,
    what: &str,
) -> Result<String> {
    let Some(mut docs) = untagged_documents(values) else {
        return Ok(values.to_string());
    };
    let before = (value == MASKED && aliases::can_hold_alias(values)).then(|| docs.clone());
    let mut text = Some(values.to_string());
    let mut changed = false;
    for field in fields {
        let field = field.replace('\\', "");
        let path: Vec<&str> = field.split('.').collect();
        let mut put = false;
        for doc in &mut docs {
            let mut slots = Vec::new();
            each_at(doc, &path, &mut slots);
            for slot in slots.into_iter().filter(|slot| takes(slot)) {
                *slot = Yaml::String(value.to_string());
                put = true;
            }
        }
        if !put {
            continue;
        }
        changed = true;
        text = text
            .and_then(|t| edit_line(&t, &path, &single_quoted(value)))
            .filter(|t| untagged_documents(t).is_some_and(|read| read == docs));
    }
    if let Some(before) = before.filter(|_| changed) {
        for (clear, doc) in before.iter().zip(&mut docs) {
            aliases::mask_copies(clear, doc, what)?;
        }
        text = text.filter(|t| untagged_documents(t).is_some_and(|read| read == docs));
    }
    match (changed, text) {
        (false, _) => Ok(values.to_string()),
        (true, Some(t)) => Ok(t),
        (true, None) => documents_yaml(&docs, what),
    }
}

/// The text of the scalar at `field` of `values`, or `None` when the values are not YAML or hold
/// no scalar there. `field` is a path of keys with dots, as for [`put_values`]. Strata reads the
/// values as [`put_values`] reads them, and gives the first scalar at the field.
fn field_text(values: &str, field: &str) -> Option<String> {
    let mut docs = untagged_documents(values)?;
    let path: Vec<&str> = field.split('.').collect();
    docs.iter_mut().find_map(|doc| {
        let mut slots = Vec::new();
        each_at(doc, &path, &mut slots);
        slots
            .into_iter()
            .find_map(|slot| slot.scalar_text().map(Cow::into_owned))
    })
}

/// `docs`, the documents of a text, as YAML text: each document in turn, with `---` between two
/// documents. `what` names the documents in the error.
fn documents_yaml(docs: &[Yaml], what: &str) -> Result<String> {
    let texts = docs
        .iter()
        .map(|doc| to_yaml(doc, what))
        .collect::<Result<Vec<_>>>()?;
    Ok(texts.join("---\n"))
}

/// `value` as YAML text. `what` names the value in the error.
fn to_yaml(value: &impl serde::Serialize, what: &str) -> Result<String> {
    serde_yaml::to_string(value).map_err(|e| serialize_error(format!("{what}: {e}")))
}

/// The error [`Error::Serialize`] with the text `message`: strata cannot write a document.
fn serialize_error(message: String) -> Error {
    Error::Serialize(<serde_json::Error as serde::ser::Error>::custom(message))
}

/// Put each value at `path` in `doc` into `out`, through maps only. A key with a tag is its text,
/// as for [`Tree::each_child`]. So two keys of a map that differ only in a tag give two values.
/// Each map under a merge key gives its entries to the map that holds the key: see [`MERGE_KEY`].
fn each_at<'a>(doc: &'a mut Yaml, path: &[&str], out: &mut Vec<&'a mut Yaml>) {
    let Some((key, rest)) = path.split_first() else {
        out.push(doc);
        return;
    };
    if let Yaml::Mapping(map) = doc {
        for (k, v) in map.iter_mut() {
            // `as_str` reads a key through its tag
            match k.as_str() {
                Some(k) if k == *key => each_at(v, rest, out),
                Some(MERGE_KEY) => match v {
                    Yaml::Sequence(maps) => maps.iter_mut().for_each(|m| each_at(m, path, out)),
                    map => each_at(map, path, out),
                },
                _ => {}
            }
        }
    }
}

/// The text of a scalar of a document: a string, a number, or a boolean. A map, a list, and a
/// null have none, so a mask never covers them.
pub(crate) trait ScalarText {
    fn scalar_text(&self) -> Option<Cow<'_, str>>;
}

impl ScalarText for Yaml {
    fn scalar_text(&self) -> Option<Cow<'_, str>> {
        match self {
            Yaml::String(s) => Some(Cow::Borrowed(s)),
            Yaml::Number(n) => Some(Cow::Owned(n.to_string())),
            Yaml::Bool(b) => Some(Cow::Owned(b.to_string())),
            _ => None,
        }
    }
}

impl ScalarText for Value {
    fn scalar_text(&self) -> Option<Cow<'_, str>> {
        match self {
            Value::String(s) => Some(Cow::Borrowed(s)),
            Value::Number(n) => Some(Cow::Owned(n.to_string())),
            Value::Bool(b) => Some(Cow::Owned(b.to_string())),
            _ => None,
        }
    }
}

/// True when the mask covers this value: a scalar with text, and no variable in it. Palette
/// masks such a value of a pack, and strata such a value of a cluster group.
fn holds_secret(v: &impl ScalarText) -> bool {
    v.scalar_text()
        .is_some_and(|text| !text.is_empty() && !holds_variable(&text))
}

/// True when the mask of a cluster group covers `value` under `key`. The key names a secret when
/// it ends with `password`, in capitals or not: `password` or `adminPassword`. The value is a
/// secret by the rule of [`is_secret_value`].
fn is_group_secret(key: &str, value: &impl ScalarText) -> bool {
    key.to_ascii_lowercase().ends_with(PASSWORD) && is_secret_value(value)
}

/// True when a mask of strata covers `value` at the place of a secret: a scalar that
/// [`holds_secret`] covers, and that holds no user macro.
///
/// A user macro, `{{.spectro.macro.NAME}}`, names a value that Palette gives when it applies the
/// profile. The name is no secret, so it keeps its text. In the values of a pack,
/// `snapshot --macros` keeps the digest of its value: see [`macro_names`]. Palette resolves no
/// macro in the values of a cluster group, so a record of a group shows only the name.
fn is_secret_value(value: &impl ScalarText) -> bool {
    holds_secret(value)
        && value
            .scalar_text()
            .is_some_and(|text| macro_names(&text).is_empty())
}

/// A document that the mask of a cluster group walks. The two types are `serde_json::Value` for
/// the canonical values of a record, and `serde_yaml::Value` for the parsed values of a saved
/// document.
pub(crate) trait Tree: ScalarText + Sized {
    /// Call `visit` with the key and the value of each entry of a map, and with no key and each
    /// item of a list. A key that is not text gives no key. A key of text with a tag gives its
    /// text.
    fn each_child(&mut self, visit: &mut impl FnMut(Option<&str>, &mut Self));

    /// The value that the mask writes over a secret.
    fn masked() -> Self;

    /// True when `takes` takes the text of a key of this map, or of a scalar in such a key at each
    /// depth. A node that is no map gives false.
    fn any_key(&self, takes: &impl Fn(&str) -> bool) -> bool;
}

impl Tree for Value {
    fn each_child(&mut self, visit: &mut impl FnMut(Option<&str>, &mut Self)) {
        match self {
            Value::Object(map) => map.iter_mut().for_each(|(k, v)| visit(Some(k), v)),
            Value::Array(items) => items.iter_mut().for_each(|v| visit(None, v)),
            _ => {}
        }
    }

    fn masked() -> Self {
        Value::String(MASKED.to_string())
    }

    fn any_key(&self, takes: &impl Fn(&str) -> bool) -> bool {
        matches!(self, Value::Object(map) if map.keys().any(|k| takes(k)))
    }
}

impl Tree for Yaml {
    fn each_child(&mut self, visit: &mut impl FnMut(Option<&str>, &mut Self)) {
        match self {
            Yaml::Mapping(map) => map.iter_mut().for_each(|(k, v)| visit(k.as_str(), v)),
            Yaml::Sequence(items) => items.iter_mut().for_each(|v| visit(None, v)),
            _ => {}
        }
    }

    fn masked() -> Self {
        Yaml::String(MASKED.to_string())
    }

    fn any_key(&self, takes: &impl Fn(&str) -> bool) -> bool {
        matches!(self, Yaml::Mapping(map) if map.keys().any(|k| any_text(k, takes)))
    }
}

/// True when `takes` takes the text of a scalar of `node`, at each depth. A tag is no part of a
/// node.
fn any_text(node: &Yaml, takes: &impl Fn(&str) -> bool) -> bool {
    match node {
        Yaml::Tagged(tagged) => any_text(&tagged.value, takes),
        Yaml::Mapping(map) => map
            .iter()
            .any(|(k, v)| any_text(k, takes) || any_text(v, takes)),
        Yaml::Sequence(items) => items.iter().any(|v| any_text(v, takes)),
        scalar => scalar.scalar_text().is_some_and(|t| takes(&t)),
    }
}

/// Write `********` over each secret in `values`, the values of a cluster group, at each depth.
/// Palette serves the values of a group with no mask, and the values have no schema. So a secret
/// is a value whose key names a password. As for a pack, strata does not mask an empty value, a
/// map, a list, or a value that holds a variable. A value under a key that is not text can hold a
/// secret too, so the walk goes into it.
pub(crate) fn mask_password_keys<T: Tree>(values: &mut T) {
    values.each_child(&mut |key, child| {
        if key.is_some_and(|k| is_group_secret(k, &*child)) {
            *child = T::masked();
        } else {
            mask_password_keys(child);
        }
    });
}

/// A copy of `values` with the mask over each secret, or `None` when no secret is there.
fn masked_copy<T: Tree + Clone + PartialEq>(values: &T) -> Option<T> {
    let mut masked = values.clone();
    mask_password_keys(&mut masked);
    (masked != *values).then_some(masked)
}

/// The values of a cluster group, as an error of their mask names them.
const GROUP_VALUES: &str = "the values of a cluster group";

/// Write the mask of [`mask_password_keys`] over `values`, the canonical form of `text`, the YAML
/// text of the values of a cluster group. When `text` can hold an alias, the mask also goes over
/// each copy of a masked value: see [`aliases`].
///
/// # Errors
///
/// [`Error::Serialize`] when a key holds a copy of a masked value, or when `text` can hold the tag
/// of binary data: see [`binary`].
pub(crate) fn mask_group_canon(values: &mut Value, text: &str) -> Result<()> {
    binary::no_binary_tag(text, GROUP_VALUES)?;
    let before = aliases::can_hold_alias(text).then(|| values.clone());
    mask_password_keys(values);
    match before {
        Some(before) => aliases::mask_copies(&before, values, GROUP_VALUES),
        None => Ok(()),
    }
}

/// `values`, the YAML text of the values of a cluster group, with `********` over each password,
/// as a record keeps them.
///
/// The rule of a password is the rule of [`mask_password_keys`]. When strata masks a value, it
/// writes the values again with no comments, from their canonical form. It does this so that a
/// record of the saved document is the record of the fetch. Values with no password stay as they
/// are. Values that are not YAML also stay as they are: strata cannot find a key in them. A record
/// of such values holds only their hash, and a saved directory holds none: see
/// [`saved_group_values`].
///
/// Some YAML has no canonical form: it has a key that is a map or a list. Two examples are an
/// explicit `? key` and a template with no quotes, `{{ .spectro.var.x }}`. Such values keep their
/// keys as they are, and strata writes them again from the parsed YAML.
pub(crate) fn mask_group_values(values: &str) -> Result<String> {
    let masked = match canon_yaml(values) {
        Canon::Parsed(parsed) => {
            let mut masked = parsed.clone();
            mask_group_canon(&mut masked, values)?;
            (masked != parsed)
                .then(|| to_yaml(&masked, "the masked values of a cluster group"))
                .transpose()?
        }
        Canon::Unparseable(_) => mask_documents(
            values,
            "the masked values of a cluster group, which have a key that is not text",
        )?,
    };
    Ok(masked.unwrap_or_else(|| values.to_string()))
}

/// `values`, the YAML text of the values of a cluster group, as a saved directory keeps them: with
/// the mask of [`mask_group_values`]. `file` is the saved file that holds them.
///
/// Strata saves no values that the parser cannot read: see [`readable`]. A record of such values
/// holds no values, and `valuesHash` covers their text: see
/// [`crate::snapshot::policy::group_fields`].
///
/// # Errors
///
/// [`Error::Serialize`], which names `file`, when the parser cannot read `values`, or when
/// [`mask_group_values`] cannot write the masked values. Values that can hold the tag of binary
/// data give it too: see [`binary`].
pub(crate) fn saved_group_values(values: &str, file: &Path) -> Result<String> {
    let what = format!("{}: the values of the cluster group", file.display());
    readable(values, &what)?;
    binary::no_binary_tag(values, &what)?;
    mask_group_values(values)
}

/// `values` with the mask of [`mask_password_keys`] over each password, when the parser reads
/// `values` as YAML. `None` when the parser cannot read them, or when no password is there.
///
/// Strata changes only the line of each password, so that the rest of the text stays: a comment,
/// and a key that is a map. When the edited text does not read as the masked documents, for
/// example for a block scalar, it writes the documents again, with no comments. A parser cannot
/// write a key that is a map: then the result is an error, and never values with a password in
/// clear. `what` names the values in the error.
fn mask_documents(values: &str, what: &str) -> Result<Option<String>> {
    masked_documents(
        values,
        what,
        |docs| docs.iter_mut().for_each(mask_password_keys),
        mask_lines,
    )
}

/// `text` with the mask that `mask` writes over its documents, when the parser reads `text` as
/// YAML. `None` when the parser cannot read it, or when `mask` changes no document.
///
/// When `text` can hold an alias, the mask also goes over each copy of a masked value: see
/// [`aliases`]. A key that holds such a copy gives an error. So does a text that the parser reads
/// and that can hold the tag of binary data: see [`binary`].
///
/// Strata first takes the text that `edit` gives, which changes only the line of each secret. When
/// that text does not read as the masked documents, it writes the documents again, with no
/// comments. A parser cannot write a key that is a map: then the result is an error, and never a
/// text with a secret in clear. `what` names the text in the error.
fn masked_documents(
    text: &str,
    what: &str,
    mask: impl FnOnce(&mut [Yaml]),
    edit: impl FnOnce(&str) -> String,
) -> Result<Option<String>> {
    let Some(docs) = untagged_documents(text) else {
        return Ok(None);
    };
    binary::no_binary_tag(text, what)?;
    let mut masked = docs.clone();
    mask(&mut masked);
    if aliases::can_hold_alias(text) {
        for (before, doc) in docs.iter().zip(&mut masked) {
            aliases::mask_copies(before, doc, what)?;
        }
    }
    if masked == docs {
        return Ok(None);
    }
    let edited = edit(text);
    if untagged_documents(&edited).is_some_and(|read| read == masked) {
        return Ok(Some(edited));
    }
    documents_yaml(&masked, what).map(Some)
}

/// The documents of `text` with no tag, or `None` when the parser cannot read the text.
///
/// It is the first read of the canonical form: see [`yaml_documents`]. So it reads each text
/// that the canonical form reads, such as an integer of 65 to 128 bits.
fn untagged_documents(text: &str) -> Option<Vec<Yaml>> {
    yaml_documents(text)
        .map(|doc| doc.map(untagged))
        .collect::<std::result::Result<_, _>>()
        .ok()
}

/// `doc` with each tag removed: a tagged value is its value, as the canonical form reads it. So
/// `!!str adminPassword: pw` has a password.
///
/// Two keys of a map can differ only in a tag, such as `!custom password` and `password`. Then
/// each key of that map keeps its tag, so that the map keeps each entry and the check of the mask
/// sees each value. [`Tree::each_child`] reads such a key as its text.
fn untagged(doc: Yaml) -> Yaml {
    match doc {
        Yaml::Tagged(tagged) => untagged(tagged.value),
        Yaml::Sequence(items) => Yaml::Sequence(items.into_iter().map(untagged).collect()),
        Yaml::Mapping(map) => {
            let keys: serde_yaml::Mapping = map
                .keys()
                .map(|k| (untagged(k.clone()), Yaml::Null))
                .collect();
            let keep_tags = keys.len() < map.len();
            Yaml::Mapping(
                map.into_iter()
                    .map(|(k, v)| (if keep_tags { k } else { untagged(k) }, untagged(v)))
                    .collect(),
            )
        }
        other => other,
    }
}

/// True when `text` holds a variable of a profile, `{{ .spectro.var.NAME }}`.
pub(crate) fn holds_variable(text: &str) -> bool {
    text.split("{{").skip(1).any(|part| {
        part.split_once("}}")
            .is_some_and(|(inner, _)| inner.trim_start().starts_with(".spectro.var."))
    })
}

/// `text` with the value of the key at `path` changed to `scalar` on its line. `scalar` is the
/// YAML text of the value, such as [`single_quoted`] gives. `None` when that key is not on a line
/// of its own in block style.
fn edit_line(text: &str, path: &[&str], scalar: &str) -> Option<String> {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let mut level = 0;
    // the indent of the key that holds the current level, and of the keys of that level
    let mut parent: Option<usize> = None;
    let mut child: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        let body = line.trim_start_matches(' ');
        if body.trim().is_empty() || body.starts_with('#') || body.starts_with("---") {
            continue;
        }
        let indent = line.len() - body.len();
        if parent.is_some_and(|p| indent <= p) {
            return None;
        }
        if indent != *child.get_or_insert(indent) {
            continue;
        }
        let Some((key, rest)) = split_key(body) else {
            continue;
        };
        if key != path[level] {
            continue;
        }
        if level + 1 < path.len() {
            level += 1;
            parent = Some(indent);
            child = None;
            continue;
        }
        if rest.trim().is_empty() {
            return None;
        }
        let end = if line.ends_with('\r') { "\r" } else { "" };
        let raw_key = &body[..body.len() - rest.len() - 1];
        lines[i] = format!("{}{raw_key}: {scalar}{end}", &line[..indent]);
        return Some(lines.join("\n"));
    }
    None
}

/// `text` as a YAML scalar in single quotes, with each quote twice.
fn single_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The YAML text of a scalar of a document, with its type: a string in single quotes, a number,
/// or a boolean. `None` for a map, a list, and a null.
fn scalar_yaml(node: &Yaml) -> Option<String> {
    match node {
        Yaml::String(s) => Some(single_quoted(s)),
        Yaml::Number(n) => Some(n.to_string()),
        Yaml::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The key of a `key: value` line, with no quotes, and the text after its colon.
fn split_key(body: &str) -> Option<(&str, &str)> {
    if body.starts_with("- ") || body == "-" {
        return None;
    }
    let (key, rest) = match body.chars().next()? {
        q @ ('"' | '\'') => {
            let close = body[1..].find(q)? + 1;
            let rest = body[close + 1..].strip_prefix(':')?;
            (&body[1..close], rest)
        }
        _ => {
            let colon = body
                .match_indices(':')
                .map(|(i, _)| i)
                .find(|&i| body[i + 1..].is_empty() || body[i + 1..].starts_with([' ', '\r']))?;
            (body[..colon].trim_end(), &body[colon + 1..])
        }
    };
    (rest.is_empty() || rest.starts_with([' ', '\r'])).then_some((key, rest))
}

/// `text` with `'********'` in place of the value on each line `key: value`. The change applies
/// to a line whose key names a password and whose value is a scalar that the mask covers. A line
/// can be an item of a list, `- key: value`. The text can hold a line that is no key, such as a
/// line of a block scalar. The caller reads the result again to check it.
fn mask_lines(text: &str) -> String {
    text.split('\n')
        .map(|line| masked_line(line, is_group_secret).unwrap_or_else(|| line.to_string()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `line` with the mask over its value, or `None` when `secret` does not take the key and the
/// value of the line.
fn masked_line(line: &str, secret: impl Fn(&str, &Yaml) -> bool) -> Option<String> {
    let mut body = line.trim_start_matches(' ');
    while let Some(item) = body.strip_prefix("- ") {
        body = item.trim_start_matches(' ');
    }
    let (key, rest) = split_key(body)?;
    // the value is one document: a text with no document, or with more, is no scalar
    let [value] = <[Yaml; 1]>::try_from(untagged_documents(rest.trim())?).ok()?;
    if !secret(key, &value) {
        return None;
    }
    let end = if line.ends_with('\r') { "\r" } else { "" };
    let raw_key = &body[..body.len() - rest.len() - 1];
    let indent = &line[..line.len() - body.len()];
    Some(format!("{indent}{raw_key}: '{MASKED}'{end}"))
}

#[cfg(test)]
mod tests;
