//! The tests of the reads of Palette: the routes, the paging, and the documents they give.

use serde_json::json;

use super::*;
use crate::api::{MemoryApi, RawCluster, ReadErrors, routes};
use crate::closed_set::ClosedSet;
use crate::model::cloud::Cloud;
use crate::model::registry_kind::RegistryKind;
use crate::model::scope::ProfileScope;
use crate::reference::{LATEST, Ref, in_project};

fn listing() -> Value {
    json!({"items": [
        {"metadata": {"name": "aws-stack", "uid": "u1"}, "spec": {"version": "1.0.0"}},
        {"metadata": {"name": "aws-stack", "uid": "u2"}, "spec": {"version": "1.1.0"}},
    ]})
}

#[test]
fn the_copy_of_a_manifest_that_a_holder_keeps_reads_as_a_manifest_of_a_profile_does() {
    // the template of the holder names the copy, and the copy gives no content
    let templates = vec![json!({"uid": "p1", "packs": [
        {"name": "cfg", "manifests": [{"name": "app-config", "uid": "m9"}]}]})];
    let mut manifests = json!({"profiles": [{"spec": {"packs": [{"spec": {"name": "cfg"}}]}}]});
    let copy = json!({"metadata": {"name": "app-config-copy", "uid": "m9"},
        "spec": {"published": {"digest": "d9"}}});
    own_manifests(&templates, |_, _, _| Ok(copy.clone()), &mut manifests).unwrap();
    assert_eq!(
        manifests["profiles"][0]["spec"]["packs"][0]["spec"]["manifests"][0],
        json!({"name": "app-config", "uid": "m9", "digest": "d9", "content": ""}),
        "the name of the template and empty text, as a profile record has them"
    );
}

#[test]
fn a_name_and_a_version_that_two_app_profiles_have_are_ambiguous() {
    let api = MemoryApi::new().with(
        routes::APP_PROFILE_LISTING,
        json!({"appProfiles": [
            {"metadata": {"name": "shop", "uid": "ap2"}, "spec": {"version": "1.0.0"}},
            {"metadata": {"name": "shop", "uid": "ap1"}, "spec": {"version": "1.0.0"}},
            {"metadata": {"name": "shop", "uid": "ap0"}, "spec": {"version": "0.9.0"}},
        ]}),
    );
    let palette = Palette::new(api);
    for asked in ["1.0.0", crate::reference::LATEST] {
        let err = palette.resolve_app_profile("shop", asked).unwrap_err();
        assert!(
            matches!(&err, Error::AppProfileNameAmbiguous { version, uids, .. }
                if version == "1.0.0" && uids == &["ap1", "ap2"]),
            "{asked}: {err}"
        );
    }
    assert_eq!(palette.resolve_app_profile("shop", "0.9.0").unwrap(), "ap0");
    let err = palette.resolve_app_profile("shop", "2.0.0").unwrap_err();
    assert!(matches!(err, Error::AppProfileNotFound { .. }), "{err}");
}

#[test]
fn a_pack_name_and_a_registry_uid_go_into_the_path_of_the_tags_escaped() {
    // with no escape, a `/` in the name ends the segment, and a `?` starts the query
    let p = Palette::new(
        MemoryApi::new()
            .with(
                routes::pack_entity_route("a%2Fb%3Fc", "r%201"),
                routes::pack_entity_answer(&[("1.x", "pk-1")]),
            )
            .with(
                format!(
                    "{}?states=disabled",
                    routes::pack_entity_route("a%2Fb%3Fc", "r%201")
                ),
                routes::pack_entity_answer(&[]),
            )
            .with(
                format!(
                    "{}?filters=spec.name=a%2Fb%3Fc&limit=100&offset=100",
                    routes::PACKS
                ),
                json!({"items": [1]}),
            ),
    );
    assert_eq!(
        p.pack_tags("a/b?c", "r 1", None).unwrap()["tags"][0]["tag"],
        "1.x"
    );
    assert_eq!(
        p.pack_tags("a/b?c", "r 1", Some("disabled")).unwrap()["tags"],
        json!([])
    );
    assert_eq!(
        p.pack_listing_page("a/b?c", 100).unwrap()["items"],
        json!([1])
    );
    let err = p.pack_tags("a/b?c", "r 2", None).unwrap_err();
    assert!(matches!(err, Error::Api { status: 404, .. }), "{err}");
}

#[test]
fn the_registry_listings_read_the_metadata_and_the_summary_of_a_kind() {
    let p = Palette::new(
        MemoryApi::new()
            .with(routes::REGISTRY_LISTING, json!({"items": [1]}))
            .with(
                routes::registry_summary_route(RegistryKind::Pack),
                json!({"items": [2]}),
            )
            .with(
                routes::registry_summary_route(RegistryKind::Oci),
                json!({"items": [3]}),
            ),
    );
    assert_eq!(p.registry_metadata().unwrap()["items"], json!([1]));
    assert_eq!(
        p.registry_summary(RegistryKind::Pack).unwrap()["items"],
        json!([2])
    );
    assert_eq!(
        p.registry_summary(RegistryKind::Oci).unwrap()["items"],
        json!([3])
    );
}

#[test]
fn resolve_finds_the_exact_name_and_version() {
    let p = Palette::new(MemoryApi::new().with(routes::PROFILE_LISTING, listing()));
    assert_eq!(p.resolve("aws-stack", "1.1.0").unwrap(), "u2");
    let err = p.resolve("aws-stack", "9.9.9").unwrap_err();
    assert!(matches!(err, Error::ProfileNotFound { .. }));
    assert!(err.to_string().contains("'aws-stack' with version '9.9.9'"));
    // at tenant scope the listing advice is a dead end: the scope holds only tenant profiles
    assert!(
        err.to_string().contains("this is tenant scope"),
        "a miss at tenant scope asks for a project first: {err}"
    );

    // in a project, the listing is the right next command, and the name may be a pack's
    let in_project = Palette::new(
        MemoryApi::new()
            .with(routes::PROFILE_LISTING, listing())
            .in_project("p1"),
    );
    let err = in_project.resolve("aws-stack", "9.9.9").unwrap_err();
    assert!(
        err.to_string().contains("`strata list --pack aws-stack`"),
        "a miss in a project points at the listing: {err}"
    );
}

/// A listing in a project with a profile of the tenant and a profile of the project named
/// `aws-stack`, both at 1.1.1, and the document of each with its scope.
fn two_scopes() -> MemoryApi {
    MemoryApi::new()
            .in_project("p1")
            .with(
                routes::PROFILE_LISTING,
                json!({"items": [
                    {"metadata": {"name": "aws-stack", "uid": "u-tenant"}, "spec": {"version": "1.1.1"}},
                    {"metadata": {"name": "aws-stack", "uid": "u-project"}, "spec": {"version": "1.1.1"}},
                    {"metadata": {"name": "aws-stack", "uid": "u-old"}, "spec": {"version": "1.0.0"}},
                ]}),
            )
            .with(
                routes::profile_route("u-tenant"),
                json!({"metadata": {"uid": "u-tenant", "annotations": {"scope": "tenant"}}}),
            )
            .with(
                routes::profile_route("u-project"),
                json!({"metadata": {"uid": "u-project", "annotations": {"scope": "project"}}}),
            )
}

#[test]
fn a_name_and_version_that_two_scopes_answer_is_an_error_that_names_each_uid_with_its_scope() {
    let p = Palette::new(two_scopes());
    let err = p.resolve("aws-stack", "1.1.1").unwrap_err();
    assert_eq!(err.kind(), "profile-name-ambiguous");
    let Error::ProfileNameAmbiguous {
        name,
        version,
        profiles,
    } = &err
    else {
        panic!("{err}");
    };
    assert_eq!((name.as_str(), version.as_str()), ("aws-stack", "1.1.1"));
    assert_eq!(
        profiles
            .iter()
            .map(|p| (p.uid.as_str(), p.scope))
            .collect::<Vec<_>>(),
        [
            ("u-project", Some(ProfileScope::Project)),
            ("u-tenant", Some(ProfileScope::Tenant)),
        ],
        "by uid, each with the scope of its document"
    );
    assert!(
        err.to_string()
            .contains("u-project (project), u-tenant (tenant); give the uid"),
        "{err}"
    );
    // the version that one scope holds still resolves
    assert_eq!(p.resolve("aws-stack", "1.0.0").unwrap(), "u-old");
}

#[test]
fn latest_is_ambiguous_only_when_two_scopes_hold_the_highest_version() {
    let p = Palette::new(two_scopes());
    let err = p.resolve_latest("aws-stack").unwrap_err();
    assert!(matches!(err, Error::ProfileNameAmbiguous { .. }), "{err}");
    assert!(
        err.to_string().contains("with version '1.1.1'"),
        "the message names the highest version, not 'latest': {err}"
    );

    // two scopes hold an older version, and one holds the highest: no error
    let listing = json!({"items": [
        {"metadata": {"name": "aws-stack", "uid": "u-tenant"}, "spec": {"version": "1.0.0"}},
        {"metadata": {"name": "aws-stack", "uid": "u-project"}, "spec": {"version": "1.0.0"}},
        {"metadata": {"name": "aws-stack", "uid": "u-new"}, "spec": {"version": "1.1.0"}},
    ]});
    let p = Palette::new(MemoryApi::new().with(routes::PROFILE_LISTING, listing));
    assert_eq!(p.resolve_latest("aws-stack").unwrap(), "u-new");
}

#[test]
fn the_profile_search_gives_the_uid_of_each_version_of_a_scope_over_each_page() {
    let body = json!({
        "filter": {"scope": "tenant"},
        "sort": [{"field": "profileName", "order": "asc"}],
    });
    // a first page of 50 names, each with one version, and a second page of one name
    let names = |from: usize, n: usize| -> Vec<Value> {
        (from..from + n)
                .map(|i| {
                    json!({"metadata": {"name": format!("p{i}")},
                           "specSummary": {"versions": [{"version": "1.0.0", "uid": format!("u{i}")}]}})
                })
                .collect()
    };
    let api = MemoryApi::new()
        .with_post(
            routes::PROFILE_SEARCH,
            &body,
            json!({"items": names(0, 50), "listmeta": {"count": 51, "limit": 50, "offset": 0}}),
        )
        .with_post(
            &format!("{}&offset=50", routes::PROFILE_SEARCH),
            &body,
            json!({"items": [{"metadata": {"name": "p50"}, "specSummary": {"versions": [
                    {"version": "1.0.0", "uid": "u50"}, {"version": "2.0.0", "uid": "u50b"}]}}],
                       "listmeta": {"count": 51, "limit": 50, "offset": 50}}),
        );
    let uids = Palette::new(&api)
        .profile_uids_in_scope(ProfileScope::Tenant)
        .unwrap();
    assert_eq!(uids.len(), 52, "{uids:?}");
    assert!(uids.contains("u0") && uids.contains("u50") && uids.contains("u50b"));
    assert_eq!(api.posted().len(), 2, "two pages, two requests");

    // a Palette with no profile search answers 404, and the caller decides
    let err = Palette::new(MemoryApi::new())
        .profile_uids_in_scope(ProfileScope::System)
        .unwrap_err();
    assert!(matches!(err, Error::Api { status: 404, .. }), "{err}");
}

#[test]
fn latest_resolves_to_the_highest_version_that_is_not_a_pre_release() {
    let listing = json!({"items": [
        {"metadata": {"name": "aws-stack", "uid": "u1"}, "spec": {"version": "1.9.0"}},
        {"metadata": {"name": "aws-stack", "uid": "u2"}, "spec": {"version": "1.10.0"}},
        {"metadata": {"name": "aws-stack", "uid": "u4"}, "spec": {"version": "1.10.0-g0123456789ab"}},
        {"metadata": {"name": "aws-stack", "uid": "u5"}, "spec": {"version": "1.11.0-rc.1"}},
        {"metadata": {"name": "aws-stack", "uid": "u0"}, "spec": {"version": "1.2.0"}},
        {"metadata": {"name": "other", "uid": "u3"}, "spec": {"version": "9.0.0"}},
    ]});
    let p = Palette::new(MemoryApi::new().with(routes::PROFILE_LISTING, listing));
    assert_eq!(p.resolve_latest("aws-stack").unwrap(), "u2");
    assert_eq!(p.resolve("aws-stack", "latest").unwrap(), "u2");
    let err = p.resolve_latest("nope").unwrap_err();
    assert!(matches!(err, Error::ProfileNotFound { .. }), "{err}");
    assert!(err.to_string().contains("'nope'"));
    assert!(err.to_string().contains("'latest'"));
}

/// Issue #616. A field test recorded `1.1.8.develop` for `@latest`, in place of `1.1.10`. Palette
/// reads a version that does not parse as its first three numbers, and so does strata.
#[test]
fn latest_reads_a_version_that_does_not_parse_by_its_three_numbers_and_ties_two_equal_versions() {
    let listing = json!({"items": [
        {"metadata": {"name": "barney", "uid": "u1"}, "spec": {"version": "1.1.8"}},
        {"metadata": {"name": "barney", "uid": "u2"}, "spec": {"version": "1.1.8.develop"}},
        {"metadata": {"name": "barney", "uid": "u3"}, "spec": {"version": "1.1.10"}},
        {"metadata": {"name": "four", "uid": "u4"}, "spec": {"version": "10.4.0.1"}},
        {"metadata": {"name": "four", "uid": "u5"}, "spec": {"version": "10.5.0"}},
        {"metadata": {"name": "develop", "uid": "u6"}, "spec": {"version": "1.1.8"}},
        {"metadata": {"name": "develop", "uid": "u7"}, "spec": {"version": "1.1.8.develop"}},
        {"metadata": {"name": "two", "uid": "u8"}, "spec": {"version": "1.2"}},
        {"metadata": {"name": "two", "uid": "u9"}, "spec": {"version": "1.2.0"}},
    ]});
    let api = MemoryApi::new()
        .with(routes::PROFILE_LISTING, listing)
        .with(
            routes::profile_route("u8"),
            json!({"metadata": {"uid": "u8"}}),
        )
        .with(
            routes::profile_route("u9"),
            json!({"metadata": {"uid": "u9"}}),
        );
    let p = Palette::new(api);
    assert_eq!(p.resolve_latest("barney").unwrap(), "u3");
    assert_eq!(p.resolve_latest("four").unwrap(), "u5");
    // `1.1.8.develop` reads as `1.1.8`, and strata puts it below `1.1.8`
    assert_eq!(p.resolve_latest("develop").unwrap(), "u6");
    // `1.2` and `1.2.0` are one version, so no uid is the latest
    let err = p.resolve_latest("two").unwrap_err();
    assert_eq!(err.kind(), "profile-name-ambiguous", "{err}");
}

/// Issue #714. `1.2.develop` holds no three numbers, so Palette reads no version in it. Strata put
/// it above each version, and `@latest` took it over `1.10.0`. Now it is a pre-release of `1.2.0`,
/// as the crate `versions` orders it.
#[test]
fn latest_skips_a_text_with_no_three_numbers_while_the_name_has_a_version() {
    let listing = json!({"items": [
        {"metadata": {"name": "short", "uid": "u1"}, "spec": {"version": "1.2.develop"}},
        {"metadata": {"name": "short", "uid": "u2"}, "spec": {"version": "1.10.0"}},
        {"metadata": {"name": "short", "uid": "u3"}, "spec": {"version": "1.9.0"}},
        {"metadata": {"name": "barney", "uid": "u10"}, "spec": {"version": "1.1.8"}},
        {"metadata": {"name": "barney", "uid": "u11"}, "spec": {"version": "1.1.8.develop"}},
        {"metadata": {"name": "barney", "uid": "u12"}, "spec": {"version": "1.1.10"}},
        {"metadata": {"name": "barney", "uid": "u13"}, "spec": {"version": "1.2.develop"}},
        {"metadata": {"name": "rc", "uid": "u4"}, "spec": {"version": "1.2.develop"}},
        {"metadata": {"name": "rc", "uid": "u5"}, "spec": {"version": "1.0.0-rc.1"}},
        {"metadata": {"name": "texts", "uid": "u6"}, "spec": {"version": "1.2.develop"}},
        {"metadata": {"name": "texts", "uid": "u7"}, "spec": {"version": "1.10.develop"}},
        {"metadata": {"name": "word", "uid": "u14"}, "spec": {"version": "develop"}},
        {"metadata": {"name": "word", "uid": "u15"}, "spec": {"version": "1.2.develop"}},
        {"metadata": {"name": "vee", "uid": "u8"}, "spec": {"version": "v1.1.8.1"}},
        {"metadata": {"name": "vee", "uid": "u9"}, "spec": {"version": "1.1.8.1"}},
    ]});
    let api = MemoryApi::new()
        .with(routes::PROFILE_LISTING, listing)
        .with(
            routes::profile_route("u8"),
            json!({"metadata": {"uid": "u8"}}),
        )
        .with(
            routes::profile_route("u9"),
            json!({"metadata": {"uid": "u9"}}),
        );
    let p = Palette::new(api);
    assert_eq!(p.resolve_latest("short").unwrap(), "u2");
    assert_eq!(p.resolve_latest("barney").unwrap(), "u12");
    // with no version that is no pre-release, the highest pre-release is the answer
    assert_eq!(p.resolve_latest("rc").unwrap(), "u4");
    assert_eq!(p.resolve_latest("texts").unwrap(), "u7");
    // a text with no version is the answer only when no item holds a version
    assert_eq!(p.resolve_latest("word").unwrap(), "u15");
    // a `v` in front does not count, so `v1.1.8.1` and `1.1.8.1` are one version, as `v1.1.8` and
    // `1.1.8` are
    let err = p.resolve_latest("vee").unwrap_err();
    assert_eq!(err.kind(), "profile-name-ambiguous", "{err}");
}

#[test]
fn an_item_with_no_version_or_no_uid_is_not_a_version_of_the_name() {
    // the one parse keeps each item of the listing. A resolve skips an item with no version or
    // no uid, so a name with no other item is profile-not-found, not an empty uid.
    let listing = json!({"items": [
        {"metadata": {"name": "x"}},
        {"metadata": {"name": "y", "uid": "u1"}},
        {"metadata": {"name": "y"}, "spec": {"version": "2.0.0"}},
        {"metadata": {"name": "y", "uid": "u2"}, "spec": {"version": "1.0.0"}},
    ]});
    let p = Palette::new(MemoryApi::new().with(routes::PROFILE_LISTING, listing));
    let err = p.resolve_latest("x").unwrap_err();
    assert!(matches!(err, Error::ProfileNotFound { .. }), "{err}");
    assert_eq!(p.resolve_latest("y").unwrap(), "u2");
    assert_eq!(p.resolve("y", "1.0.0").unwrap(), "u2");
    let err = p.resolve("y", "2.0.0").unwrap_err();
    assert!(matches!(err, Error::ProfileNotFound { .. }), "{err}");
}

#[test]
fn fetch_profile_tolerates_a_missing_variables_endpoint_only() {
    let base = MemoryApi::new()
        .with(
            routes::profile_route("u1"),
            json!({"metadata": {"uid": "u1"}}),
        )
        .with(
            routes::manifests_route("u1"),
            json!({"spec": {"packs": []}}),
        );
    let raw = Palette::new(base.clone())
        .fetch_profile("u1", &Progress::silent())
        .unwrap();
    assert_eq!(raw.variables, json!({"variables": []}));

    let err = Palette::new(base.failing(routes::variables_route("u1"), 500, "boom"))
        .fetch_profile("u1", &Progress::silent())
        .unwrap_err();
    assert!(matches!(err, Error::Api { status: 500, .. }), "{err}");
}

#[test]
fn a_uid_with_a_slash_goes_into_each_route_escaped() {
    // with no escape, a `/` in a uid ends the segment, and a `?` starts the query
    assert_eq!(
        route(PROFILES, &["a/b", "packs", "x?y"]),
        "/v1/clusterprofiles/a%2Fb/packs/x%3Fy"
    );
    let (uid, escaped) = ("a/b", "a%2Fb");
    let p = Palette::new(
        MemoryApi::new()
            .with(
                routes::cluster_route(escaped),
                json!({"metadata": {"uid": uid}}),
            )
            .with(
                routes::cluster_resolved_values_route(escaped),
                json!({"profiles": []}),
            )
            .with(
                routes::cluster_notifications_route(escaped),
                json!({"items": [1], "listmeta": {"continue": ""}}),
            )
            .with(
                routes::profile_route(escaped),
                json!({"metadata": {"uid": uid}}),
            )
            .with(
                routes::manifests_route(escaped),
                json!({"spec": {"packs": []}}),
            )
            .with(routes::variables_route(escaped), json!({"variables": []})),
    );
    let doc = p.subject_document(SubjectKind::Cluster, uid).unwrap();
    assert_eq!(text(&doc, "/metadata/uid"), uid);
    let values = p.resolved_values(SubjectKind::Cluster, uid).unwrap();
    assert_eq!(values["profiles"], json!([]));
    assert_eq!(p.cluster_notifications(uid).unwrap(), vec![json!(1)]);
    assert_eq!(
        text(&p.profile_document(uid).unwrap(), "/metadata/uid"),
        uid
    );
    let raw = p.fetch_profile(uid, &Progress::silent()).unwrap();
    assert_eq!(raw.variables, json!({"variables": []}));
}

#[test]
fn one_pager_walks_a_get_listing_and_a_post_search_by_continue() {
    let notifications = routes::cluster_notifications_route("c1");
    let search = routes::EDGE_HOST_SEARCH;
    let api = MemoryApi::new()
        .with(
            &notifications,
            json!({"items": [1, 2], "listmeta": {"continue": "t1"}}),
        )
        .with(
            format!("{notifications}?continue=t1"),
            json!({"items": [3], "listmeta": {"continue": ""}}),
        )
        .with(
            routes::post(search),
            json!({"items": [4], "listmeta": {"continue": "t 2"}}),
        )
        .with(
            format!("{}&continue=t%202", routes::post(search)),
            json!({"items": null, "listmeta": {"continue": "t3"}}),
        );
    let p = Palette::new(&api);
    assert_eq!(
        p.cluster_notifications("c1").unwrap(),
        vec![json!(1), json!(2), json!(3)]
    );
    // a page with no items ends the search, also with a token
    assert_eq!(p.edge_hosts().unwrap(), vec![json!(4)]);
    assert_eq!(api.posted().len(), 2);
    assert_eq!(page_after("/v1/x", ""), "/v1/x");
    assert_eq!(page_after("/v1/x", "a b"), "/v1/x?continue=a%20b");
    assert_eq!(
        page_after("/v1/x?limit=50", "t"),
        "/v1/x?limit=50&continue=t"
    );
}

#[test]
fn fetch_subject_reads_each_kind_by_uid_and_then_by_name_after_a_404() {
    // the three kinds share one lookup: the uid first, then the one object of the name
    let templates =
        |uid: &str| json!({"metadata": {"uid": uid}, "spec": {"clusterProfileTemplates": []}});
    let api = MemoryApi::new()
        .with(
            routes::CLUSTER_LISTING,
            json!([{"metadata": {"name": "lab", "uid": "c1"}}]),
        )
        .with(
            routes::CLUSTER_SEARCH_SCHEMA,
            json!({"schema": {"properties": []}}),
        )
        .with(routes::cluster_route("c1"), templates("c1"))
        .with(
            routes::cluster_manifests_route("c1"),
            json!({"profiles": []}),
        )
        .with(routes::cluster_variables_route("c1"), json!([]))
        .with(
            routes::GROUP_LISTING,
            json!({"items": [{"name": "dev", "uid": "g1"}]}),
        )
        .with(routes::group_route("g1"), templates("g1"))
        .with(
            routes::post(routes::EDGE_HOST_SEARCH),
            json!({"items": [{"metadata": {"name": "store", "uid": "e1"}}],
                    "listmeta": {"continue": ""}}),
        )
        .with(routes::edge_host_route("e1"), templates("e1"));
    let p = Palette::new(&api);
    let quiet = Progress::silent();
    for (kind, name, uid) in [
        (SubjectKind::Cluster, "lab", "c1"),
        (SubjectKind::ClusterGroup, "dev", "g1"),
        (SubjectKind::EdgeHost, "store", "e1"),
    ] {
        let by_uid = p.fetch_subject(kind, uid, &quiet).unwrap();
        assert_eq!(text(&by_uid.cluster, "/metadata/uid"), uid);
        let by_name = p.fetch_subject(kind, name, &quiet).unwrap();
        assert_eq!(text(&by_name.cluster, "/metadata/uid"), uid);
        let err = p.fetch_subject(kind, "nope", &quiet).unwrap_err();
        let expected = match kind {
            SubjectKind::Cluster => "cluster-not-found",
            SubjectKind::ClusterGroup => "cluster-group-not-found",
            SubjectKind::EdgeHost => "edge-host-not-found",
        };
        assert_eq!(err.kind(), expected, "{err}");
    }
    // another error of the document by uid returns, and strata tries no name
    let lookups = api.calls(routes::CLUSTER_LISTING);
    let broken = api.clone().failing(routes::cluster_route("c9"), 500, "{}");
    let err = Palette::new(&broken)
        .fetch_subject(SubjectKind::Cluster, "c9", &quiet)
        .unwrap_err();
    assert!(matches!(err, Error::Api { status: 500, .. }), "{err}");
    assert_eq!(broken.calls(routes::CLUSTER_LISTING), lookups);
}

#[test]
fn the_pack_the_cloud_account_and_the_events_of_a_cluster_go_into_the_path_escaped() {
    // with no escape, a `/` in a uid ends the segment, and a `?` starts the query
    let p = Palette::new(
        MemoryApi::new()
            .with(
                routes::pack_route("a%2Fb%3Fc"),
                json!({"metadata": {"uid": "a/b?c"}}),
            )
            .with(
                routes::cloud_account_route(Cloud::Aws.as_str(), "a%2Fb%3Fc"),
                json!({"metadata": {"uid": "a/b?c"}}),
            )
            .with(
                routes::cluster_events_route("a%2Fb%3Fc"),
                json!({"items": [1, 2]}),
            ),
    );
    assert_eq!(
        text(&p.pack_document("a/b?c").unwrap(), "/metadata/uid"),
        "a/b?c"
    );
    assert_eq!(
        text(&p.cloud_account("aws", "a/b?c").unwrap(), "/metadata/uid"),
        "a/b?c"
    );
    assert_eq!(p.cluster_events("a/b?c").unwrap(), vec![json!(1), json!(2)]);
    let err = p.cloud_account("gcp", "a/b?c").unwrap_err();
    assert!(matches!(err, Error::Api { status: 404, .. }), "{err}");
}

#[test]
fn the_events_of_a_cluster_with_items_null_or_with_no_items_are_an_empty_list() {
    let events = routes::cluster_events_route("c1");
    for answer in [json!({"items": null}), json!({}), json!({"items": {}})] {
        let p = Palette::new(MemoryApi::new().with(&events, answer.clone()));
        assert!(p.cluster_events("c1").unwrap().is_empty(), "{answer}");
    }
}

#[test]
fn the_path_functions_give_the_route_that_the_read_sends() {
    assert_eq!(
        subject_path(SubjectKind::Cluster, "a/b"),
        routes::cluster_route("a%2Fb")
    );
    assert_eq!(
        subject_path(SubjectKind::EdgeHost, "u1"),
        routes::edge_host_route("u1")
    );
    assert_eq!(
        cluster_summary_path("u1"),
        routes::cluster_summary_route("u1")
    );
    assert_eq!(
        cluster_events_path("u1"),
        routes::cluster_events_route("u1")
    );
    // the read sends the route of the helper, which is the path that the function gives
    let (summary, cluster) = (
        routes::cluster_summary_route("u1"),
        routes::cluster_route("u1"),
    );
    let api = MemoryApi::new()
        .with(summary.as_str(), json!({"status": {}}))
        .with(cluster.as_str(), json!({"spec": {}}));
    let p = Palette::new(&api);
    p.fetch_cluster_summary("u1").unwrap();
    p.subject_document(SubjectKind::Cluster, "u1").unwrap();
    assert_eq!(api.calls(&summary), 1);
    assert_eq!(api.calls(&cluster), 1);
}

#[test]
fn the_variables_of_a_cluster_come_with_a_flag_for_a_missing_route() {
    let entries = json!([{"profileUid": "p1", "variables": [{"name": "a", "value": "1"}]}]);
    let api = MemoryApi::new()
        .with(
            routes::cluster_route("c1"),
            json!({"metadata": {"uid": "c1"}}),
        )
        .with(routes::cluster_variables_route("c1"), entries.clone());
    let read = Palette::new(&api)
        .cluster_variables("c1", &Progress::silent())
        .unwrap();
    assert_eq!(
        read,
        VariablesRead {
            answer: entries,
            route_missing: false
        }
    );
    // an older Palette answers 404 or 405 for the route: no variable, and the flag
    for status in [404, 405] {
        let older = MemoryApi::new()
            .with(
                routes::cluster_route("c1"),
                json!({"metadata": {"uid": "c1"}}),
            )
            .failing(routes::cluster_variables_route("c1"), status, "{}");
        let read = Palette::new(&older)
            .cluster_variables("c1", &Progress::silent())
            .unwrap();
        assert_eq!(
            read,
            VariablesRead {
                answer: json!([]),
                route_missing: true
            },
            "{status}"
        );
    }
    // a cluster that Palette does not have is an error, and so is any other failure
    let gone = MemoryApi::new();
    let err = Palette::new(&gone)
        .cluster_variables("c1", &Progress::silent())
        .unwrap_err();
    assert!(matches!(err, Error::Api { status: 404, .. }), "{err}");
    let broken = MemoryApi::new().failing(routes::cluster_variables_route("c1"), 500, "boom");
    let err = Palette::new(&broken)
        .cluster_variables("c1", &Progress::silent())
        .unwrap_err();
    assert!(matches!(err, Error::Api { status: 500, .. }), "{err}");
}

#[test]
fn each_validate_request_of_the_client_goes_to_the_route_that_the_codes_name() {
    use crate::api::Method;
    use crate::api::codes::ValidateRoute;

    let api = MemoryApi::new();
    let p = Palette::new(&api);
    let body = json!({});
    // the answers are 404: the requests are what the test reads
    let _ = p.validate_packs("u1", &body);
    let _ = p.validate_profile_packs(None, &body);
    let _ = p.validate_profile_packs(Some("u2"), &body);
    let _ = p.validate_profile_import(&body);
    let mut routes: Vec<_> = api
        .posted()
        .iter()
        .map(|(path, _)| ValidateRoute::of(Method::Post, path))
        .collect();
    // the name route is a GET: the 404 error holds the method and the path with the query that the
    // client sent
    let err = p.validate_profile_name("a b", "1.0.0").unwrap_err();
    let Error::Api { method, path, .. } = err else {
        panic!("the answer is a 404");
    };
    assert!(path.contains("?name=a%20b&version=1.0.0"), "{path}");
    routes.push(ValidateRoute::of(method, &path));
    assert_eq!(
        routes,
        [
            Some(ValidateRoute::ClusterPacks),
            Some(ValidateRoute::ProfilePacks),
            Some(ValidateRoute::ProfilePacks),
            Some(ValidateRoute::ProfileImport),
            Some(ValidateRoute::ProfileName),
        ]
    );
}

#[test]
fn the_copy_of_a_manifest_goes_into_a_pack_whose_spec_is_not_an_object() {
    let templates = vec![json!({"uid": "p1", "packs": [
        {"name": "cfg", "manifests": [{"name": "app-config", "uid": "m9"}]}]})];
    let mut manifests = json!({"profiles": [{"spec": {"packs": [
        {"metadata": {"name": "cfg"}, "spec": 5}]}}]});
    let copy = json!({"metadata": {"name": "app-config-copy", "uid": "m9"}});
    own_manifests(&templates, |_, _, _| Ok(copy.clone()), &mut manifests).unwrap();
    assert_eq!(
        manifests["profiles"][0]["spec"]["packs"][0]["spec"]["manifests"][0]["uid"],
        "m9"
    );
}

#[test]
fn the_update_that_waits_goes_into_a_cluster_whose_spec_is_not_an_object() {
    let api = MemoryApi::new().with(
        format!("{}/profileUpdates", routes::cluster_route("c1")),
        json!({"profiles": []}),
    );
    let raw = RawCluster {
        cluster: json!({"metadata": {"uid": "c1"}, "spec": "junk"}),
        manifests: Value::Null,
        variables: Value::Null,
        variables_unavailable: false,
        project_uid: None,
        fetched_at: None,
        notifications: None,
        repave: None,
        resolved_values: None,
        cloud_config: None,
        rbacs: None,
        namespaces: None,
        errors: ReadErrors::default(),
    };
    let pending = Palette::new(api).with_pending(raw).unwrap();
    assert_eq!(
        pending.cluster["spec"]["clusterProfileTemplates"],
        json!([])
    );
}

#[test]
fn a_listing_whose_next_page_is_the_page_it_is_ends_there_and_does_not_ask_again() {
    let palette = Palette::new(MemoryApi::new());
    let asked = std::cell::Cell::new(0);
    let page = json!({"items": [{"metadata": {"uid": "a"}}], "listmeta": {"continue": "tok"}});
    let items = palette
        .each_continue_page("/v1/things", take_items, |_| {
            asked.set(asked.get() + 1);
            assert!(asked.get() < 10, "the walk asks for the same page for ever");
            Ok(page.clone())
        })
        .unwrap();
    assert_eq!(
        asked.get(),
        2,
        "the first page, and the page that the token names"
    );
    assert_eq!(items.len(), 2);
}

#[test]
fn a_listing_by_offset_ends_at_a_page_that_starts_with_the_item_the_page_before_started_with() {
    let palette = Palette::new(MemoryApi::new());
    let asked = std::cell::Cell::new(0);
    let full = json!({"items": [{"uid": "a"}, {"uid": "b"}], "listmeta": {"count": 1_000_000}});
    let mut seen = Vec::new();
    palette
        .each_offset_page(
            2,
            |_| {
                asked.set(asked.get() + 1);
                assert!(asked.get() < 10, "the walk asks for the same page for ever");
                Ok(full.clone())
            },
            |item| {
                seen.push(item);
                true
            },
        )
        .unwrap();
    assert_eq!(asked.get(), 2, "the second page repeats the first");
    assert_eq!(seen.len(), 2, "the repeated page gives no item");
}

#[test]
fn each_template_of_a_route_that_gives_a_closed_set_starts_from_its_collection() {
    assert_eq!(PROFILE_TEMPLATE, format!("{PROFILES}/{{uid}}"));
    assert_eq!(CLUSTER_TEMPLATE, format!("{CLUSTERS}/{{uid}}"));
    assert_eq!(
        OCI_SUMMARY_TEMPLATE,
        route(REGISTRIES, &[RegistryKind::Oci.as_str(), "summary"])
    );
}

/// Issue #625. `@latest` of a profile and of an app profile gives the uid of the version that it
/// takes. It also gives the highest pre-release above it, which it skips. An exact version skips
/// nothing.
#[test]
fn latest_of_a_profile_and_of_an_app_profile_names_the_pre_release_that_it_skips() {
    let listed = |(name, uid, version): &(&str, &str, &str)| json!({"metadata": {"name": name, "uid": uid}, "spec": {"version": version}});
    let items: Vec<Value> = [
        ("barney", "u1", "1.0.0"),
        ("barney", "u2", "1.0.1-mr2.770685"),
        ("barney", "u3", "1.0.1-mr1.770600"),
        ("hotfix", "u4", "2.2.8"),
        ("hotfix", "u5", "2.2.8-hotfix"),
    ]
    .iter()
    .map(listed)
    .collect();
    let api = MemoryApi::new()
        .with(routes::PROFILE_LISTING, json!({"items": items}))
        .with(routes::APP_PROFILE_LISTING, json!({"appProfiles": items}));
    let p = Palette::new(api);
    let pick = |found: profiles::PickedUid| {
        let skipped = found.picked.skipped;
        (found.uid, found.picked.version, skipped)
    };
    let want = |uid: &str, version: &str, skipped: Option<&str>| {
        (
            uid.to_string(),
            version.to_string(),
            skipped.map(str::to_string),
        )
    };
    let barney = want("u1", "1.0.0", Some("1.0.1-mr2.770685"));
    // `2.2.8-hotfix` is below `2.2.8` by SemVer, so `@latest` skips nothing above `2.2.8`
    let hotfix = want("u4", "2.2.8", None);
    assert_eq!(pick(p.latest("barney").unwrap()), barney);
    assert_eq!(pick(p.app_profile_at("barney", LATEST).unwrap()), barney);
    assert_eq!(pick(p.latest("hotfix").unwrap()), hotfix);
    assert_eq!(pick(p.app_profile_at("hotfix", LATEST).unwrap()), hotfix);
    let exact = p.app_profile_at("barney", "1.0.0").unwrap();
    assert_eq!(pick(exact), want("u1", "1.0.0", None));
}

#[test]
fn a_uid_that_palette_does_not_have_and_that_is_a_profile_name_gives_its_versions_and_latest() {
    // a profile of the tenant and a profile of the project hold 1.0.0, and the versions read in the
    // order of a version
    let api = MemoryApi::new()
        .with(
            routes::PROFILE_LISTING,
            json!({"items": [
                {"metadata": {"name": "aws-stack", "uid": "u3"}, "spec": {"version": "1.10.0"}},
                {"metadata": {"name": "aws-stack", "uid": "u1"}, "spec": {"version": "1.0.0"}},
                {"metadata": {"name": "aws-stack", "uid": "u4"}, "spec": {"version": "1.0.0"}},
                {"metadata": {"name": "aws-stack", "uid": "u2"}, "spec": {"version": "1.9.0"}},
                {"metadata": {"name": "other", "uid": "u5"}, "spec": {"version": "2.0.0"}},
            ]}),
        )
        .with(
            routes::profile_route("u1"),
            json!({"metadata": {"uid": "u1"}}),
        );
    let p = Palette::new(&api);
    let read =
        |reference: &Ref, id: &str| p.or_name_with_no_version(reference, p.profile_document(id));
    let uid = |id: &str| Ref::Uid(id.to_string());
    let draft = |id: &str| Ref::Draft {
        id: id.to_string(),
        version: None,
    };
    let cases = [
        (
            uid("aws-stack"),
            "aws-stack@1.0.0, aws-stack@1.9.0, aws-stack@1.10.0",
            "aws-stack@latest",
        ),
        (
            draft("aws-stack"),
            "aws-stack@1.0.0@draft, aws-stack@1.9.0@draft, aws-stack@1.10.0@draft",
            "aws-stack@latest@draft",
        ),
    ];
    // a ref in a project gets each ref in that project, so a copy of one reads there
    let in_dev = |r: &str| in_project("dev", r);
    let in_dev_cases = cases.clone().map(|(reference, refs, latest)| {
        let refs: Vec<String> = refs.split(", ").map(in_dev).collect();
        let reference = Ref::InProject {
            project: "dev".into(),
            reference: Box::new(reference),
        };
        (reference, refs.join(", "), in_dev(latest))
    });
    let cases = cases.map(|(reference, refs, latest)| (reference, refs.into(), latest.into()));
    for (reference, refs, latest) in cases.into_iter().chain(in_dev_cases) {
        let err = read(&reference, "aws-stack").unwrap_err();
        assert_eq!(err.kind(), "usage", "{err}");
        assert_eq!(
            err.to_string(),
            format!(
                "'aws-stack' is a profile name with no version. Strata reads a ref with no version \
                 as a uid, and Palette has no profile with that uid. Give one of the versions: \
                 {refs}. Or give {latest}, the highest version that is not a pre-release"
            )
        );
    }
    assert_eq!(api.calls(routes::PROFILE_LISTING), 4);
    // a name that no profile has keeps the 404 of Palette
    let err = read(&uid("barney"), "barney").unwrap_err();
    assert!(matches!(err, Error::Api { status: 404, .. }), "{err}");
    // a uid that Palette has, a 404 of another route, and a ref with a version read no listing
    assert_eq!(read(&uid("u1"), "u1").unwrap()["metadata"]["uid"], "u1");
    let manifests = p.profile_pack_manifests("aws-stack");
    let err = p
        .or_name_with_no_version(&uid("aws-stack"), manifests)
        .unwrap_err();
    assert!(matches!(err, Error::Api { status: 404, .. }), "{err}");
    let named = Ref::NameVersion {
        name: "aws-stack".into(),
        version: "9.9.9".into(),
    };
    let err = read(&named, "aws-stack").unwrap_err();
    assert!(matches!(err, Error::Api { status: 404, .. }), "{err}");
    assert_eq!(api.calls(routes::PROFILE_LISTING), 5);
}

#[test]
fn the_project_of_a_text_is_the_project_with_that_uid_else_the_project_with_that_name() {
    // a name can be the uid of another project: the uid has priority
    let api = MemoryApi::new().with(
        routes::PROJECT_LISTING,
        json!({"items": [
            {"metadata": {"name": "prod", "uid": "p-prod"}},
            {"metadata": {"name": "p-prod", "uid": "p-other"}},
        ]}),
    );
    let palette = Palette::new(api);
    assert_eq!(palette.project_uid_of("p-prod").unwrap(), "p-prod");
    assert_eq!(palette.project_uid_of("prod").unwrap(), "p-prod");
    assert_eq!(palette.project_uid_of("p-other").unwrap(), "p-other");
    let err = palette.project_uid_of("staging").unwrap_err();
    assert!(
        matches!(&err, Error::ProjectNotFound { name, available, .. }
            if name == "staging" && available == &["p-prod", "prod"]),
        "{err}"
    );
    // a name of the listing is no uid for --project-name
    assert!(palette.project_uid_named("p-other").is_err());
}

#[test]
fn a_project_that_no_project_has_is_named_as_a_uid_for_a_text_of_a_uid_and_else_as_a_name() {
    let api = MemoryApi::new().with(
        routes::PROJECT_LISTING,
        json!({"items": [{"metadata": {"name": "prod", "uid": "64f20000000000000000a0d2"}}]}),
    );
    let palette = Palette::new(api);
    let uid = "64f20000000000000000a0ff";
    let words = |err: Error| err.to_string().split(" that ").next().unwrap().to_string();
    assert_eq!(
        words(palette.project_uid_of("staging").unwrap_err()),
        "no project named 'staging'"
    );
    assert_eq!(
        words(palette.project_uid_of(uid).unwrap_err()),
        format!("no project with the uid '{uid}'")
    );
    // --project-name reads a name, also a text with the form of a uid
    assert_eq!(
        words(palette.project_uid_named(uid).unwrap_err()),
        format!("no project named '{uid}'")
    );
}
