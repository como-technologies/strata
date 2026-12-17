//! The answer of the repave route of a cluster, `POST /v1/spectroclusters/{uid}/validate/repave`,
//! when the tenant holds no file for the route. A chapter that writes an answer gets that answer.
//!
//! The stand-in then builds the target cluster from the body, and compares it with the cluster, as
//! Palette does:
//!
//! - A profile that the cluster runs keeps its copy when the body gives it no pack values. With
//!   pack values, it holds only the packs that the body names, with the sent values over the copy.
//!   A pack whose sent tag is not the version of the copy comes from the profile as it is now. So
//!   does a named pack that the copy does not hold.
//! - Another uid is the published profile, with the sent values over it.
//! - The target holds no profile that the body does not name. Palette reads no
//!   `replaceWithProfile` and no `variables` on this route.
//! - A profile variable gets the value of the cluster in a profile that the cluster runs, and its
//!   default in another profile.
//! - Palette compares the Kubernetes pack, then the OS pack: a pack that one side does not hold,
//!   another version, or values with other keys. Other values of the Kubernetes pack repave when
//!   a key starts with a key of [`K8S_REPAVE_KEYS`]. Other values of the OS pack always repave.
//!
//! The clusters of the tenant run on AWS, so the stand-in has the keys of the kubeadm engine.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use serde_yaml::Value as Yaml;

use super::{file_for, refusal_of, route_path};
use crate::common_palette::{
    cluster_route, cluster_validate_repave_route, cluster_variables_route, profile_route,
    variables_route,
};
use crate::server::Request;

/// The keys of the values of the Kubernetes pack whose change repaves a cluster of the kubeadm
/// engine, as Palette lists them. A key of the change repaves when it starts with one of them.
const K8S_REPAVE_KEYS: &[&str] = &[
    "kubeadmconfig.apiServer.certSANs",
    "kubeadmconfig.apiServer.extraArgs",
    "kubeadmconfig.apiServer.extraVolumes",
    "kubeadmconfig.controllerManager.extraArgs",
    "kubeadmconfig.scheduler.extraArgs.profiling",
    "kubeadmconfig.kubeletExtraArgs",
    "kubeadmconfig.files",
    "kubeadmconfig.preKubeadmCommands",
    "kubeadmconfig.postKubeadmCommands",
    "microk8sConfig.addons",
    "cloud",
];

/// The prefix of the name of a profile variable in its macro, `{{ .spectro.var.NAME }}`.
const VARIABLE_PREFIX: &str = ".spectro.var.";

/// The answer of Palette to `request`, as JSON. `None` when `request` is no question of the
/// repave route of a cluster, or when the tenant holds a file for the route or no cluster.
pub(super) fn answered(root: &Path, request: &Request) -> Option<Vec<u8>> {
    if request.method != "POST" {
        return None;
    }
    let uid = request.target.split('/').nth(3)?;
    if route_path(&request.target) != route_path(&cluster_validate_repave_route(uid)) {
        return None;
    }
    let path = file_for(root, request.project(), &request.target)?;
    if path.is_file() || refusal_of(&path).is_some() {
        return None;
    }
    let read = |route: &str| -> Option<Value> {
        let path = file_for(root, request.project(), route)?;
        serde_json::from_slice(&fs::read(path).ok()?).ok()
    };
    let cluster = read(&cluster_route(uid))?;
    let body: Value = serde_json::from_str(&request.body).ok()?;
    let values = read(&cluster_variables_route(uid)).unwrap_or_else(|| json!([]));
    let current: Vec<Value> = templates(&cluster)
        .iter()
        .flat_map(|t| {
            resolved_packs(
                items(&t["packs"]),
                &cluster_values(&values, text(&t["uid"])),
            )
        })
        .collect();
    let target = target_packs(&cluster, &values, &body, &read);
    Some(answer(&current, &target).to_string().into_bytes())
}

/// The items of `v`, or none when `v` is no array.
fn items(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// The text of `v`, or empty text when `v` is no string.
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The templates of the profiles that `cluster` runs.
fn templates(cluster: &Value) -> &[Value] {
    items(&cluster["spec"]["clusterProfileTemplates"])
}

/// The value of each variable that the cluster gives in the profile `uid`, by name. `values` is
/// the answer of the variables route of the cluster.
fn cluster_values(values: &Value, uid: &str) -> BTreeMap<String, String> {
    items(values)
        .iter()
        .filter(|p| text(&p["profileUid"]) == uid)
        .flat_map(|p| items(&p["variables"]))
        .map(|v| (text(&v["name"]).to_string(), text(&v["value"]).to_string()))
        .collect()
}

/// The default of each variable of the published profile `profile`, the answer of its variables
/// route, by name.
fn default_values(profile: &Value) -> BTreeMap<String, String> {
    items(&profile["variables"])
        .iter()
        .map(|v| {
            (
                text(&v["name"]).to_string(),
                text(&v["defaultValue"]).to_string(),
            )
        })
        .collect()
}

/// `values` with the value of each variable of `vars` in place of its macro. The macro of a
/// variable that `vars` does not hold stays as it is.
fn resolved(values: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(values.len());
    let mut rest = values;
    while let Some(start) = rest.find("{{") {
        let Some(len) = rest[start..].find("}}") else {
            break;
        };
        let end = start + len + 2;
        out.push_str(&rest[..start]);
        let name = rest[start + 2..end - 2]
            .trim()
            .strip_prefix(VARIABLE_PREFIX);
        match name.and_then(|n| vars.get(n)) {
            Some(value) => out.push_str(value),
            None => out.push_str(&rest[start..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// `packs` with each variable of their values resolved with `vars`.
fn resolved_packs(packs: &[Value], vars: &BTreeMap<String, String>) -> Vec<Value> {
    packs
        .iter()
        .map(|p| {
            let mut p = p.clone();
            p["values"] = json!(resolved(text(&p["values"]), vars));
            p
        })
        .collect()
}

/// The packs of the target that `body` names, each with its variables resolved. `values` is the
/// answer of the variables route of the cluster, and `read` reads a document of the tenant.
fn target_packs(
    cluster: &Value,
    values: &Value,
    body: &Value,
    read: &dyn Fn(&str) -> Option<Value>,
) -> Vec<Value> {
    let mut named: BTreeMap<&str, &[Value]> = items(&body["profiles"])
        .iter()
        .map(|p| (text(&p["uid"]), items(&p["packValues"])))
        .collect();
    let mut packs = Vec::new();
    for t in templates(cluster) {
        let uid = text(&t["uid"]);
        let Some(sent) = named.remove(uid) else {
            continue;
        };
        let published = read(&profile_route(uid)).unwrap_or_default();
        let own = copy_with_sent(items(&t["packs"]), sent, published_packs(&published));
        packs.extend(resolved_packs(&own, &cluster_values(values, uid)));
    }
    for (uid, sent) in named {
        let published = read(&profile_route(uid)).unwrap_or_default();
        let own: Vec<Value> = published_packs(&published)
            .iter()
            .map(|p| with_sent_values(p, sent))
            .collect();
        let defaults = default_values(&read(&variables_route(uid)).unwrap_or_default());
        packs.extend(resolved_packs(&own, &defaults));
    }
    packs
}

/// The packs of the published profile `profile`.
fn published_packs(profile: &Value) -> &[Value] {
    items(&profile["spec"]["published"]["packs"])
}

/// `pack` with the values that `sent` gives its name, when they are not empty.
fn with_sent_values(pack: &Value, sent: &[Value]) -> Value {
    let mut pack = pack.clone();
    let values = sent
        .iter()
        .find(|s| s["name"] == pack["name"])
        .map_or("", |s| text(&s["values"]));
    if !values.is_empty() {
        pack["values"] = json!(values);
    }
    pack
}

/// The packs of a profile that the cluster runs, from `copy`, the packs of the cluster, and
/// `sent`, the pack values of the body. `published` holds the packs of the profile as it is now.
fn copy_with_sent(copy: &[Value], sent: &[Value], published: &[Value]) -> Vec<Value> {
    if sent.is_empty() {
        return copy.to_vec();
    }
    let from_profile = |name: &Value| published.iter().find(|p| &p["name"] == name);
    let mut packs = Vec::new();
    for s in sent {
        let held = copy.iter().find(|p| p["name"] == s["name"]);
        let pack = match held {
            Some(p) if s["tag"] == p["version"] => Some(p),
            Some(p) => from_profile(&s["name"]).or(Some(p)),
            None => from_profile(&s["name"]),
        };
        if let Some(pack) = pack {
            let mut pack = pack.clone();
            pack["values"] = s["values"].clone();
            packs.push(pack);
        }
    }
    packs
}

/// The answer of the route: one reason for the Kubernetes layer and one for the OS layer, when
/// the layer repaves.
fn answer(current: &[Value], target: &[Value]) -> Value {
    let reasons: Vec<Value> = ["k8s", "os"]
        .into_iter()
        .filter_map(|layer| {
            let of = |packs: &'_ [Value]| packs.iter().find(|p| p["layer"] == layer).cloned();
            reason(layer, of(current), of(target))
        })
        .collect();
    json!({"isRepaveRequired": !reasons.is_empty(), "reasons": reasons})
}

/// The reason of Palette for the pack of `layer` on the two sides, or `None` when the layer does
/// not repave. The message is the one that Palette writes for each code.
fn reason(layer: &str, current: Option<Value>, target: Option<Value>) -> Option<Value> {
    let name = |p: &Option<Value>| p.as_ref().map_or("", |p| text(&p["name"])).to_string();
    let version = |p: &Option<Value>| p.as_ref().map_or("", |p| text(&p["version"])).to_string();
    let (code, message, keys) = match (&current, &target) {
        (None, None) => return None,
        (None, Some(_)) => (
            "PackAdded",
            format!("Pack '{}' is added", name(&target)),
            vec![],
        ),
        (Some(_), None) => (
            "PackRemoved",
            format!("Pack '{}' is removed", name(&current)),
            vec![],
        ),
        (Some(c), Some(t)) if c["version"] != t["version"] => {
            let message = format!(
                "Pack '{}' is upgraded '{}' -> '{}'",
                name(&current),
                version(&current),
                version(&target)
            );
            ("PackUpgraded", message, vec![])
        }
        (Some(c), Some(t)) => {
            let keys = changed_keys(text(&c["values"]), text(&t["values"]));
            let repaves =
                |k: &String| layer != "k8s" || K8S_REPAVE_KEYS.iter().any(|p| k.starts_with(p));
            if !keys.iter().any(repaves) {
                return None;
            }
            let message = format!("Pack '{}' values are updated", name(&current));
            ("PackValuesUpdated", message, keys)
        }
    };
    let side = |p: &Option<Value>| json!({"name": name(p), "version": version(p)});
    Some(json!({
        "code": code,
        "message": message,
        "pack": {"current": side(&current), "target": side(&target), "diffConfigKeys": keys},
    }))
}

/// The keys whose values differ between the values `a` and `b`, sorted. A key joins the keys of
/// the maps on its path with `.`. A list differs when its length or the set of its items differs.
/// Values that do not parse give no key.
fn changed_keys(a: &str, b: &str) -> Vec<String> {
    let (Ok(a), Ok(b)) = (
        serde_yaml::from_str::<Yaml>(a),
        serde_yaml::from_str::<Yaml>(b),
    ) else {
        return Vec::new();
    };
    let mut keys = Vec::new();
    differ("", &a, &b, &mut keys);
    keys.sort();
    keys
}

/// Add to `keys` each key under `prefix` whose value differs between `a` and `b`.
fn differ(prefix: &str, a: &Yaml, b: &Yaml, keys: &mut Vec<String>) {
    let key = |k: &Yaml| {
        let k = k.as_str().map_or_else(|| format!("{k:?}"), str::to_string);
        if prefix.is_empty() {
            k
        } else {
            format!("{prefix}.{k}")
        }
    };
    match (a, b) {
        (Yaml::Mapping(x), Yaml::Mapping(y)) => {
            for (k, v) in x {
                match y.get(k) {
                    Some(w) => differ(&key(k), v, w, keys),
                    None => keys.push(key(k)),
                }
            }
            keys.extend(y.keys().filter(|k| !x.contains_key(*k)).map(key));
        }
        (Yaml::Sequence(x), Yaml::Sequence(y)) => {
            let set =
                |s: &[Yaml]| -> BTreeSet<String> { s.iter().map(|v| format!("{v:?}")).collect() };
            if x.len() != y.len() || set(x) != set(y) {
                keys.push(prefix.to_string());
            }
        }
        _ if a != b => keys.push(prefix.to_string()),
        _ => {}
    }
}

#[cfg(test)]
mod tests;
