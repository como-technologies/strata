//! The repaves of Palette.
//!
//! `compare --repave` records the answer of Palette to a repave question in the diff. A cluster
//! record holds the [`PendingRepave`] that waits for approval. Each holds the
//! [`PaletteRepaveReason`] reasons that Palette gives.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_yaml::Value as Yaml;

use crate::api::mask::holds_variable;
use crate::json::{arr, first_nonempty, str_at, strings, text};
use crate::timestamp::Rfc3339OrEmpty;

/// The state of a repave that waits for approval, in `status.repave.state` of a cluster. Palette
/// also gives `Approved` and `Reverted`.
const PENDING_STATE: &str = "Pending";

/// True when the cluster document `cluster` says that a repave waits for approval.
pub(crate) fn is_pending(cluster: &Value) -> bool {
    str_at(cluster, "/status/repave/state") == PENDING_STATE
}

/// One reason Palette gives for a repave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaletteRepaveReason {
    /// For example `PackValuesUpdated`.
    pub code: String,
    /// Palette's sentence.
    pub message: String,
    /// The pack the reason is about.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pack: String,
    /// The config keys that differ, such as `kubeadmconfig.postKubeadmCommands`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    /// Each key of `keys` whose value in the side that the cluster moves to holds a profile
    /// variable, `{{.spectro.var.NAME}}`. Palette compares the values after it resolves each
    /// variable, so the key can differ when the text is the same. Empty in a repave that waits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variable_keys: Vec<String>,
}

/// The word that takes the place of a profile variable in the values, before the parse: see
/// [`templates_as_words`].
const VARIABLE_WORD: &str = "strata-profile-variable";

/// The word that takes the place of each other template in the values, before the parse.
const TEMPLATE_WORD: &str = "strata-template";

/// `values` with a plain word in place of each template `{{ ... }}`, so that a template with no
/// quotes parses as YAML. A profile variable gets [`VARIABLE_WORD`], and another template gets
/// [`TEMPLATE_WORD`].
fn templates_as_words(values: &str) -> String {
    let mut out = String::with_capacity(values.len());
    let mut rest = values;
    while let Some(start) = rest.find("{{") {
        let Some(len) = rest[start..].find("}}") else {
            break;
        };
        let end = start + len + 2;
        out.push_str(&rest[..start]);
        let variable = holds_variable(&rest[start..end]);
        out.push_str(if variable {
            VARIABLE_WORD
        } else {
            TEMPLATE_WORD
        });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The node of `tree` at `key`, a config key of a reason.
///
/// Palette writes such a key as the keys of the maps on its path, joined with `.`, and with no
/// index of a list. A key of a map can hold a `.` too, so each key at the start of `key` can be
/// the next step.
fn node_at<'a>(tree: &'a Yaml, key: &str) -> Option<&'a Yaml> {
    let Yaml::Mapping(map) = tree else {
        return None;
    };
    map.iter().find_map(|(k, v)| {
        let k = k.as_str()?;
        if k == key {
            return Some(v);
        }
        let rest = key.strip_prefix(k)?.strip_prefix('.')?;
        node_at(v, rest)
    })
}

/// True when a text of `node`, at any depth, holds [`VARIABLE_WORD`].
fn holds_variable_word(node: &Yaml) -> bool {
    match node {
        Yaml::String(s) => s.contains(VARIABLE_WORD),
        Yaml::Sequence(items) => items.iter().any(holds_variable_word),
        Yaml::Mapping(map) => map
            .iter()
            .any(|(k, v)| holds_variable_word(k) || holds_variable_word(v)),
        Yaml::Tagged(t) => holds_variable_word(&t.value),
        _ => false,
    }
}

impl PaletteRepaveReason {
    /// Each reason of the list at the pointer `ptr` of `doc`, in the order of Palette.
    ///
    /// The list is `reasons` of an answer of `validate/repave`, or `spec.reasons` of the repave of
    /// a cluster. No list gives no reason.
    pub(crate) fn read_all(doc: &Value, ptr: &str) -> Vec<PaletteRepaveReason> {
        arr(doc, ptr)
            .iter()
            .map(PaletteRepaveReason::read)
            .collect()
    }

    /// One reason. A pack that the change removes has no `target`, and a pack that it adds has no
    /// `current`, so the name comes from the side that is there.
    fn read(r: &Value) -> PaletteRepaveReason {
        PaletteRepaveReason {
            code: text(r, "/code"),
            message: text(r, "/message"),
            pack: first_nonempty(&[
                str_at(r, "/pack/current/name"),
                str_at(r, "/pack/target/name"),
            ]),
            keys: strings(r, "/pack/diffConfigKeys"),
            variable_keys: Vec::new(),
        }
    }

    /// Set [`PaletteRepaveReason::variable_keys`] from `values`, the values of the pack of the
    /// reason on the side that the cluster moves to.
    ///
    /// Values that do not parse as YAML mark no key, also with the templates as words. A key
    /// that the values do not hold is not marked: it is a key of the cluster side.
    pub(crate) fn mark_variable_keys(&mut self, values: &str) {
        let Ok(tree) = serde_yaml::from_str::<Yaml>(&templates_as_words(values)) else {
            // no key is marked: the report then shows the keys of Palette alone
            return;
        };
        self.variable_keys = self
            .keys
            .iter()
            .filter(|k| node_at(&tree, k).is_some_and(holds_variable_word))
            .cloned()
            .collect();
    }
}

/// A repave of a cluster that waits for approval.
///
/// Palette replaces the nodes only after a person approves it. While it waits, Palette refuses an
/// update of the profiles of the cluster, and holds a delete of the cluster in `Deleting`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PendingRepave {
    /// What started the repave, as Palette names it: `hubble` when Palette found the change, or
    /// `user`.
    pub source: String,
    /// When the repave started to wait, in RFC 3339.
    #[schemars(with = "Rfc3339OrEmpty")]
    pub since: String,
    /// Each reason Palette gives, in its order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<PaletteRepaveReason>,
}

impl PendingRepave {
    /// The repave in `doc`, the answer of `GET /v1/spectroclusters/{uid}/repave/status`.
    pub(crate) fn read(doc: &Value) -> PendingRepave {
        PendingRepave {
            source: text(doc, "/spec/source"),
            // Palette sets the time at each change of the state, so it is the time of `Pending`
            since: text(doc, "/status/repaveTransitionTime"),
            reasons: PaletteRepaveReason::read_all(doc, "/spec/reasons"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_repave_reads_its_source_its_time_and_the_pack_of_each_reason() {
        let doc = json!({
            "spec": {"source": "hubble", "reasons": [
                {"code": "PackValuesUpdated", "message": "Pack 'kubernetes' values are updated",
                 "pack": {"current": {"name": "kubernetes", "values": "echo one"},
                          "target": {"name": "kubernetes", "values": "echo two"},
                          "diffConfigKeys": ["kubeadmconfig.postKubeadmCommands"]}},
                {"code": "PackAdded", "message": "Pack 'cni' is added",
                 "pack": {"target": {"name": "cni"}}},
            ]},
            "status": {"state": "Pending", "repaveTransitionTime": "2026-09-25T03:20:00Z"},
        });
        let r = PendingRepave::read(&doc);
        assert_eq!(r.source, "hubble");
        assert_eq!(r.since, "2026-09-25T03:20:00Z");
        assert_eq!(r.reasons.len(), 2);
        assert_eq!(r.reasons[0].pack, "kubernetes");
        assert_eq!(r.reasons[0].keys, ["kubeadmconfig.postKubeadmCommands"]);
        assert_eq!(r.reasons[1].pack, "cni");
        assert!(r.reasons[1].keys.is_empty());
        assert!(is_pending(
            &json!({"status": {"repave": {"state": "Pending"}}})
        ));
        assert!(!is_pending(
            &json!({"status": {"repave": {"state": "Approved"}}})
        ));
        assert!(!is_pending(&json!({"status": {}})));
    }

    /// A reason of `PackValuesUpdated` for the pack `kubernetes`, with `keys`.
    fn values_reason(keys: &[&str]) -> PaletteRepaveReason {
        PaletteRepaveReason::read(&json!({
            "code": "PackValuesUpdated", "message": "Pack 'kubernetes' values are updated",
            "pack": {"current": {"name": "kubernetes"}, "diffConfigKeys": keys}}))
    }

    #[test]
    fn a_key_whose_value_holds_a_profile_variable_is_marked_and_each_other_key_is_not() {
        let values = "kubeadmconfig:\n  apiServer:\n    extraArgs:\n      oidc-client-id: \
                      {{ .spectro.var.oidc_client }}\n      profiling: \"false\"\n  \
                      postKubeadmCommands:\n    - chmod {{.spectro.var.strata_mode}} /var/lib/x\n  \
                      preKubeadmCommands:\n    - echo {{.spectro.macro.region}}\n  files:\n    \
                      - path: /etc/a\n  node.kubernetes.io/zone: \"{{ .spectro.var.zone }}\"\n";
        let keys = [
            "kubeadmconfig.apiServer.extraArgs",
            "kubeadmconfig.postKubeadmCommands",
            "kubeadmconfig.preKubeadmCommands",
            "kubeadmconfig.files",
            "kubeadmconfig.node.kubernetes.io/zone",
            "kubeadmconfig.scheduler",
        ];
        let mut reason = values_reason(&keys);
        reason.mark_variable_keys(values);
        // a variable with no quotes as a whole value, in a command of a list, and in quotes under a
        // key that holds dots. A macro is no variable, and the cluster side alone holds the last key
        assert_eq!(
            reason.variable_keys,
            [
                "kubeadmconfig.apiServer.extraArgs",
                "kubeadmconfig.postKubeadmCommands",
                "kubeadmconfig.node.kubernetes.io/zone",
            ]
        );
        assert_eq!(reason.keys, keys, "the keys of Palette stay");

        // values that do not parse mark no key
        let mut reason = values_reason(&keys);
        reason.mark_variable_keys("kubeadmconfig: [\n  {{ .spectro.var.x }}\n");
        assert!(reason.variable_keys.is_empty());
        // a repave that waits holds no mark, and the record gives none
        let json = serde_json::to_value(values_reason(&keys)).unwrap();
        assert!(json.get("variableKeys").is_none(), "{json}");
    }

    #[test]
    fn each_template_becomes_one_word_and_the_other_text_stays() {
        assert_eq!(
            templates_as_words("a: {{ .spectro.var.x }}\nb: x{{.spectro.macro.y}}y\nc: {{ open"),
            format!("a: {VARIABLE_WORD}\nb: x{TEMPLATE_WORD}y\nc: {{{{ open")
        );
        assert_eq!(
            templates_as_words("é: {{.spectro.var.ü}}"),
            format!("é: {VARIABLE_WORD}")
        );
    }
}
