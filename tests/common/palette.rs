//! The routes of Palette, and the documents that a test or a benchmark serves from them.
//!
//! The crate names each route in a const of its own that is not public. So this file names the
//! route again, in one place. `tests/common/mod.rs` re-exports it for the tests. The libraries
//! of `benches/` and `fuzz/`, the tests of `strata-preflight`, and the unit tests of
//! `src/api/http.rs` include it with `#[path]`. So does the test of the knurl adapter. So no second
//! list of the routes exists.
//!
//! The stand-in of `xtask/` builds the body of each error and the message of a denial with it, as
//! the tests do. It also takes from it each route that it serves and that a helper here gives. So
//! the stand-in writes no route of this file again.
//!
//! The route helpers write the route that Palette serves, on purpose. They do not call
//! `strata::api::subject_path` or another function of `strata::api` that builds a route. A test
//! that builds its routes with the code under test cannot see a change of a route. A test of a
//! shipped script or of a stand-in server needs the same route text as the script.

use serde_json::{Value, json};
use strata::closed_set::ClosedSet;
use strata::model::cloud::Cloud;
use strata::model::registry_kind::RegistryKind;

/// The uid of the fixture a, `lab-profile@1.2.0`, and of each fixture made from a. The fuzz
/// targets give it to their profile too, so that one text names the uid of a profile document.
pub const UID_A: &str = "64f0000000000000000000a1";

/// The profile listing, `GET /v1/dashboard/clusterprofiles/metadata`.
pub const PROFILE_LISTING: &str = "/v1/dashboard/clusterprofiles/metadata";

/// The profile search, `POST /v1/dashboard/clusterprofiles?limit=50`.
pub const PROFILE_SEARCH: &str = "/v1/dashboard/clusterprofiles?limit=50";

/// The cluster listing, `GET /v1/dashboard/spectroclusters/meta`.
pub const CLUSTER_LISTING: &str = "/v1/dashboard/spectroclusters/meta";

/// The project listing, `GET /v1/dashboard/projects/metadata`.
pub const PROJECT_LISTING: &str = "/v1/dashboard/projects/metadata";

/// The projects of the tenant, `/v1/projects`. The route of each project starts with it, such as
/// the route of the macros of a project that `api.sh` changes. strata never sends such a route.
pub const PROJECTS: &str = "/v1/projects";

/// The app profile listing, `GET /v1/dashboard/appProfiles/metadata`.
pub const APP_PROFILE_LISTING: &str = "/v1/dashboard/appProfiles/metadata";

/// The listing of the saved tag filters of the tenant, `GET /v1/filters/metadata?filterType=tag`.
pub const TAG_FILTER_LISTING: &str = "/v1/filters/metadata?filterType=tag";

/// The saved tag filters of the tenant, `/v1/filters/tag`. A `POST` saves a tag filter.
pub const TAG_FILTERS: &str = "/v1/filters/tag";

/// One saved tag filter, `GET /v1/filters/tag/{uid}`.
pub fn tag_filter_route(uid: &str) -> String {
    format!("{TAG_FILTERS}/{uid}")
}

/// The listing of the cluster groups of the type host cluster,
/// `GET /v1/clustergroups/hostCluster/metadata`.
pub const GROUP_LISTING: &str = "/v1/clustergroups/hostCluster/metadata";

/// The first page of the virtual clusters of the cluster group `uid`, as strata reads it.
pub fn group_members_route(uid: &str) -> String {
    format!("/v1/dashboard/clustergroups/{uid}/virtualClusters?limit=50")
}

/// The body of an error that Palette answers: its `code` and its `message`, as JSON text.
pub fn error_body(code: &str, message: &str) -> String {
    json!({"code": code, "message": message}).to_string()
}

/// The message of the refusal of a route as a whole, with HTTP 403 and the code `AccessDenied`. The
/// role does not give `permission` in `scope`, such as `filter.list` in `tenant`. Palette names the
/// permission two times: as the operation, and as the permission that the route needs.
pub fn access_denied_message(permission: &str, scope: &str) -> String {
    format!(
        "{permission} operation is not permitted, required permissions '{permission}' in the scope(s) {scope}"
    )
}

/// The `scope` of [`access_denied_message`] for a permission that a role can give in each scope,
/// such as `cluster.create` and `audit.list`.
pub const EACH_SCOPE: &str = "project or tenant or system";

/// The message of the refusal of one object, with HTTP 500 and the code `OperationForbidden`. The
/// role does not give `permission`, such as `cluster.get`. The message names the permission two
/// times.
pub fn operation_forbidden_message(permission: &str) -> String {
    format!("Operation '{permission}' is forbidden. Verify the user has '{permission}' permission")
}

/// The message of the refusal of a request in the project `project`, with HTTP 500 and the code
/// `ResourceAccessDenied`. No role of the user in the project gives the access. Palette names the
/// project by its name or by its uid.
pub fn project_denied_message(project: &str) -> String {
    format!("Project '{project}' access denied")
}

/// The message of the refusal of a request by the user `user`, with HTTP 500 and the code
/// `NoRolesAssociated`. The user has no role at all. Palette names the user by its user name.
pub fn no_roles_message(user: &str) -> String {
    format!("No roles associated to user '{user}'")
}

/// The message of the refusal of the required variable `name` with no value, with the code
/// `InvalidVariable`. Palette names the variable, and quotes no value.
pub fn required_variable_message(name: &str) -> String {
    format!(
        "spectrocluster variable is invalid due to default value can't be empty for required variable '{name}'"
    )
}

/// The answer of Palette to the cluster listing for a key whose roles in the project `lab` do not
/// give `cluster.list`. It is HTTP 500, not 403, with the code of [`Denial::Project`].
///
/// [`Denial::Project`]: strata::api::codes::Denial::Project
pub fn clusters_denied() -> String {
    error_body(
        strata::api::codes::Denial::Project.as_str(),
        &project_denied_message("lab"),
    )
}

/// The answer of Palette to [`TAG_FILTER_LISTING`] for a user with no role that gives
/// `filter.list`: HTTP 403 with the code of [`Denial::Route`].
///
/// [`Denial::Route`]: strata::api::codes::Denial::Route
pub fn filters_denied() -> String {
    error_body(
        strata::api::codes::Denial::Route.as_str(),
        &access_denied_message("filter.list", "tenant"),
    )
}

/// The answer of Palette to [`AUDIT_LOG`] for a key whose role does not give `audit.list`: HTTP
/// 403 with the code of [`Denial::Route`].
///
/// [`Denial::Route`]: strata::api::codes::Denial::Route
pub fn audits_denied() -> String {
    error_body(
        strata::api::codes::Denial::Route.as_str(),
        &access_denied_message("audit.list", EACH_SCOPE),
    )
}

/// The cluster search, `POST /v1/dashboard/spectroclusters/search?limit=50`.
pub const CLUSTER_SEARCH: &str = "/v1/dashboard/spectroclusters/search?limit=50";

/// The schema of the cluster search: the properties that a search can filter on.
pub const CLUSTER_SEARCH_SCHEMA: &str = "/v1/dashboard/spectroclusters/search/schema";

/// The edge host search, `POST /v1/dashboard/edgehosts/search?limit=50`.
pub const EDGE_HOST_SEARCH: &str = "/v1/dashboard/edgehosts/search?limit=50";

/// The app deployment listing, `POST /v1/dashboard/appDeployments?limit=50`.
pub const APP_DEPLOYMENT_LISTING: &str = "/v1/dashboard/appDeployments?limit=50";

/// The key of a POST to `route` in the in-memory Palette, for one answer to each body.
pub fn post(route: &str) -> String {
    format!("POST {route}")
}

/// The profiles of the tenant or of a project, `/v1/clusterprofiles`. A `POST` makes a profile. The
/// live scripts send it, and strata never does. The route of each profile version builds on it.
pub const PROFILES: &str = "/v1/clusterprofiles";

/// The document of the profile version `uid`, `GET /v1/clusterprofiles/{uid}`.
pub fn profile_route(uid: &str) -> String {
    format!("{PROFILES}/{uid}")
}

/// The publish of the draft of the profile version `uid`,
/// `PATCH /v1/clusterprofiles/{uid}/publish`.
/// `api.sh` of the live example sends it.
pub fn publish_route(uid: &str) -> String {
    format!("{}/publish", profile_route(uid))
}

/// The route of the check of the name `name` and the version `version` of a new profile.
pub fn validate_name_route(name: &str, version: &str) -> String {
    format!("{PROFILES}/validate/name?name={name}&version={version}")
}

/// The import validate route.
pub const IMPORT_ROUTE: &str = "/v1/clusterprofiles/import/validate";

/// The route that asks Palette if it takes the packs of a new profile.
pub const PROFILE_VALIDATE_PACKS: &str = "/v1/clusterprofiles/validate/packs";

/// The route that asks Palette if it takes the packs of an update of the profile version `uid`.
pub fn update_validate_packs_route(uid: &str) -> String {
    format!("{}/validate/packs", profile_route(uid))
}

/// The answer of a `validate/packs` route when Palette takes each pack: `packs.results` is empty.
pub fn no_pack_results() -> Value {
    json!({"packs": {"results": []}})
}

/// The template of the route of a profile version, with the text `{uid}` for the segment that varies.
/// The log of the unknown values names a read by this template, and never by a real uid.
pub const PROFILE_TEMPLATE: &str = "/v1/clusterprofiles/{uid}";

/// The pack manifests of the profile version `uid`.
pub fn manifests_route(uid: &str) -> String {
    format!("{}/packs/manifests", profile_route(uid))
}

/// The variables of the profile version `uid`.
pub fn variables_route(uid: &str) -> String {
    format!("{}/variables", profile_route(uid))
}

/// The value of each macro of the object at the route `object`, as Palette resolves it. A profile
/// version, a cluster, and a cluster group each give it under their own route.
fn resolved_values_of(object: &str) -> String {
    format!("{object}/packs/resolvedValues")
}

/// The value of each macro of the profile version `uid`, as Palette resolves it.
pub fn resolved_values_route(uid: &str) -> String {
    resolved_values_of(&profile_route(uid))
}

/// The value of each macro of the cluster `uid`, as Palette resolves it.
pub fn cluster_resolved_values_route(uid: &str) -> String {
    resolved_values_of(&cluster_route(uid))
}

/// The value of each macro of the cluster group `uid`, as Palette resolves it.
pub fn group_resolved_values_route(uid: &str) -> String {
    resolved_values_of(&group_route(uid))
}

/// The document of the cluster `uid`, `GET /v1/spectroclusters/{uid}`.
pub fn cluster_route(uid: &str) -> String {
    format!("/v1/spectroclusters/{uid}")
}

/// The create of a cluster on the cloud type `cloud`, `POST /v1/spectroclusters/{cloudType}`. The
/// path is the path of a cluster document, with the cloud type in place of the uid.
pub fn create_route(cloud: &str) -> String {
    cluster_route(cloud)
}

/// The summary of the cluster `uid`, `GET /v1/dashboard/spectroclusters/{uid}`.
pub fn cluster_summary_route(uid: &str) -> String {
    format!("/v1/dashboard/spectroclusters/{uid}")
}

/// The events of the cluster `uid`, as strata reads the first page of them.
pub fn cluster_events_route(uid: &str) -> String {
    format!("/v1/events/components/spectrocluster/{uid}?limit=50")
}

/// The notifications of the cluster `uid`: the updates that wait for it.
pub fn cluster_notifications_route(uid: &str) -> String {
    format!("/v1/notifications/spectrocluster/{uid}")
}

/// The cloud config `uid` of the cloud type `kind`, `GET /v1/cloudconfigs/{kind}/{uid}`.
pub fn cloud_config_route(kind: &str, uid: &str) -> String {
    format!("/v1/cloudconfigs/{kind}/{uid}")
}

/// The machine pool `pool` of the cloud config `uid` of the cloud type `kind`,
/// `/v1/cloudconfigs/{kind}/{uid}/machinePools/{pool}`. A `PUT` changes the pool. `tiers.sh` sends
/// it, and strata never does.
pub fn machine_pool_route(kind: &str, uid: &str, pool: &str) -> String {
    format!("{}/machinePools/{pool}", cloud_config_route(kind, uid))
}

/// The machines of the pool `pool` of the cloud config `uid` of the cloud type `kind`. `lib.sh`
/// reads them, and strata never does.
pub fn pool_machines_route(kind: &str, uid: &str, pool: &str) -> String {
    format!("{}/machines", machine_pool_route(kind, uid, pool))
}

/// The cloud account `uid` of the cloud type `kind`, `GET /v1/cloudaccounts/{kind}/{uid}`.
pub fn cloud_account_route(kind: &str, uid: &str) -> String {
    format!("/v1/cloudaccounts/{kind}/{uid}")
}

/// The pack listing, `GET /v1/packs`. Its query filters the packs and gives the page.
pub const PACKS: &str = "/v1/packs";

/// The document of the pack `uid`, `GET /v1/packs/{uid}`: its values and the schema of its values.
pub fn pack_route(uid: &str) -> String {
    format!("{PACKS}/{uid}")
}

/// The download of the profile version `uid`, `GET /v1/clusterprofiles/{uid}/spc/download`.
pub fn download_route(uid: &str) -> String {
    format!("{}/spc/download", profile_route(uid))
}

/// The body of the HTTP 429 that Palette gives to a download of a profile version. Palette gives
/// the 429 in the 10 seconds after another download of that version.
pub const DOWNLOAD_LIMIT_REFUSAL: &str = r#"{"code":"TooManyRequests","message":"Too Many Requests, only 1 request in 10 seconds is allowed"}"#;

/// The document of the cluster group `uid`, `GET /v1/clustergroups/{uid}`.
pub fn group_route(uid: &str) -> String {
    format!("/v1/clustergroups/{uid}")
}

/// The app profiles of a project, `/v1/appProfiles`. A `POST` makes an app profile. The live
/// scripts send it, and strata never does.
pub const APP_PROFILES: &str = "/v1/appProfiles";

/// The document of the app profile `uid`, `GET /v1/appProfiles/{uid}`.
pub fn app_profile_route(uid: &str) -> String {
    format!("{APP_PROFILES}/{uid}")
}

/// The tiers of the app profile `uid`, `GET /v1/appProfiles/{uid}/tiers`.
pub fn app_tiers_route(uid: &str) -> String {
    format!("{}/tiers", app_profile_route(uid))
}

/// The tier `tier` of the app profile `uid`, `GET /v1/appProfiles/{uid}/tiers/{tier}`.
pub fn app_tier_route(uid: &str, tier: &str) -> String {
    format!("{}/{tier}", app_tiers_route(uid))
}

/// The manifest `manifest` of the tier `tier` of the app profile `uid`,
/// `GET /v1/appProfiles/{uid}/tiers/{tier}/manifests/{manifest}`.
pub fn app_tier_manifest_route(uid: &str, tier: &str, manifest: &str) -> String {
    format!("{}/manifests/{manifest}", app_tier_route(uid, tier))
}

/// The app deployment `uid`, `GET /v1/appDeployments/{uid}`.
pub fn app_deployment_route(uid: &str) -> String {
    format!("/v1/appDeployments/{uid}")
}

/// The document of the edge host `uid`, `GET /v1/edgehosts/{uid}`.
pub fn edge_host_route(uid: &str) -> String {
    format!("/v1/edgehosts/{uid}")
}

/// The manifest `manifest` of the pack of the edge host `uid`,
/// `GET /v1/edgehosts/{uid}/pack/manifests/{manifest}`.
pub fn edge_host_manifest_route(uid: &str, manifest: &str) -> String {
    format!("{}/pack/manifests/{manifest}", edge_host_route(uid))
}

/// The profiles of the cluster `uid`, which a `PUT` or a `PATCH` changes.
pub fn cluster_profiles_route(uid: &str) -> String {
    format!("{}/profiles", cluster_route(uid))
}

/// The pack manifests of each profile of the cluster `uid`.
pub fn cluster_manifests_route(uid: &str) -> String {
    format!("{}/packs/manifests", cluster_profiles_route(uid))
}

/// The variables of the cluster `uid`.
pub fn cluster_variables_route(uid: &str) -> String {
    format!("{}/variables", cluster_route(uid))
}

/// The metadata of the cluster `uid`, `/v1/spectroclusters/{uid}/metadata`. A `PATCH` changes its
/// labels. The live scripts send it, and strata never does.
pub fn cluster_metadata_route(uid: &str) -> String {
    format!("{}/metadata", cluster_route(uid))
}

/// The kubeconfig of the cluster `uid`, which `api.sh get-kubeconfig` reads.
pub fn cluster_kubeconfig_route(uid: &str) -> String {
    format!("{}/assets/kubeconfig", cluster_route(uid))
}

/// The role bindings of the cluster `uid`, `GET /v1/spectroclusters/{uid}/config/rbacs`.
pub fn cluster_rbacs_route(uid: &str) -> String {
    format!("{}/config/rbacs", cluster_route(uid))
}

/// The role bindings of a cluster with all their subjects, before [`rbacs_answer`].
///
/// A binding of the system gives fred `cluster-admin`, and wilma and barney `view`. A binding that
/// is not of the system gives the group platform `view`.
pub fn system_rbacs() -> Value {
    let binding = |role: &str, kind: &str, names: &[&str]| {
        let subjects: Vec<Value> = names
            .iter()
            .map(|name| json!({"type": kind, "name": name, "namespace": ""}))
            .collect();
        json!({"type": "ClusterRoleBinding", "namespace": "",
            "role": {"kind": "ClusterRole", "name": role}, "subjects": subjects})
    };
    json!({"items": [
        {"spec": {"isSystem": true, "bindings": [
            binding("cluster-admin", "User", &["fred@example.com"]),
            binding("view", "User", &["wilma@example.com", "barney@example.com"])]}},
        {"spec": {"isSystem": false, "bindings": [binding("view", "Group", &["platform"])]}}]})
}

/// The answer of [`cluster_rbacs_route`] to the key of the user `user`, from `stored`, the role
/// bindings of the cluster with all their subjects.
///
/// `user` is the email of the user. In a binding of the system, an item with `spec.isSystem` true,
/// Palette answers only the subject that is the user of the key. It drops a binding with no such
/// subject. Each other item stays as it is. The code of Palette shows it; no live run shows it yet.
pub fn rbacs_answer(mut stored: Value, user: &str) -> Value {
    let items = stored.pointer_mut("/items").and_then(Value::as_array_mut);
    for item in items.into_iter().flatten() {
        if item.pointer("/spec/isSystem") != Some(&Value::Bool(true)) {
            continue;
        }
        let Some(bindings) = item
            .pointer_mut("/spec/bindings")
            .and_then(Value::as_array_mut)
        else {
            continue;
        };
        bindings.retain_mut(|binding| {
            let Some(subjects) = binding.get_mut("subjects").and_then(Value::as_array_mut) else {
                return false;
            };
            subjects.retain(|s| s.get("name").and_then(Value::as_str) == Some(user));
            subjects.truncate(1);
            !subjects.is_empty()
        });
    }
    stored
}

/// The namespaces of the cluster `uid`, `GET /v1/spectroclusters/{uid}/config/namespaces`.
pub fn cluster_namespaces_route(uid: &str) -> String {
    format!("{}/config/namespaces", cluster_route(uid))
}

/// The last repave of the cluster `uid`, `GET /v1/spectroclusters/{uid}/repave/status`.
pub fn cluster_repave_route(uid: &str) -> String {
    format!("{}/repave/status", cluster_route(uid))
}

/// The question whether the profiles of a body repave the cluster `uid`,
/// `POST /v1/spectroclusters/{uid}/validate/repave`.
pub fn cluster_validate_repave_route(uid: &str) -> String {
    format!("{}/validate/repave", cluster_route(uid))
}

/// The same question for the clusters of the cluster template `uid`,
/// `POST /v1/spectroclusters/clusterTemplates/{uid}/validate/repave`.
pub fn template_validate_repave_route(uid: &str) -> String {
    format!("/v1/spectroclusters/clusterTemplates/{uid}/validate/repave")
}

/// The question whether Palette takes the packs of a change of the profiles of the cluster `uid`,
/// `POST /v1/spectroclusters/{uid}/validate/packs`.
pub fn cluster_validate_packs_route(uid: &str) -> String {
    format!("{}/validate/packs", cluster_route(uid))
}

/// The question whether Palette takes the body of a create of a cluster on the cloud type `cloud`,
/// `POST /v1/spectroclusters/{cloudType}/validate`.
pub fn create_validate_route(cloud: &str) -> String {
    format!("/v1/spectroclusters/{cloud}/validate")
}

/// The validate route of a create on AWS, `POST /v1/spectroclusters/aws/validate`.
pub fn aws_validate_route() -> String {
    create_validate_route(Cloud::Aws.as_str())
}

/// The answer of the validate route of a create when Palette finds no fault in the body. It has
/// no result for a profile or for a machine pool.
pub fn no_create_results() -> Value {
    json!({"profiles": [], "machinePools": {"results": []}})
}

/// The question whether the credentials of the account in the body are valid on the cloud type
/// `cloud`, `POST /v1/clouds/{cloud}/account/validate`.
#[allow(
    dead_code,
    reason = "the unit tests of strata and the tests of strata-preflight send it, and no test of tests/ does"
)]
pub fn cloud_account_validate_route(cloud: &str) -> String {
    format!("/v1/clouds/{cloud}/account/validate")
}

/// The question whether the cloud type `cloud` takes the properties in the body, such as a region
/// and a key pair, `POST /v1/clouds/{cloud}/properties/validate`.
pub fn cloud_properties_validate_route(cloud: &str) -> String {
    format!("/v1/clouds/{cloud}/properties/validate")
}

/// The property route of AWS, `POST /v1/clouds/aws/properties/validate`.
pub fn aws_properties_route() -> String {
    cloud_properties_validate_route(Cloud::Aws.as_str())
}

/// The answer of a `validate/repave` route when the body repaves no node.
pub fn no_repave() -> Value {
    json!({"isRepaveRequired": false, "reasons": []})
}

/// The pack listing of the pack `name`, as strata asks for its first page.
pub fn pack_listing_route(name: &str) -> String {
    pack_page_route(Some(name), 0)
}

/// The page of the pack listing that starts at `offset`, with 100 packs at most. It lists the pack
/// `name`, or each pack with no name. strata asks for a page of one pack, and `api.sh` of the live
/// example asks for a page of each pack too.
pub fn pack_page_route(name: Option<&str>, offset: usize) -> String {
    let filter = name
        .map(|name| format!("filters=spec.name={name}&"))
        .unwrap_or_default();
    format!("{PACKS}?{filter}limit=100&offset={offset}")
}

/// The pack `name` in the registry `registry`, `GET /v1/packs/{name}/registries/{registry}`: its
/// tags.
pub fn pack_entity_route(name: &str, registry: &str) -> String {
    format!("{PACKS}/{name}/registries/{registry}")
}

/// The [`pack_entity_route`] of the pack `name` in the registry `registry`, with the states query:
/// the tags of its retired versions.
pub fn pack_states_route(name: &str, registry: &str) -> String {
    format!(
        "{}?states=deprecated,disabled,deleted",
        pack_entity_route(name, registry)
    )
}

/// One row of the list `tags` of the answer of [`pack_entity_route`]. It holds the tag `tag` and
/// the uid `pack` of the pack that the tag points at.
pub fn tag_row(tag: &str, pack: &str) -> Value {
    json!({"tag": tag, "packUid": pack})
}

/// The answer of [`pack_entity_route`], with one [`tag_row`] of its list `tags` for each pair of
/// `tags`. A pair holds a tag and the uid of the pack that the tag points at.
pub fn pack_entity_answer(tags: &[(&str, &str)]) -> Value {
    let rows: Vec<Value> = tags.iter().map(|(tag, pack)| tag_row(tag, pack)).collect();
    json!({ "tags": rows })
}

/// The [`pack_entity_answer`] of `tags`, for a pack of the layer `layer`. The route gives one layer
/// for all the versions of the pack.
pub fn layer_entity_answer(layer: strata::model::layer::Layer, tags: &[(&str, &str)]) -> Value {
    let mut answer = pack_entity_answer(tags);
    answer["layer"] = json!(layer.to_string());
    answer
}

/// `answer`, an answer of [`pack_entity_route`], where the row of each tag of `parents` names the
/// tags above it in its list `parentTags`.
pub fn with_parent_tags(mut answer: Value, parents: &[(&str, &[&str])]) -> Value {
    let rows = answer.get_mut("tags").and_then(Value::as_array_mut);
    for row in rows.into_iter().flatten() {
        if let Some((_, above)) = parents.iter().find(|(tag, _)| row["tag"] == *tag) {
            row["parentTags"] = json!(above);
        }
    }
    answer
}

/// The registry listing, `GET /v1/registries/metadata`.
pub const REGISTRY_LISTING: &str = "/v1/registries/metadata";

/// The registries of the kind `kind`, `/v1/registries/{kind}`. A `POST` makes a registry of the
/// kind: the live scripts send it, and strata never does. Each other route of a registry builds on
/// it.
pub fn registries_route(kind: RegistryKind) -> String {
    format!("/v1/registries/{}", kind.as_str())
}

/// The summary listing of the registries of the kind `kind`, `GET /v1/registries/{kind}/summary`.
/// It gives the sync of each registry, and the provider type of each OCI registry.
pub fn registry_summary_route(kind: RegistryKind) -> String {
    format!("{}/summary", registries_route(kind))
}

/// The Helm registry or the pack registry `uid`, of the kind `kind`, `/v1/registries/{kind}/{uid}`.
/// The route of an OCI registry also names its type: see [`oci_registry_route`]. `registry_base` of
/// `palette-curl.sh` builds these routes for the live scripts, and this file states them again for
/// the tests of the scripts.
pub fn registry_route(kind: RegistryKind, uid: &str) -> String {
    format!("{}/{uid}", registries_route(kind))
}

/// The OCI registries of the type `registry_type`, such as `ecr` or `basic`,
/// `/v1/registries/oci/{type}`. A `POST` makes an OCI registry of the type.
pub fn oci_registries_route(registry_type: &str) -> String {
    format!("{}/{registry_type}", registries_route(RegistryKind::Oci))
}

/// The OCI registry `uid` of the type `registry_type`, such as `ecr` or `basic`,
/// `/v1/registries/oci/{uid}/{type}`.
pub fn oci_registry_route(uid: &str, registry_type: &str) -> String {
    format!("{}/{registry_type}", registry_route(RegistryKind::Oci, uid))
}

/// The sync of the registry at the route `registry`, such as an [`oci_registry_route`]. A `POST`
/// starts a sync.
pub fn registry_sync_route(registry: &str) -> String {
    format!("{registry}/sync")
}

/// The status of the last sync of the registry at the route `registry`.
pub fn registry_sync_status_route(registry: &str) -> String {
    format!("{}/status", registry_sync_route(registry))
}

/// The release of Palette, `GET /v1/mgmt/app/version`. `api.sh` of the live example reads it, and
/// strata never does.
pub const PALETTE_RELEASE: &str = "/v1/mgmt/app/version";

/// The API keys of the tenant, `GET /v1/apiKeys`. The live scripts list them, and strata never
/// does.
pub const API_KEYS: &str = "/v1/apiKeys";

/// The API key `uid`, which a `DELETE` removes.
pub fn api_key_route(uid: &str) -> String {
    format!("{API_KEYS}/{uid}")
}

/// The user of the key, `GET /v1/users/info`. The header of `strata tui` reads it.
pub const USER_INFO: &str = "/v1/users/info";

/// The roles of the user `uid` in the tenant, `GET /v1/users/{uid}/roles`.
pub fn user_roles_route(uid: &str) -> String {
    format!("/v1/users/{uid}/roles")
}

/// The roles of the user `uid` in each project, `GET /v1/users/{uid}/projects`.
pub fn user_projects_route(uid: &str) -> String {
    format!("/v1/users/{uid}/projects")
}

/// The answer of Palette to [`USER_INFO`] for the user `uid` of the tenant `tenant`.
pub fn user_info_answer(uid: &str, tenant: &str) -> Value {
    json!({"userUid": uid, "tenantUid": tenant, "orgName": "acme"})
}

/// The roles of a user in one scope, as an answer of the roles of a user gives them.
#[derive(Debug, Clone, Copy)]
pub struct UserRoles<'a> {
    /// The roles of the user itself.
    pub own: &'a [&'a str],
    /// The roles of the teams of the user.
    pub teams: &'a [&'a str],
}

/// The roles of a user in one project, in the answer of [`user_projects_route`].
#[derive(Debug, Clone, Copy)]
pub struct ProjectRoles<'a> {
    /// The name of the project.
    pub name: &'a str,
    /// The uid of the project.
    pub uid: &'a str,
    /// The roles of the user in the project.
    pub roles: UserRoles<'a>,
}

/// The roles of `names`, each with its name and a uid, as an answer of the roles of a user gives
/// them.
fn role_entries(names: &[&str]) -> Vec<Value> {
    names
        .iter()
        .map(|name| json!({"name": name, "uid": format!("role-{}", name.replace(' ', "-"))}))
        .collect()
}

/// The answer of Palette to [`user_roles_route`]: the roles of the user in the tenant.
pub fn user_roles_answer(roles: UserRoles<'_>) -> Value {
    json!({"roles": role_entries(roles.own), "inheritedRoles": role_entries(roles.teams)})
}

/// The answer of Palette to [`user_projects_route`]: the roles of the user in each project of
/// `projects`.
pub fn user_projects_answer(projects: &[ProjectRoles<'_>]) -> Value {
    let entries: Vec<Value> = projects
        .iter()
        .map(|p| {
            json!({"name": p.name, "uid": p.uid, "roles": role_entries(p.roles.own),
                "inheritedRoles": role_entries(p.roles.teams)})
        })
        .collect();
    json!({"projects": entries})
}

/// The answer of Palette to [`user_projects_route`] for a key whose roles do not give `user.get`
/// in the tenant: HTTP 403 with the code of [`Denial::Route`].
///
/// [`Denial::Route`]: strata::api::codes::Denial::Route
pub fn user_projects_denied() -> String {
    error_body(
        strata::api::codes::Denial::Route.as_str(),
        &access_denied_message("user.get", "tenant or system"),
    )
}

/// The code of Palette in the answer to a key that it does not know: HTTP 401.
pub const KEY_UNKNOWN_CODE: &str = "UnAuthorizedAccess";

/// The answer of Palette to a key that it does not know: HTTP 401 with [`KEY_UNKNOWN_CODE`].
pub fn key_unknown() -> String {
    error_body(KEY_UNKNOWN_CODE, "Unauthorized Access")
}

/// The summary of the cloud accounts of a project, `GET /v1/cloudaccounts/summary`. `create_body`
/// of `lib.sh` reads it, and strata never does.
pub const CLOUD_ACCOUNT_SUMMARY: &str = "/v1/cloudaccounts/summary";

/// The forward of the console of the app `uid` of the tenant, `/v1/tenantApps/{uid}/`, such as the
/// console of the VM Orchestrator pack. `repave.sh` asks the console address, and strata never
/// does.
pub fn tenant_app_route(uid: &str) -> String {
    format!("/v1/tenantApps/{uid}/")
}

/// The audit log, `GET /v1/audits`. [`audits_route`] adds the query of one resource.
pub const AUDIT_LOG: &str = "/v1/audits";

/// The first page of the audit log of the resource `uid`, `GET /v1/audits`, as strata reads it.
///
/// `kind` gives `resourceKind`, and strata sends none for a cluster. With `since`, the log starts
/// at that time. The stand-in names the file of a log with no time, so it gives no `since`.
pub fn audits_route(
    kind: Option<strata::api::AuditKind>,
    uid: &str,
    since: Option<&str>,
) -> String {
    let kind = kind.map_or(String::new(), |kind| {
        format!("resourceKind={}&", kind.as_str())
    });
    let since = since.map_or(String::new(), |since| format!("&startTime={since}"));
    format!("{AUDIT_LOG}?{kind}resourceUid={uid}{since}&limit=100")
}

/// The audit log of the profile version `uid` from the time `since`, as `verify --who` reads it.
pub fn profile_audits_route(uid: &str, since: &str) -> String {
    audits_route(
        Some(strata::api::AuditKind::ClusterProfile),
        uid,
        Some(since),
    )
}

/// The answer of the pack listing, `GET /v1/packs`, on a page that holds each pack: the pack
/// summaries `items`, an array, and their count.
pub fn pack_listing_answer(items: Value) -> Value {
    let count = items.as_array().map_or(0, Vec::len);
    json!({"items": items, "listmeta": {"count": count}})
}

/// Serve the pack listing of the pack `name`: the [`pack_listing_answer`] of the pack summaries
/// `items`.
pub fn serve_pack_listing(
    api: strata::api::MemoryApi,
    name: &str,
    items: Value,
) -> strata::api::MemoryApi {
    api.with(pack_listing_route(name), pack_listing_answer(items))
}

/// The registry endpoints strata reads for one pack, as the examples cached them from a live
/// tenant. They are the version listing filtered by name, and the pack entity with its tags.
pub fn serve_registry_pack(
    api: strata::api::MemoryApi,
    name: &str,
    summaries: Value,
    entity: Value,
    registry: &str,
) -> strata::api::MemoryApi {
    serve_pack_listing(api, name, summaries).with(pack_entity_route(name, registry), entity)
}

/// One manifest `manifest` of the pack `pack` of the profile version `uid`, with the content of
/// each template.
pub fn manifest_route(uid: &str, pack: &str, manifest: &str) -> String {
    format!("{}/packs/{pack}/manifests/{manifest}", profile_route(uid))
}

// ---- the profile documents ---------------------------------------------------------------------

/// A template of a profile version: the cloud type, the type of the profile, and its packs.
pub fn template(cloud: &str, kind: &str, packs: Value) -> Value {
    json!({"cloudType": cloud, "type": kind, "packs": packs})
}

/// A template with no pack: the published template of a version that nobody published, or the
/// draft of a version with no draft.
pub fn no_template() -> Value {
    json!({"packs": []})
}

/// The document of the profile version `uid`, as `GET /v1/clusterprofiles/{uid}` gives it.
///
/// `published` and `draft` are its two templates. `status.isPublished` is true when the published
/// template has a pack. With `draft` None, the document has no draft template at all.
pub fn profile_document(
    uid: &str,
    name: &str,
    version: &str,
    published: Value,
    draft: Option<Value>,
) -> Value {
    let is_published = published["packs"].as_array().is_some_and(|p| !p.is_empty());
    let mut doc = json!({
        "metadata": {"name": name, "uid": uid},
        "spec": {"version": version, "published": published},
        "status": {"isPublished": is_published, "inUseClusterUids": []},
    });
    if let Some(draft) = draft {
        doc["spec"]["draft"] = draft;
    }
    doc
}

/// The entry of `spec.clusterProfileTemplates` that a cluster holds for a profile version. It has
/// the uid, the name, `profileVersion`, and the published type, cloud type, and packs of
/// `document`. `document` is a profile as [`profile_document`] builds it.
pub fn cluster_template(document: &Value) -> Value {
    let published = &document["spec"]["published"];
    json!({
        "uid": document["metadata"]["uid"], "name": document["metadata"]["name"],
        "profileVersion": document["spec"]["version"], "type": published["type"],
        "cloudType": published["cloudType"], "packs": published["packs"],
    })
}

// ---- the pack documents ------------------------------------------------------------------------

/// The registry of a pack when a fixture names none.
pub const PUBLIC_REGISTRY: &str = "reg-public";

/// The registry that the fixture `a3` takes each pack of `a` from: the same pack versions in a
/// second registry.
pub const PROD_REGISTRY: &str = "reg-prod";

/// The two registries that the key can see, as [`REGISTRY_LISTING`] lists them:
/// [`PUBLIC_REGISTRY`] and [`PROD_REGISTRY`].
pub fn two_registries() -> Value {
    json!({"items": [
        {"name": "Public Repo", "uid": PUBLIC_REGISTRY, "kind": "pack"},
        {"name": "Prod Repo", "uid": PROD_REGISTRY, "kind": "pack"},
    ]})
}

/// A pack as a fixture states it: the fields that its pack ref, its pack manifests, and its entry
/// in the pack listing share.
///
/// The tag of the pack ref is the version.
#[derive(Debug, Clone, Copy)]
pub struct PackFixture<'a> {
    name: &'a str,
    layer: &'a str,
    version: &'a str,
    pack_uid: &'a str,
    registry_uid: &'a str,
    digest: &'a str,
    values: &'a str,
}

impl<'a> PackFixture<'a> {
    /// A pack of the registry `registry_uid`.
    ///
    /// `name` is the name in the profile. `values` is YAML. An empty `digest` omits the digest
    /// from the pack ref.
    pub fn new(
        name: &'a str,
        layer: &'a str,
        version: &'a str,
        pack_uid: &'a str,
        registry_uid: &'a str,
        digest: &'a str,
        values: &'a str,
    ) -> PackFixture<'a> {
        PackFixture {
            name,
            layer,
            version,
            pack_uid,
            registry_uid,
            digest,
            values,
        }
    }

    /// A pack of the registry [`PUBLIC_REGISTRY`]: [`PackFixture::new`] with no registry.
    pub fn public(
        name: &'a str,
        layer: &'a str,
        version: &'a str,
        pack_uid: &'a str,
        digest: &'a str,
        values: &'a str,
    ) -> PackFixture<'a> {
        PackFixture::new(
            name,
            layer,
            version,
            pack_uid,
            PUBLIC_REGISTRY,
            digest,
            values,
        )
    }

    /// The pack ref on the template of a profile (`V1PackRef`). It lists each manifest of
    /// `manifests` by its name and its uid.
    pub fn pack_ref(&self, manifests: &[Value]) -> Value {
        let refs: Vec<Value> = manifests
            .iter()
            .map(|m| json!({"name": m["name"], "uid": m["uid"]}))
            .collect();
        let mut v = json!({
            "name": self.name, "layer": self.layer, "type": "spectro", "tag": self.version,
            "version": self.version, "packUid": self.pack_uid, "registryUid": self.registry_uid,
            "values": self.values, "manifests": refs, "params": {}, "presets": [],
        });
        if !self.digest.is_empty() {
            v["digest"] = json!(self.digest);
        }
        v
    }

    /// The entry of the pack in `packs/manifests` (`V1ClusterProfilePackManifests`), with the
    /// manifests `manifests`.
    pub fn pack_manifests(&self, manifests: Vec<Value>) -> Value {
        json!({
            "metadata": {"name": self.name, "uid": self.pack_uid},
            "spec": {
                "name": self.name, "layer": self.layer, "version": self.version,
                "digest": self.digest, "registryUid": self.registry_uid, "values": self.values,
                "manifests": manifests,
            },
            "status": {},
        })
    }

    /// The entry of the pack in the pack listing of [`pack_listing_route`], for the clouds
    /// `clouds`. The uid of the entry is the uid of the pack, and its type is `spectro`. An empty
    /// `clouds` omits `cloudTypes`, and an empty digest omits the digest.
    pub fn summary(&self, clouds: &[&str]) -> Value {
        let mut v = json!({
            "metadata": {"uid": self.pack_uid},
            "spec": {"name": self.name, "version": self.version, "registryUid": self.registry_uid,
                     "layer": self.layer, "type": "spectro", "values": self.values},
        });
        if !self.digest.is_empty() {
            v["spec"]["digest"] = json!(self.digest);
        }
        if !clouds.is_empty() {
            v["spec"]["cloudTypes"] = json!(clouds);
        }
        v
    }
}

/// A pack of the listing: its name, version, and registry, and the uid and the values of the pack.
pub fn listed_pack(name: &str, version: &str, registry: &str) -> Value {
    let (uid, values) = (
        format!("pk-{name}-{version}"),
        format!("values of {name}\n"),
    );
    PackFixture::new(name, "addon", version, &uid, registry, "", &values).summary(&[])
}

/// The values of the pack of virtual machines `pack`. The values hold `address` as the YAML text
/// of the address that its console forwards to, and the value `replicas` beside it.
pub fn console_pack_values(pack: &str, address: &str, replicas: u8) -> String {
    format!(
        "charts:\n  {pack}:\n    appConfig:\n      clusterInfo:\n        consoleBaseAddress: \
         {address}\n    replicas: {replicas}\n"
    )
}

/// The line of the console address in values that strata wrote, with `address` in quotes.
pub fn console_address_line(address: &str) -> String {
    format!("consoleBaseAddress: '{address}'")
}

/// The field of [`console_pack_values`] that holds the console address, as a path of keys with
/// dots. The tests pin this text of Palette on purpose, because the type of strata that holds it
/// is private.
pub fn console_address_field(pack: &str) -> String {
    format!("charts.{pack}.appConfig.clusterInfo.consoleBaseAddress")
}

/// A manifest of a pack, as `packs/manifests` lists it.
pub fn manifest(name: &str, uid: &str, digest: &str, content: &str) -> Value {
    json!({"name": name, "uid": uid, "digest": digest, "content": content})
}

/// A variable of a profile, as `variables` lists it. It is required, and neither hidden nor
/// immutable.
pub fn variable(name: &str, display: &str, default: &str, sensitive: bool) -> Value {
    json!({
        "name": name, "displayName": display, "defaultValue": default, "format": "string",
        "inputType": strata::model::input_type::InputType::Text.as_str(),
        "required": true, "hidden": false, "immutable": false,
        "isSensitive": sensitive, "options": [],
    })
}

/// True when `variable`, a variable of a profile, is sensitive and the UI asks for its value with
/// its options.
fn is_sensitive_dropdown(variable: &Value) -> bool {
    use strata::model::input_type::InputType;
    variable["isSensitive"] == true
        && variable["inputType"]
            .as_str()
            .and_then(InputType::from_text)
            == Some(InputType::Dropdown)
}

/// True when `variable`, a variable of a profile, is sensitive and is not a dropdown. Palette
/// masks its default value and the value that a cluster gives it.
pub fn is_masked_variable(variable: &Value) -> bool {
    variable["isSensitive"] == true && !is_sensitive_dropdown(variable)
}

/// The variable `stored` of a profile, as `GET /v1/clusterprofiles/{uid}/variables` serves it.
///
/// Palette writes `********` over the value of each option of a sensitive dropdown variable. It
/// also writes the mask over a default value that is not empty of a variable of
/// [`is_masked_variable`]. The code of Palette shows it; no live run shows it yet.
pub fn profile_route_variable(stored: &Value) -> Value {
    let mut served = stored.clone();
    if is_masked_variable(stored)
        && stored["defaultValue"]
            .as_str()
            .is_some_and(|d| !d.is_empty())
    {
        served["defaultValue"] = json!(strata::api::MASKED);
    }
    if is_sensitive_dropdown(stored)
        && let Some(options) = served["options"].as_array_mut()
    {
        for option in options {
            option["value"] = json!(strata::api::MASKED);
        }
    }
    served
}

/// The variable `stored` of a profile, as `GET /v1/spectroclusters/{uid}/variables` serves its
/// fields beside the value of the cluster.
///
/// The route masks the fields that [`profile_route_variable`] masks. It also writes `********`
/// over an empty default value of a variable of [`is_masked_variable`]. The code of Palette shows
/// it; no live run shows it yet.
pub fn cluster_route_variable(stored: &Value) -> Value {
    let mut served = profile_route_variable(stored);
    if is_masked_variable(stored) {
        served["defaultValue"] = json!(strata::api::MASKED);
    }
    served
}

/// Serve the three documents of the profile version `uid`: its document, its pack manifests,
/// and its variables.
pub fn serve_profile(
    api: strata::api::MemoryApi,
    uid: &str,
    document: Value,
    manifests: Value,
    variables: Value,
) -> strata::api::MemoryApi {
    api.with(profile_route(uid), document)
        .with(manifests_route(uid), manifests)
        .with(variables_route(uid), variables)
}

/// The answer of `packs/manifests` for a version with these `packs`, such as
/// [`PackFixture::pack_manifests`] builds them.
pub fn manifests_answer(packs: Vec<Value>) -> Value {
    json!({"spec": {"packs": packs}})
}

/// The answer of `packs/manifests` for a version whose packs have no manifest.
pub fn no_manifests() -> Value {
    manifests_answer(Vec::new())
}

/// The answer of `variables` for a version with no variable.
pub fn no_variables() -> Value {
    json!({"variables": []})
}
