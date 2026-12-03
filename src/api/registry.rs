//! The registries of Palette, read one time for each command.
//!
//! [`Registries`] holds the listings of the registries that a command reads. The registries that
//! the key can see are `GET /v1/registries/metadata`, and the summary of each kind is
//! `GET /v1/registries/{kind}/summary`. It reads each listing one time, when a check first needs
//! it. From it come the registry that a name or a uid names, the name of a uid, and the provider
//! type of an OCI registry. Also the registries that Palette does not sync, and the last sync of
//! a registry.
//!
//! The state that the listing gives a pack version, such as `deleted` or `disabled`, is here too.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use serde_json::Value;

use super::{OCI_SUMMARY_TEMPLATE, PACKS, Palette, PaletteApi, REGISTRY_METADATA};
use crate::closed_set::{ClosedSet, Open};
use crate::diff::{RegistrySync, SyncRecovery};
use crate::error::{Error, Result, reason_words, served};
use crate::json::{flag, opt_set, opt_text, str_at, take_items, text};
use crate::model::oci_provider::OciProvider;
use crate::model::pack_state::PackState;
use crate::model::pack_type::PackType;
use crate::model::registry_kind::RegistryKind;
use crate::reference::one_named;
use crate::term::progress::Progress;

/// The state that Palette gives to the recovery of a sync when no sync waits for a recovery.
const SYNC_RECOVERED: &str = "Recovered";

/// The entries of a registry listing, or `None` when Palette has no such listing: it answers
/// HTTP 404 or 405.
pub(crate) type RegistryListing = Option<Vec<Value>>;

/// The registry listings of one command, each read one time, when a check first needs it.
pub(crate) struct Registries<'a, A: PaletteApi> {
    palette: &'a Palette<A>,
    /// The answer of `GET /v1/registries/metadata`, after the first read.
    metadata: Option<RegistryListing>,
    /// The answer of the summary listing of each kind, after the first read.
    summaries: BTreeMap<RegistryKind, RegistryListing>,
}

impl<'a, A: PaletteApi> Registries<'a, A> {
    /// Listings that no check has read yet. `palette` reads each one.
    pub(crate) fn new(palette: &'a Palette<A>) -> Self {
        Self::with_metadata(palette, None)
    }

    /// [`Registries::new`], with `metadata`, the answer of `GET /v1/registries/metadata` that
    /// another client of the same project read. [`Registries::into_metadata`] gives it back.
    ///
    /// Palette lists the registries that the project of the request can see. So a command that
    /// reads several records of one project reads the listing one time, also when Palette has no
    /// such listing.
    pub(crate) fn with_metadata(
        palette: &'a Palette<A>,
        metadata: Option<RegistryListing>,
    ) -> Self {
        Registries {
            palette,
            metadata,
            summaries: BTreeMap::new(),
        }
    }

    /// The answer of `GET /v1/registries/metadata`, when a check read it, for the next client of
    /// the same project.
    pub(crate) fn into_metadata(self) -> Option<RegistryListing> {
        self.metadata
    }

    /// The client that reads the listings.
    pub(crate) fn palette(&self) -> &'a Palette<A> {
        self.palette
    }

    /// The entries of `GET /v1/registries/metadata`: each registry that the key can see, with
    /// its `uid`, `name`, `kind`, and `isPrivate`, in the order Palette lists them.
    ///
    /// # Errors
    ///
    /// Each error of the request. When [`Registries::listed`] kept an answer of HTTP 404 or 405,
    /// this check reads the listing again, so that it gives the error of Palette.
    pub(crate) fn metadata(&mut self) -> Result<&[Value]> {
        match &mut self.metadata {
            Some(Some(entries)) => Ok(entries.as_slice()),
            listing => {
                let entries = take_items(self.palette.registry_metadata()?);
                Ok(listing.get_or_insert(None).insert(entries).as_slice())
            }
        }
    }

    /// The entries of the summary listing of the registries of `kind`, `GET
    /// /v1/registries/{kind}/summary`.
    ///
    /// Each has its last sync in `status.sync`, and an OCI registry has its provider type in
    /// `spec.providerType`. `None` when Palette has no such listing: it answers HTTP 404 or 405.
    ///
    /// # Errors
    ///
    /// Each other error of the request, also a 401, a 403, or a 429. A record of a pack from an
    /// OCI registry holds the provider type. So a key that cannot read the listing must not
    /// change the root with no error.
    pub(crate) fn summary(&mut self, kind: RegistryKind) -> Result<Option<&[Value]>> {
        let entries = match self.summaries.entry(kind) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(v) => {
                v.insert(served(self.palette.registry_summary(kind))?.map(take_items))
            }
        };
        Ok(entries.as_deref())
    }

    /// The name and the uid of each registry that the key can see, in the order Palette lists
    /// them.
    pub(crate) fn names(&mut self) -> Result<Vec<(String, String)>> {
        Ok(self
            .metadata()?
            .iter()
            .filter_map(|it| Some((opt_text(it, "/name")?, opt_text(it, "/uid")?)))
            .collect())
    }

    /// The registry that `reference` names, by name or by uid: its name and its uid.
    ///
    /// Palette refuses a second registry with the name of a registry of the tenant, of each
    /// kind, with the code `ResourceNameAlreadyExists`. It checks one scope, so a registry of the
    /// system and a registry of the tenant can have one name.
    ///
    /// # Errors
    ///
    /// [`Error::RegistryNotFound`], with the names of the registries that the key can see, when
    /// none has the name or the uid. [`Error::RegistryNameAmbiguous`] when two or more have the
    /// name. Each error of the request.
    pub(crate) fn by_ref(&mut self, reference: &str) -> Result<(String, String)> {
        let names = self.names()?;
        let hits = names
            .iter()
            .filter(|(n, u)| n == reference || u == reference)
            .cloned()
            .collect();
        one_named(
            hits,
            |(_, uid)| uid.as_str(),
            || Error::RegistryNotFound {
                registry: reference.to_string(),
                available: names.iter().map(|(n, _)| n.clone()).collect(),
            },
            |uids| Error::RegistryNameAmbiguous {
                name: reference.to_string(),
                uids,
            },
        )
    }

    /// The entries of [`Registries::metadata`], or `None` when Palette has no such listing: it
    /// answers HTTP 404 or 405.
    ///
    /// A record and a pack row of `list` read the name of the registry of each pack here. The
    /// pack ref of a profile gives the uid of its registry, and no name. The answer of HTTP 404 or
    /// 405 stays too, so the records of a set of one project read the listing one time.
    ///
    /// # Errors
    ///
    /// Each other error of the request, also a 401, a 403, or a 429. A record holds the names, so
    /// a key that cannot read the listing must not change the record with no error.
    pub(crate) fn listed(&mut self) -> Result<Option<&[Value]>> {
        let listing = match &mut self.metadata {
            Some(listing) => listing,
            none => none.insert(served(self.palette.registry_metadata())?.map(take_items)),
        };
        Ok(listing.as_deref())
    }

    /// The name of the registry `uid`, or `None` when the key cannot see the registry.
    pub(crate) fn name_of(&mut self, uid: &str) -> Result<Option<String>> {
        Ok(registry_name(self.metadata()?, uid))
    }

    /// The provider type of the OCI registry `uid`, `pack`, `helm`, or `zarf`, from
    /// `spec.providerType` of the OCI summary listing.
    ///
    /// The pack listing does not carry it. `None` when Palette has no such listing, when the
    /// listing does not have the registry, and when the entry names no type.
    pub(crate) fn oci_provider_type(&mut self, uid: &str) -> Result<Option<Open<OciProvider>>> {
        Ok(self
            .summary(RegistryKind::Oci)?
            .and_then(|regs| registry_entry(regs, "/metadata/uid", uid))
            .and_then(provider_of))
    }

    /// How Palette makes the pack of a layer from the registry `uid`, when it does not sync the
    /// registry.
    ///
    /// It does not sync a Helm registry that is private, or an OCI registry of the provider type
    /// `helm` or `zarf` with sync off. So the pack listing has no pack of it, and Palette makes the
    /// pack of such a layer when it creates the profile. The metadata gives the kind and
    /// `isPrivate`, and the OCI summary gives the provider type and `status.sync.isSyncSupported`.
    /// `None` for a registry that syncs, for a registry that the key cannot see, and when Palette
    /// has no OCI summary.
    pub(crate) fn unsynced(&mut self, uid: &str) -> Result<Option<Unsynced>> {
        let Some(meta) = registry_entry(self.metadata()?, "/uid", uid) else {
            return Ok(None);
        };
        let kind = registry_kind(meta).as_ref().and_then(Open::known);
        let private = flag(meta, "/isPrivate");
        match kind {
            Some(RegistryKind::Helm) => Ok(private.then_some(Unsynced {
                kind: RegistryKind::Helm,
                provider: None,
            })),
            Some(RegistryKind::Oci) => {
                let Some(regs) = self.summary(RegistryKind::Oci)? else {
                    return Ok(None);
                };
                let Some(reg) = registry_entry(regs, "/metadata/uid", uid) else {
                    return Ok(None);
                };
                // Palette syncs each OCI registry of the provider type pack
                let provider = provider_of(reg);
                let syncs = provider.as_ref().is_some_and(|p| *p == OciProvider::Pack)
                    || flag(reg, "/status/sync/isSyncSupported");
                Ok((!syncs).then_some(Unsynced {
                    kind: RegistryKind::Oci,
                    provider,
                }))
            }
            _ => Ok(None),
        }
    }

    /// The names of the registries of `registries` (name and uid) that Palette does not sync.
    ///
    /// An error that finds no pack names them: Palette lists a pack of such a registry only while
    /// a profile pins the pack. The rule of [`Registries::unsynced`] decides for each registry.
    pub(crate) fn unsynced_names<'r>(
        &mut self,
        registries: impl IntoIterator<Item = &'r (String, String)>,
    ) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for (name, uid) in registries {
            if self.unsynced(uid)?.is_some() {
                names.push(name.clone());
            }
        }
        Ok(names)
    }

    /// The last sync of the registry `uid`, which holds a pack of type `pack_type`.
    ///
    /// It comes from `status.sync` of the registry in the summary listing of its kind. The type
    /// `spectro` reads `GET /v1/registries/pack/summary`, and `helm` and `oci` read the same route
    /// under their own kind. A summary listing gives the sync as Palette stores it. `None` for a
    /// registry that does not sync, for a manifest pack, and for a type that is no pack type:
    /// `pack_type` is then `None`. Also `None` for a registry that the listing does not have, and
    /// when Palette has no such listing.
    pub(crate) fn sync(
        &mut self,
        uid: &str,
        pack_type: Option<PackType>,
    ) -> Result<Option<RegistrySync>> {
        let Some(kind) = pack_type.and_then(RegistryKind::of_pack_type) else {
            return Ok(None);
        };
        let Some(entries) = self.summary(kind)? else {
            return Ok(None);
        };
        let Some(status) =
            registry_entry(entries, "/metadata/uid", uid).and_then(|e| e.pointer("/status/sync"))
        else {
            return Ok(None);
        };
        if !flag(status, "/isSyncSupported") {
            return Ok(None);
        }
        // Palette writes the zero time for a registry that never completed a sync
        let time = |ptr: &str| {
            opt_text(status, ptr)
                .filter(|t| !t.starts_with("0001-"))
                .unwrap_or_default()
        };
        let sync_recovery = opt_text(status, "/syncRecovery/syncRecoveryState")
            .filter(|s| s != SYNC_RECOVERED)
            .map(|state| SyncRecovery {
                sync_recovery_state: state,
                message: text(status, "/syncRecovery/message"),
            });
        Ok(Some(RegistrySync {
            last_synced_time: time("/lastSyncedTime"),
            last_run_time: time("/lastRunTime"),
            status: text(status, "/status"),
            message: text(status, "/message"),
            sync_recovery,
        }))
    }

    /// The last sync of the registry `uid`, which holds a pack of type `pack_type`, as a note
    /// beside an answer that stands on its own.
    ///
    /// The answer is the verdict of a pack record, or a pin of `behind`. An error of Palette, such
    /// as a 403 or a 5xx, and a request that does not complete do not stop the answer. The note
    /// then names the reason, and `progress` gets a line. Each other error is an error of the run.
    pub(crate) fn sync_note(
        &mut self,
        uid: &str,
        pack_type: Option<PackType>,
        progress: &Progress,
    ) -> Result<RegistrySyncNote> {
        match self.sync(uid, pack_type) {
            Ok(sync) => Ok(RegistrySyncNote { sync, error: None }),
            Err(e) if e.is_failed_read() => {
                let reason = e.reason();
                progress.note(&unread_sync_note(uid, &reason));
                Ok(RegistrySyncNote {
                    sync: None,
                    error: Some(reason),
                })
            }
            Err(e) => Err(e),
        }
    }
}

/// The note for a sync of the registry `uid` that strata could not read. It gives the words of
/// `reason`, the reason that the answer keeps: see [`reason_words`].
fn unread_sync_note(uid: &str, reason: &str) -> String {
    format!(
        "note: the sync status of registry {uid} is unavailable ({})",
        reason_words(reason)
    )
}

/// The entry of the registry `uid` in `entries`, the items of a registry listing.
///
/// `ptr` points to the uid of each entry: `/uid` in the metadata listing, `/metadata/uid` in a
/// summary.
pub(crate) fn registry_entry<'e>(entries: &'e [Value], ptr: &str, uid: &str) -> Option<&'e Value> {
    entries.iter().find(|it| str_at(it, ptr) == uid)
}

/// The name of the registry `uid` in `entries`, the items of `GET /v1/registries/metadata`.
/// `None` when no entry has the uid, or when the entry has no name.
pub(crate) fn registry_name(entries: &[Value], uid: &str) -> Option<String> {
    registry_entry(entries, "/uid", uid).and_then(|it| opt_text(it, "/name"))
}

/// The kind of the registry in `entry`, an item of `GET /v1/registries/metadata`, or `None` when
/// the entry names no kind. A kind of a later Palette release is [`Open::Unknown`], with a note.
pub(crate) fn registry_kind(entry: &Value) -> Option<Open<RegistryKind>> {
    opt_set(entry, "/kind", REGISTRY_METADATA)
}

/// The provider type of the OCI registry in `reg`, an entry of the OCI summary listing, or `None`
/// when the entry names no type.
fn provider_of(reg: &Value) -> Option<Open<OciProvider>> {
    opt_set(reg, "/spec/providerType", OCI_SUMMARY_TEMPLATE)
}

/// How Palette makes the pack of a layer from a registry that it does not sync.
#[derive(Debug, Clone)]
pub(crate) struct Unsynced {
    /// The kind of the registry, which gives the pack its type: `helm` or `oci`.
    pub kind: RegistryKind,
    /// The provider type of an OCI registry: `helm` or `zarf`.
    pub provider: Option<Open<OciProvider>>,
}

/// The last sync of a registry, read as a note beside an answer.
#[derive(Debug, Clone)]
pub(crate) struct RegistrySyncNote {
    /// The sync, when Palette gives one: see [`Registries::sync`].
    pub sync: Option<RegistrySync>,
    /// Why strata has no sync: Palette answered with an error, such as a 403 or a 5xx, or the
    /// request did not complete. `sync` is then `None`.
    pub error: Option<String>,
}

/// The annotation of a pack version that a profile must not hold, with the value `true`.
/// Spectro Cloud sets it on a version in its registries, and the version keeps no `system_state`.
/// Palette refuses a profile that holds such a version with `DisabledPacksForbidden`, also on
/// its validate route.
const DISABLED_MARK: &str = "/spec/annotations/disabled";

/// The state that the listing gives a pack version, and nothing for a pack in use.
///
/// The state is the `system_state`: `deprecated`, `disabled`, or `deleted`. It is `disabled` for
/// a version with the [`DISABLED_MARK`] and no `system_state`. A `system_state` that this release
/// does not know stays in the answer as text.
pub(crate) fn pack_state(summary: &Value) -> Option<Open<PackState>> {
    system_state(summary).or_else(|| {
        (str_at(summary, DISABLED_MARK) == "true").then_some(Open::Known(PackState::Disabled))
    })
}

/// The state that Spectro Cloud gives a version that it retired: `deprecated`, `disabled`, or
/// `deleted`.
fn system_state(summary: &Value) -> Option<Open<PackState>> {
    opt_set(summary, "/spec/annotations/system_state", PACKS)
}

/// The state of a pack version that Palette no longer serves: `disabled` or `deleted` in
/// `system_state`. Palette serves a version with the [`DISABLED_MARK`] alone, and its validate
/// route refuses a profile that holds it. So strata does not refuse that version itself. The rule
/// is [`PackState::is_retired`], and [`PackBuild::retired`](crate::ops::PackBuild::retired) keeps it
/// too.
pub(crate) fn retired_state(summary: &Value) -> Option<PackState> {
    system_state(summary)?.known().filter(|s| s.is_retired())
}

/// The type of the pack of `summary`, an entry of the pack listing, from its `spec.type`.
///
/// A registry gives each pack the type of its kind: `spectro`, `helm`, or `oci`. The API of
/// Palette names one more type, `manifest`, for a pack from no registry. An entry with no type,
/// or with a text that is none of the four, is a pack of a pack registry: `spectro`. A record, a
/// listing of `packs`, and a sync note of `behind` all read the type here, so they agree.
pub(crate) fn pack_type_of(summary: &Value) -> PackType {
    PackType::parse(str_at(summary, "/spec/type")).unwrap_or(PackType::Spectro)
}

/// The layer of the pack of `summary`, an entry of the pack listing, else of `tags`, the answers
/// of the registry route of the pack. `None` when neither gives a layer.
///
/// The listing gives the layer of each version. The registry route gives one layer for all the
/// versions of the pack: the layer of one of them. So the layer of the version comes first.
pub(crate) fn registry_layer(summary: &Value, tags: &[Value]) -> Option<String> {
    opt_text(summary, "/spec/layer").or_else(|| tags.iter().find_map(|t| opt_text(t, "/layer")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::MemoryApi;
    use crate::api::routes::{REGISTRY_LISTING, registry_summary_route};
    use serde_json::json;

    /// A summary listing of registries that holds the one registry `uid` with the sync `sync`.
    fn summary(uid: &str, sync: Value) -> Value {
        json!({"items": [{"metadata": {"uid": uid}, "status": {"sync": sync}}]})
    }

    /// A tenant with a pack registry, a private Helm registry, and an OCI registry of the
    /// provider type zarf with sync off.
    fn tenant() -> MemoryApi {
        MemoryApi::new()
            .with(
                REGISTRY_LISTING,
                json!({"items": [
                    {"name": "Public Repo", "uid": "reg-public", "kind": "pack"},
                    {"name": "charts-auth", "uid": "reg-auth", "kind": "helm", "isPrivate": true},
                    {"name": "zarf", "uid": "reg-zarf", "kind": "oci"},
                ]}),
            )
            .with(
                registry_summary_route(RegistryKind::Oci),
                json!({"items": [{"metadata": {"uid": "reg-zarf"},
                    "spec": {"providerType": "zarf"},
                    "status": {"sync": {"isSyncSupported": false}}}]}),
            )
    }

    #[test]
    fn the_listings_are_read_one_time_and_give_the_registry_of_a_name_or_a_uid() {
        let api = tenant();
        let palette = Palette::new(&api);
        let mut registries = Registries::new(&palette);
        assert_eq!(
            registries.by_ref("zarf").unwrap(),
            ("zarf".to_string(), "reg-zarf".to_string())
        );
        assert_eq!(registries.by_ref("reg-auth").unwrap().0, "charts-auth");
        let err = registries.by_ref("nope").unwrap_err();
        assert!(matches!(err, Error::RegistryNotFound { .. }), "{err}");
        assert!(
            err.to_string().contains("Public Repo, charts-auth, zarf"),
            "the names in the order of the listing: {err}"
        );
        assert_eq!(
            registries.name_of("reg-public").unwrap().as_deref(),
            Some("Public Repo")
        );
        assert_eq!(registries.name_of("reg-gone").unwrap(), None);
        assert_eq!(registries.names().unwrap().len(), 3);
        assert_eq!(
            registries.oci_provider_type("reg-zarf").unwrap(),
            Some(OciProvider::Zarf.into())
        );
        assert_eq!(registries.oci_provider_type("reg-public").unwrap(), None);
        let unsynced = registries.unsynced("reg-zarf").unwrap().unwrap();
        assert_eq!(
            (unsynced.kind, unsynced.provider),
            (RegistryKind::Oci, Some(OciProvider::Zarf.into()))
        );
        assert_eq!(
            registries.unsynced("reg-auth").unwrap().unwrap().kind,
            RegistryKind::Helm
        );
        assert!(registries.unsynced("reg-public").unwrap().is_none());
        let names = registries.names().unwrap();
        assert_eq!(
            registries.unsynced_names(&names).unwrap(),
            vec!["charts-auth", "zarf"]
        );
        assert_eq!(api.calls(REGISTRY_LISTING), 1, "one read of the metadata");
        assert_eq!(
            api.calls(&registry_summary_route(RegistryKind::Oci)),
            1,
            "one read of the OCI summary"
        );
    }

    #[test]
    fn a_client_of_the_same_project_takes_the_listing_that_another_client_read() {
        let api = tenant();
        let (first, next) = (Palette::new(&api), Palette::new(&api));
        let mut registries = Registries::new(&first);
        assert_eq!(registries.names().unwrap().len(), 3);
        let mut registries = Registries::with_metadata(&next, registries.into_metadata());
        assert_eq!(
            registries.name_of("reg-auth").unwrap().as_deref(),
            Some("charts-auth")
        );
        assert_eq!(
            api.calls(REGISTRY_LISTING),
            1,
            "one read for the two clients"
        );
        assert!(
            Registries::new(&next).into_metadata().is_none(),
            "no check read it"
        );
    }

    #[test]
    fn a_listing_that_palette_does_not_have_is_kept_and_a_check_of_its_entries_gets_the_error() {
        for status in [404, 405] {
            let api = MemoryApi::new().failing(REGISTRY_LISTING, status, "{}");
            let (first, next) = (Palette::new(&api), Palette::new(&api));
            let mut registries = Registries::new(&first);
            assert!(registries.listed().unwrap().is_none());
            assert!(registries.listed().unwrap().is_none());
            let mut registries = Registries::with_metadata(&next, registries.into_metadata());
            assert!(registries.listed().unwrap().is_none());
            assert_eq!(
                api.calls(REGISTRY_LISTING),
                1,
                "HTTP {status}: one read for the two clients"
            );
            // a check that needs the entries reads again, and gets the answer of Palette
            let err = registries.metadata().unwrap_err();
            assert!(
                matches!(err, Error::Api { status: s, .. } if s == status),
                "{err}"
            );
            assert!(registries.listed().unwrap().is_none(), "the answer stays");
            assert_eq!(api.calls(REGISTRY_LISTING), 2, "HTTP {status}");
        }
    }

    #[test]
    fn a_name_that_two_registries_have_is_ambiguous_and_the_uid_names_one() {
        // a registry of the system and a registry of the tenant
        let api = MemoryApi::new().with(
            REGISTRY_LISTING,
            json!({"items": [
                {"name": "Public Repo", "uid": "reg-system", "kind": "pack"},
                {"name": "Public Repo", "uid": "reg-public", "kind": "pack"},
            ]}),
        );
        let palette = Palette::new(&api);
        let mut registries = Registries::new(&palette);
        let err = registries.by_ref("Public Repo").unwrap_err();
        assert!(
            matches!(&err, Error::RegistryNameAmbiguous { uids, .. }
                if uids == &["reg-public", "reg-system"]),
            "{err}"
        );
        assert_eq!(
            registries.by_ref("reg-system").unwrap(),
            ("Public Repo".to_string(), "reg-system".to_string())
        );
    }

    #[test]
    fn a_summary_that_palette_does_not_serve_has_no_entry_and_each_other_error_is_an_error() {
        let api = MemoryApi::new()
            .with(REGISTRY_LISTING, json!({"items": []}))
            .failing(registry_summary_route(RegistryKind::Pack), 500, "{}")
            .failing(registry_summary_route(RegistryKind::Helm), 405, "{}");
        let palette = Palette::new(&api);
        let mut registries = Registries::new(&palette);
        // the OCI summary is not registered: a 404
        assert!(registries.summary(RegistryKind::Oci).unwrap().is_none());
        assert!(registries.summary(RegistryKind::Oci).unwrap().is_none());
        assert_eq!(
            api.calls(&registry_summary_route(RegistryKind::Oci)),
            1,
            "a 404 is read one time too"
        );
        assert!(registries.summary(RegistryKind::Helm).unwrap().is_none());
        let err = registries.summary(RegistryKind::Pack).unwrap_err();
        assert!(matches!(err, Error::Api { status: 500, .. }), "{err}");
        // the key or the rate is no listing with no entry: the provider type of an OCI pack is
        // in its record
        for status in [401, 403, 429] {
            let refused = Palette::new(MemoryApi::new().failing(
                registry_summary_route(RegistryKind::Oci),
                status,
                "{}",
            ));
            let err = Registries::new(&refused)
                .oci_provider_type("reg-zarf")
                .unwrap_err();
            assert!(
                matches!(err, Error::Api { status: s, .. } if s == status),
                "{err}"
            );
        }
        // a 404 of the metadata is an error: each Palette has the listing
        let none = Palette::new(MemoryApi::new());
        let err = Registries::new(&none).metadata().unwrap_err();
        assert!(matches!(err, Error::Api { status: 404, .. }), "{err}");
    }

    #[test]
    fn the_sync_of_a_registry_is_read_from_the_summary_listing_of_its_kind() {
        let completed = json!({"isSyncSupported": true, "status": "Completed",
            "lastSyncedTime": "2026-09-30T00:00:11.000Z",
            "syncRecovery": {"syncRecoveryState": "Recovered"}});
        let api = MemoryApi::new()
            .with(
                registry_summary_route(RegistryKind::Pack),
                summary("reg-pack", completed.clone()),
            )
            .with(
                registry_summary_route(RegistryKind::Helm),
                summary("reg-helm", completed.clone()),
            )
            .with(
                registry_summary_route(RegistryKind::Oci),
                summary("reg-oci", completed),
            )
            // the route of one registry is not read
            .failing("/v1/registries/oci/reg-oci/basic/sync/status", 500, "{}");
        let palette = Palette::new(api);
        let mut registries = Registries::new(&palette);
        for (uid, pack_type) in [
            ("reg-pack", PackType::Spectro),
            ("reg-helm", PackType::Helm),
            ("reg-oci", PackType::Oci),
        ] {
            let sync = registries.sync(uid, Some(pack_type)).unwrap().unwrap();
            assert_eq!(sync.last_synced_time, "2026-09-30T00:00:11.000Z");
            // a recovery that is Recovered is no recovery that waits
            assert_eq!(sync.sync_recovery, None);
        }
        // a manifest pack has no registry, and a tier type is no pack type; the listing of the
        // kind does not have the registry
        for pack_type in [Some(PackType::Manifest), None] {
            assert!(registries.sync("reg-oci", pack_type).unwrap().is_none());
        }
        assert!(
            registries
                .sync("reg-pack", Some(PackType::Oci))
                .unwrap()
                .is_none()
        );
        // Palette answers no listing
        let none = Palette::new(MemoryApi::new());
        assert!(
            Registries::new(&none)
                .sync("reg-oci", Some(PackType::Oci))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_registry_that_never_completed_a_sync_gives_no_time() {
        let never = Palette::new(MemoryApi::new().with(
            registry_summary_route(RegistryKind::Helm),
            summary(
                "reg-helm",
                json!({"isSyncSupported": true, "status": "InProgress",
                    "lastRunTime": "2026-10-05T16:03:58.598Z",
                    "lastSyncedTime": "0001-01-01T00:00:00.000Z",
                    "syncRecovery": {"syncRecoveryState": "Recovering",
                        "message": "sync interrupted"}}),
            ),
        ));
        let sync = Registries::new(&never)
            .sync("reg-helm", Some(PackType::Helm))
            .unwrap()
            .unwrap();
        assert_eq!(sync.last_synced_time, "");
        assert_eq!(sync.last_run_time, "2026-10-05T16:03:58.598Z");
        assert!(sync.in_progress());
        assert_eq!(
            sync.sync_recovery,
            Some(SyncRecovery {
                sync_recovery_state: "Recovering".into(),
                message: "sync interrupted".into(),
            })
        );
    }

    #[test]
    fn a_version_with_the_disabled_mark_and_no_system_state_is_disabled_and_not_retired() {
        let marked = json!({"spec": {"annotations": {"disabled": "true"}}});
        assert_eq!(pack_state(&marked), Some(PackState::Disabled.into()));
        assert_eq!(
            retired_state(&marked),
            None,
            "Palette serves the version, and its validate route refuses the profile"
        );
        let deleted =
            json!({"spec": {"annotations": {"disabled": "true", "system_state": "deleted"}}});
        assert_eq!(pack_state(&deleted), Some(PackState::Deleted.into()));
        assert_eq!(retired_state(&deleted), Some(PackState::Deleted));
        for summary in [
            json!({"spec": {"annotations": {"disabled": "false"}}}),
            json!({"spec": {"annotations": {"disabled": true}}}),
            json!({"spec": {"annotations": {"system_state": ""}}}),
            json!({"spec": {}}),
        ] {
            assert_eq!(pack_state(&summary), None, "{summary}");
            assert_eq!(retired_state(&summary), None, "{summary}");
        }
    }

    #[test]
    fn a_state_that_this_release_does_not_know_stays_text_and_is_not_retired() {
        let later = json!({"spec": {"annotations": {"system_state": "quarantined"}}});
        assert_eq!(
            pack_state(&later),
            Some(Open::Unknown("quarantined".to_string()))
        );
        assert_eq!(retired_state(&later), None);
    }

    #[test]
    fn a_sync_that_palette_refuses_keeps_the_reason_and_its_note_gives_the_words_of_palette() {
        let body = crate::api::routes::error_body("InternalError", "the sync status is not ready");
        // Palette ends a body with a newline
        let api = MemoryApi::new().failing(
            registry_summary_route(RegistryKind::Pack),
            500,
            format!("{body}\n"),
        );
        let palette = Palette::new(api);
        let note = Registries::new(&palette)
            .sync_note("reg-pack", Some(PackType::Spectro), &Progress::silent())
            .unwrap();
        let reason = note.error.unwrap();
        assert_eq!(
            reason,
            format!("HTTP 500: {body}"),
            "the document keeps the body"
        );
        let line = unread_sync_note("reg-pack", &reason);
        assert_eq!(
            line,
            "note: the sync status of registry reg-pack is unavailable (HTTP 500: InternalError: \
             the sync status is not ready)"
        );
        assert!(!line.contains('{'), "no JSON of the body: {line}");
    }
}
