//! The header of the frame: where the reads go, what they read, what they show about the key, and
//! the roles of the key.

use strata::api::KeyRoles;
use strata::config::Config;

use crate::detail::READING;
use crate::failure::Failure;
use crate::read::Settings;

/// What the header says about the key, from the reads of the session.
///
/// A read works when it gives its documents, and the command of each one exits 0 or 1 on it. The
/// first refusal of the key stays in the header. When no read shows a refusal, the first failure
/// stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyState {
    /// No read gave an answer yet.
    NotRead,
    /// Each read of Palette worked.
    Works,
    /// A read failed, and no read showed a refusal of the key. It holds the name of the first read
    /// that failed and the words of its failure, with the error code of Palette when Palette
    /// answered.
    Failed(String),
    /// Palette refused the key: the words of the refusal, with its error code.
    Refused(String),
}

impl KeyState {
    /// The words of the header.
    pub fn words(&self) -> String {
        match self {
            KeyState::NotRead => "no read yet".to_string(),
            KeyState::Works => "each read works".to_string(),
            KeyState::Failed(words) => format!("a read failed: {words}"),
            KeyState::Refused(words) => words.clone(),
        }
    }

    /// The state that `failure` shows: a refusal of the key, or a read that failed. `line` names
    /// the read and gives the words of the failure, as the status line does.
    pub(super) fn of(failure: &Failure, line: String) -> KeyState {
        match &failure.refusal {
            Some(refusal) => KeyState::Refused(refusal.words()),
            None => KeyState::Failed(line),
        }
    }

    /// The rank of the state. A state takes the place of a state of a lower rank only, so the
    /// first state of a rank stays.
    pub(super) fn rank(&self) -> u8 {
        match self {
            KeyState::NotRead => 0,
            KeyState::Works => 1,
            KeyState::Failed(_) => 2,
            KeyState::Refused(_) => 3,
        }
    }
}

/// What the header says about the roles of the key, from the read of its user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Roles {
    /// The read of the roles runs.
    Reading,
    /// The names of the roles of the user of the key.
    Got(KeyRoles),
    /// The read failed, with the error code of Palette when Palette answered.
    Failed(Failure),
}

impl Roles {
    /// The words of the header. The roles in the project come first, then the roles in the
    /// tenant, each with its scope. A refusal names the permission that Palette refused, with its
    /// error code.
    pub fn words(&self) -> String {
        match self {
            Roles::Reading => READING.to_string(),
            Roles::Got(roles) => {
                let scoped = |names: &[String], scope: &str| -> Vec<String> {
                    names.iter().map(|n| format!("{n} ({scope})")).collect()
                };
                // a read with no project gives no role in a project
                let project = roles.project.as_deref().unwrap_or_default();
                let mut words = scoped(project, "project");
                words.extend(scoped(&roles.tenant, "tenant"));
                if words.is_empty() {
                    NO_ROLE.to_string()
                } else {
                    words.join(", ")
                }
            }
            Roles::Failed(failure) => match &failure.refusal {
                Some(refusal) => refusal.words(),
                None => failure.words.clone(),
            },
        }
    }
}

/// The words of the roles of a user that has no role in the tenant and none in the project.
const NO_ROLE: &str = "none";

/// The header of the frame: where the reads go, and what they read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// The tenant: the host of the address of Palette.
    pub tenant: String,
    /// The project of the reads, by name or by uid, or `tenant scope`.
    pub project: String,
    /// The glob of the records.
    pub records: String,
}

/// The project of a session with neither a project nor a name.
const TENANT_SCOPE: &str = "tenant scope";

impl Header {
    /// The header of a session of `settings`, with `config`, the settings of the environment.
    /// `None` when strata cannot read them: the first read then names the fault.
    pub fn of(settings: &Settings, config: Option<&Config>) -> Header {
        let tenant = config.map_or_else(
            || "-".to_string(),
            |c| {
                let url = c.base_url.as_str();
                url.split_once("://")
                    .map_or(url, |(_, host)| host)
                    .to_string()
            },
        );
        let named = config.and_then(|c| c.project_name.clone());
        let project = match (&settings.project, &settings.project_name) {
            (Some(uid), _) if uid.is_empty() => TENANT_SCOPE.to_string(),
            (Some(uid), _) => uid.clone(),
            (None, Some(name)) => name.clone(),
            (None, None) => named
                .or_else(|| config.and_then(|c| c.project_uid.clone()))
                .unwrap_or_else(|| TENANT_SCOPE.to_string()),
        };
        Header {
            tenant,
            project,
            records: settings.records.clone(),
        }
    }
}
