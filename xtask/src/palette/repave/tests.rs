//! The tests of the answer that the stand-in builds for the repave route of a cluster.

use std::net::TcpListener;
use std::path::Path;

use serde_json::{Value, json};
use strata::api::{HttpApi, Palette};
use strata::config::Config;
use strata::model::repave::PaletteRepaveReason;
use strata::ops;
use strata::snapshot::{AppliedProfile, Snapshot};

use super::*;
use crate::common_palette::{PackFixture, cluster_manifests_route};
use crate::palette::serve_on;
use crate::tenant::{Tenant, file_route, manifests_route, profile_route, variables_route};

/// The project of the tenant.
const PROJECT: &str = "p-repave";
/// The cluster, which runs [`RUNS`].
const CLUSTER: &str = "c1a5000000000000000000c9";
/// The version that the cluster runs. Its Kubernetes pack reads the variable `max_age`.
const RUNS: &str = "64e0000000000000000001a0";
/// Another version with the text of the OS and Kubernetes packs of [`RUNS`], and another value of
/// the CNI pack.
const SAME: &str = "64e0000000000000000001a1";
/// Another version with another kubeadm command.
const KEY: &str = "64e0000000000000000001a2";
/// Another version whose kubeadm command reads the variable `max_age`.
const VARIABLE: &str = "64e0000000000000000001a3";
/// Another version with another Kubernetes version.
const BUMP: &str = "64e0000000000000000001a4";

/// The macro of the variable `max_age`.
fn max_age() -> String {
    format!("{{{{ {VARIABLE_PREFIX}max_age }}}}")
}

/// The values of the Kubernetes pack, with the kubeadm command `command`. An argument of the API
/// server reads the variable `max_age`.
fn k8s_values(command: &str) -> String {
    format!(
        "kubeadmconfig:\n  apiServer:\n    extraArgs:\n      audit-log-maxage: \"{}\"\n  \
         postKubeadmCommands:\n    - {command}\n",
        max_age()
    )
}

/// The value that the cluster gives `max_age`. Its default is another value.
const CLUSTER_MAX_AGE: &str = "90";

/// Publish the version `uid` of the profile `lab-stack` in `tenant`, with the packs of the OS, the
/// Kubernetes, and the CNI layer, and the variable `max_age` with the default `30`.
fn publish(tenant: &Tenant, uid: &str, version: &str, k8s: (&str, &str), cni: &str) {
    let packs = [
        PackFixture::public("ubuntu-aws", "os", "22.04", "pk-os", "", "os: {}\n"),
        PackFixture::public("kubernetes", "k8s", k8s.0, "pk-k8s", "", k8s.1),
        PackFixture::public("cni-calico", "cni", "3.28.0", "pk-cni", "", cni),
    ];
    let metadata = json!({"uid": uid, "name": "lab-stack", "annotations": {"scope": "project"}});
    let refs: Vec<Value> = packs.iter().map(|p| p.pack_ref(&[])).collect();
    let published = json!({"cloudType": "aws", "type": "cluster", "packs": refs});
    tenant.put(
        PROJECT,
        &profile_route(uid),
        &json!({"metadata": metadata, "spec": {"version": version, "published": published},
            "status": {"isPublished": true}}),
    );
    let entries: Vec<Value> = packs.iter().map(|p| p.pack_manifests(vec![])).collect();
    tenant.put(
        PROJECT,
        &manifests_route(uid),
        &json!({"metadata": metadata, "spec": {"packs": entries}}),
    );
    let variable = json!({"name": "max_age", "defaultValue": "30", "format": "string",
        "inputType": "text", "required": false, "hidden": false, "immutable": false,
        "isSensitive": false, "options": []});
    tenant.put(
        PROJECT,
        &variables_route(uid),
        &json!({"variables": [variable]}),
    );
}

/// The tenant of the tests: the cluster runs [`RUNS`] with `max_age` [`CLUSTER_MAX_AGE`], and
/// each other version is published.
fn tenant(dir: &Path) -> Tenant {
    let tenant = Tenant::new(dir, Path::new("/nowhere"));
    let k8s = |command: &str| ("1.30.4", k8s_values(command));
    let variable = format!("echo {}", max_age());
    for (uid, version, (k8s_version, values), cni) in [
        (RUNS, "1.0.0", k8s("echo one"), "a: 1\n"),
        (SAME, "1.0.1", k8s("echo one"), "a: 2\n"),
        (KEY, "1.0.2", k8s("echo two"), "a: 1\n"),
        (VARIABLE, "1.0.3", k8s(&variable), "a: 1\n"),
        (BUMP, "1.0.4", ("1.31.0", k8s_values("echo one")), "a: 1\n"),
    ] {
        publish(&tenant, uid, version, (k8s_version, &values), cni);
    }
    tenant.cluster(
        PROJECT,
        CLUSTER,
        "payments",
        &[RUNS],
        &[("max_age", CLUSTER_MAX_AGE)],
    );
    tenant
}

/// The document of `route` in the tenant.
fn document(tenant: &Tenant, route: &str) -> Value {
    let text = std::fs::read_to_string(tenant.doc(PROJECT, &file_route(route))).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The record of the cluster, or of the profile version `uid`, from its documents in the tenant,
/// as `snapshot` writes it from a saved directory.
fn record(tenant: &Tenant, dir: &Path, uid: Option<&str>) -> Snapshot {
    let files = match uid {
        Some(uid) => [
            ("profile.json", crate::common_palette::profile_route(uid)),
            (
                "manifests.json",
                crate::common_palette::manifests_route(uid),
            ),
            (
                "variables.json",
                crate::common_palette::variables_route(uid),
            ),
        ],
        None => [
            ("cluster.json", cluster_route(CLUSTER)),
            ("manifests.json", cluster_manifests_route(CLUSTER)),
            ("variables.json", cluster_variables_route(CLUSTER)),
        ],
    };
    let saved = dir.join(uid.unwrap_or(CLUSTER));
    std::fs::create_dir_all(&saved).unwrap();
    for (file, route) in files {
        let text = serde_json::to_string(&document(tenant, &route)).unwrap();
        std::fs::write(saved.join(file), text).unwrap();
    }
    ops::snapshot_from_dir(&saved, uid.unwrap_or("cluster"), "2026-09-17T09:30:00Z").unwrap()
}

/// A client of the stand-in on the files under `root`, in [`PROJECT`].
fn client(root: &Path) -> HttpApi {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let root = root.to_path_buf();
    std::thread::spawn(move || serve_on(&root, &listener));
    HttpApi::new(Config::new(url, "a-key").with_project(PROJECT))
}

/// The code, the pack, the keys, and the keys from a variable of each reason.
fn said(reasons: &[PaletteRepaveReason]) -> Vec<(String, String, Vec<String>, Vec<String>)> {
    reasons
        .iter()
        .map(|r| {
            let (code, pack) = (r.code.clone(), r.pack.clone());
            (code, pack, r.keys.clone(), r.variable_keys.clone())
        })
        .collect()
}

#[test]
fn a_move_to_a_version_with_the_same_text_and_a_variable_of_the_cluster_repaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let tenant = tenant(&dir.path().join("served"));
    let api = client(tenant.root());
    let palette = Palette::new(&api);
    let cluster = record(&tenant, dir.path(), None);
    let ask = |uid: &str| {
        let target = record(&tenant, dir.path(), Some(uid));
        let level = ops::compare(&cluster, &target, "t1").summary.max_impact;
        ops::palette_repave(&palette, &cluster, &target, level).unwrap()
    };
    let keys = |k: &[&str]| k.iter().map(|k| k.to_string()).collect::<Vec<_>>();

    // the same OS and Kubernetes text, and another CNI value: strata names the profile that the
    // cluster runs, so the variable gets the value of the cluster on both sides (#1134)
    let r = ask(SAME);
    assert!(!r.required, "{:?}", r.reasons);
    // another kubeadm command repaves, with its key
    let r = ask(KEY);
    assert_eq!(
        said(&r.reasons),
        [(
            "PackValuesUpdated".into(),
            "kubernetes".into(),
            keys(&[POST_KUBEADM_COMMANDS]),
            vec![],
        )]
    );
    // a command that reads the variable gets the value of the cluster, and strata marks its key
    let r = ask(VARIABLE);
    let key = keys(&[POST_KUBEADM_COMMANDS]);
    assert_eq!(
        said(&r.reasons),
        [(
            "PackValuesUpdated".into(),
            "kubernetes".into(),
            key.clone(),
            key
        )]
    );
    // another Kubernetes version: strata names the version by its uid, and Palette compares the
    // versions first
    let r = ask(BUMP);
    assert_eq!(r.reasons[0].code, "PackUpgraded");
    assert_eq!(
        r.reasons[0].message,
        "Pack 'kubernetes' is upgraded '1.30.4' -> '1.31.0'"
    );

    // the body that names the version by its uid alone gives each variable its default, so the
    // same text repaves at the key that reads the variable, as on the host
    let doc = document(&tenant, &cluster_route(CLUSTER));
    let same = record(&tenant, dir.path(), Some(SAME));
    let body = ops::validate_body(&AppliedProfile::of_cluster(&doc), &same);
    let answer = palette.validate_repave(CLUSTER, &body).unwrap();
    assert_eq!(answer["isRepaveRequired"], true, "{answer}");
    assert_eq!(
        answer["reasons"][0]["pack"]["diffConfigKeys"],
        json!(["kubeadmconfig.apiServer.extraArgs.audit-log-maxage"])
    );
}

#[test]
fn a_file_of_the_route_gives_its_own_answer() {
    let dir = tempfile::tempdir().unwrap();
    let tenant = tenant(dir.path());
    let fixed = json!({"isRepaveRequired": false, "reasons": []});
    tenant.put(
        PROJECT,
        &file_route(&cluster_validate_repave_route(CLUSTER)),
        &fixed,
    );
    let api = client(tenant.root());
    let body = json!({"profiles": [{"uid": KEY}]});
    let answer = Palette::new(&api).validate_repave(CLUSTER, &body).unwrap();
    assert_eq!(answer, fixed);
}

#[test]
fn a_profile_that_the_cluster_runs_takes_the_sent_values_over_its_copy() {
    let copy = [
        json!({"name": "kubernetes", "layer": "k8s", "version": "1.30.4", "values": "a: 1"}),
        json!({"name": "ubuntu-aws", "layer": "os", "version": "22.04", "values": "b: 1"}),
    ];
    let published = [
        json!({"name": "kubernetes", "layer": "k8s", "version": "1.30.9", "values": "a: 0"}),
        json!({"name": "cni-calico", "layer": "cni", "version": "3.28.0", "values": "c: 0"}),
    ];
    // a sent tag that is the version of the copy keeps the copy; another tag takes the pack of the
    // profile as it is now. A pack that the body does not name leaves the target
    let sent = [json!({"name": "kubernetes", "tag": "1.31.0", "values": "a: 2"})];
    let packs = copy_with_sent(&copy, &sent, &published);
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0]["version"], "1.30.9");
    assert_eq!(packs[0]["values"], "a: 2");
    let sent = [
        json!({"name": "kubernetes", "tag": "1.30.4", "values": "a: 3"}),
        json!({"name": "cni-calico", "tag": "3.28.0", "values": "c: 1"}),
        json!({"name": "no-such-pack", "tag": "1.0.0", "values": "d: 1"}),
    ];
    let packs = copy_with_sent(&copy, &sent, &published);
    let names: Vec<&str> = packs.iter().map(|p| str_at(p, "/name")).collect();
    assert_eq!(names, ["kubernetes", "cni-calico"]);
    assert_eq!(packs[0]["version"], "1.30.4");
    // no pack values: the copy
    assert_eq!(copy_with_sent(&copy, &[], &published), copy);
}

#[test]
fn the_keys_that_differ_join_the_keys_of_the_maps_and_read_a_list_as_a_set() {
    let a = "x:\n  y: 1\n  l: [1, 2]\n  m: [1]\nz: 1\n";
    let b = "x:\n  y: 2\n  l: [2, 1]\n  m: [1, 2]\nw: 1\n";
    assert_eq!(changed_keys(a, b), ["w", "x.m", "x.y", "z"]);
    assert!(changed_keys(a, a).is_empty());
    assert!(
        changed_keys("x: [", a).is_empty(),
        "values that do not parse give no key"
    );
    let vars = BTreeMap::from([("max_age".to_string(), "90".to_string())]);
    assert_eq!(
        resolved(
            "a: {{ .spectro.var.max_age }}\nb: {{.spectro.var.other}}\n",
            &vars
        ),
        "a: 90\nb: {{.spectro.var.other}}\n"
    );
}
