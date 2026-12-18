//! The chapter `fields`: documents that carry the fields which a fact reads and no page shows.
//!
//! The contract run compares the type of each field in the answer of a real tenant with the types
//! in the documents of the stand-in. A field that no document holds has no type to compare, so the
//! run reports a difference for each tenant that gives the field. The command of a page prints some
//! fields, such as the note of an audit entry, only in a state that no page builds. A document here
//! holds each such field. The chapter runs no command and writes no output.
//!
//! A document holds only the fields that a fact reads. The type of each field is the type that the
//! API definition of Palette gives, such as a list for `spec.archType` of the cluster listing.
//! Each value is one that Palette can give.

use serde_json::json;
use strata::api::MASKED;
use strata::closed_set::ClosedSet;
use strata::json::set_at;
use strata::model::cluster_state::ClusterState;
use strata::model::input_type::InputType;
use strata::model::registry_kind::RegistryKind;
use strata::model::scope::ProfileScope;

use super::ids::{
    DEV, FIELDS_ACCOUNT, FIELDS_APP_PROFILE, FIELDS_AUDIT_OF_A_SERVICE, FIELDS_AUDIT_WITH_A_NOTE,
    FIELDS_CLUSTER, FIELDS_CONTAINER_REGISTRY, FIELDS_DISABLED_PACK, FIELDS_GROUP,
    FIELDS_OCI_CHARTS, FIELDS_OCI_PACKS, FIELDS_PACKS_STOPPED, FIELDS_PACKS_SYNCED,
    FIELDS_PASSWORD_PACK, FIELDS_PROFILE,
};
use crate::book::Runner;
use crate::common_palette::pack_listing_answer;
use crate::tenant::{
    AUDITS, CLUSTER_LISTING, RegistrySync, app_profile_route, app_tier_manifest_route,
    app_tiers_route, group_route, pack_listing, pack_version_route, profile_route,
    registry_summary_route, registry_sync, variables_route,
};

/// Build the documents of the chapter.
pub(super) fn run(r: &mut Runner) {
    r.chapter("fields", &[]);
    cluster_and_group(r);
    app_profile(r);
    profile(r);
    cluster_variables(r);
    registries_and_packs(r);
    audit_log(r);
}

/// A cluster that Palette deletes, as the listing gives it, and a cluster group that is active.
fn cluster_and_group(r: &mut Runner) {
    r.answer(
        DEV,
        CLUSTER_LISTING,
        &json!([{
            "metadata": {"name": "ledger", "uid": FIELDS_CLUSTER,
                "creationTimestamp": "2026-09-01T10:00:00.000Z",
                "lastModifiedTimestamp": "2026-09-17T08:00:00.000Z",
                "deletionTimestamp": "2026-09-18T09:00:00.000Z",
                "labels": {"managed-by": "opentofu"}},
            "spec": {"cloudType": "aws", "clusterType": "PureManage",
                "cloudAccountUid": FIELDS_ACCOUNT, "cloudRegion": "us-east-2",
                "archType": ["amd64"],
                "location": {"countryCode": "US", "countryName": "United States",
                    "regionCode": "OH", "regionName": "Ohio"},
                "tags": ["env:dev"]},
            "status": {"state": ClusterState::Deleting.as_str()},
        }]),
    );
    r.answer(
        DEV,
        &group_route(FIELDS_GROUP),
        &json!({"metadata": {"name": "vclusters", "uid": FIELDS_GROUP},
            "spec": {"clusterProfileTemplates": [],
                "clustersConfig": {"endpointType": "LoadBalancer"}},
            "status": {"isActive": true}}),
    );
}

/// An app profile with a container tier, whose manifest has a digest.
fn app_profile(r: &mut Runner) {
    let route = app_profile_route(FIELDS_APP_PROFILE);
    r.answer(
        DEV,
        &route,
        &json!({"metadata": {"name": "jobs", "uid": FIELDS_APP_PROFILE,
                "lastModifiedTimestamp": "2026-09-17T09:00:00.000Z"},
            "spec": {"version": "1.0.0"},
            "status": {"inUseApps": []}}),
    );
    r.answer(
        DEV,
        &app_tiers_route(FIELDS_APP_PROFILE),
        &json!({"spec": {"appTiers": [
            {"metadata": {"name": "worker", "uid": format!("{FIELDS_APP_PROFILE}1")},
                "spec": {"type": "container", "version": "1.0.0",
                    "containerRegistryUid": FIELDS_CONTAINER_REGISTRY,
                    "values": "replicas: 1\n", "properties": []}},
            {"metadata": {"name": "settings", "uid": format!("{FIELDS_APP_PROFILE}2")},
                "spec": {"type": "manifest", "version": "1.0.0",
                    "manifests": [{"uid": format!("{FIELDS_APP_PROFILE}3")}]}},
        ]}}),
    );
    r.answer(
        DEV,
        &app_tier_manifest_route(
            FIELDS_APP_PROFILE,
            &format!("{FIELDS_APP_PROFILE}2"),
            &format!("{FIELDS_APP_PROFILE}3"),
        ),
        &json!({"spec": {"published": {
            "content": "apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: settings\n",
            "digest": "686122de341e08f21472eae762a35db4ef64ec5a"}}}),
    );
}

/// A profile of a project. The cluster of [`cluster_and_group`] runs it, so the two lists of the
/// clusters in its status name that cluster. Its manifest pack has a manifest with a uid in the
/// published template and in the draft. Its variable has every property that Palette gives.
fn profile(r: &mut Runner) {
    let manifests = json!([{"name": "namespace-policy", "uid": format!("{FIELDS_PROFILE}m")}]);
    let pack = json!({"name": "namespace-policy", "layer": "addon", "type": "manifest",
        "tag": "1.0.0", "version": "1.0.0", "manifests": manifests});
    r.answer(
        DEV,
        &profile_route(FIELDS_PROFILE),
        &json!({"metadata": {"name": "platform-policy", "uid": FIELDS_PROFILE,
                "annotations": {"scope": ProfileScope::Project.as_str(), "projectUid": DEV}},
            "spec": {"version": "1.0.0",
                "published": {"type": "add-on", "cloudType": "all", "packs": [pack]},
                "draft": {"type": "add-on", "cloudType": "all", "packs": [pack]}},
            "status": {"isPublished": true, "inUseClusterUids": [FIELDS_CLUSTER],
                "inUseClusters": [{"uid": FIELDS_CLUSTER, "name": "ledger", "projectUid": DEV}]}}),
    );
    r.answer(
        DEV,
        &variables_route(FIELDS_PROFILE),
        &json!({"variables": [{
            "name": "owner", "displayName": "Owner",
            "description": "The team that owns the cluster", "defaultValue": "platform",
            "format": "string", "inputType": InputType::Text.as_str(), "regex": "^[a-z]+$",
            "required": true, "hidden": false, "immutable": false, "isSensitive": false,
            "options": [{"label": "Platform", "value": "platform",
                "description": "The platform team", "default": true}],
        }]}),
    );
}

/// The variables of the cluster that Palette deletes. The cluster runs the profile of [`profile`],
/// so its route serves each field of the variable of that profile, with the value of the cluster.
fn cluster_variables(r: &mut Runner) {
    r.tenant(|t| t.write_cluster_variables(DEV, FIELDS_CLUSTER, &[FIELDS_PROFILE], &[]));
}

/// The summary of the registries of each kind: a registry whose sync stopped has a message, and a
/// registry whose sync is complete has none. A pack version that Spectro Cloud marks `disabled`.
fn registries_and_packs(r: &mut Runner) {
    let recovered = registry_sync(RegistrySync::Complete);
    let mut stopped = registry_sync(RegistrySync::Stopped);
    set_at(&mut stopped, &["message"], json!("sync in progress"));
    r.answer(
        DEV,
        &registry_summary_route(RegistryKind::Oci),
        &json!({"items": [
            {"metadata": {"uid": FIELDS_OCI_PACKS}, "spec": {"providerType": "pack"},
                "status": {"sync": recovered}},
            {"metadata": {"uid": FIELDS_OCI_CHARTS}, "spec": {"providerType": "helm"},
                "status": {"sync": stopped}},
        ]}),
    );
    r.answer(
        DEV,
        &registry_summary_route(RegistryKind::Pack),
        &json!({"items": [
            {"metadata": {"uid": FIELDS_PACKS_SYNCED}, "status": {"sync": recovered}},
            {"metadata": {"uid": FIELDS_PACKS_STOPPED}, "status": {"sync": stopped}},
        ]}),
    );
    r.answer(
        DEV,
        &pack_listing("gloo"),
        &pack_listing_answer(json!([{"metadata": {"uid": FIELDS_DISABLED_PACK},
            "spec": {"name": "gloo", "version": "1.2.18", "annotations": {"disabled": "true"}}}])),
    );
    // Palette writes the mask over the default of a value whose schema format is a password
    r.answer(
        DEV,
        &pack_version_route(FIELDS_PASSWORD_PACK),
        &json!({"name": "grafana", "packValues": [{"packUid": FIELDS_PASSWORD_PACK,
            "values": format!("adminPassword: {MASKED}\n"),
            "schema": [{"name": "adminPassword", "format": "${password}"}]}]}),
    );
}

/// An audit log with an entry of a Palette service, and an entry with a summary and a note.
fn audit_log(r: &mut Runner) {
    r.answer(
        DEV,
        AUDITS,
        &json!({"items": [
            {"metadata": {"uid": FIELDS_AUDIT_OF_A_SERVICE,
                    "creationTimestamp": "2026-09-18T14:05:11.482Z"},
                "spec": {"actionType": "update",
                    "actor": {"actorType": "service", "serviceName": "system"},
                    "resource": {"kind": "clusterprofile", "name": "platform-policy",
                        "uid": FIELDS_PROFILE}}},
            {"metadata": {"uid": FIELDS_AUDIT_WITH_A_NOTE,
                    "creationTimestamp": "2026-09-18T14:06:11.482Z"},
                "spec": {"actionType": "update",
                    "actor": {"actorType": "user",
                        // the user of each audit entry that the stand-in writes, with the same uid
                        "user": {"uid": "64fb00000000000000000001",
                            "firstName": "John", "lastName": "Doe",
                            "emailId": "john.doe@example.com"}},
                    "contentMsg": "version is updated 1.0.1 > 1.0.2",
                    "userMsg": "bumped for the patch window",
                    "resource": {"kind": "clusterprofile", "name": "platform-policy",
                        "uid": FIELDS_PROFILE}}},
        ], "listmeta": {"continue": ""}}),
    );
}
