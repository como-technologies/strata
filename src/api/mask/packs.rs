//! The mask of the values of each pack of a profile and of a cluster, as a record and a saved
//! directory keep them.
//!
//! Palette writes `********` only over a value whose schema format is `password`. So the values of
//! a pack can hold a password in clear under a key that no schema marks. Strata writes the mask
//! over each value whose key names a password, by the rule of the mask of a cluster group: see
//! [`mask_password_keys`](super::mask_password_keys). The params of a pack get the same mask, such
//! as the properties of a tier of an app profile. It also writes the mask over the console address
//! of a pack of virtual machines: see [`console`](super::console). It writes it over each value of
//! a Secret in the content of a manifest too: see [`manifests`](super::manifests). So a record and
//! a saved directory hold no such value in clear, whatever the schema of the pack says.

use std::borrow::Cow;
use std::collections::BTreeSet;

use serde_json::Value;
use serde_yaml::Value as Yaml;

use super::aliases::mask_text_copies;
use super::binary::can_hold_binary;
use super::console::{ConsolePack, console_address};
use super::manifests::{mask_entities, mask_manifests};
use super::{
    MASKED, PASSWORD, PROFILE_TEMPLATES, documents_yaml, edit_line, mask_documents, masked_copy,
    readable, scalar_yaml, untagged_documents,
};
use crate::api::raw::RawProfile;
use crate::error::Result;
use crate::json::{first_nonempty, str_at};

/// The pointer of the uid of a pack in a template of Palette, and in an entry of `packValues` of the
/// answer of `GET /v1/packs/{uid}`.
pub(super) const PACK_UID_AT: &str = "/packUid";

/// Where a pack of a document of Palette holds its uid, its name, and its values.
#[derive(Debug, Clone, Copy)]
pub(super) enum PackForm {
    /// A pack of a template, such as `spec.published.packs[]` of a profile: `packUid`, `name`,
    /// and `values`.
    Template,
    /// An entry of the answer of `packs/manifests`: `metadata.uid`, `metadata.name` or
    /// `spec.name`, and `spec.values`.
    Manifests,
}

impl PackForm {
    /// The pointer of the uid of a pack in this form.
    pub(super) fn uid_at(self) -> &'static str {
        match self {
            PackForm::Template => PACK_UID_AT,
            PackForm::Manifests => "/metadata/uid",
        }
    }

    /// The names that `pk` can give the pack in this form.
    pub(super) fn names(self, pk: &Value) -> Vec<&str> {
        match self {
            PackForm::Template => vec![str_at(pk, "/name")],
            PackForm::Manifests => vec![str_at(pk, "/metadata/name"), str_at(pk, "/spec/name")],
        }
    }

    /// The pointer of the values of a pack in this form.
    pub(super) fn values_at(self) -> &'static str {
        match self {
            PackForm::Template => "/values",
            PackForm::Manifests => "/spec/values",
        }
    }

    /// The pointer of the params of a pack in this form, or `None` when the form has no params.
    fn params_at(self) -> Option<&'static str> {
        match self {
            PackForm::Template => Some("/params"),
            PackForm::Manifests => None,
        }
    }

    /// The pointer of the manifests of a pack in this form. A pack of a template names each
    /// manifest with no content.
    fn manifests_at(self) -> &'static str {
        match self {
            PackForm::Template => "/manifests",
            PackForm::Manifests => "/spec/manifests",
        }
    }
}

/// True when the text `values` can hold a key that the mask of a pack covers. Each pack of virtual
/// machines can hold its console address. A key that names a password holds `password` in its
/// text, in capitals or not. A key in double quotes can also write a letter with an escape, such
/// as `\x50`, so a backslash can hide such a key. The tag of binary data can hide it too: see
/// [`binary`](super::binary).
fn can_hold_secret(values: &str, console: Option<ConsolePack>) -> bool {
    console.is_some()
        || values.contains('\\')
        || values.to_ascii_lowercase().contains(PASSWORD)
        || can_hold_binary(values)
}

/// `values`, the values of the pack `name`, with `********` over each secret that strata finds
/// itself. A secret is a value whose key names a password, and the console address of `console`,
/// a pack of virtual machines.
///
/// Strata finds a secret only in values that the parser reads. When the parser cannot read values
/// that can hold a secret, strata cannot make sure that they hold no secret in clear. Then the
/// result is an error, and strata writes no record and saves no file of them. Values that cannot
/// hold a secret stay as they are: see [`can_hold_secret`].
///
/// # Errors
///
/// [`Error::Serialize`](crate::Error::Serialize), which names the pack, when the parser cannot
/// read values that can hold a secret, or when strata cannot write the masked values. A key that
/// holds a copy of a masked value gives it too: see [`aliases`](super::aliases). So do values
/// that can hold the tag of binary data: see [`binary`](super::binary).
pub(super) fn mask_pack(name: &str, console: Option<ConsolePack>, values: &str) -> Result<String> {
    let what = format!("the values of the pack {name}");
    if can_hold_secret(values, console) {
        readable(values, &what)?;
    }
    let masked = mask_documents(values, &what)?;
    let masked = masked.as_deref().unwrap_or(values);
    match console {
        // the first mask can write the values again with no alias: see `mask_text_copies`
        Some(pack) => mask_text_copies(values, &pack.mask(masked, &what)?, &what),
        None => Ok(masked.to_string()),
    }
}

/// Write the mask of [`mask_pack`] over the values of each pack of `packs`, a list of packs in the
/// form `form`. Write the mask of [`mask_password_keys`](super::mask_password_keys) over the params
/// of each pack too, such as the properties of a tier of an app profile. Write the mask of
/// [`mask_manifests`] over the manifests of each pack, with the uids of the masked manifests in
/// `masked`. True when the mask changed a value.
fn mask_packs(
    packs: Option<&mut Value>,
    form: PackForm,
    masked: &mut BTreeSet<String>,
) -> Result<bool> {
    let mut changed = false;
    let packs = packs.and_then(Value::as_array_mut);
    for pk in packs.into_iter().flatten() {
        let names = form.names(pk);
        let console = names.iter().copied().find_map(ConsolePack::from_text);
        let name = first_nonempty(&names);
        if let Some(v) = pk.pointer_mut(form.values_at())
            && let Some(text) = v.as_str()
        {
            let masked = mask_pack(&name, console, text)?;
            if masked != text {
                *v = Value::String(masked);
                changed = true;
            }
        }
        if let Some(params) = form.params_at().and_then(|at| pk.pointer_mut(at))
            && let Some(masked) = masked_copy(&*params)
        {
            *params = masked;
            changed = true;
        }
        changed |= mask_manifests(pk.pointer_mut(form.manifests_at()), &name, masked)?;
    }
    Ok(changed)
}

/// `raw` with the mask of [`mask_pack`] over the values of each pack: in each template of the
/// profile, and in the answer of `packs/manifests`. The manifests get the mask of
/// [`mask_manifests`], in that answer, in [`RawProfile::manifest_entities`], and in each template.
/// A profile with no such secret gives `raw` as it is.
///
/// Each record of a profile, of a draft, of a cluster, and of a candidate comes from such
/// documents, so it holds the mask. So does each saved directory of a profile.
///
/// # Errors
///
/// The errors of [`mask_pack`] and of [`mask_manifests`].
pub(crate) fn mask_profile(raw: &RawProfile) -> Result<Cow<'_, RawProfile>> {
    let mut out = raw.clone();
    // the manifests with content come first: a template names the masked manifests by uid
    let mut masked = BTreeSet::new();
    let mut changed = mask_packs(
        out.manifests.pointer_mut("/spec/packs"),
        PackForm::Manifests,
        &mut masked,
    )?;
    changed |= mask_entities(out.manifest_entities.as_mut(), &mut masked)?;
    for t in PROFILE_TEMPLATES {
        let packs = out.profile.pointer_mut(&format!("/spec/{t}/packs"));
        changed |= mask_packs(packs, PackForm::Template, &mut masked)?;
    }
    Ok(if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(raw)
    })
}

/// Write the mask of [`mask_pack`] over the values of each pack in the documents of a cluster, as a
/// saved directory keeps them. Write the mask of [`mask_manifests`] over each manifest too.
/// `cluster` is the answer of `GET /v1/spectroclusters/{uid}`, and `manifests` the answer of its
/// `profiles/packs/manifests`.
///
/// # Errors
///
/// The errors of [`mask_pack`] and of [`mask_manifests`].
pub(crate) fn mask_cluster(cluster: &mut Value, manifests: &mut Value) -> Result<()> {
    // the manifests with content come first: a template names the masked manifests by uid
    let mut masked = BTreeSet::new();
    let profiles = manifests
        .pointer_mut("/profiles")
        .and_then(Value::as_array_mut);
    for profile in profiles.into_iter().flatten() {
        let packs = profile.pointer_mut("/spec/packs");
        mask_packs(packs, PackForm::Manifests, &mut masked)?;
    }
    let templates = cluster
        .pointer_mut("/spec/clusterProfileTemplates")
        .and_then(Value::as_array_mut);
    for template in templates.into_iter().flatten() {
        mask_packs(
            template.pointer_mut("/packs"),
            PackForm::Template,
            &mut masked,
        )?;
    }
    Ok(())
}

/// The values that a question to Palette sends for the pack `name` of a record, in place of its
/// `values`. `None` when the values go as they are.
///
/// A mask is no value of the cluster. So a question sends the value of the cluster in place of a
/// mask where it can. `held` is the values of the pack as the cluster runs it, when it runs the
/// pack.
///
/// - When `held` with the mask of [`mask_pack`] is `values`, the question sends `held`.
/// - Else the question sends `values` with the value of `held` in place of each mask at the same
///   path: see [`held_in_place_of_masks`]. A console address that `held` does not give is empty:
///   see [`console_address`].
///
/// # Errors
///
/// [`Error::Serialize`](crate::Error::Serialize) when strata cannot write the values with the
/// values of the cluster.
pub(crate) fn question_values(
    name: &str,
    values: &str,
    held: Option<&str>,
) -> Result<Option<String>> {
    let console = ConsolePack::from_text(name);
    let Some(held) = held else {
        return match console {
            Some(pack) => console_address(pack, values, None),
            None => Ok(None),
        };
    };
    if held == values {
        return Ok(None);
    }
    // held values that strata cannot mask are no values of a record, so they are not `values`
    if mask_pack(name, console, held).is_ok_and(|masked| masked == values) {
        return Ok(Some(held.to_string()));
    }
    let restored = held_in_place_of_masks(values, held)?;
    let Some(pack) = console else {
        return Ok(restored);
    };
    let current = restored.as_deref().unwrap_or(values);
    Ok(console_address(pack, current, Some(held))?.or(restored))
}

/// `values` with the value of `held` in place of each mask at the same path. `None` when `held`
/// gives no value for a mask.
///
/// A path goes through the keys of maps and the items of lists, in the same document. `held`
/// gives a scalar that is not the mask, and the value keeps its type. Strata changes only the line
/// of each value. When it cannot change one line, for example in a list, it writes the values again
/// from the parsed YAML.
///
/// # Errors
///
/// [`Error::Serialize`](crate::Error::Serialize) when strata cannot write the values again.
fn held_in_place_of_masks(values: &str, held: &str) -> Result<Option<String>> {
    let (Some(mut docs), Some(held_docs)) = (untagged_documents(values), untagged_documents(held))
    else {
        return Ok(None);
    };
    let mut lines = Vec::new();
    let mut changed = false;
    for (doc, held_doc) in docs.iter_mut().zip(&held_docs) {
        changed |= put_held(doc, held_doc, Some(Vec::new()), &mut lines);
    }
    if !changed {
        return Ok(None);
    }
    let edited = lines
        .iter()
        .try_fold(values.to_string(), |text, (path, scalar)| {
            let path: Vec<&str> = path.iter().map(String::as_str).collect();
            edit_line(&text, &path, scalar)
        })
        .filter(|text| untagged_documents(text).is_some_and(|read| read == docs));
    match edited {
        Some(text) => Ok(Some(text)),
        None => documents_yaml(&docs, "the values of a question to Palette").map(Some),
    }
}

/// Put the value of `held` in place of each mask of `doc` at the same path. `keys` is the path of
/// `doc` through keys of text, or `None` under an item of a list or a key that is not text. Each
/// value under such a path goes into `lines`, with its YAML text, for the edit of its line. True
/// when a value changed.
fn put_held(
    doc: &mut Yaml,
    held: &Yaml,
    keys: Option<Vec<String>>,
    lines: &mut Vec<(Vec<String>, String)>,
) -> bool {
    match (doc, held) {
        (Yaml::Mapping(map), Yaml::Mapping(held_map)) => {
            let mut changed = false;
            for (k, v) in map.iter_mut() {
                if let Some(h) = held_map.get(k) {
                    let path = keys.clone().zip(k.as_str()).map(|(mut path, key)| {
                        path.push(key.to_string());
                        path
                    });
                    changed |= put_held(v, h, path, lines);
                }
            }
            changed
        }
        (Yaml::Sequence(items), Yaml::Sequence(held_items)) => {
            let mut changed = false;
            for (v, h) in items.iter_mut().zip(held_items) {
                changed |= put_held(v, h, None, lines);
            }
            changed
        }
        (slot, held) if slot.as_str() == Some(MASKED) && held.as_str() != Some(MASKED) => {
            let Some(scalar) = scalar_yaml(held) else {
                return false;
            };
            *slot = held.clone();
            if let Some(path) = keys {
                lines.push((path, scalar));
            }
            true
        }
        _ => false,
    }
}
