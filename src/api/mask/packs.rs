//! The mask of the values of each pack of a profile and of a cluster, as a record and a saved
//! directory keep them.
//!
//! Palette writes `********` only over a value whose schema format is `password`. So the values of
//! a pack can hold a password in clear under a key that no schema marks. Strata writes the mask
//! over each value whose key names a password, by the rule of the mask of a cluster group: see
//! [`mask_password_keys`](super::mask_password_keys). It also writes the mask over the console
//! address of a pack of virtual machines: see [`console`](super::console). So a record and a saved
//! directory hold no such value in clear, whatever the schema of the pack says.

use std::borrow::Cow;

use serde_json::Value;

use super::console::{ConsolePack, console_address};
use super::{PASSWORD, mask_password_documents, readable};
use crate::api::raw::RawProfile;
use crate::error::Result;
use crate::json::{first_nonempty, str_at};
use crate::snapshot::Template;

/// Where a pack of a document of Palette holds its name and its values.
#[derive(Debug, Clone, Copy)]
enum PackForm {
    /// A pack of a template, such as `spec.published.packs[]` of a profile: `name` and `values`.
    Template,
    /// An entry of the answer of `packs/manifests`: `metadata.name` or `spec.name`, and
    /// `spec.values`.
    Manifests,
}

impl PackForm {
    /// The names that `pk` can give the pack in this form.
    fn names(self, pk: &Value) -> Vec<&str> {
        match self {
            PackForm::Template => vec![str_at(pk, "/name")],
            PackForm::Manifests => vec![str_at(pk, "/metadata/name"), str_at(pk, "/spec/name")],
        }
    }

    /// The pointer of the values of a pack in this form.
    fn values_at(self) -> &'static str {
        match self {
            PackForm::Template => "/values",
            PackForm::Manifests => "/spec/values",
        }
    }
}

/// True when the text `values` can hold a key that the mask of a pack covers. Each pack of virtual
/// machines can hold its console address. A key that names a password holds `password` in its
/// text, in capitals or not. A key in double quotes can also write a letter with an escape, such
/// as `\x50`, so a backslash can hide such a key.
fn can_hold_secret(values: &str, console: Option<ConsolePack>) -> bool {
    console.is_some() || values.contains('\\') || values.to_ascii_lowercase().contains(PASSWORD)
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
/// read values that can hold a secret, or when strata cannot write the masked values.
pub(super) fn mask_pack(name: &str, console: Option<ConsolePack>, values: &str) -> Result<String> {
    let what = format!("the values of the pack {name}");
    if can_hold_secret(values, console) {
        readable(values, &what)?;
    }
    let masked = mask_password_documents(values, &what)?;
    let masked = masked.as_deref().unwrap_or(values);
    match console {
        Some(pack) => pack.mask(masked),
        None => Ok(masked.to_string()),
    }
}

/// Write the mask of [`mask_pack`] over the values of each pack of `packs`, a list of packs in the
/// form `form`. True when the mask changed a value.
fn mask_packs(packs: Option<&mut Value>, form: PackForm) -> Result<bool> {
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
    }
    Ok(changed)
}

/// `raw` with the mask of [`mask_pack`] over the values of each pack: in each template of the
/// profile, and in the answer of `packs/manifests`. A profile with no such secret gives `raw` as
/// it is.
///
/// Each record of a profile, of a draft, of a cluster, and of a candidate comes from such
/// documents, so it holds the mask. So does each saved directory of a profile.
///
/// # Errors
///
/// The errors of [`mask_pack`].
pub(crate) fn mask_profile(raw: &RawProfile) -> Result<Cow<'_, RawProfile>> {
    let mut out = raw.clone();
    let mut changed = false;
    for t in [Template::Published, Template::Draft] {
        let packs = out.profile.pointer_mut(&format!("/spec/{t}/packs"));
        changed |= mask_packs(packs, PackForm::Template)?;
    }
    changed |= mask_packs(
        out.manifests.pointer_mut("/spec/packs"),
        PackForm::Manifests,
    )?;
    Ok(if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(raw)
    })
}

/// Write the mask of [`mask_pack`] over the values of each pack in the documents of a cluster, as a
/// saved directory keeps them. `cluster` is the answer of `GET /v1/spectroclusters/{uid}`, and
/// `manifests` the answer of its `profiles/packs/manifests`.
///
/// # Errors
///
/// The errors of [`mask_pack`].
pub(crate) fn mask_cluster(cluster: &mut Value, manifests: &mut Value) -> Result<()> {
    let templates = cluster
        .pointer_mut("/spec/clusterProfileTemplates")
        .and_then(Value::as_array_mut);
    for template in templates.into_iter().flatten() {
        mask_packs(template.pointer_mut("/packs"), PackForm::Template)?;
    }
    let profiles = manifests
        .pointer_mut("/profiles")
        .and_then(Value::as_array_mut);
    for profile in profiles.into_iter().flatten() {
        mask_packs(profile.pointer_mut("/spec/packs"), PackForm::Manifests)?;
    }
    Ok(())
}

/// The values that a question to Palette sends for the pack `name` of a record, in place of its
/// `values`. `None` when the values go as they are.
///
/// At `validate/repave`, Palette reads `********` as a value, and compares it with the value that
/// the cluster runs. So a question sends no mask of strata where it can send the value of the
/// cluster. `held` is the values of the pack as the cluster runs it, when it runs the pack.
///
/// - When `held` with the mask of [`mask_pack`] is `values`, the question sends `held`.
/// - Else the question sends `values` with the console address of `held` in place of its mask:
///   see [`console_address`]. Each other mask of strata stays, as a mask of Palette stays.
///
/// # Errors
///
/// [`Error::Serialize`](crate::Error::Serialize) when strata cannot write the values with the
/// console address.
pub(crate) fn question_values(
    name: &str,
    values: &str,
    held: Option<&str>,
) -> Result<Option<String>> {
    let console = ConsolePack::from_text(name);
    // held values that strata cannot mask are no values of a record, so they are not `values`
    if let Some(held) = held
        && held != values
        && mask_pack(name, console, held).is_ok_and(|masked| masked == values)
    {
        return Ok(Some(held.to_string()));
    }
    match console {
        Some(pack) => console_address(pack, values, held),
        None => Ok(None),
    }
}
