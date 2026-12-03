//! The routes of Palette that the tenant serves, as the stand-in names their files.

use std::sync::LazyLock;

use serde_json::{Value, json};
use strata::model::registry_kind::RegistryKind;

use crate::common_palette;

// The routes of Palette, as the server names their files: the path, and the query after an `@`.
// A route that two helpers write has one const or one fn here, and the server reads the same
// one. A route that `tests/common/palette.rs` names comes from that file, through `file_route` or
// `file_path`. So the tests and the stand-in write each such route one time.

/// The route `route` of [`crate::common_palette`], as the stand-in names its file: with no first
/// `/`, and with an `@` in place of the `?` of the query.
pub(super) fn file_route(route: &str) -> String {
    let route = route.trim_start_matches('/');
    match route.split_once('?') {
        Some((path, query)) => format!("{path}@{query}"),
        None => route.to_string(),
    }
}

/// The path of the route `route` of [`crate::common_palette`], as the server matches it: with no
/// first `/` and no query. A const of the stand-in takes its path with it.
const fn file_path(route: &'static str) -> &'static str {
    let bytes = route.as_bytes();
    let mut end = 0;
    while end < bytes.len() && bytes[end] != b'?' {
        end += 1;
    }
    let (path, _) = route.split_at(end);
    match path.as_bytes() {
        [b'/', ..] => path.split_at(1).1,
        _ => panic!("a route of common_palette starts with a /"),
    }
}

/// The projects that the key can see, `GET /v1/dashboard/projects/metadata`.
pub const PROJECT_LISTING: &str = file_path(common_palette::PROJECT_LISTING);
/// The profile search, `POST /v1/dashboard/clusterprofiles`.
///
/// The server keeps the items of the scope that the body names.
pub const PROFILE_SEARCH_PATH: &str = file_path(common_palette::PROFILE_SEARCH);
/// The app deployment listing of a project, `POST /v1/dashboard/appDeployments`. The items of a
/// page are in `appDeployments`.
pub(super) const APP_DEPLOYMENT_LISTING: &str = file_path(common_palette::APP_DEPLOYMENT_LISTING);
/// The cluster search, `POST /v1/dashboard/spectroclusters/search`.
///
/// The server keeps the clusters that the body selects.
pub const CLUSTER_SEARCH_PATH: &str = file_path(common_palette::CLUSTER_SEARCH);
/// The most entries in one page of the audit log, as Palette serves it. The stand-in models
/// Palette, not the code that it tests. So it keeps its own copy of the value, and does not take it
/// from strata. A test holds the literal.
const AUDIT_PAGE: u32 = 100;
/// The audit log, `GET /v1/audits`.
///
/// The server answers an empty log for a resource with no file.
pub const AUDITS: &str = "v1/audits";
/// The profile documents of a scope, `v1/clusterprofiles/{uid}`.
pub(super) const PROFILES: &str = "v1/clusterprofiles";
/// The cluster documents of a project, `v1/spectroclusters/{uid}`.
pub(super) const CLUSTERS: &str = "v1/spectroclusters";
/// The cluster group documents of a project, `v1/clustergroups/{uid}`.
pub(super) const GROUPS: &str = "v1/clustergroups";
/// The edge host documents of a project, `v1/edgehosts/{uid}`.
pub(super) const EDGE_HOSTS: &str = "v1/edgehosts";
/// The pack registries of a scope, `GET /v1/registries/metadata`.
pub(crate) const REGISTRY_LISTING: &str = file_path(common_palette::REGISTRY_LISTING);
/// The cluster listing, `GET /v1/dashboard/spectroclusters/meta`.
pub(crate) const CLUSTER_LISTING: &str = file_path(common_palette::CLUSTER_LISTING);

/// The saved tag filters of the tenant, `GET /v1/filters/metadata?filterType=tag`, as a file.
///
/// The file has a query, so no const can name it. A test keeps the file in a list of documents for
/// the whole run, so the function gives a `&'static str`.
pub(crate) fn tag_filter_listing() -> &'static str {
    static FILE: LazyLock<String> =
        LazyLock::new(|| file_route(common_palette::TAG_FILTER_LISTING));
    &FILE
}

/// The last sync of each registry of the kind `kind`, `GET /v1/registries/{kind}/summary`.
pub(crate) fn registry_summary_route(kind: RegistryKind) -> String {
    file_route(&common_palette::registry_summary_route(kind))
}

/// The file of a listing or a search that strata reads by pages: `path` with the page of
/// strata.
///
/// One page holds every item of the stand-in.
pub(super) fn paged(path: &str) -> String {
    format!("{path}@limit=50")
}

/// The document of the profile version `uid`, `GET /v1/clusterprofiles/{uid}`.
pub(crate) fn profile_route(uid: &str) -> String {
    file_route(&common_palette::profile_route(uid))
}

/// The manifests of the profile version `uid`, `GET /v1/clusterprofiles/{uid}/packs/manifests`.
pub(crate) fn manifests_route(uid: &str) -> String {
    file_route(&common_palette::manifests_route(uid))
}

/// The variables of the profile version `uid`, `GET /v1/clusterprofiles/{uid}/variables`.
pub(crate) fn variables_route(uid: &str) -> String {
    file_route(&common_palette::variables_route(uid))
}

/// One manifest of the pack `pack` of the profile version `uid`,
/// `GET /v1/clusterprofiles/{uid}/packs/{pack}/manifests/{manifest}`.
pub(super) fn manifest_route(uid: &str, pack: &str, manifest: &str) -> String {
    file_route(&common_palette::manifest_route(uid, pack, manifest))
}

/// The document of the cluster `uid`, `GET /v1/spectroclusters/{uid}`.
pub(super) fn cluster_route(uid: &str) -> String {
    file_route(&common_palette::cluster_route(uid))
}

/// The validate route of a create for the cloud type `cloud`,
/// `POST /v1/spectroclusters/{cloudType}/validate`.
pub fn cluster_validate_route(cloud: &str) -> String {
    file_route(&common_palette::create_validate_route(cloud))
}

/// The property route of the cloud type `cloud`, `POST /v1/clouds/{cloud}/properties/validate`.
pub(crate) fn properties_validate_route(cloud: &str) -> String {
    file_route(&common_palette::cloud_properties_validate_route(cloud))
}

/// The cloud type of the validate route of a create, `v1/spectroclusters/{cloudType}/validate`.
/// `None` for any other path.
pub fn validated_cloud(path: &str) -> Option<&str> {
    segment_between(path, CLUSTERS, "validate")
}

/// The one segment of `path` between `parent` and `last`, as the uid of
/// `v1/spectroclusters/{uid}/config/rbacs`. `None` for a path of another form, and for a segment
/// that is empty or holds a `/`.
fn segment_between<'a>(path: &'a str, parent: &str, last: &str) -> Option<&'a str> {
    let segment = path
        .strip_prefix(parent)?
        .strip_prefix('/')?
        .strip_suffix(last)?
        .strip_suffix('/')?;
    (!segment.is_empty() && !segment.contains('/')).then_some(segment)
}

/// The variables of the cluster `uid`, `GET /v1/spectroclusters/{uid}/variables`.
pub(super) fn cluster_variables_route(uid: &str) -> String {
    file_route(&common_palette::cluster_variables_route(uid))
}

/// The pack manifests of each profile of the cluster `uid`,
/// `GET /v1/spectroclusters/{uid}/profiles/packs/manifests`.
pub(super) fn cluster_manifests_route(uid: &str) -> String {
    file_route(&common_palette::cluster_manifests_route(uid))
}

/// The last part of the route of the role bindings of a cluster.
const RBACS: &str = "config/rbacs";

/// The role bindings of the cluster `uid`, `GET /v1/spectroclusters/{uid}/config/rbacs`. The
/// server reads the route with [`is_rbacs_route`].
pub fn rbacs_route(uid: &str) -> String {
    file_route(&common_palette::cluster_rbacs_route(uid))
}

/// True when `path` is the route of the role bindings of a cluster,
/// `v1/spectroclusters/{uid}/config/rbacs`.
pub fn is_rbacs_route(path: &str) -> bool {
    segment_between(path, CLUSTERS, RBACS).is_some()
}

/// The namespaces of the cluster `uid`, `GET /v1/spectroclusters/{uid}/config/namespaces`.
pub(super) fn namespaces_route(uid: &str) -> String {
    file_route(&common_palette::cluster_namespaces_route(uid))
}

/// The repave check of the cluster `uid`, `POST /v1/spectroclusters/{uid}/validate/repave`.
pub(super) fn repave_route(uid: &str) -> String {
    file_route(&common_palette::cluster_validate_repave_route(uid))
}

/// The notifications of the cluster `uid`, `GET /v1/notifications/spectrocluster/{uid}`.
pub(super) fn notifications_route(uid: &str) -> String {
    file_route(&common_palette::cluster_notifications_route(uid))
}

/// The document of the cluster group `uid`, `GET /v1/clustergroups/{uid}`.
pub(crate) fn group_route(uid: &str) -> String {
    file_route(&common_palette::group_route(uid))
}

/// The virtual clusters of the cluster group `uid`, as the server names the file of
/// `GET /v1/dashboard/clustergroups/{uid}/virtualClusters`.
pub(super) fn virtual_clusters_file(uid: &str) -> String {
    paged(&format!("v1/dashboard/clustergroups/{uid}/virtualClusters"))
}

/// The document of the app profile `uid`, `GET /v1/appProfiles/{uid}`.
pub(crate) fn app_profile_route(uid: &str) -> String {
    file_route(&common_palette::app_profile_route(uid))
}

/// The tiers of the app profile `uid`, `GET /v1/appProfiles/{uid}/tiers`.
pub(crate) fn app_tiers_route(uid: &str) -> String {
    file_route(&common_palette::app_tiers_route(uid))
}

/// The manifest `manifest` of the tier `tier` of the app profile `uid`,
/// `GET /v1/appProfiles/{uid}/tiers/{tier}/manifests/{manifest}`.
pub(crate) fn app_tier_manifest_route(uid: &str, tier: &str, manifest: &str) -> String {
    format!("{}/{tier}/manifests/{manifest}", app_tiers_route(uid))
}

/// The macros of the project `project`, `GET /v1/projects/{project}/macros`.
pub(super) fn macros_route(project: &str) -> String {
    format!("v1/projects/{project}/macros")
}
/// The last segment of the export route of a profile version.
pub(super) const EXPORT: &str = "export";

/// The value of each macro of the object at `route`, `GET {route}/packs/resolvedValues`.
pub(super) fn resolved_values_file(route: &str) -> String {
    format!("{route}/packs/resolvedValues")
}

/// The segments of the download route of a profile version after its uid,
/// `GET /v1/clusterprofiles/{uid}/spc/download`.
const DOWNLOAD: &str = "spc/download";

/// The download of the profile version `uid`, `GET /v1/clusterprofiles/{uid}/spc/download`. The
/// tests ask the server for it. The server reads the route with [`downloaded_profile`].
#[cfg(test)]
pub(crate) fn download_route(uid: &str) -> String {
    file_route(&common_palette::download_route(uid))
}

/// The profile route of the download route `path`, `v1/clusterprofiles/{uid}/spc/download`:
/// `v1/clusterprofiles/{uid}`. `None` for any other path.
pub fn downloaded_profile(path: &str) -> Option<&str> {
    profile_under(path, DOWNLOAD)
}

/// The profile route of `path`, the route `v1/clusterprofiles/{uid}/{last}` of one profile:
/// `v1/clusterprofiles/{uid}`. `None` for any other path.
fn profile_under<'a>(path: &'a str, last: &str) -> Option<&'a str> {
    segment_between(path, PROFILES, last)?;
    path.strip_suffix(last)?.strip_suffix('/')
}

/// The file of the export of the profile version `uid` as JSON,
/// `GET /v1/clusterprofiles/{uid}/export?format=json`.
pub(super) fn export_file(uid: &str) -> String {
    format!("{}/{EXPORT}@format=json", profile_route(uid))
}

/// The profile route of the export route `path`, `v1/clusterprofiles/{uid}/export`:
/// `v1/clusterprofiles/{uid}`. `None` for any other path.
pub fn exported_profile(path: &str) -> Option<&str> {
    profile_under(path, EXPORT)
}

/// The versions of the pack `name` in each registry, as the server names the file of
/// `GET /v1/packs?filters=spec.name={name}&limit=100&offset=0`: the first page of the listing.
pub(crate) fn pack_listing(name: &str) -> String {
    file_route(&common_palette::pack_listing_route(name))
}

/// The pack `name` in the registry `registry`, `GET /v1/packs/{name}/registries/{registry}`.
pub(super) fn pack_entity_route(name: &str, registry: &str) -> String {
    file_route(&common_palette::pack_entity_route(name, registry))
}

/// The tags of the retired versions of the pack `name` in the registry `registry`, as the server
/// names the file of [`pack_entity_route`] with `?states=deprecated,disabled,deleted`.
pub(super) fn pack_states_file(name: &str, registry: &str) -> String {
    file_route(&common_palette::pack_states_route(name, registry))
}

/// The audit log of the resource `uid` of the kind `kind`, as the server names the file of
/// `GET /v1/audits?resourceKind={kind}&resourceUid={uid}&limit=100`.
///
/// The server omits the time from the query.
pub(super) fn audit_log_file(kind: &str, uid: &str) -> String {
    format!("{AUDITS}@resourceKind={kind}&resourceUid={uid}&limit={AUDIT_PAGE}")
}

/// The audit log of a resource with no entry. Palette answers it for such a resource, and not 404.
pub fn empty_audit_log() -> Value {
    json!({"items": [], "listmeta": {"continue": "", "limit": AUDIT_PAGE}})
}

/// The uid of the cloud config of the cluster `uid`: the uid of the cluster with a `c` at the end.
pub(super) fn cloud_config_uid(uid: &str) -> String {
    format!("{uid}c")
}

/// The cloud config of the cluster `uid` for the cloud type `kind`.
///
/// Palette serves the cloud config of each cloud type at its own path. The stand-in gives the
/// config the uid of the cluster with a `c` at the end.
pub(super) fn cloud_config_route(kind: &str, uid: &str) -> String {
    file_route(&common_palette::cloud_config_route(
        kind,
        &cloud_config_uid(uid),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A const of a search or a listing that strata reads by pages holds only the path of its
    /// route. With the page of the stand-in, it names the file of the route that the tests serve.
    #[test]
    fn the_path_of_a_paged_route_with_the_page_of_the_stand_in_is_the_file_of_its_route() {
        for (path, route) in [
            (PROFILE_SEARCH_PATH, common_palette::PROFILE_SEARCH),
            (CLUSTER_SEARCH_PATH, common_palette::CLUSTER_SEARCH),
            (
                APP_DEPLOYMENT_LISTING,
                common_palette::APP_DEPLOYMENT_LISTING,
            ),
        ] {
            assert_eq!(paged(path), file_route(route), "{route}");
        }
    }

    #[test]
    fn the_validate_route_of_a_create_names_the_cloud_type_that_it_checks() {
        assert_eq!(
            cluster_validate_route("aws"),
            "v1/spectroclusters/aws/validate"
        );
        assert_eq!(validated_cloud(&cluster_validate_route("gcp")), Some("gcp"));
        for other in [
            "v1/spectroclusters/validate",
            "v1/spectroclusters//validate",
            "v1/spectroclusters/aws/validate/packs",
            "v1/spectroclusters/c1/config/rbacs",
            "v1/clusterprofiles/aws/validate",
        ] {
            assert_eq!(validated_cloud(other), None, "{other}");
        }
    }

    #[test]
    fn the_route_of_the_role_bindings_names_one_cluster() {
        assert!(is_rbacs_route(&rbacs_route("c1")));
        for other in [
            "v1/spectroclusters/config/rbacs",
            "v1/spectroclusters//config/rbacs",
            "v1/spectroclusters/a/b/config/rbacs",
            "v1/spectroclusters/c1/config/rbacs/r1",
            "v1/spectroclusters/c1/config/namespaces",
            "v1/clustergroups/c1/config/rbacs",
        ] {
            assert!(!is_rbacs_route(other), "{other}");
        }
    }

    #[test]
    fn the_empty_audit_log_has_no_item_and_the_page_size_of_a_request_for_a_log() {
        assert_eq!(
            empty_audit_log().to_string(),
            r#"{"items":[],"listmeta":{"continue":"","limit":100}}"#
        );
        assert!(audit_log_file("clusterprofile", "u1").ends_with("&limit=100"));
    }

    #[test]
    fn the_download_route_names_the_profile_it_downloads() {
        let download = download_route("u1");
        assert_eq!(downloaded_profile(&download), Some("v1/clusterprofiles/u1"));
        for other in [
            "v1/clusterprofiles/spc/download",
            "v1/clusterprofiles//spc/download",
            "v1/clusterprofiles/u1/download",
            "v1/clusterprofiles/u1/spc/download/more",
            "v1/spectroclusters/u1/spc/download",
            "v1/clusterprofiles/u1",
        ] {
            assert_eq!(downloaded_profile(other), None, "{other}");
        }
    }

    #[test]
    fn the_export_route_names_the_profile_it_exports() {
        let export = format!("{}/export", profile_route("u1"));
        assert_eq!(exported_profile(&export), Some("v1/clusterprofiles/u1"));
        // the file of the stand-in has the query after an `@`, and is not the route
        assert_eq!(exported_profile(&export_file("u1")), None);
        for other in [
            "v1/clusterprofiles/export",
            "v1/clusterprofiles//export",
            "v1/clusterprofiles/u1/packs/export",
            "v1/clusterprofiles/u1/export/more",
            "v1/spectroclusters/u1/export",
            "v1/clusterprofiles/u1",
        ] {
            assert_eq!(exported_profile(other), None, "{other}");
        }
    }
}
