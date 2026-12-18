//! The mask of each field of the values of a pack whose schema format is `password`.
//!
//! The schema of a pack, from `GET /v1/packs/{uid}`, can give a field of its values the format
//! `password`. Strata writes `********` over each such field in the values of each pack that a
//! record holds. So no record keeps a field of the schema with the format `password` in clear. The
//! packs are those of the two templates of a profile, and of the templates of a cluster, an edge
//! host, and a cluster group. Their answers of `packs/manifests` get the mask too.
//!
//! Palette serves the packs of a draft with no mask. Strata does not depend on the mask of Palette
//! for the other packs either: see "Secrets in the values" in `profiles.md`.

use std::collections::BTreeMap;

use serde_json::Value;

use super::packs::{self, PackForm};
use super::{PASSWORD, PROFILE_TEMPLATES, aliases, console, mask_values, readable};
use crate::api::has_draft;
use crate::closed_set::ClosedSet;
use crate::error::Result;
use crate::json::{arr, first_nonempty, opt_text, str_at};
use crate::model::pack_type::PackType;
use crate::snapshot::Template;

/// The fields of the values of each pack whose schema format is `password`, by pack uid. A field
/// is a path of keys with dots, such as `charts.app.adminPassword`.
pub(crate) type PasswordFields = BTreeMap<String, Vec<String>>;

/// True when a format of the pack schema marks a secret: one of its `${...}` parts starts with
/// `password`, as Palette finds it. `${password}` and `${password:/.{8,}/}` are
/// secrets; `${string}` is not.
pub(super) fn is_password_format(format: &str) -> bool {
    format.split("${").skip(1).any(|part| {
        let end = part.find([':', '}']).unwrap_or(part.len());
        &part[..end] == PASSWORD
    })
}

/// Each entry of `packValues` of `pack`, the answer of `GET /v1/packs/{uid}`, that names the pack
/// `uid`.
pub(crate) fn entries_of<'a>(pack: &'a Value, uid: &'a str) -> impl Iterator<Item = &'a Value> {
    arr(pack, "/packValues")
        .iter()
        // an entry of `packValues` names its pack as a pack of a template does
        .filter(move |v| str_at(v, PackForm::Template.uid_at()) == uid)
}

/// The names of the secret fields of the pack `uid`, from the answer of `GET /v1/packs/{uid}`. They
/// are each `packValues[].schema[]` of that pack whose format is a password.
pub(crate) fn password_fields(pack: &Value, uid: &str) -> Vec<String> {
    entries_of(pack, uid)
        .flat_map(|v| arr(v, "/schema"))
        .filter(|s| is_password_format(str_at(s, "/format")))
        .filter_map(|s| opt_text(s, "/name"))
        .collect()
}

/// The uids of the packs of the two templates of `profile` that can have a schema: see
/// [`schema_uids`].
pub(crate) fn profile_pack_uids(profile: &Value) -> Vec<String> {
    schema_uids(
        PROFILE_TEMPLATES
            .iter()
            .flat_map(|t| arr(profile, &format!("/spec/{t}/packs"))),
    )
}

/// The uids of the packs of the templates of `cluster` that can have a schema: see
/// [`schema_uids`]. `cluster` is the document of a cluster, an edge host, or a cluster group.
pub(crate) fn cluster_pack_uids(cluster: &Value) -> Vec<String> {
    schema_uids(
        arr(cluster, "/spec/clusterProfileTemplates")
            .iter()
            .flat_map(|t| arr(t, "/packs")),
    )
}

/// The uid of each pack of `packs` that can have a schema, sorted, each one time. A manifest pack
/// has no schema, so this list does not have it.
fn schema_uids<'a>(packs: impl Iterator<Item = &'a Value>) -> Vec<String> {
    let mut uids: Vec<String> = packs
        .filter(|pk| PackType::parse(str_at(pk, "/type")) != Some(PackType::Manifest))
        .filter_map(|pk| opt_text(pk, PackForm::Template.uid_at()))
        .collect();
    uids.sort();
    uids.dedup();
    uids
}

/// Write `********` over each field of `fields` in the values of the packs of a profile.
///
/// The values of a pack are in `spec.published.packs` and `spec.draft.packs` of `profile`, and in
/// `spec.packs` of `manifests`, the answer of `packs/manifests`. That answer holds the packs of the
/// draft when the profile has one, and else the published packs: see [`mask_packs`].
///
/// # Errors
///
/// The errors of [`mask_packs`].
pub(crate) fn mask_profile_fields(
    profile: &mut Value,
    manifests: &mut Value,
    fields: &PasswordFields,
) -> Result<()> {
    if fields.is_empty() {
        return Ok(());
    }
    let served = if has_draft(profile) {
        Template::Draft
    } else {
        Template::Published
    };
    for template in PROFILE_TEMPLATES {
        let packs = profile.pointer_mut(&format!("/spec/{template}/packs"));
        mask_packs(packs, PackForm::Template, template, fields)?;
    }
    let packs = manifests.pointer_mut("/spec/packs");
    mask_packs(packs, PackForm::Manifests, served, fields)
}

/// Write `********` over each field of `fields` in the values of the packs of a cluster, an edge
/// host, or a cluster group.
///
/// The values of a pack are in `spec.clusterProfileTemplates[].packs` of `cluster`, and in
/// `profiles[].spec.packs` of `manifests`, the pack manifests of each profile: see
/// [`mask_packs`].
///
/// # Errors
///
/// The errors of [`mask_packs`].
pub(crate) fn mask_cluster_fields(
    cluster: &mut Value,
    manifests: &mut Value,
    fields: &PasswordFields,
) -> Result<()> {
    if fields.is_empty() {
        return Ok(());
    }
    let templates = cluster
        .pointer_mut("/spec/clusterProfileTemplates")
        .and_then(Value::as_array_mut);
    for template in templates.into_iter().flatten() {
        let packs = template.pointer_mut("/packs");
        mask_packs(packs, PackForm::Template, Template::Applied, fields)?;
    }
    let profiles = manifests
        .pointer_mut("/profiles")
        .and_then(Value::as_array_mut);
    for profile in profiles.into_iter().flatten() {
        let packs = profile.pointer_mut("/spec/packs");
        mask_packs(packs, PackForm::Manifests, Template::Applied, fields)?;
    }
    Ok(())
}

/// Write `********` over each field of `fields` in the values of each pack of `packs`, a list of
/// packs in the form `form`, by pack uid. `template` names the template of the packs in an error.
///
/// Such values also get the mask of a record: see [`schema_values`]. A value that holds the mask
/// stays as it is: see [`mask_values`].
///
/// # Errors
///
/// [`Error::Serialize`](crate::Error::Serialize), which names the pack and `template`, when the
/// parser cannot read the values of a pack with a secret field. Strata then cannot make sure that
/// the values hold no secret in clear: see [`readable`]. The errors of [`schema_values`] too.
fn mask_packs(
    packs: Option<&mut Value>,
    form: PackForm,
    template: Template,
    fields: &PasswordFields,
) -> Result<()> {
    let packs = packs.and_then(Value::as_array_mut);
    for pk in packs.into_iter().flatten() {
        let name = first_nonempty(&form.names(pk));
        let Some(secret) = opt_text(pk, form.uid_at()).and_then(|uid| fields.get(&uid)) else {
            continue;
        };
        if let Some(v) = pk.pointer_mut(form.values_at())
            && let Some(text) = v.as_str().filter(|t| !t.is_empty())
        {
            let what = format!("the values of the {template} pack {name}");
            readable(text, &what)?;
            *v = Value::String(schema_values(text, secret, &name, &what)?);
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
