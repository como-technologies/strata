//! The user of the key, and the names of its roles in the tenant and in a project.
//!
//! The answer of the user of the key holds no role. So strata reads the roles of that user in two
//! more routes, and sends the three requests at tenant scope.

use serde_json::Value;

use super::Palette;
use crate::api::PaletteApi;
use crate::error::Result;
use crate::json::{arr, str_at, text};
use crate::text::query_value;

/// The user of the key: `userUid`, `tenantUid`, and `orgName`. Palette needs no permission for it.
const USER_INFO: &str = "/v1/users/info";
/// The collection of the users: the roles of the user `{uid}` are under `/v1/users/{uid}`.
const USERS: &str = "/v1/users";
/// The two arrays of an answer of the roles of a user: the roles of the user itself, then the
/// roles of its teams.
const ROLE_ARRAYS: [&str; 2] = ["roles", "inheritedRoles"];

/// The names of the roles of the user of a key, as Palette gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRoles {
    /// The uid of the user of the key.
    pub user: String,
    /// The roles of the user in the tenant: its own roles, then the roles of its teams. Each name
    /// is in the list one time.
    pub tenant: Vec<String>,
    /// The roles of the user in the project of the read, in the same order. `None` for a read
    /// with no project. Empty when the user has no role in the project.
    pub project: Option<Vec<String>>,
}

impl<A: PaletteApi> Palette<A> {
    /// The user of the key, `GET /v1/users/info`: `userUid`, `tenantUid`, and `orgName`.
    ///
    /// # Errors
    ///
    /// The error of the request. Palette refuses a key that it does not know with HTTP 401 and the
    /// code `UnAuthorizedAccess`.
    pub fn key_user(&self) -> Result<Value> {
        self.api.get_json(USER_INFO)
    }

    /// The names of the roles of the user of the key: in the tenant, and in `project` when it is
    /// some. Call it with a client of the tenant.
    ///
    /// It reads [`Palette::key_user`], then `GET /v1/users/{uid}/roles`. With a project, it also
    /// reads `GET /v1/users/{uid}/projects` and takes the entry of the project.
    ///
    /// # Errors
    ///
    /// The error of the first request that fails. Palette refuses the roles in each project with
    /// HTTP 403 and the code `AccessDenied` to a key whose roles do not give `user.get` in the
    /// tenant.
    pub fn key_roles(&self, project: Option<&str>) -> Result<KeyRoles> {
        // Palette gives each user a uid. An answer with none sends a route with an empty uid, and
        // the error of Palette for it shows.
        let user = text(&self.key_user()?, "/userUid");
        let tenant = role_names(&self.api.get_json(&tenant_roles_route(&user))?);
        let project = match project {
            Some(project) => {
                let answer = self.api.get_json(&project_roles_route(&user))?;
                Some(project_roles(&answer, project))
            }
            None => None,
        };
        Ok(KeyRoles {
            user,
            tenant,
            project,
        })
    }
}

/// The roles of the user `user` in the tenant, `GET /v1/users/{uid}/roles`. A user reads its own
/// roles with no permission.
fn tenant_roles_route(user: &str) -> String {
    format!("{USERS}/{}/roles", query_value(user))
}

/// The roles of the user `user` in each project, `GET /v1/users/{uid}/projects`. Palette needs the
/// permission `user.get` in the tenant for it, also for the user itself.
fn project_roles_route(user: &str) -> String {
    format!("{USERS}/{}/projects", query_value(user))
}

/// The names of the roles of `entry`, an answer of the roles of a user or an entry of a project:
/// the names of [`ROLE_ARRAYS`], in order. A name that two arrays hold is in the list one time.
fn role_names(entry: &Value) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for role in ROLE_ARRAYS
        .iter()
        .flat_map(|key| arr(entry, &format!("/{key}")))
    {
        let name = str_at(role, "/name");
        if !name.is_empty() && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// The names of the roles of the user in the project `project`, from `answer`, the roles of the
/// user in each project. No role when the answer has no entry of the project.
fn project_roles(answer: &Value, project: &str) -> Vec<String> {
    arr(answer, "/projects")
        .iter()
        .find(|entry| str_at(entry, "/uid") == project)
        .map(role_names)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::MemoryApi;
    use crate::api::codes::Denial;
    use crate::api::routes::{self, ProjectRoles, UserRoles};
    use crate::error::Error;

    /// The uid of the user of the key in each test.
    const FRED: &str = "u-fred";

    /// The uid of the project of a read.
    const DEV: &str = "p-dev";

    /// No role.
    const NONE: UserRoles<'static> = UserRoles {
        own: &[],
        teams: &[],
    };

    /// The project prod, where the user is Project Admin.
    const PROD: ProjectRoles<'static> = ProjectRoles {
        name: "prod",
        uid: "p-prod",
        roles: UserRoles {
            own: &["Project Admin"],
            teams: &[],
        },
    };

    /// An API that gives the user [`FRED`], with the roles `tenant` in the tenant.
    fn user_with(tenant: UserRoles<'_>) -> MemoryApi {
        MemoryApi::new()
            .with(routes::USER_INFO, routes::user_info_answer(FRED, "t-1"))
            .with(
                routes::user_roles_route(FRED),
                routes::user_roles_answer(tenant),
            )
    }

    /// The code of Palette in the body of the error `e` of a read, with its HTTP status.
    fn status_and_code(e: &Error) -> (u16, String) {
        match e {
            Error::Api { status, body, .. } => {
                let body: Value = serde_json::from_str(body).unwrap();
                (*status, text(&body, "/code"))
            }
            other => panic!("no answer of Palette: {other}"),
        }
    }

    #[test]
    fn the_roles_of_the_key_are_its_own_roles_then_the_roles_of_its_teams_in_the_tenant_and_in_the_project()
     {
        let dev = ProjectRoles {
            name: "dev",
            uid: DEV,
            roles: UserRoles {
                own: &["Project Viewer"],
                teams: &["Cluster Admin", "Project Viewer"],
            },
        };
        let projects = routes::user_projects_answer(&[PROD, dev]);
        let tenant = UserRoles {
            own: &["Tenant Viewer"],
            teams: &["Tenant Viewer", "Tenant Admin"],
        };
        let api = user_with(tenant).with(routes::user_projects_route(FRED), projects);
        let palette = Palette::new(&api);
        let roles = palette.key_roles(Some(DEV)).unwrap();
        assert_eq!(
            roles,
            KeyRoles {
                user: FRED.to_string(),
                tenant: vec!["Tenant Viewer".to_string(), "Tenant Admin".to_string()],
                project: Some(vec![
                    "Project Viewer".to_string(),
                    "Cluster Admin".to_string()
                ]),
            }
        );
        // with no project, the read sends no request for the projects
        let tenant = palette.key_roles(None).unwrap();
        assert_eq!(tenant.project, None);
        assert_eq!(api.calls(&routes::user_projects_route(FRED)), 1);
        assert_eq!(api.calls(routes::USER_INFO), 2);
    }

    #[test]
    fn a_key_with_tenant_roles_only_has_no_role_in_the_project() {
        let tenant = UserRoles {
            own: &["Tenant Admin"],
            teams: &[],
        };
        let projects = routes::user_projects_answer(&[PROD]);
        let api = user_with(tenant).with(routes::user_projects_route(FRED), projects);
        let roles = Palette::new(api).key_roles(Some(DEV)).unwrap();
        assert_eq!(roles.tenant, ["Tenant Admin"]);
        assert_eq!(roles.project, Some(Vec::new()));
    }

    #[test]
    fn a_key_with_project_roles_only_reads_no_role_in_the_tenant_and_palette_refuses_its_projects()
    {
        let api = user_with(NONE).failing(
            routes::user_projects_route(FRED),
            Denial::Route.http_status(),
            routes::user_projects_denied(),
        );
        let palette = Palette::new(&api);
        assert_eq!(
            palette.key_roles(None).unwrap().tenant,
            Vec::<String>::new()
        );
        let refused = palette.key_roles(Some(DEV)).unwrap_err();
        assert_eq!(
            status_and_code(&refused),
            (403, Denial::Route.as_str().to_string())
        );
    }

    #[test]
    fn palette_refuses_a_key_that_it_does_not_know_at_the_first_read() {
        let api = MemoryApi::new().failing(routes::USER_INFO, 401, routes::key_unknown());
        let palette = Palette::new(&api);
        let refused = palette.key_user().unwrap_err();
        assert_eq!(
            status_and_code(&refused),
            (401, routes::KEY_UNKNOWN_CODE.to_string())
        );
        assert!(palette.key_roles(Some(DEV)).is_err());
        assert_eq!(api.calls(&routes::user_roles_route(FRED)), 0);
    }
}
