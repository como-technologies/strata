//! `consumers pack:<name>@<version>`: the profile versions in the scope that pin one pack version,
//! and the consumers of each one. The answer of "Where does this pack version run?".

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ConsumersOptions, ConsumersReport, consumers_with};
use crate::api::registry::Registries;
use crate::api::{Palette, PaletteApi};
use crate::error::{Error, ErrorDocument, Result};
use crate::model::scope::ProfileScope;
use crate::ops::in_project;
use crate::ops::list::profiles::list_profiles;
use crate::ops::list::{ListOptions, ListedPack, ListedProfile};
use crate::reference::{LATEST, PACK_PREFIX, Ref};
use crate::snapshot::Tool;
use crate::term::progress::Progress;
use crate::timestamp::Rfc3339;

/// Schema id of the document that `consumers pack:<name>@<version>` writes.
pub const PACK_CONSUMERS_SCHEMA: &str = "strata-pack-consumers/1";

/// The pack version whose users `consumers` lists, as the ref names it.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConsumedPack {
    /// The pack name.
    pub name: String,
    /// The pack version.
    pub version: String,
    /// The registry that the ref names, by name or by uid. Absent when the ref names none: then a
    /// pin of the version from any registry counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registry: Option<String>,
}

/// One profile version that pins the pack version, and its consumers.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PinningProfile {
    /// `<name>@<version>`, for `snapshot`, `compare`, and `consumers`.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The profile uid.
    pub uid: String,
    /// The profile name.
    pub name: String,
    /// The profile version.
    pub version: String,
    /// The scope of the version: `project`, `tenant`, or `system`, from the profile document.
    /// Absent when the document does not give it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ProfileScope>,
    /// The layer of the pin, such as `k8s`. Empty when strata could not read the profile document.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub layer: String,
    /// The name of the registry of the pin, from the registry listing. Empty when the key cannot
    /// see the registry.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub registry: String,
    /// The uid of the registry of the pin.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub registry_uid: String,
    /// The document of `consumers <uid>` for the version. Absent when strata could not read the
    /// profile document: `error` then says why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumers: Option<ConsumersReport>,
    /// Why strata could not read the profile document, or the consumers of the version. The
    /// version can pin the pack, so it stays in the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<ErrorDocument>")]
    pub error: Option<Value>,
}

impl PinningProfile {
    /// True when strata could not read the version or one of its readings, so a consumer can be
    /// missing from the answer.
    pub fn incomplete(&self) -> bool {
        self.error.is_some()
            || self
                .consumers
                .as_ref()
                .is_some_and(ConsumersReport::incomplete)
    }

    /// The number of consumers of the version. 0 when strata could not read them.
    pub fn count(&self) -> usize {
        self.consumers.as_ref().map_or(0, |c| c.count)
    }

    /// The exit status of `consumers` for the version: see [`ConsumersReport::exit_code`]. 2 when
    /// strata could not read the version or its consumers.
    pub fn exit_code(&self) -> u8 {
        self.consumers
            .as_ref()
            .map_or(2, ConsumersReport::exit_code)
    }
}

/// The document of `consumers pack:<name>@<version>`: `strata-pack-consumers/1`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackConsumersReport {
    /// The schema id of this document
    #[schemars(extend("const" = PACK_CONSUMERS_SCHEMA))]
    pub schema: String,
    /// Which tool wrote the document.
    pub tool: Tool,
    /// When, RFC 3339 UTC.
    #[schemars(with = "Rfc3339")]
    pub generated_at: String,
    /// The pack version.
    pub pack: ConsumedPack,
    /// The number of consumers of all the profile versions. Exit status 1 when it is not zero:
    /// see [`PackConsumersReport::exit_code`].
    pub count: usize,
    /// Each profile version in the scope that pins the pack version, by name and then by version.
    /// A version whose document strata could not read is here too, with its error.
    pub profiles: Vec<PinningProfile>,
}

impl PackConsumersReport {
    /// True when a reading failed, so a consumer can be missing from the answer: see
    /// [`PinningProfile::incomplete`].
    pub fn incomplete(&self) -> bool {
        self.profiles.iter().any(PinningProfile::incomplete)
    }

    /// The exit status, from the exit status of each profile version that pins the pack version. 1
    /// when one has a consumer, whatever else failed. 2 when none has one and a reading failed. 0
    /// when none has one and each reading succeeded, also when no profile version pins it.
    pub fn exit_code(&self) -> u8 {
        let codes: BTreeSet<u8> = self
            .profiles
            .iter()
            .map(PinningProfile::exit_code)
            .collect();
        [1, 2].into_iter().find(|c| codes.contains(c)).unwrap_or(0)
    }
}

/// List the profile versions in the scope that pin a pack version, and the consumers of each one.
///
/// `reference` is `pack:<name>@<version>`, or `pack:<registry>/<name>@<version>` to keep the pins
/// from one registry, by name or by uid. Strata reads each profile version of the scope for its
/// packs, as `list --pack` does. Then it reads the consumers of each version that pins the pack
/// version, as [`consumers_with`] does with `options`.
///
/// `connect` gives a client for a project uid, with `None` for the configured scope.
/// `generated_at` is the time of the report, in RFC 3339.
///
/// # Errors
///
/// `Usage` for a ref that names no pack version, for `@latest`, and for a pack ref in a project.
/// The error of `connect` for the scope, and the error of the profile listing or of the registry
/// listing. A profile version that strata cannot read stays in the report with its error.
pub fn pack_consumers<A, F>(
    reference: &Ref,
    options: &ConsumersOptions,
    mut connect: F,
    generated_at: &str,
    progress: &Progress,
) -> Result<PackConsumersReport>
where
    A: PaletteApi,
    F: FnMut(Option<&str>) -> Result<Palette<A>>,
{
    let pack = consumed_pack(reference)?;
    let home = connect(None)?;
    let listed = list_profiles(
        &home,
        &ListOptions {
            pack: Some(pack.name.clone()),
            ..ListOptions::default()
        },
        &mut Registries::new(&home),
        progress,
    )?;
    let mut profiles = Vec::new();
    for profile in listed {
        let Some(pinning) = pinning(&pack, profile) else {
            continue;
        };
        profiles.push(with_consumers(
            pinning,
            options,
            &mut connect,
            generated_at,
            progress,
        ));
    }
    Ok(PackConsumersReport {
        schema: PACK_CONSUMERS_SCHEMA.to_string(),
        tool: Tool::current(),
        generated_at: generated_at.to_string(),
        count: profiles.iter().map(PinningProfile::count).sum(),
        pack,
        profiles,
    })
}

/// The pack version that `reference` names.
///
/// # Errors
///
/// `Usage` for a ref that names no pack version, for `@latest`, and for a pack ref in a project,
/// before the first request.
fn consumed_pack(reference: &Ref) -> Result<ConsumedPack> {
    let Ref::Pack {
        registry,
        name,
        version,
    } = in_project::checked(reference)?
    else {
        return Err(Error::Usage {
            message: format!(
                "{reference} is not a pack version: give {PACK_PREFIX}<name>@<version>"
            ),
        });
    };
    // the pins of a profile name a version, and `@latest` changes with the registry
    if version == LATEST {
        return Err(Error::Usage {
            message: format!(
                "{reference} names no version: give one version, as `strata packs {name}` lists them"
            ),
        });
    }
    Ok(ConsumedPack {
        name: name.clone(),
        version: version.clone(),
        registry: registry.clone(),
    })
}

/// The pin of `pack` in `profile`, as a profile version that pins it. `None` when the profile pins
/// another version or another pack. A profile whose document strata could not read can pin it,
/// so it stays, with its error.
fn pinning(pack: &ConsumedPack, profile: ListedProfile) -> Option<PinningProfile> {
    let pin = match &profile.packs {
        Some(packs) => Some(packs.iter().find(|pk| pins(pack, pk))?),
        None if profile.error.is_some() => None,
        None => return None,
    };
    let text_of = |field: fn(&ListedPack) -> &String| pin.map(field).cloned().unwrap_or_default();
    Some(PinningProfile {
        layer: text_of(|pk| &pk.layer),
        registry: text_of(|pk| &pk.registry),
        registry_uid: text_of(|pk| &pk.registry_uid),
        reference: profile.reference,
        uid: profile.uid,
        name: profile.name,
        version: profile.version,
        scope: profile.scope,
        consumers: None,
        error: profile.error,
    })
}

/// True when `pk`, a pack of a profile version, is the version that `pack` names. The name and
/// the version are the same. When the ref names a registry, the registry of `pk` has its name or
/// its uid.
fn pins(pack: &ConsumedPack, pk: &ListedPack) -> bool {
    pk.name == pack.name
        && pk.version == pack.version
        && pack
            .registry
            .as_deref()
            .is_none_or(|r| pk.registry == r || pk.registry_uid == r)
}

/// `pinning`, with the consumers of its version. A version that strata could not read keeps its
/// error and reads no consumer. An error of the read of the consumers goes into `error`.
fn with_consumers<A, F>(
    mut pinning: PinningProfile,
    options: &ConsumersOptions,
    connect: &mut F,
    generated_at: &str,
    progress: &Progress,
) -> PinningProfile
where
    A: PaletteApi,
    F: FnMut(Option<&str>) -> Result<Palette<A>>,
{
    if pinning.error.is_some() {
        return pinning;
    }
    let read = consumers_with(
        &Ref::Uid(pinning.uid.clone()),
        options,
        &mut *connect,
        generated_at,
        progress,
    );
    match read {
        Ok(report) => pinning.consumers = Some(report),
        Err(e) => pinning.error = Some(e.to_json()),
    }
    pinning
}
