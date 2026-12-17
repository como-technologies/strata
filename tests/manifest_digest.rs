//! A Secret manifest of a published version, of a draft, of a cluster, of an edge host, and of a
//! cluster group. Palette gives the digest of its content in `digest` of the manifest. It also
//! gives it in `resourceVersion` of the reference to the manifest in a pack of a template. The
//! record and each saved answer hold `********` in place of each such field, as in place of each
//! value of the Secret.

use std::path::Path;

use serde_json::{Value, json};

use strata::api::{MemoryApi, Palette};
use strata::closed_set::ClosedSet;
use strata::model::cloud::CLOUD_ALL;
use strata::model::profile_type::ProfileType;
use strata::reference::{CLUSTER_GROUP_PREFIX, CLUSTER_PREFIX, DRAFT_SUFFIX, EDGE_HOST_PREFIX};
use strata::snapshot::SubjectKind;
use strata::term::progress::Progress;

use crate::common;
use common::{
    assert_no_saved_file_holds, cluster_manifests_route, cluster_route, cluster_variables_route,
    edge_host_manifest_route, edge_host_route, group_members_route, group_route, manifest_route,
    manifests_answer, no_template, no_variables, post, profile_document, serve_profile,
    snapshot_of, template,
};

const PROFILE: &str = "64f0000000000000000000da";
const CLUSTER: &str = "c1a5000000000000000000da";
const HOST: &str = "e1";
const GROUP: &str = "g1";
/// The manifest of the profile.
const MANIFEST: &str = "m1";
/// The copy of [`MANIFEST`] that a cluster, an edge host, or a cluster group keeps.
const COPY: &str = "m1-copy";
const SECRET: &str = "s3cret-of-the-db-manifest";
/// The digest of the content of the Secret manifest, which holds [`SECRET`].
const DIGEST: &str = "digest-of-the-secret";

/// The content of the manifest `db`: a Secret with [`SECRET`].
fn content() -> String {
    format!("kind: Secret\nmetadata:\n  name: db\nstringData:\n  token: {SECRET}\n")
}

/// The packs of a template: the manifest pack `secrets`, which names the manifest `uid` as Palette
/// does, with the digest of its content in `resourceVersion`.
fn packs(uid: &str) -> Value {
    json!([{"name": "secrets", "layer": "addon", "type": "manifest", "tag": "1.0.0",
        "version": "1.0.0", "packUid": "pk-secrets", "values": "",
        "manifests": [{"name": "db", "uid": uid, "kind": "manifest", "resourceVersion": DIGEST}]}])
}

/// The template of a holder that runs [`PROFILE`], with the manifest `uid`.
fn holder_template(uid: &str) -> Value {
    json!({"uid": PROFILE, "name": "barney", "profileVersion": "1.0.0", "type": "add-on",
        "cloudType": CLOUD_ALL, "packs": packs(uid)})
}

/// The entry of the pack `secrets` in an answer of `packs/manifests`, with the manifest `uid`, its
/// content, and its digest.
fn served(uid: &str) -> Value {
    json!({"metadata": {"name": "secrets", "uid": "pk-secrets"}, "spec": {"name": "secrets",
        "manifests": [{"name": "db", "uid": uid, "digest": DIGEST, "content": content()}]}})
}

/// The answer of the route of the manifest `uid`: its published side, and its draft side when
/// `draft`.
fn entity(uid: &str, draft: bool) -> Value {
    let side = json!({"content": content(), "digest": DIGEST});
    let draft = if draft { side.clone() } else { json!({}) };
    json!({"metadata": {"name": "db", "uid": uid}, "spec": {"published": side, "draft": draft}})
}

/// Palette with the version [`PROFILE`]. With `draft`, nobody published the version, so its pack
/// is in the draft.
fn with_profile(api: MemoryApi, draft: bool) -> MemoryApi {
    let packs = template(CLOUD_ALL, ProfileType::AddOn.as_str(), packs(MANIFEST));
    let document = if draft {
        profile_document(PROFILE, "barney", "1.0.0", no_template(), Some(packs))
    } else {
        profile_document(PROFILE, "barney", "1.0.0", packs, None)
    };
    let manifests = manifests_answer(vec![served(MANIFEST)]);
    serve_profile(api, PROFILE, document, manifests, no_variables()).with(
        manifest_route(PROFILE, "secrets", MANIFEST),
        entity(MANIFEST, draft),
    )
}

/// [`with_profile`], and the cluster [`CLUSTER`] that runs the version, with its copy [`COPY`].
fn with_cluster(api: MemoryApi) -> MemoryApi {
    let cluster = json!({"metadata": {"uid": CLUSTER, "name": "wilma-lab"},
        "spec": {"cloudType": CLOUD_ALL, "clusterProfileTemplates": [holder_template(COPY)]}});
    let manifests = json!({"profiles": [{"metadata": {"uid": PROFILE, "name": "barney"},
        "spec": {"packs": [served(COPY)]}}]});
    with_profile(api, false)
        .with(cluster_route(CLUSTER), cluster)
        .with(cluster_manifests_route(CLUSTER), manifests)
        .with(cluster_variables_route(CLUSTER), json!([]))
}

/// [`with_profile`], and the edge host [`HOST`] that runs the version, with its copy [`COPY`].
fn with_edge_host(api: MemoryApi) -> MemoryApi {
    let host = json!({"metadata": {"uid": HOST, "name": "edge-1"},
        "spec": {"clusterProfileTemplates": [holder_template(COPY)]}});
    with_profile(api, false)
        .with(edge_host_route(HOST), host)
        .with(edge_host_manifest_route(HOST, COPY), entity(COPY, false))
}

/// [`with_profile`], and the cluster group [`GROUP`] that pins the version, with its copy
/// [`COPY`].
fn with_group(api: MemoryApi) -> MemoryApi {
    let group = json!({"metadata": {"uid": GROUP, "name": "group-1"},
        "spec": {"type": "hostCluster", "clusterProfileTemplates": [holder_template(COPY)]}});
    with_profile(api, false)
        .with(group_route(GROUP), group)
        .with(
            post(&group_members_route(GROUP)),
            json!({"items": [], "listmeta": {"continue": ""}}),
        )
        .with(
            manifest_route(PROFILE, "secrets", COPY),
            entity(COPY, false),
        )
}

/// Assert that the record of `reference` holds neither [`SECRET`] nor [`DIGEST`]. `what` names the
/// record.
fn assert_record_masks(api: &MemoryApi, reference: &str, what: &str) {
    let record = snapshot_of(api, reference).unwrap().to_json(false).unwrap();
    for clear in [SECRET, DIGEST] {
        assert!(
            !record.contains(clear),
            "the record of {what} holds {clear:?}"
        );
    }
}

/// Assert that no file that `save` writes holds [`SECRET`] or [`DIGEST`].
fn assert_saved_masks(save: impl FnOnce(&Path)) {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path());
    assert_no_saved_file_holds(dir.path(), &[SECRET, DIGEST]);
}

#[test]
fn a_version_and_its_draft_mask_each_field_that_holds_the_digest_of_a_secret_manifest() {
    let quiet = Progress::silent();
    for draft in [false, true] {
        let api = with_profile(MemoryApi::new(), draft);
        let (reference, what) = if draft {
            (format!("{PROFILE}{DRAFT_SUFFIX}"), "the draft")
        } else {
            (PROFILE.to_string(), "the published version")
        };
        assert_record_masks(&api, &reference, what);
        let raw = Palette::new(&api).fetch_profile(PROFILE, &quiet).unwrap();
        assert_saved_masks(|dir| raw.save_dir(dir, "t0").unwrap());
    }
}

#[test]
fn a_cluster_an_edge_host_and_a_cluster_group_mask_each_field_that_holds_the_digest_of_a_secret_manifest()
 {
    let quiet = Progress::silent();
    let holders = [
        (
            SubjectKind::Cluster,
            CLUSTER_PREFIX,
            CLUSTER,
            with_cluster(MemoryApi::new()),
        ),
        (
            SubjectKind::EdgeHost,
            EDGE_HOST_PREFIX,
            HOST,
            with_edge_host(MemoryApi::new()),
        ),
        (
            SubjectKind::ClusterGroup,
            CLUSTER_GROUP_PREFIX,
            GROUP,
            with_group(MemoryApi::new()),
        ),
    ];
    for (kind, prefix, uid, api) in holders {
        let reference = format!("{prefix}{uid}");
        assert_record_masks(&api, &reference, &reference);
        let raw = Palette::new(&api).fetch_subject(kind, uid, &quiet).unwrap();
        assert_saved_masks(|dir| raw.save_dir(dir, "t0").unwrap());
    }
}
