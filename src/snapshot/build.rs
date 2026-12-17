//! The build of a record from the responses of Palette: of a profile, of its draft, or of a
//! cluster.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::cluster::{
    AppliedProfile, ClusterSource, ClusterVariable, PendingUpdate, cluster_errors, cluster_tiers,
    macro_digests, profile_macro_digests,
};
use super::pack::Pack;
use super::variable::{Variable, hash_of};
use super::{
    Consumers, SNAPSHOT_SCHEMA, Snapshot, Source, SubjectKind, Template, Tool, macros_of,
    variable_names,
};
use crate::api::mask::packs::mask_profile;
use crate::api::registry::registry_name;
use crate::api::{CLUSTER_TEMPLATE, PROFILE_TEMPLATE, RawCluster, RawProfile};
use crate::content::hash::{content_of, root_of};
use crate::error::{Error, Result};
use crate::json::{arr, first_nonempty, str_at, strings, text, text_map};
use crate::model::repave::{PendingRepave, is_pending};
use crate::model::scope::ProfileScope;

/// The manifests of pack `pk` of one template, each as [`manifest_of`] gives it, from the
/// answers of the manifests by uid (see [`RawProfile::manifest_entities`]).
fn manifests_of_template(pk: &Value, entities: &Value, template: Template) -> Vec<Value> {
    arr(pk, "/manifests")
        .iter()
        .map(|m| {
            let entity = entities.get(str_at(m, "/uid")).unwrap_or(&Value::Null);
            manifest_of(entity, m, template)
        })
        .collect()
}

/// One manifest as a record reads it: its `name`, `uid`, `digest`, and `content`. `entity` is
/// the answer of the route of the manifest, and `reference` is the entry of the manifest in the
/// pack of a template.
///
/// The name and the uid come from `reference`, else from `entity`. A manifest of the published
/// template has its published content. A manifest of the draft has its draft content, else its
/// published content when the draft did not change it. Palette writes the draft content of a
/// manifest at an edit, and empties it at the publish. A field that `entity` does not give is
/// empty text.
pub(crate) fn manifest_of(entity: &Value, reference: &Value, template: Template) -> Value {
    let edited = !str_at(entity, &format!("/spec/{template}/content")).is_empty();
    let from = if edited {
        template
    } else {
        Template::Published
    };
    manifest_entry(
        &first_nonempty(&[str_at(reference, "/name"), str_at(entity, "/metadata/name")]),
        &first_nonempty(&[str_at(reference, "/uid"), str_at(entity, "/metadata/uid")]),
        &text(entity, &format!("/spec/{from}/digest")),
        &text(entity, &format!("/spec/{from}/content")),
    )
}

/// One manifest as a record reads it, from its four fields. A manifest of a candidate has no uid
/// and no digest yet, so those two are empty text.
pub(crate) fn manifest_entry(name: &str, uid: &str, digest: &str, content: &str) -> Value {
    json!({"name": name, "uid": uid, "digest": digest, "content": content})
}

impl Snapshot {
    /// Build a snapshot from the raw API responses of one profile: of its published template, or
    /// of its draft when it has no published template.
    ///
    /// `reference` is the text of the ref that the record names as its source. `fetched_at` is the
    /// time of the read, in RFC 3339.
    ///
    /// # Errors
    ///
    /// [`Error::Serialize`] when strata cannot write the masked values of a pack or the masked
    /// content of a manifest. It also gives it when the parser cannot read pack values that can
    /// hold a secret. The same holds for the content of a manifest that can hold a Secret. The
    /// build reads only `raw`, and a field that is not there is empty.
    pub fn from_raw(raw: &RawProfile, reference: &str, fetched_at: &str) -> Result<Snapshot> {
        Self::from_raw_at(raw, reference, fetched_at, PROFILE_TEMPLATE)
    }

    /// [`Snapshot::from_raw`], for responses that came from the route with the template `route`.
    ///
    /// A cluster gives the responses of each profile that it runs, so the route is not always
    /// `/v1/clusterprofiles/{uid}`. A value that this release does not know names the route in the
    /// log of the unknown values.
    pub(crate) fn from_raw_at(
        raw: &RawProfile,
        reference: &str,
        fetched_at: &str,
        route: &'static str,
    ) -> Result<Snapshot> {
        let template = crate::api::recorded_template(&raw.profile);
        Self::from_raw_template(raw, reference, fetched_at, template, route)
    }

    /// Build a snapshot of an app profile from its raw API responses. Its consumers are app
    /// deployments, and not clusters, so the record counts none.
    pub(crate) fn from_app_profile(
        raw: &RawProfile,
        reference: &str,
        fetched_at: &str,
    ) -> Result<Snapshot> {
        let mut snap = Self::from_raw(raw, reference, fetched_at)?;
        snap.source.consumers = None;
        Ok(snap)
    }

    /// Build a snapshot of the draft template of one profile: what the next publish makes the
    /// version. A profile with no draft is the error [`Error::NoDraft`].
    ///
    /// # Errors
    ///
    /// [`Error::NoDraft`] for a profile with no draft, and the errors of [`Snapshot::from_raw`].
    pub fn from_raw_draft(raw: &RawProfile, reference: &str, fetched_at: &str) -> Result<Snapshot> {
        let prof = &raw.profile;
        if !crate::api::has_draft(prof) {
            return Err(Error::NoDraft {
                name: text(prof, "/metadata/name"),
                version: text(prof, "/spec/version"),
                uid: text(prof, "/metadata/uid"),
            });
        }
        Self::from_raw_template(
            raw,
            reference,
            fetched_at,
            Template::Draft,
            PROFILE_TEMPLATE,
        )
    }

    /// Build a snapshot of one template of a profile: [`Template::Published`] or
    /// [`Template::Draft`]. The record holds `********` over each password in the values of each
    /// pack, and over the console address of each pack of virtual machines. It also holds it over
    /// each value of a Secret in a manifest, and over the digest of such a manifest: see
    /// [`mask_profile`].
    fn from_raw_template(
        raw: &RawProfile,
        reference: &str,
        fetched_at: &str,
        template: Template,
        route: &'static str,
    ) -> Result<Snapshot> {
        let raw = &*mask_profile(raw)?;
        let prof = &raw.profile;
        let tpl_ptr = format!("/spec/{template}");
        let tpl_packs = arr(prof, &format!("{tpl_ptr}/packs"));
        let mut mpacks = arr(&raw.manifests, "/spec/packs").to_vec();
        if crate::api::has_draft(prof) && template == Template::Published {
            // packs/manifests holds the packs of the draft: keep only the entries of the packs
            // that the published template holds, by pack uid
            let uids: BTreeSet<&str> = tpl_packs.iter().map(|pk| str_at(pk, "/packUid")).collect();
            mpacks.retain(|m| uids.contains(str_at(m, "/metadata/uid")));
        }

        let tags = text_map(prof, "/metadata/labels");
        let clusters = strings(prof, "/status/inUseClusterUids");
        let variables: Vec<Variable> = arr(&raw.variables, "/variables")
            .iter()
            .map(Variable::from_palette)
            .collect();
        let packs: Vec<Pack> = tpl_packs
            .iter()
            .map(|pk| {
                // a ref that lists no manifest keeps the manifests of the packs/manifests entry
                let given = raw
                    .manifest_entities
                    .as_ref()
                    .filter(|_| !arr(pk, "/manifests").is_empty())
                    .map(|e| manifests_of_template(pk, e, template));
                Pack::from_api_with(pk, &mpacks, given, route)
            })
            .collect();
        let source = Source {
            reference: reference.to_string(),
            uid: text(prof, "/metadata/uid"),
            project_uid: String::new(),
            scope: ProfileScope::of_document(prof),
            name: text(prof, "/metadata/name"),
            version: text(prof, "/spec/version"),
            cloud_type: text(prof, &format!("{tpl_ptr}/cloudType")),
            kind: text(prof, &format!("{tpl_ptr}/type")),
            template: template.into(),
            variables_unavailable: raw.variables_unavailable,
            tags,
            consumers: Some(Consumers {
                count: clusters.len(),
                clusters,
            }),
            fetched_at: fetched_at.to_string(),
            cluster: None,
            pack: None,
            palette_validation: None,
            macro_values: raw
                .resolved_values
                .as_ref()
                .map(|r| profile_macro_digests(r, &macros_of(&packs))),
        };
        Ok(Snapshot::assemble(source, variables, packs))
    }

    /// The record of `source`, with `variables` sorted by name, `packs` in profile order, and
    /// the root and the content digest over both.
    ///
    /// Each kind of record comes from this function. A change here moves the root of each one, so
    /// it is a change of the schema id.
    pub(super) fn assemble(
        source: Source,
        mut variables: Vec<Variable>,
        packs: Vec<Pack>,
    ) -> Snapshot {
        variables.sort_by(|a, b| a.name.cmp(&b.name));
        let variables_hash = hash_of(&variables);
        Snapshot {
            schema: SNAPSHOT_SCHEMA.to_string(),
            tool: Tool::current(),
            source,
            root: root_of(&variables_hash, &packs),
            content_digest: content_of(&variables_hash, &packs),
            variables,
            variables_hash,
            packs,
        }
    }

    /// The record of the layer of the pack `name` alone: that pack, and the variables that its
    /// values use. The source stays.
    ///
    /// The root covers only these, as the root of a `pack:` record covers its one pack. So beside
    /// the record of that pack version, an equal root says that the layer holds the pack as the
    /// registry gives it. A record with no pack of that name gives a record with no pack.
    pub(crate) fn layer(&self, name: &str) -> Snapshot {
        let packs: Vec<Pack> = self
            .packs
            .iter()
            .filter(|p| p.name == name)
            .cloned()
            .collect();
        let used: BTreeSet<String> = packs
            .iter()
            .flat_map(|p| variable_names(&p.values))
            .collect();
        let variables = self
            .variables
            .iter()
            .filter(|v| used.contains(&v.name))
            .cloned()
            .collect();
        Snapshot::assemble(self.source.clone(), variables, packs)
    }

    /// A snapshot for each profile that a cluster applies, from one read of the cluster, in the
    /// canonical order of [`AppliedProfile::of_cluster`]. Each one is the snapshot that
    /// `cluster:<cluster>/<profile>` gives.
    ///
    /// # Errors
    ///
    /// The errors of [`Snapshot::from_cluster`].
    pub fn each_from_cluster(
        raw: &RawCluster,
        reference: &str,
        fetched_at: &str,
    ) -> Result<Vec<Snapshot>> {
        AppliedProfile::of_cluster(&raw.cluster)
            .iter()
            .map(|applied| Snapshot::from_cluster(raw, Some(&applied.uid), reference, fetched_at))
            .collect()
    }

    /// Record the project scope the snapshot was taken in; `None` is tenant scope. The scope is
    /// metadata: it does not enter the root.
    pub fn with_project(mut self, project_uid: Option<&str>) -> Snapshot {
        self.source.project_uid = project_uid.unwrap_or("").to_string();
        self
    }

    /// True when a pack names a registry, and the record does not name that registry yet.
    pub(crate) fn has_unnamed_registry(&self) -> bool {
        self.packs
            .iter()
            .any(|p| !p.registry_uid.is_empty() && p.registry_name.is_empty())
    }

    /// Give each pack with no registry name the name of its registry in `registries`, the items
    /// of `GET /v1/registries/metadata`. A registry that the key cannot see gets no name.
    pub(crate) fn name_registries(&mut self, registries: &[Value]) {
        for p in &mut self.packs {
            if p.registry_name.is_empty()
                && let Some(name) = registry_name(registries, &p.registry_uid)
            {
                p.registry_name = name;
            }
        }
    }

    /// Build a snapshot of what a cluster runs from its raw API responses. Each applied profile is
    /// hashed as the profile itself would be, so a cluster that runs a recorded version has the
    /// root of that record. With `profile`, only the applied profile of that name (or uid) is
    /// covered; without, every applied profile in order, packs concatenated and variables merged.
    /// `reference` and `fetched_at` are as for [`Snapshot::from_raw`].
    ///
    /// # Errors
    ///
    /// - [`Error::ClusterProfileNotFound`] when `profile` names none of the applied profiles of the
    ///   cluster.
    /// - [`Error::Serialize`] for a cluster group whose values have no canonical form, when strata
    ///   cannot mask a password in them. Also the errors of [`Snapshot::from_raw`] for each
    ///   profile of the cluster.
    pub fn from_cluster(
        raw: &RawCluster,
        profile: Option<&str>,
        reference: &str,
        fetched_at: &str,
    ) -> Result<Snapshot> {
        // In canonical order, so two clusters built from one definition have one merged root
        // whatever order Palette lists their profiles in.
        let (templates, applied): (Vec<Value>, Vec<AppliedProfile>) =
            AppliedProfile::templates_of(&raw.cluster)
                .into_iter()
                .unzip();
        let chosen = chosen_profiles(raw, &applied, profile)?;
        let parts = chosen
            .iter()
            .map(|&i| {
                Snapshot::from_raw_at(
                    &raw.template_raw(&templates[i]),
                    reference,
                    fetched_at,
                    CLUSTER_TEMPLATE,
                )
            })
            .collect::<Result<Vec<Snapshot>>>()?;
        let covered: Vec<AppliedProfile> = chosen.iter().map(|&i| applied[i].clone()).collect();

        let variables: Vec<Variable> = parts.iter().flat_map(|p| p.variables.clone()).collect();
        let packs: Vec<Pack> = parts.iter().flat_map(|p| p.packs.clone()).collect();

        let joined = |f: fn(&Source) -> &String| {
            parts
                .iter()
                .map(|p| f(&p.source).as_str())
                .collect::<Vec<_>>()
                .join("+")
        };
        let source = Source {
            reference: reference.to_string(),
            uid: match parts.as_slice() {
                [only] => only.source.uid.clone(),
                _ => String::new(),
            },
            project_uid: String::new(),
            scope: None,
            name: joined(|s| &s.name),
            version: joined(|s| &s.version),
            cloud_type: parts
                .first()
                .map(|p| p.source.cloud_type.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| RawCluster::cloud_type(&raw.cluster).to_string()),
            kind: joined(|s| &s.kind),
            template: Template::Applied.into(),
            variables_unavailable: raw.variables_unavailable,
            tags: BTreeMap::new(),
            consumers: None,
            fetched_at: fetched_at.to_string(),
            pack: None,
            palette_validation: None,
            // a cluster record holds the digests in cluster.macroValues
            macro_values: None,
            cluster: Some(cluster_source(raw, profile, covered, &packs)?),
        };
        Ok(Snapshot::assemble(source, variables, packs))
    }
}

/// The index in `applied` of each profile that a record of the cluster covers. With no `profile`,
/// it covers all of them. Else it covers those that `profile` names by name or by uid.
///
/// # Errors
///
/// `ClusterProfileNotFound` when `profile` names none of the applied profiles.
fn chosen_profiles(
    raw: &RawCluster,
    applied: &[AppliedProfile],
    profile: Option<&str>,
) -> Result<Vec<usize>> {
    let Some(p) = profile else {
        return Ok((0..applied.len()).collect());
    };
    // `a+b` selects several profiles, as compare does for a cluster group
    let wanted: Vec<&str> = p.split('+').collect();
    let chosen: Vec<usize> = applied
        .iter()
        .enumerate()
        .filter(|(_, a)| wanted.contains(&a.name.as_str()) || wanted.contains(&a.uid.as_str()))
        .map(|(i, _)| i)
        .collect();
    if chosen.is_empty() {
        return Err(Error::ClusterProfileNotFound {
            cluster: text(&raw.cluster, "/metadata/uid"),
            profile: p.to_string(),
            applied: applied.iter().map(|a| a.name.clone()).collect(),
        });
    }
    Ok(chosen)
}

/// The cluster part of a record: what the cluster `raw` runs and waits for, for the profiles
/// `covered`. `packs` are their packs, in order.
fn cluster_source(
    raw: &RawCluster,
    profile: Option<&str>,
    covered: Vec<AppliedProfile>,
    packs: &[Pack],
) -> Result<ClusterSource> {
    let pending_updates = raw
        .notifications
        .as_ref()
        .map(|n| PendingUpdate::read(n, &covered))
        .unwrap_or_default();
    Ok(ClusterSource {
        uid: text(&raw.cluster, "/metadata/uid"),
        name: text(&raw.cluster, "/metadata/name"),
        profile: profile.map(str::to_string),
        variables: ClusterVariable::read(raw, &covered),
        updates_pending: raw
            .notifications
            .as_ref()
            .map(|_| !pending_updates.is_empty()),
        pending_updates,
        repave_pending: Some(is_pending(&raw.cluster)),
        pending_repave: raw.repave.as_ref().map(PendingRepave::read),
        errors: cluster_errors(raw),
        macro_values: raw
            .resolved_values
            .as_ref()
            .map(|r| macro_digests(r, &covered, &macros_of(packs))),
        labels: text_map(&raw.cluster, "/metadata/labels"),
        tiers: cluster_tiers(raw, &covered)?,
        pending: false,
        kind: SubjectKind::Cluster.into(),
        members: Vec::new(),
        profiles: covered,
    })
}
