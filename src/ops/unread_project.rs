//! A project of the tenant that strata could not read. `consumers` searches each project for a
//! version of the tenant, and `same-release --labels` lists the profiles of each project.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, ErrorDocument};
use crate::ops::list::ListedProject;

/// A project where strata could not read, with the error of the read.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnreadProject {
    /// The project uid.
    pub uid: String,
    /// The project name, from the project listing of the tenant.
    pub name: String,
    /// True when Palette answered the read with a denial, such as `ResourceAccessDenied`: no role
    /// of the key gives the listing in the project. False when the read failed in another way.
    pub denied: bool,
    /// What Palette answered to the read, or why the read did not complete.
    #[schemars(with = "ErrorDocument")]
    pub error: Value,
}

impl UnreadProject {
    /// The project `project`, which strata could not read, with the error `e`.
    pub(crate) fn of(project: &ListedProject, e: &Error) -> Self {
        UnreadProject {
            uid: project.uid.clone(),
            name: project.name.clone(),
            denied: e.denial().is_some(),
            error: e.to_json(),
        }
    }
}
