//! The body of `validate/repave` for a move of a cluster to another version of a profile.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{pack_value, profile_entry, profiles_body, validate_body};
use crate::json::{set_at, str_at};
use crate::model::layer::Layer;
use crate::snapshot::{AppliedProfile, Snapshot};

/// The body of `validate/repave` for a move of the cluster `doc` to `target`. It names the profile
/// that `target` replaces, with the uid of `target` in `replaceWithProfile`.
///
/// A profile that the cluster runs gets the values of the cluster for its variables. Another uid
/// gets the defaults. So [`validate_body`] can get a repave for a key from a variable, also when
/// the text of the two versions is the same. This body gives the profile that `target` replaces
/// the packs of `target` in `packValues`, with the values as the record holds them. Palette then
/// resolves the two sides with the values of the cluster. Palette does not read
/// `replaceWithProfile` on this route. The field names the move.
///
/// Palette takes a pack with another sent tag from the profile that the cluster runs. So when the
/// move changes the name or the version of a pack of the OS or Kubernetes layer, the body is
/// [`validate_body`]. Palette compares the versions first, and the version of `target` repaves.
/// The body is [`validate_body`] also for a version that the cluster runs, and for one that
/// replaces no profile.
pub(super) fn body(doc: &Value, target: &Snapshot) -> Value {
    let running = AppliedProfile::of_cluster(doc);
    let uid = target.source.uid.as_str();
    let replaced = AppliedProfile::replaced_by(&running, &target.source).filter(|r| {
        r.uid != uid && keeps_node_packs(AppliedProfile::template_packs(doc, &r.uid), target)
    });
    let Some(replaced) = replaced else {
        return validate_body(&running, target);
    };
    profiles_body(running.iter().map(|p| p.uid.as_str()), |running_uid| {
        if running_uid != replaced.uid {
            return profile_entry(running_uid, None);
        }
        let packs = target.packs.iter().map(pack_value).collect();
        let mut entry = profile_entry(running_uid, Some(packs));
        set_at(&mut entry, &["replaceWithProfile"], json!(uid));
        entry
    })
}

/// True when the OS and Kubernetes packs of `target` have the names and the versions of those
/// packs in `copy`. `copy` holds the packs of a profile that the cluster runs. Palette checks only
/// these two layers for a repave.
fn keeps_node_packs(copy: &[Value], target: &Snapshot) -> bool {
    let node = |layer: &str| matches!(Layer::parse(layer), Layer::Os | Layer::K8s);
    let ran: BTreeSet<(&str, &str)> = copy
        .iter()
        .filter(|p| node(str_at(p, "/layer")))
        .map(|p| (str_at(p, "/name"), str_at(p, "/version")))
        .collect();
    let next: BTreeSet<(&str, &str)> = target
        .packs
        .iter()
        .filter(|p| node(&p.layer))
        .map(|p| (p.name.as_str(), p.version.as_str()))
        .collect();
    ran == next
}
