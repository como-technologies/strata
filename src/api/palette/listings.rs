//! The listings and the searches of Palette: profiles, clusters, projects, edge hosts, cluster
//! groups, tag filters, pack versions, registries, and the audit log.

use std::collections::BTreeSet;

use serde_json::Value;

use super::{
    APP_DEPLOYMENT_ITEMS, APP_DEPLOYMENT_LISTING, AUDIT_PAGE, AUDITS, CLUSTER_GROUP_LISTING,
    CLUSTER_LISTING, CLUSTER_SEARCH, CLUSTER_SEARCH_SCHEMA, EDGE_HOST_SEARCH, PACK_LISTING_PAGE,
    PACKS, PROFILE_LISTING, PROJECT_LISTING, Palette, REGISTRIES, REGISTRY_METADATA,
    SEARCH_ENVIRONMENT, SEARCH_STRING, SearchedClusters, TAG_FILTER_LISTING, TAG_FILTERS,
    named_entries, query_value, route, search_all, sorted_names, uids_named, with_limit,
    with_nested,
};
use crate::api::mask::schema::entries_of;
use crate::api::{AuditKind, PaletteApi};
use crate::closed_set::ClosedSet;
use crate::error::{Error, Identifier, Result, found, served};
use crate::json::{arr, items, opt_text, str_at, take_array, text};
use crate::model::registry_kind::RegistryKind;
use crate::model::uid::looks_like_uid;
use crate::reference::one_named;

impl<A: PaletteApi> Palette<A> {
    /// The profile listing, `GET /v1/dashboard/clusterprofiles/metadata`: `items[]` with each
    /// version's name, uid, version, and cloud type. In a project it holds that project's
    /// profiles; at tenant scope, the tenant's own.
    ///
    /// # Errors
    ///
    /// The error of the request.
    pub fn profile_listing(&self) -> Result<Value> {
        self.api.get_json(PROFILE_LISTING)
    }

    /// The cluster listing, `GET /v1/dashboard/spectroclusters/meta`: an array with each cluster's
    /// name, uid, cloud type, and state. At tenant scope it holds the clusters of every project.
    ///
    /// # Errors
    ///
    /// The error of the request.
    pub fn cluster_listing(&self) -> Result<Value> {
        self.api.get_json(CLUSTER_LISTING)
    }

    /// The uid of the project named `name`, from [`Palette::project_listing`]. Call it at tenant
    /// scope: in a project, Palette lists only that project.
    ///
    /// The first project with the name is the one project with the name. Palette refuses a
    /// second project with the name of a project of the tenant, with the code
    /// `ResourceNameAlreadyExists`. It compares the names with no regard to case.
    ///
    /// # Errors
    ///
    /// [`Error::ProjectNotFound`] when no project has the name. Each error of the request.
    pub fn project_uid_named(&self, name: &str) -> Result<String> {
        let listing = self.project_listing()?;
        uid_of_project_named(&named_entries(&listing), name, Identifier::Name)
    }

    /// The uid of the project that `text` names, from [`Palette::project_listing`]. Call it at
    /// tenant scope.
    ///
    /// It is the project with the uid `text`, else the project with the name `text`, as
    /// [`Palette::project_uid_named`] finds it. A ref `project:<project>/<ref>` names its project
    /// with such a text.
    ///
    /// # Errors
    ///
    /// [`Error::ProjectNotFound`] when no project has the uid or the name. Its message names a
    /// text with the form of a uid as a uid, and each other text as a name. Each error of the
    /// request.
    pub fn project_uid_of(&self, text: &str) -> Result<String> {
        let listing = self.project_listing()?;
        let projects = named_entries(&listing);
        if projects.iter().any(|(_, uid)| uid == text) {
            return Ok(text.to_string());
        }
        let by = if looks_like_uid(text) {
            Identifier::Uid
        } else {
            Identifier::Name
        };
        uid_of_project_named(&projects, text, by)
    }

    /// The uid of the one cluster named `name` in the scope.
    ///
    /// It reads [`Palette::cluster_listing`] and [`Palette::virtual_cluster_search`]. The listing omits
    /// each virtual cluster, so the search gives them, when it takes `environment`.
    ///
    /// # Errors
    ///
    /// [`Error::ClusterNotFound`] when no cluster has the name, and
    /// [`Error::ClusterNameAmbiguous`] when two or more have it.
    pub fn cluster_uid_named(&self, name: &str) -> Result<String> {
        let listing = self.cluster_listing()?;
        let mut clusters = named_entries(&listing);
        let properties = self.cluster_search_properties()?;
        if let Some(found) = self.virtual_clusters(&properties, &Value::Null, || {})? {
            clusters.extend(named_entries(&Value::Array(found)));
        }
        one_named(
            uids_named(&clusters, name),
            String::as_str,
            || Error::ClusterNotFound {
                cluster: name.to_string(),
                available: sorted_names(&clusters),
            },
            |uids| Error::ClusterNameAmbiguous {
                name: name.to_string(),
                uids,
            },
        )
    }

    /// The project listing, `GET /v1/dashboard/projects/metadata`: `items[]` with each project's
    /// name and uid. At tenant scope it holds every project the key can see; in a project, only
    /// that project.
    ///
    /// # Errors
    ///
    /// The error of the request.
    pub fn project_listing(&self) -> Result<Value> {
        self.api.get_json(PROJECT_LISTING)
    }

    /// The entries of the audit log of Palette for one resource, `GET /v1/audits`, that it logged
    /// at `since` or after, every page. With no `kind`, Palette gives the entries of each kind
    /// for the uid. Palette lists them newest first, and at most
    /// 100 on a page; `listmeta.continue` names the next page, and is empty on the last one. An
    /// empty `since` reads the full log of the resource.
    ///
    /// # Errors
    ///
    /// The error of the first request that fails.
    pub fn audits(&self, kind: Option<AuditKind>, uid: &str, since: &str) -> Result<Vec<Value>> {
        let mut query = Vec::new();
        if let Some(kind) = kind {
            query.push(format!("resourceKind={}", kind.as_str()));
        }
        query.push(format!("resourceUid={}", query_value(uid)));
        if !since.is_empty() {
            query.push(format!("startTime={}", query_value(since)));
        }
        query.push(format!("limit={AUDIT_PAGE}"));
        self.listed(&format!("{AUDITS}?{}", query.join("&")))
    }

    /// Every edge host the scope can list, `POST /v1/dashboard/edgehosts/search`, every page.
    /// Each item names the profiles bound to the host in `spec.clusterProfileTemplates`, as a
    /// summary: uid, name, and version.
    ///
    /// # Errors
    ///
    /// The error of the first request that fails.
    pub fn edge_hosts(&self) -> Result<Vec<Value>> {
        self.searched(&with_limit(EDGE_HOST_SEARCH), &search_all())
    }

    /// Every app deployment of the scope, `POST /v1/dashboard/appDeployments`, every page. Each
    /// item names the app profile version that it runs in `spec.profile.metadata`: `uid`,
    /// `name`, and `version`. The filter of the listing takes no profile.
    ///
    /// # Errors
    ///
    /// The error of the first request that fails. In a project where no role of the key gives
    /// the listing, Palette answers HTTP 500 with the code `ResourceAccessDenied`.
    pub fn app_deployments(&self) -> Result<Vec<Value>> {
        let body = search_all();
        self.each_continue_page(
            &with_limit(APP_DEPLOYMENT_LISTING),
            |page| take_array(page, APP_DEPLOYMENT_ITEMS),
            |path| self.api.post_json(path, &body),
        )
    }

    /// The clusters that a search filter selects, `POST /v1/dashboard/spectroclusters/search`,
    /// every page. `filter` is the `filter` of the body: groups of conditions on the properties
    /// that `cluster_search_schema` names. At tenant scope it holds the clusters of each project
    /// the key can read, each with its labels and its project. It holds no virtual cluster,
    /// unless a condition asks for the environment `nested`: see
    /// [`Palette::virtual_cluster_search`].
    ///
    /// # Errors
    ///
    /// The error of the first request that fails.
    pub fn cluster_search(&self, filter: &Value) -> Result<Vec<Value>> {
        self.searched(
            &with_limit(CLUSTER_SEARCH),
            &serde_json::json!({"filter": filter, "sort": [{"field": "clusterName", "order": "asc"}]}),
        )
    }

    /// The first page of the cluster search with no condition, `POST
    /// /v1/dashboard/spectroclusters/search`: at most one page of clusters. At tenant scope,
    /// Palette refuses the search to a key whose role does not give `project.list` in the tenant.
    /// So the answer shows if the project listing of the tenant holds each project.
    ///
    /// # Errors
    ///
    /// The error of the request. For such a key, Palette answers HTTP 403 with the code
    /// `AccessDenied`.
    pub(crate) fn cluster_search_page(&self) -> Result<Value> {
        self.api
            .post_json(&with_limit(CLUSTER_SEARCH), &search_all())
    }

    /// The virtual clusters that a search filter selects: [`Palette::cluster_search`] with the
    /// condition `environment eq nested` added to `filter` as one more group. The search omits
    /// each virtual cluster unless a condition asks for that environment, the cloud type of
    /// a virtual cluster. `filter` joins its groups with `and`, and `Null` has no condition, so
    /// the answer then holds each virtual cluster in the scope. Each item names the host cluster
    /// and the cluster group of the virtual cluster in `status.virtual`.
    ///
    /// # Errors
    ///
    /// Each error of the search: see [`Palette::cluster_search`].
    pub fn virtual_cluster_search(&self, filter: &Value) -> Result<Vec<Value>> {
        self.cluster_search(&with_nested(filter))
    }

    /// The virtual clusters that `filter` selects, when the search takes `environment`.
    ///
    /// It is [`Palette::virtual_cluster_search`] behind the one check of that property.
    /// `properties` is the answer of [`Palette::cluster_search_properties`]. `None` when the
    /// search does not take `environment`: no condition can then ask for a virtual cluster, and
    /// the search omits each one. `on_search` runs before the search, when there is one, so
    /// that a caller can note it.
    ///
    /// # Errors
    ///
    /// Each error of the search.
    pub(crate) fn virtual_clusters(
        &self,
        properties: &BTreeSet<String>,
        filter: &Value,
        on_search: impl FnOnce(),
    ) -> Result<Option<Vec<Value>>> {
        if !properties.contains(SEARCH_ENVIRONMENT) {
            return Ok(None);
        }
        on_search();
        self.virtual_cluster_search(filter).map(Some)
    }

    /// The clusters that `filter` selects, with the virtual clusters among them.
    ///
    /// The clusters come from [`Palette::cluster_search`], and the virtual clusters from
    /// [`Palette::virtual_clusters`], when the search takes `environment`. `properties` is the
    /// answer of [`Palette::cluster_search_properties`], and `on_virtual` runs before the search
    /// of the virtual clusters, when there is one.
    ///
    /// # Errors
    ///
    /// Each error of the search of the clusters, or of the search of the virtual clusters.
    pub(crate) fn cluster_search_with_virtual(
        &self,
        properties: &BTreeSet<String>,
        filter: &Value,
        on_virtual: impl FnOnce(),
    ) -> Result<SearchedClusters> {
        let mut items = self.cluster_search(filter)?;
        let nested = self.virtual_clusters(properties, filter, on_virtual)?;
        let includes_virtual = nested.is_some();
        items.extend(nested.into_iter().flatten());
        Ok(SearchedClusters {
            items,
            includes_virtual,
        })
    }

    /// The properties that the cluster search takes, `GET
    /// /v1/dashboard/spectroclusters/search/schema`: `schema.properties[]` with `name` and `type`.
    ///
    /// # Errors
    ///
    /// The error of the request, also [`Error::Api`] with HTTP 404 or 405 when Palette has no
    /// search.
    pub fn cluster_search_schema(&self) -> Result<Value> {
        self.api.get_json(CLUSTER_SEARCH_SCHEMA)
    }

    /// The names of the string properties that the cluster search takes, from
    /// [`Palette::cluster_search_schema`]. Empty when Palette has no search: it answers 404 or
    /// 405 for the schema.
    ///
    /// # Errors
    ///
    /// Each other error of the request.
    pub fn cluster_search_properties(&self) -> Result<BTreeSet<String>> {
        let Some(schema) = served(self.cluster_search_schema())? else {
            return Ok(BTreeSet::new());
        };
        Ok(arr(&schema, "/schema/properties")
            .iter()
            .filter(|p| str_at(p, "/type") == SEARCH_STRING)
            .filter_map(|p| opt_text(p, "/name"))
            .collect())
    }

    /// The saved tag filters, `GET /v1/filters/metadata?filterType=tag`: the uid and the name of
    /// each. A tag filter belongs to the tenant.
    ///
    /// # Errors
    ///
    /// The error of the request.
    pub fn tag_filters(&self) -> Result<Value> {
        self.api.get_json(TAG_FILTER_LISTING)
    }

    /// One saved tag filter, `GET /v1/filters/tag/{uid}`: `spec.filterGroup` holds its
    /// conjunction and its conditions.
    ///
    /// # Errors
    ///
    /// The error of the request, such as a 404 for a filter that Palette does not have.
    pub fn tag_filter(&self, uid: &str) -> Result<Value> {
        self.api.get_json(&route(TAG_FILTERS, &[uid]))
    }

    /// The name and the uid of each cluster group in the scope, from `GET
    /// /v1/clustergroups/hostCluster/metadata`.
    ///
    /// # Errors
    ///
    /// The error of the request.
    pub fn cluster_groups(&self) -> Result<Vec<(String, String)>> {
        let listing = self.api.get_json(CLUSTER_GROUP_LISTING)?;
        Ok(items(&listing)
            .map(|g| (text(g, "/name"), text(g, "/uid")))
            .collect())
    }

    /// The pack `uid`, `GET /v1/packs/{uid}`: one pack version, with its values and the schema of
    /// its values. Palette answers 404 when it no longer has the pack.
    ///
    /// # Errors
    ///
    /// The error of the request, also [`Error::Api`] with HTTP 404 when Palette has no pack with
    /// the uid `uid`.
    pub fn pack_document(&self, uid: &str) -> Result<Value> {
        self.api.get_json(&route(PACKS, &[uid]))
    }

    /// The default values of the pack version `uid`, as YAML text: `packValues[].values` of the
    /// entry of the pack in the answer of `GET /v1/packs/{uid}`. Palette writes `********` over
    /// each field whose schema format is `password`.
    ///
    /// None when Palette no longer has the pack (404), or when the answer holds no entry of it.
    ///
    /// # Errors
    ///
    /// The error of the request, apart from 404.
    pub(crate) fn pack_values(&self, uid: &str) -> Result<Option<String>> {
        let Some(pack) = found(self.pack_document(uid))? else {
            return Ok(None);
        };
        Ok(entries_of(&pack, uid).next().map(|v| text(v, "/values")))
    }

    /// One page of the pack listing of `name`,
    /// `GET /v1/packs?filters=spec.name={name}&limit=100&offset={offset}`. It gives each version
    /// of the pack in each registry, [`PACK_LISTING_PAGE`] on a page. `listmeta.count` counts the
    /// whole listing.
    pub(crate) fn pack_listing_page(&self, name: &str, offset: usize) -> Result<Value> {
        self.api.get_json(&format!(
            "{PACKS}?filters=spec.name={}&limit={PACK_LISTING_PAGE}&offset={offset}",
            query_value(name)
        ))
    }

    /// The tags of the pack `name` in the registry `registry_uid`,
    /// `GET /v1/packs/{name}/registries/{uid}`. Each tag names its version. The answer also
    /// holds the values of the pack, and its layer. Palette answers 404 when the registry serves
    /// no version of the pack.
    ///
    /// With `states`, a list such as `deprecated,disabled,deleted`, the request adds the query
    /// `states=<states>`, and Palette gives the versions in those states only. The crate gives
    /// the list, as the route reads it, so it goes in with no escape.
    pub(crate) fn pack_tags(
        &self,
        name: &str,
        registry_uid: &str,
        states: Option<&str>,
    ) -> Result<Value> {
        let path = route(PACKS, &[name, "registries", registry_uid]);
        match states {
            Some(states) => self.api.get_json(&format!("{path}?states={states}")),
            None => self.api.get_json(&path),
        }
    }

    /// The registries that the key can see, `GET /v1/registries/metadata`: the `uid`, the
    /// `name`, the `kind`, and `isPrivate` of each, as `items`.
    pub(crate) fn registry_metadata(&self) -> Result<Value> {
        self.api.get_json(REGISTRY_METADATA)
    }

    /// The summary listing of the registries of one `kind`, `GET /v1/registries/{kind}/summary`.
    /// Each registry is an entry of `items`, with its last sync in `status.sync`. An OCI registry
    /// also has its provider type in `spec.providerType`.
    pub(crate) fn registry_summary(&self, kind: RegistryKind) -> Result<Value> {
        self.api
            .get_json(&route(REGISTRIES, &[kind.as_str(), "summary"]))
    }
}

/// The uid of the project with the name `name`, from `projects`, the name and the uid of each
/// project of the listing.
///
/// # Errors
///
/// [`Error::ProjectNotFound`] when no project has the name. It lists the names of `projects`, and
/// its message names `name` as `by` says.
pub(crate) fn uid_of_project_named(
    projects: &[(String, String)],
    name: &str,
    by: Identifier,
) -> Result<String> {
    match projects.iter().find(|(n, _)| n == name) {
        Some((_, uid)) => Ok(uid.clone()),
        None => Err(Error::ProjectNotFound {
            name: name.to_string(),
            by,
            available: sorted_names(projects),
        }),
    }
}
