//! The tests of the pack versions that a ref picks from.

use serde_json::json;

use super::*;
use crate::api::{MemoryApi, routes};
use crate::model::layer::Layer;

/// The route of the tags of `nginx` in the registry `reg-public`.
fn tags_route() -> String {
    routes::pack_entity_route("nginx", "reg-public")
}

/// The listing entry of `nginx` at `version` in `registry`, in `state` when it is not empty.
fn entry(registry: &str, version: &str, state: &str) -> Value {
    let mut entry = json!({
        "metadata": {"uid": format!("pk-{version}")},
        "spec": {"name": "nginx", "version": version, "registryUid": registry},
    });
    if !state.is_empty() {
        entry["spec"]["annotations"] = json!({"system_state": state});
    }
    entry
}

/// An API whose registry answer holds a tag for each of `tagged`. The tag of a version points at
/// the uid of its [`entry`].
fn tags_for(tagged: &[&str]) -> MemoryApi {
    let uids: Vec<String> = tagged.iter().map(|v| format!("pk-{v}")).collect();
    let tags: Vec<(&str, &str)> = tagged
        .iter()
        .copied()
        .zip(uids.iter().map(String::as_str))
        .collect();
    MemoryApi::new().with(
        tags_route(),
        routes::layer_entity_answer(Layer::Addon, &tags),
    )
}

/// The pick of `version` of `entries` in `reg-public`.
fn pick(api: &MemoryApi, entries: &[Value], version: &str) -> Option<Picked> {
    picked_in(&Palette::new(api), entries, "nginx", "reg-public", version).unwrap()
}

/// The version that [`pick`] takes.
fn picked(api: &MemoryApi, entries: &[Value], version: &str) -> Option<String> {
    pick(api, entries, version).map(|p| p.version)
}

/// Issue #625. `pack:<name>@latest` names the highest pre-release that it skips, of the versions
/// that the registry serves. An exact version skips nothing.
#[test]
fn latest_names_the_highest_pre_release_that_it_skips_of_the_versions_that_the_registry_serves() {
    // the registry gives no tag to 1.31.0-rc.1, so it does not serve that version
    let api = tags_for(&["1.29.0", "1.30.0-rc.1"]);
    let entries = [
        entry("reg-public", "1.29.0", ""),
        entry("reg-public", "1.30.0-rc.1", ""),
        entry("reg-public", "1.31.0-rc.1", ""),
    ];
    let latest = pick(&api, &entries, LATEST).unwrap();
    assert_eq!(
        (latest.version.as_str(), latest.skipped.as_deref()),
        ("1.29.0", Some("1.30.0-rc.1"))
    );
    assert_eq!(
        latest.skip_words(),
        "; it skips 1.30.0-rc.1, a pre-release by SemVer"
    );
    assert_eq!(pick(&api, &entries, "1.29.0").unwrap().skipped, None);
}

#[test]
fn latest_is_picked_from_the_versions_that_the_registry_serves_and_an_exact_version_from_the_listing()
 {
    // the registry gives no tag to 1.30.0, as a FIPS tenant does for a version that is not FIPS
    let api = tags_for(&["1.29.0"]);
    let entries = [
        entry("reg-public", "1.30.0", ""),
        entry("reg-public", "1.29.0", ""),
    ];
    assert_eq!(picked(&api, &entries, LATEST).as_deref(), Some("1.29.0"));
    assert_eq!(picked(&api, &entries, "1.30.0").as_deref(), Some("1.30.0"));
    assert_eq!(picked(&api, &entries, "1.31.0"), None);
}

#[test]
fn latest_keeps_a_version_that_spectro_cloud_retired_and_picks_none_when_the_registry_answers_404()
{
    // the plain answer has no disabled version, and the registry answers 404 to the states query
    let entries = [
        entry("reg-public", "1.30.0", "disabled"),
        entry("reg-public", "1.29.0", ""),
    ];
    let api = tags_for(&["1.29.0"]);
    assert_eq!(picked(&api, &entries, LATEST).as_deref(), Some("1.30.0"));

    // the registry serves no version: only the retired one remains
    let api = MemoryApi::new();
    assert_eq!(picked(&api, &entries, LATEST).as_deref(), Some("1.30.0"));
    assert_eq!(picked(&api, &entries[1..], LATEST), None);
}

#[test]
fn latest_asks_no_registry_that_has_no_version_of_the_pack() {
    let api = tags_for(&["1.29.0"]);
    let entries = [entry("reg-other", "1.29.0", "")];
    assert_eq!(picked(&api, &entries, LATEST), None);
    assert_eq!(api.calls(&tags_route()), 0);
}
