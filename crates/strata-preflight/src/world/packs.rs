//! The facts about each pack of the world that strata derives. A rule reads them, and does not
//! write a rule of strata again in a program.

use serde_json::{Map, Value, json};
use strata::closed_set::ClosedSet;
use strata::json::{arr, opt_str, str_at, strings, text, value_at};
use strata::model::cloud::supports;
use strata::model::pack_state::PackState;

/// The `packFacts` of `world`: for the uid of each pack of `packs`, an object with
/// `supportsCloud`, `state`, `retired`, and `annotations`.
///
/// `supportsCloud` is true when the cloud types of the pack include the cloud type of the engine
/// (`routeCloud`). That is the rule of Palette for the create of a profile. It is `null` when the
/// world has no engine. `state` is the `system_state` of the pack, or empty text for a pack that
/// has none. `retired` is true for a state that a profile cannot pin: `disabled` and `deleted`.
///
/// `annotations` is the object of the annotations of the pack, or an empty object. Palette reads
/// the engine of a Kubernetes pack and the image of an OS pack there.
pub(super) fn pack_facts(world: &Value) -> Value {
    let route_cloud = opt_str(world, "/routeCloud");
    let facts: Map<String, Value> = value_at(world, "/packs")
        .as_object()
        .into_iter()
        .flatten()
        .map(|(uid, pack)| {
            let annotations = annotations_of(pack, uid);
            let state = text(&annotations, "/system_state");
            let retired = PackState::parse(&state).is_some_and(PackState::is_retired);
            let supported = route_cloud.map(|cloud| supports(&strings(pack, "/cloudTypes"), cloud));
            (
                uid.clone(),
                json!({"supportsCloud": supported, "state": state, "retired": retired,
                    "annotations": annotations}),
            )
        })
        .collect();
    Value::Object(facts)
}

/// The annotations of the pack `uid` in its document: the object `annotations` of the entry of
/// `packValues` that holds the uid, or an empty object.
fn annotations_of(pack: &Value, uid: &str) -> Value {
    arr(pack, "/packValues")
        .iter()
        .find(|entry| str_at(entry, "/packUid") == uid)
        .map(|entry| value_at(entry, "/annotations"))
        .filter(|annotations| annotations.is_object())
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()))
}
