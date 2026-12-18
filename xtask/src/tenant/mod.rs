//! The tenant that the stand-in for Palette serves.
//!
//! Each chapter of the book builds the tenant that one page needs, from the real pack data in
//! `examples/`. A chapter changes the tenant between two commands, in the way that Palette
//! changes it. Examples are an edit in place, a version bump, and a cluster that takes an update.
//!
//! A document here answers one request. `Tenant::doc` gives the file that answers a path, and
//! every helper writes one or more of those files.
//!
//! This file holds the tenant, and the read and the write of one document. The other files each
//! hold the helpers of one kind of object:
//!
//! - `routes.rs`: the routes of Palette, as the stand-in names their files.
//! - `edit.rs`: the edits that a person makes to a published profile.
//! - `profiles.rs`: the profile versions, the edits in place, and the drafts.
//! - `clusters.rs`: the clusters, their cloud configs, and the changes of a cluster.
//! - `holders.rs`: the edge hosts, the cluster templates, the cluster groups, and the app profiles.
//! - `listings.rs`: the listings and the searches.
//! - `macros.rs`: the project macros, and the values that Palette resolves for them.
//! - `registries.rs`: the pack registries, and the versions of a pack.
//! - `notifications.rs`: the notifications of a cluster, and the updates that wait for it.
//! - `answers.rs`: the answers of the routes that check a change.
//! - `times.rs`: the times of the documents that a chapter makes one after the other.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::common_palette::{
    ProjectRoles, USER_INFO, UserRoles, user_info_answer, user_projects_answer,
    user_projects_route, user_roles_answer, user_roles_route,
};
use crate::files::files_under;
use crate::palette::route_of;

mod answers;
mod clusters;
mod edit;
mod holders;
mod listings;
mod macros;
mod notifications;
mod profiles;
mod registries;
mod routes;
mod times;

pub use answers::{PackRefusal, UpgradeRefusal, profile_exists_message};
pub use edit::Edit;
pub use routes::{
    AUDITS, CLUSTER_SEARCH_PATH, PROFILE_SEARCH_PATH, PROJECT_LISTING, cluster_validate_route,
    downloaded_profile, empty_audit_log, exported_profile, is_rbacs_route, rbacs_route,
    validated_cloud,
};
// the routes and the sync answers that the chapter `fields` writes: each document there has the
// route and the answer of its kind
pub(crate) use registries::{BITNAMI, RegistrySync, registry_sync};
pub(crate) use routes::{
    CLUSTER_LISTING, REGISTRY_LISTING, app_profile_route, app_tier_manifest_route, app_tiers_route,
    file_route, group_route, manifests_route, pack_listing, pack_version_route, profile_route,
    properties_validate_route, registry_summary_route, tag_filter_listing, variables_route,
};
#[cfg(test)]
pub(crate) use routes::{audit_log_file, export_file};

/// The directory of the documents that Palette serves at tenant scope, with no `ProjectUid`.
pub const TENANT: &str = "tenant";

/// The file at the root of the tenant that names the user of each key. It maps each key to the
/// email of its user. No request reads it, so it is outside the directory of each scope.
pub const KEY_USERS: &str = "key-users.json";

/// The tenant directory, and the repository that holds the example pack data.
pub struct Tenant {
    root: PathBuf,
    repo: PathBuf,
}

impl Tenant {
    /// A tenant under `root`, reading its example profiles from `repo`.
    pub fn new(root: &Path, repo: &Path) -> Self {
        Tenant {
            root: root.to_path_buf(),
            repo: repo.to_path_buf(),
        }
    }

    /// The directory that holds the documents of the tenant.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The file that answers `GET path` in `project`, or at tenant scope for `"tenant"`. The
    /// directory above it is created, so a caller can write the file at once.
    pub fn doc(&self, project: &str, path: &str) -> PathBuf {
        let file = self.root.join(project).join(format!("{path}.json"));
        if let Some(parent) = file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        file
    }

    /// Write the answer of one request, for a route that no other helper writes. `path` is the
    /// request path without the leading slash, such as `v1/spectroclusters/aws/validate`.
    pub fn put(&self, project: &str, path: &str, value: &Value) {
        self.write(project, path, value);
    }

    fn write(&self, project: &str, path: &str, value: &Value) {
        let file = self.doc(project, path);
        let text = serde_json::to_string_pretty(value).expect("a document is JSON");
        std::fs::write(&file, text + "\n").unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    }

    fn read(&self, project: &str, path: &str) -> Value {
        let file = self.doc(project, path);
        let text =
            std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
    }

    /// Empty the tenant, and keep the directory: the server holds its path.
    pub fn clear(&self) {
        if let Ok(entries) = std::fs::read_dir(&self.root) {
            for entry in entries.flatten() {
                let path = entry.path();
                let _ = if path.is_dir() {
                    std::fs::remove_dir_all(&path)
                } else {
                    std::fs::remove_file(&path)
                };
            }
        }
    }

    /// The route of each document that the tenant holds now, in each project and at tenant scope.
    /// A route has no project, no query, and no status of a refusal: see [`route_of`].
    pub fn routes(&self) -> BTreeSet<String> {
        files_under(&self.root, "json")
            .iter()
            .filter_map(|file| file.strip_prefix(&self.root).ok()?.to_str())
            .filter_map(route_of)
            .collect()
    }

    /// Copy each document of the tenant into the directory `dest`, with the layout of the tenant.
    /// The layout has a directory for each project and one for the tenant scope.
    pub fn copy_to(&self, dest: &Path) {
        listings::copy_dir(&self.root, dest);
    }

    /// The projects that the key can see, as `name=uid` pairs. Each project and the tenant scope
    /// serve each pack version of the examples: see [`Tenant::pack_versions`].
    pub fn projects(&self, pairs: &[(&str, &str)]) {
        let items: Vec<Value> = pairs
            .iter()
            .map(|(name, uid)| json!({"metadata": {"name": name, "uid": uid}}))
            .collect();
        for (pair, item) in pairs.iter().zip(&items) {
            self.write(pair.1, PROJECT_LISTING, &json!({"items": [item]}));
            self.pack_versions(pair.1);
        }
        self.write(TENANT, PROJECT_LISTING, &json!({"items": items}));
        self.pack_versions(TENANT);
        self.listings();
    }

    /// The user of each key, as `key=email` pairs, in the file [`KEY_USERS`]. The stand-in answers
    /// a role binding of the system to that user.
    pub fn key_users(&self, pairs: &[(&str, &str)]) {
        let users: serde_json::Map<String, Value> = pairs
            .iter()
            .map(|(key, email)| (key.to_string(), Value::from(*email)))
            .collect();
        let file = self.root.join(KEY_USERS);
        std::fs::write(&file, Value::Object(users).to_string())
            .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    }

    /// The user `uid` of each key, with the roles `tenant` in the tenant, and its roles in each
    /// project of `projects`. strata reads the three routes of the user with no project, so the
    /// tenant scope serves them.
    pub fn user(&self, uid: &str, tenant: UserRoles<'_>, projects: &[ProjectRoles<'_>]) {
        for (route, answer) in [
            (USER_INFO.to_string(), user_info_answer(uid, "acme-tenant")),
            (user_roles_route(uid), user_roles_answer(tenant)),
            (user_projects_route(uid), user_projects_answer(projects)),
        ] {
            self.write(TENANT, &routes::file_route(&route), &answer);
        }
    }
}

/// The time of each record that a test of the tenant builds.
#[cfg(test)]
const RECORD_TIME: &str = "2026-09-17T09:30:00Z";

/// The record that `strata snapshot` writes of the profile `doc`, with the pack summaries
/// `manifests` and the answer `variables` of its variables route. The tests of the edits and of
/// the clusters read it.
#[cfg(test)]
fn profile_record(doc: &Value, manifests: &Value, variables: &Value) -> strata::snapshot::Snapshot {
    use strata::api::{MemoryApi, Palette};
    use strata::ops::{self, SnapshotOptions};
    use strata::reference::Ref;
    use strata::term::progress::Progress;

    let uid = doc["metadata"]["uid"].as_str().expect("a uid");
    let api = crate::common_palette::serve_profile(
        MemoryApi::new(),
        uid,
        doc.clone(),
        manifests.clone(),
        variables.clone(),
    );
    ops::snapshot_for(
        &Ref::Uid(uid.to_string()),
        &SnapshotOptions::default(),
        || Ok(Palette::new(api)),
        RECORD_TIME,
        &Progress::silent(),
    )
    .expect("the record builds")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_routes_of_a_tenant_are_the_routes_of_its_documents_in_each_project() {
        let dir = tempfile::tempdir().unwrap();
        let tenant = Tenant::new(dir.path(), Path::new("/nowhere"));
        tenant.put("p1", &profile_route("u1"), &json!({}));
        tenant.put("p2", &profile_route("u1"), &json!({}));
        tenant.put(TENANT, &profile_route("u2"), &json!({}));
        tenant.put("p1", &pack_listing("a"), &json!({}));
        tenant.forbid("p1", &rbacs_route("c1"));
        let routes = tenant.routes();
        let want = [
            profile_route("u1"),
            profile_route("u2"),
            "v1/packs".to_string(),
            rbacs_route("c1"),
        ];
        assert_eq!(routes, want.into_iter().collect());
    }
}
