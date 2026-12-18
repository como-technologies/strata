//! A local stand-in for the Palette API. It serves JSON files from a directory.
//!
//! The book shows real strata output. The examples runner starts this server, points strata at it
//! with `PALETTE_API`, and runs each command of the book.
//!
//! A request reads one file:
//!
//! ```text
//! GET <path>            ProjectUid: <uid>   ->  <root>/<uid>/<path>.json
//! GET <path>            no ProjectUid       ->  <root>/tenant/<path>.json
//! GET <path>?<query>    ...                 ->  <root>/.../<path>@<query>.json
//! ```
//!
//! The query omits `startTime` and `endTime`: see `without_time`.
//!
//! When the file `<name>.json` is empty, the answer is HTTP 204 with no body, as Palette answers
//! some validate routes.
//!
//! When the file `<name>.<status>.json` exists in place of `<name>.json`, for a status of
//! [`REFUSALS`], Palette refuses the request. The answer is that status with that file as the
//! body.
//!
//! The validate route of a create, `POST /v1/spectroclusters/{cloudType}/validate`, checks the
//! permission of the key first: a file of a 403 refusal gives its answer. It then reads the body.
//! When a profile of the body is of another cloud type, the answer is HTTP 500 with the code
//! `ClusterProfilesNotSupported`, as Palette gives it. See `profile_cloud_refusal`.
//!
//! A route of the tenant, such as the saved tag filters under `/v1/filters`, refuses each request
//! that names a project. The answer is HTTP 403 with the code `ProjectUidIsNotEmpty`, whatever
//! the query, as Palette gives it: see `project_refusal`.
//!
//! The export route of a profile, `GET /v1/clusterprofiles/{uid}/export`, and its download route,
//! `GET /v1/clusterprofiles/{uid}/spc/download`, read the `Accept` header. To
//! `Accept: application/json` the answer is `{"Reader":{}}`, as Palette gives it: see the module
//! `reader`. Any other `Accept`, or none, gets the file.
//!
//! The route of the role bindings of a cluster, `GET /v1/spectroclusters/{uid}/config/rbacs`, reads
//! the `ApiKey` header. Its file holds each binding with all its subjects. A binding of the system
//! gets only the subject that is the user of the key, as Palette answers it: see the module
//! `rbacs`.
//!
//! The repave route of a cluster, `POST /v1/spectroclusters/{uid}/validate/repave`, gives its file
//! when the tenant holds one. Else the stand-in builds the target of the body and compares it with
//! the cluster, as Palette does: see the module `repave`.
//!
//! The route `POST /strata-report` is no route of Palette. It is a stand-in for the endpoint of the
//! report, so that a page can show the send of strata: see `REPORT_ENDPOINT`.
//!
//! When the file does not exist, the answer is HTTP 404 with the body that Palette gives. The
//! server reads each file at each request. So the runner can change the tenant between two
//! commands. A page can show what Palette does after an edit in place.
//!
//! The runner gives the server a log file. The server adds a line `METHOD TARGET` to it for each
//! request. So a test can show what a command sent, such as no request that changes Palette.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::{fs, thread};

use strata::api::FILE_TYPE;
use strata::api::codes::PROJECT_SCOPE_CODE;

use crate::common_palette::error_body;
use crate::server::{HttpAnswer, Request, read_request, write_answer};
use crate::tenant::{
    AUDITS, CLUSTER_SEARCH_PATH, PROFILE_SEARCH_PATH, TENANT, empty_audit_log, profile_route,
    validated_cloud,
};

mod download;
mod rbacs;
mod reader;
pub(crate) mod repave;
mod report;
use reader::{accepts_json, file_reader};
pub use report::REPORT_ENDPOINT;
use report::{REPORT_TAKEN, REPORT_TAKEN_STATUS};

/// Serve `root` on a free port of 127.0.0.1, write the port to `port_file`, and never return. With
/// `log`, add a line `METHOD TARGET` to that file for each request: a test reads what a command
/// sent.
pub fn serve(root: &Path, port_file: &Path, log: Option<&Path>) -> std::io::Result<()> {
    // The runner holds the write end of this server's standard input. Whatever ends the runner --
    // a clean exit, a failed step, a panic, a kill -- closes it, and this server stops with it.
    // A server that outlives its runner keeps the tenant directory and the port, and holds open
    // whatever the runner's output was piped into.
    thread::spawn(|| {
        let mut sink = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut sink);
        std::process::exit(0);
    });
    let listener = TcpListener::bind("127.0.0.1:0")?;
    fs::write(port_file, listener.local_addr()?.port().to_string())?;
    serve_logged(root, &listener, log)
}

/// Answer each request that arrives on `listener` from the files under `root`, and never return.
/// A test serves a tenant in its own process with this function.
#[cfg(test)]
pub fn serve_on(root: &Path, listener: &TcpListener) -> std::io::Result<()> {
    serve_logged(root, listener, None)
}

/// Answer each request that arrives on `listener` from the files under `root`, and never return.
/// With `log`, add the line of each request to that file.
fn serve_logged(root: &Path, listener: &TcpListener, log: Option<&Path>) -> std::io::Result<()> {
    let root = root.canonicalize()?;
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let root = root.clone();
        let log = log.map(Path::to_path_buf);
        // One thread for each request, as the runner can ask for several at once. A panic in one
        // request must not stop the server, and a joinless thread ends with its request.
        thread::spawn(move || {
            let _ = answer(&root, stream, log.as_deref());
        });
    }
    Ok(())
}

fn answer(root: &Path, stream: TcpStream, log: Option<&Path>) -> std::io::Result<()> {
    let Some(request) = read_request(&stream)? else {
        return Ok(());
    };
    if let Some(log) = log {
        // one write for each line, so the lines of two requests at once do not mix
        let line = format!("{} {}\n", request.method, request.target);
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)?
            .write_all(line.as_bytes())?;
    }
    let (status, body) = match profile_cloud_refusal(root, &request) {
        Some(body) => (500, body),
        None => served(root, &request)?,
    };
    let mut answer = HttpAnswer::json(status, body);
    // the file of a download is no JSON
    if status == 200 && download::is_download(&request.target) && !accepts_json(&request) {
        answer.kind = FILE_TYPE;
    }
    write_answer(&stream, &answer)
}

/// The routes that belong to the tenant: each path under them is not an operation of the project
/// scope. The saved tag filters are such routes, for the listing and for one filter.
pub(crate) const TENANT_ROUTES: &[&str] = &["/v1/filters"];

/// The refusal of a request that names a project on a route of [`TENANT_ROUTES`]: HTTP 403 and the
/// code [`PROJECT_SCOPE_CODE`], with each query. `None` for another request.
fn project_refusal(request: &Request) -> Option<Vec<u8>> {
    request.project().filter(|project| !project.is_empty())?;
    let path = route_path(&request.target);
    let on_tenant_route = TENANT_ROUTES.iter().any(|route| {
        path.strip_prefix(route_path(route))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    });
    on_tenant_route.then(|| {
        error_body(
            PROJECT_SCOPE_CODE,
            "Operation is not allowed in project scope and ProjectUid should be empty",
        )
        .into_bytes()
    })
}

/// The status and the body that the files of the tenant give for `request`.
fn served(root: &Path, request: &Request) -> std::io::Result<(u16, Vec<u8>)> {
    if let Some(body) = project_refusal(request) {
        return Ok((403, body));
    }
    if request.target == REPORT_ENDPOINT {
        return Ok((REPORT_TAKEN_STATUS, REPORT_TAKEN.to_vec()));
    }
    if let Some(body) = repave::answered(root, request) {
        return Ok((200, body));
    }
    if let Some(body) = file_reader(root, request) {
        return Ok((200, body));
    }
    if let Some(answer) = download::download(root, request) {
        return Ok(answer);
    }
    let path = file_for(root, request.project(), &request.target);
    let refusal = path.as_deref().and_then(refusal_of);
    Ok(match (path, refusal) {
        (Some(path), _) if path.is_file() && with_query(&request.target, CLUSTER_SEARCH_PATH) => {
            (200, searched(&fs::read(path)?, request.body.as_bytes()))
        }
        (Some(path), _) if path.is_file() && with_query(&request.target, PROFILE_SEARCH_PATH) => (
            200,
            profiles_searched(&fs::read(path)?, request.body.as_bytes()),
        ),
        (Some(path), _) if path.is_file() => match fs::read(path)? {
            body if body.is_empty() => (204, body),
            body => (200, rbacs::answered(root, request, body)?),
        },
        (Some(path), Some(status)) => (status, fs::read(refused(&path, status))?),
        // Palette answers an empty log for an object with no entry, and not 404
        (Some(_), None) if with_query(&request.target, AUDITS) => {
            (200, empty_audit_log().to_string().into_bytes())
        }
        _ => (
            404,
            error_body(
                "ResourceNotFound",
                &format!("no file for {}", request.target),
            )
            .into_bytes(),
        ),
    })
}

/// The refusal of the validate route of a create for a body with a profile of another cloud type,
/// as Palette gives it. It has HTTP 500, the code `ClusterProfilesNotSupported`, and the names of
/// those profiles. A profile of the cloud type `all` fits each cloud. `None` when `request` is
/// not that route, or when each profile of its body fits the cloud of the route.
///
/// A live run shows the message for one profile. The stand-in joins the names of several with a
/// comma, which no run shows.
fn profile_cloud_refusal(root: &Path, request: &Request) -> Option<Vec<u8>> {
    let cloud = validated_cloud(route_path(&request.target))?;
    // Palette checks `cluster.create` before it reads the body: a key that it refuses gets the 403
    let route = file_for(root, request.project(), &request.target);
    if route.as_deref().and_then(refusal_of) == Some(403) {
        return None;
    }
    let entity: serde_json::Value = serde_json::from_str(&request.body).ok()?;
    let names: Vec<String> = entity["spec"]["profiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let route = profile_route(p["uid"].as_str()?);
            let file = file_for(root, request.project(), &route)?;
            let profile: serde_json::Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
            let kind = profile["spec"]["published"]["cloudType"].as_str()?;
            if kind == "all" || kind.eq_ignore_ascii_case(cloud) {
                return None;
            }
            profile["metadata"]["name"].as_str().map(str::to_string)
        })
        .collect();
    if names.is_empty() {
        return None;
    }
    let message = format!(
        "Cluster profiles '{}' are not supported with '{cloud}' environment",
        names.join(", ")
    );
    Some(error_body("ClusterProfilesNotSupported", &message).into_bytes())
}

/// True when `target` asks for the route `path` with a query, as a search or a log does.
///
/// The path alone, or a longer path under it, is another route. `target` can start with no `/`, or
/// with more than one, because [`route_path`] drops each `/` at its start. The target of a request
/// starts with one.
fn with_query(target: &str, path: &str) -> bool {
    route_path(target) == path && target.contains('?')
}

/// The statuses of a refusal that a file beside the file of the answer gives:
///
/// - 403: Palette refuses the route as a whole to the key, as the audit log to a role without
///   `audit.list`.
/// - 409: the resource exists.
/// - 422: the API schema refuses the body.
/// - 500: Palette gives the refusal the type of a server fault. An example is the refusal of one
///   object to a role without the permission, with the code `OperationForbidden`.
pub(crate) const REFUSALS: [u16; 4] = [403, 409, 422, 500];

/// The file whose presence makes the server refuse the request for `path` with `status`.
pub fn refused(path: &Path, status: u16) -> PathBuf {
    path.with_extension(format!("{status}.json"))
}

/// The status of the refusal of the request for `path`, when a file of [`REFUSALS`] is there.
fn refusal_of(path: &Path) -> Option<u16> {
    REFUSALS
        .into_iter()
        .find(|status| refused(path, *status).is_file())
}

/// The clusters of the search file that the body of a search selects, as Palette reads it: each
/// group of conditions holds. A condition on `tags` holds when a value `key:value` names a label
/// of the cluster, or a value `key` names a label key. A condition on `clusterProfiles` holds when
/// a value is the name of a profile of the cluster. This is because Palette changes each name into
/// the uids of the profiles with that name, and a uid matches no name (#181). A condition on
/// `environment` holds when a value is the cloud type of the cluster. The search omits each virtual
/// cluster, of the cloud type `nested`, unless a condition asks for it.
fn searched(file: &[u8], body: &[u8]) -> Vec<u8> {
    let Ok(mut doc) = serde_json::from_slice::<serde_json::Value>(file) else {
        return file.to_vec();
    };
    let query: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    let groups = query["filter"]["filterGroups"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let holds = |cluster: &serde_json::Value, item: &serde_json::Value| {
        let c = &item["condition"]["string"];
        let labels = &cluster["metadata"]["labels"];
        let summary = &cluster["specSummary"];
        let hit = c["match"]["values"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|v| {
                let v = v.as_str().unwrap_or_default();
                match item["property"].as_str().unwrap_or_default() {
                    "clusterProfiles" => summary["clusterProfileTemplates"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|t| t["name"] == v),
                    "environment" => summary["cloudConfig"]["cloudType"] == v,
                    _ => match v.split_once(':') {
                        Some((k, value)) => labels[k] == value,
                        None => labels.get(v).is_some(),
                    },
                }
            });
        hit != c["negation"].as_bool().unwrap_or(false)
    };
    let asks_nested = groups.iter().any(|g| {
        g["filters"].as_array().into_iter().flatten().any(|f| {
            f["property"] == "environment"
                && f["condition"]["string"]["match"]["values"]
                    .as_array()
                    .is_some_and(|vs| vs.iter().any(|v| v == "nested"))
        })
    });
    if let Some(items) = doc["items"].as_array_mut() {
        items.retain(|cluster| {
            let nested = cluster["specSummary"]["cloudConfig"]["cloudType"] == "nested";
            (asks_nested || !nested)
                && groups.iter().all(|g| {
                    let filters = g["filters"].as_array().cloned().unwrap_or_default();
                    if g["conjunction"] == "or" {
                        filters.iter().any(|f| holds(cluster, f))
                    } else {
                        filters.iter().all(|f| holds(cluster, f))
                    }
                })
        });
    }
    doc.to_string().into_bytes()
}

/// The profiles of the search file that the body of a profile search selects, as Palette reads
/// it. With `filter.scope`, the items of that scope alone stay, and `listmeta.count` counts them.
/// The search gives one item for each profile name of each scope, with the uid of each version
/// in `specSummary.versions[]`.
fn profiles_searched(file: &[u8], body: &[u8]) -> Vec<u8> {
    let Ok(mut doc) = serde_json::from_slice::<serde_json::Value>(file) else {
        return file.to_vec();
    };
    let query: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    if let Some(scope) = query["filter"]["scope"].as_str()
        && let Some(items) = doc["items"].as_array_mut()
    {
        items.retain(|p| p["metadata"]["annotations"]["scope"] == scope);
        let count = items.len();
        doc["listmeta"]["count"] = serde_json::json!(count);
    }
    doc.to_string().into_bytes()
}

/// The file that answers `target` in `project`, or at tenant scope when there is no project.
/// A path that leaves the root answers nothing.
fn file_for(root: &Path, project: Option<&str>, target: &str) -> Option<PathBuf> {
    let name = file_name(target)?;
    let scope = project.filter(|p| !p.is_empty()).unwrap_or(TENANT);
    if scope.contains('/') || scope == ".." {
        return None;
    }
    Some(root.join(scope).join(name + ".json"))
}

/// The name of the file that answers the route `target`, under the directory of its scope and
/// with no `.json`. The tenant names the file of a route with it too, so the two name one file.
///
/// The name is the path with no first `/`, and the query with no time after an `@`. Both lose
/// their escapes. `None` for a path that is empty, has an empty part, or leaves the directory.
pub(crate) fn file_name(target: &str) -> Option<String> {
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (target, None),
    };
    let path = percent_decode(path.trim_matches('/'));
    if path.is_empty() || path.split('/').any(|p| p == ".." || p.is_empty()) {
        return None;
    }
    Some(match query.map(without_time) {
        Some(q) if !q.is_empty() => format!("{path}@{}", percent_decode(&q)),
        _ => path,
    })
}

/// The path of the route `target`, as the server matches it: with no query and no first `/`. A
/// const of the stand-in takes its path with it too.
pub(crate) const fn route_path(target: &str) -> &str {
    let bytes = target.as_bytes();
    let mut end = 0;
    while end < bytes.len() && bytes[end] != b'?' {
        end += 1;
    }
    let mut start = 0;
    while start < end && bytes[start] == b'/' {
        start += 1;
    }
    let (path, _) = target.split_at(end);
    path.split_at(start).1
}

/// The route that the file `relative` answers, the inverse of [`file_for`]. The path `relative` is
/// under the tenant directory, so its first part is the project or `tenant`. The route has no
/// project, no query, and no status of a refusal. `None` for a file that no request reads.
pub fn route_of(relative: &str) -> Option<String> {
    let (_scope, name) = relative.split_once('/')?;
    let (name, _) = split_refusal(name.strip_suffix(".json")?);
    let path = name.split_once('@').map_or(name, |(path, _)| path);
    Some(path.to_string())
}

/// True when the file `relative` holds the refusal of a request and not a document. Its name ends
/// with the status of a refusal, as in `v1/spectroclusters/c1/config/rbacs.500.json`.
pub fn is_refusal(relative: &str) -> bool {
    relative
        .strip_suffix(".json")
        .is_some_and(|name| split_refusal(name).1)
}

/// The name of a file without the status of a refusal, and whether it had one.
fn split_refusal(name: &str) -> (&str, bool) {
    REFUSALS
        .iter()
        .find_map(|status| name.strip_suffix(&format!(".{status}")))
        .map_or((name, false), |name| (name, true))
}

/// The query without `startTime` and `endTime`. A command sends the real time, as `verify --who`
/// sends the time of its record, and a file name cannot hold it. The server gives the full audit
/// log of a resource, and the tenant logs a write only after a record.
fn without_time(query: &str) -> String {
    query
        .split('&')
        .filter(|p| !p.starts_with("startTime=") && !p.starts_with("endTime="))
        .collect::<Vec<_>>()
        .join("&")
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&text[i + 1..i + 3], 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use strata::api::{AuditKind, PROJECT_UID_HEADER};
    use strata::closed_set::ClosedSet;
    use strata::model::cloud::Cloud;

    use super::*;
    use crate::common_palette::{
        PROFILE_LISTING, PROFILE_SEARCH, aws_validate_route, cluster_rbacs_route,
        create_validate_route, profile_audits_route,
    };
    use crate::tenant::{
        PROJECT_LISTING, Tenant, audit_log_file, pack_listing, tag_filter_listing,
    };

    /// The body of a search with one condition on `clusterProfiles`.
    fn profile_query(value: &str) -> Vec<u8> {
        serde_json::json!({"filter": {"conjunction": "and", "filterGroups": [
            {"conjunction": "and", "filters": [{"property": "clusterProfiles", "type": "string",
                "condition": {"string": {"operator": "eq", "negation": false, "ignoreCase": false,
                    "match": {"conjunction": "or", "values": [value]}}}}]}]}})
        .to_string()
        .into_bytes()
    }

    #[test]
    fn the_route_of_a_file_has_no_project_no_query_and_no_status_of_a_refusal() {
        for (file, route) in [
            ("p1/v1/clusterprofiles/abc.json", "v1/clusterprofiles/abc"),
            ("tenant/v1/packs@filters=a=b&limit=1.json", "v1/packs"),
            (
                "p1/v1/spectroclusters/c1/config/rbacs.500.json",
                "v1/spectroclusters/c1/config/rbacs",
            ),
            (
                "p1/v1/audits@resourceKind=clusterprofile&resourceUid=u1&limit=100.json",
                "v1/audits",
            ),
        ] {
            assert_eq!(route_of(file).as_deref(), Some(route), "{file}");
        }
        for file in ["p1/notes.txt", "v1.json", "p1/v1/packs.yaml"] {
            assert_eq!(route_of(file), None, "{file}");
        }
    }

    #[test]
    fn the_route_of_the_file_that_answers_a_request_is_the_path_of_the_request() {
        let root = Path::new("/r");
        for target in [
            crate::common_palette::profile_route("abc"),
            "/v1/packs?filters=a%3Db&limit=1".to_string(),
            profile_audits_route("u1", "2026-09-24T10:00:00Z"),
        ] {
            let file = file_for(root, Some("p1"), &target).unwrap();
            let relative = file.strip_prefix(root).unwrap().to_str().unwrap();
            let path = route_path(&target);
            assert_eq!(route_of(relative).as_deref(), Some(path), "{target}");
        }
    }

    #[test]
    fn the_search_takes_the_name_of_a_profile_and_a_uid_selects_no_cluster() {
        // Palette changes the name into the uids of the profiles with that name, and a value that
        // is no name selects nothing (#181)
        let file = serde_json::json!({"items": [{
            "metadata": {"uid": "c1", "name": "fred"},
            "specSummary": {"cloudConfig": {"cloudType": "aws"},
                "clusterProfileTemplates": [{"uid": "p-uid", "name": "lab-profile", "type": "cluster"}]},
        }]})
        .to_string()
        .into_bytes();
        let names = |body: &[u8]| -> Vec<String> {
            let doc: serde_json::Value = serde_json::from_slice(&searched(&file, body)).unwrap();
            doc["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["metadata"]["name"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(names(&profile_query("lab-profile")), ["fred"]);
        assert!(names(&profile_query("p-uid")).is_empty());
    }

    #[test]
    fn a_project_uid_is_the_first_part_of_the_path() {
        let route = crate::common_palette::profile_route("abc");
        let got = file_for(Path::new("/r"), Some("p1"), &route);
        assert_eq!(got.unwrap(), Path::new("/r/p1/v1/clusterprofiles/abc.json"));
    }

    /// The tenant names the file of a route of `common_palette` from the route itself. The server
    /// reads that file for a request of the route, with a query and with none. It also reads it
    /// for a route with an escape, and for a route with a time in its query.
    #[test]
    fn the_server_reads_the_file_that_the_tenant_names_for_a_route_of_the_test_helpers() {
        let root = Path::new("/r");
        for (route, file) in [
            (
                crate::common_palette::pack_listing_route("csi"),
                pack_listing("csi"),
            ),
            (
                crate::common_palette::TAG_FILTER_LISTING.to_string(),
                tag_filter_listing().to_string(),
            ),
            (
                crate::common_palette::profile_route("u1"),
                profile_route("u1"),
            ),
            (
                crate::common_palette::profile_route("a%20b"),
                profile_route("a%20b"),
            ),
            (
                profile_audits_route("u1", "2026-09-24T10:00:00Z"),
                audit_log_file(AuditKind::ClusterProfile, "u1"),
            ),
        ] {
            assert_eq!(
                file_for(root, None, &route).unwrap(),
                root.join(TENANT).join(format!("{file}.json")),
                "{route}"
            );
        }
    }

    #[test]
    fn no_project_uid_is_tenant_scope() {
        let got = file_for(Path::new("/r"), None, &format!("/{PROJECT_LISTING}"));
        assert_eq!(
            got.unwrap(),
            Path::new("/r")
                .join(TENANT)
                .join(format!("{PROJECT_LISTING}.json"))
        );
    }

    /// An empty `ProjectUid` header is tenant scope, as an empty `--project` is.
    #[test]
    fn an_empty_project_uid_is_tenant_scope() {
        let got = file_for(Path::new("/r"), Some(""), "/v1/packs");
        assert_eq!(
            got.unwrap(),
            Path::new("/r").join(TENANT).join("v1/packs.json")
        );
    }

    /// The profile listing is under the path of the profile search, and is not the search. A
    /// target of the search with no `/` at its start, or with two, asks for the search too. No
    /// caller sends such a target, and this test keeps the form that [`with_query`] takes.
    #[test]
    fn a_search_is_its_path_with_a_query() {
        assert!(with_query(PROFILE_SEARCH, PROFILE_SEARCH_PATH));
        assert!(with_query(
            &format!("/{PROFILE_SEARCH}"),
            PROFILE_SEARCH_PATH
        ));
        assert!(with_query(
            PROFILE_SEARCH.trim_start_matches('/'),
            PROFILE_SEARCH_PATH
        ));
        assert!(!with_query(
            &format!("/{PROFILE_SEARCH_PATH}"),
            PROFILE_SEARCH_PATH
        ));
        assert!(!with_query(PROFILE_LISTING, PROFILE_SEARCH_PATH));
    }

    /// The server matches the path of a request with no query and with no `/` at its start.
    #[test]
    fn the_path_of_a_route_has_no_query_and_no_slash_at_its_start() {
        for (target, path) in [
            ("/v1/packs?filters=a/b&limit=1", "v1/packs"),
            ("//v1/packs", "v1/packs"),
            ("v1/packs", "v1/packs"),
            ("/v1/packs?", "v1/packs"),
            ("/?q=/v1", ""),
        ] {
            assert_eq!(route_path(target), path, "{target}");
        }
    }

    /// A query string is part of the file name, so one path with two queries is two files.
    #[test]
    fn a_query_string_joins_the_name_after_an_at_sign() {
        let got = file_for(
            Path::new("/r"),
            Some("p1"),
            "/v1/packs?filters=a%3Db&limit=1",
        );
        assert_eq!(
            got.unwrap(),
            Path::new("/r/p1/v1/packs@filters=a=b&limit=1.json")
        );
    }

    /// The time in a query is the real time, so the file name omits it.
    #[test]
    fn a_query_leaves_out_the_time() {
        let got = file_for(
            Path::new("/r"),
            Some("p1"),
            &profile_audits_route("u1", "2026-09-24T10:00:00Z"),
        );
        assert_eq!(
            got.unwrap(),
            Path::new("/r/p1/v1/audits@resourceKind=clusterprofile&resourceUid=u1&limit=100.json")
        );
    }

    /// The validate route of a create refuses a body with a profile of another cloud type with
    /// HTTP 500 and `ClusterProfilesNotSupported`. A live run shows this (#415). A profile of the
    /// cloud type `all` fits each cloud.
    #[test]
    fn the_validate_route_of_a_create_refuses_a_profile_of_another_cloud_type() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let tenant = Tenant::new(dir, dir);
        for (uid, name, cloud) in [
            ("u-aws", "aws-stack", "aws"),
            ("u-gcp", "gcp-stack", "gcp"),
            ("u-all", "addons", "all"),
        ] {
            let profile = serde_json::json!({"metadata": {"name": name},
                "spec": {"published": {"cloudType": cloud}}});
            tenant.put("p1", &profile_route(uid), &profile);
        }
        let refusal = |target: &str, uids: &[&str]| {
            let profiles: Vec<_> = uids.iter().map(|u| serde_json::json!({"uid": u})).collect();
            let body = serde_json::json!({"spec": {"profiles": profiles}}).to_string();
            let request = Request::new("POST", target, &[(PROJECT_UID_HEADER, Some("p1"))], &body);
            profile_cloud_refusal(dir, &request)
                .map(|body| serde_json::from_slice::<serde_json::Value>(&body).unwrap())
        };
        let route = aws_validate_route();
        assert_eq!(refusal(&route, &["u-aws", "u-all"]), None);
        let got = refusal(&route, &["u-aws", "u-gcp"]).unwrap();
        assert_eq!(got["code"], "ClusterProfilesNotSupported");
        assert_eq!(
            got["message"],
            "Cluster profiles 'gcp-stack' are not supported with 'aws' environment"
        );
        // the route of another cloud type, and another route under it, are not this check
        let gcp = create_validate_route(Cloud::Gcp.as_str());
        assert_eq!(refusal(&gcp, &["u-gcp"]), None);
        assert_eq!(refusal(&format!("{route}/packs"), &["u-gcp"]), None);
        // Palette checks `cluster.create` before it reads the body. So a key that it refuses gets
        // the 403 of the route, and not the refusal of the profile
        let validate = file_for(dir, Some("p1"), &route).unwrap();
        fs::create_dir_all(validate.parent().unwrap()).unwrap();
        fs::write(refused(&validate, 403), "{}").unwrap();
        assert_eq!(refusal(&route, &["u-aws", "u-gcp"]), None);
    }

    /// A file of a refusal gives its status, and the first status of [`REFUSALS`] wins.
    #[test]
    fn the_file_of_a_refusal_gives_its_status() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let answer = dir.join("name@name=barney&version=1.1.1.1.json");
        assert_eq!(refusal_of(&answer), None);
        let file = refused(&answer, 500);
        assert_eq!(file, dir.join("name@name=barney&version=1.1.1.1.500.json"));
        fs::write(&file, "{}").unwrap();
        assert_eq!(refusal_of(&answer), Some(500));
        fs::write(refused(&answer, 409), "{}").unwrap();
        assert_eq!(refusal_of(&answer), Some(409));
    }

    /// The file that makes the server refuse a request is beside the file of the answer.
    #[test]
    fn the_file_of_a_refusal_is_beside_the_file_of_the_answer() {
        let got = file_for(Path::new("/r"), Some("p1"), &cluster_rbacs_route("c1"));
        assert_eq!(
            refused(&got.unwrap(), 500),
            Path::new("/r/p1/v1/spectroclusters/c1/config/rbacs.500.json")
        );
    }

    #[test]
    fn a_path_that_climbs_out_of_the_root_answers_nothing() {
        assert!(file_for(Path::new("/r"), None, "/../etc/passwd").is_none());
        assert!(file_for(Path::new("/r"), Some(".."), "/v1/packs").is_none());
        assert!(file_for(Path::new("/r"), Some("a/b"), "/v1/packs").is_none());
        assert!(file_for(Path::new("/r"), None, "/").is_none());
    }
}
