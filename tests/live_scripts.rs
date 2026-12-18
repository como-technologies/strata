//! The scripts of the live example under examples/live/.
//! No network: every host and every command outside this repository is a recording stand-in.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::*;
use strata::api::codes::{
    CLUSTER_UPDATE_FAILURE_CODE, DUPLICATE_CLUSTER_PACKS_CODE, Denial, INVALID_VARIABLE_CODE,
    K8S_UPGRADE_NOT_SUPPORTED_CODE, OPERATION_FORBIDDEN_CODE, PACKS_IN_CONFLICT_CODE,
    PROFILE_EXISTS_CODE, UPGRADE_NOT_SUPPORTED_CODE,
};
use strata::api::{FILE_TYPE, JSON_TYPE, MASKED, Method, PROJECT_UID_HEADER};
use strata::closed_set::ClosedSet;
use strata::model::cloud::Cloud;
use strata::model::cluster_state::ClusterState;
use strata::model::pack_state::PackState;
use strata::model::pack_type::PackType;
use strata::model::profile_type::ProfileType;
use strata::model::registry_kind::RegistryKind;
use strata::model::update::MinorSkip;
use strata::model::validation::{PaletteRefusal, answer_lines};
use strata::reference::{CLUSTER_PREFIX, TAG_PREFIX};
use strata::render::palette_line;

// ---- examples/live helpers -------------------------------------------------------------------

/// A `tofu` that reports the host and whether a key arrived, never the key itself.
const FAKE_TOFU: &str = r#"#!/usr/bin/env bash
echo "host=${SPECTROCLOUD_HOST-<unset>} key=${SPECTROCLOUD_APIKEY:+set} args=$*"
"#;

fn tf_sh(envs: &[(&str, &str)], palette_env: Option<&str>) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let bin = fake_bin(dir.path(), &[("tofu", FAKE_TOFU)]);
    let home = dir.path().join("home");
    std::fs::create_dir(&home).unwrap();
    if let Some(text) = palette_env {
        std::fs::write(home.join(".palette.env"), text).unwrap();
    }
    let mut c = Command::new("bash");
    c.arg(live_script("tf.sh"))
        .arg("output")
        .env("PATH", path_with(&bin))
        .env("HOME", &home)
        .env_remove("SPECTROCLOUD_APIKEY")
        .env_remove("SPECTROCLOUD_HOST")
        .env_remove("PALETTE_API_KEY")
        .env_remove("PALETTE_API");
    for (k, v) in envs {
        c.env(k, v);
    }
    let o = c.output_locked().unwrap();
    drop(dir);
    o
}

#[test]
fn tf_sh_passes_the_key_and_a_self_hosted_address_to_tofu() {
    let o = tf_sh(&[("PALETTE_API_KEY", "k")], None);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout).trim(),
        "host=<unset> key=set args=-chdir=".to_string()
            + live_script("terraform").to_str().unwrap()
            + " output",
        "SaaS: no host, so the provider uses its default"
    );

    let o = tf_sh(
        &[
            ("PALETTE_API_KEY", "k"),
            ("PALETTE_API", "https://palette.example.com/"),
        ],
        None,
    );
    assert!(
        text(&o.stdout).starts_with("host=palette.example.com key=set"),
        "{}",
        text(&o.stdout)
    );

    // both read from ~/.palette.env, as strata reads them
    let o = tf_sh(
        &[],
        Some("PALETTE_API_KEY=k\nexport PALETTE_API=\"http://palette.internal:8080\"\n"),
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).starts_with("host=palette.internal:8080 key=set"),
        "{}",
        text(&o.stdout)
    );

    // an explicit SPECTROCLOUD_HOST wins
    let o = tf_sh(
        &[
            ("PALETTE_API_KEY", "k"),
            ("PALETTE_API", "https://a.example.com"),
            ("SPECTROCLOUD_HOST", "b.example.com"),
        ],
        None,
    );
    assert!(
        text(&o.stdout).starts_with("host=b.example.com"),
        "{}",
        text(&o.stdout)
    );

    let o = tf_sh(&[], None);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("PALETTE_API_KEY"),
        "{}",
        text(&o.stderr)
    );
}

/// A `curl` for `tofu-install.sh`. It logs each URL to `$FAKE_CURL_LOG`, and writes the file of
/// `-o`. The archive is `$FAKE_ARCHIVE` for each `.tar.gz`. The checksums give that archive for each
/// system, or a wrong sum when `$FAKE_WRONG_SUM` has a value.
const FAKE_RELEASE_CURL: &str = r#"#!/usr/bin/env bash
out=""; url=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    --retry) shift 2 ;;
    -*) shift ;;
    *) url=$1; shift ;;
  esac
done
echo "$url" >> "$FAKE_CURL_LOG"
case "$url" in
  *_SHA256SUMS)
    sum=$(sha256sum "$FAKE_ARCHIVE" | cut -d' ' -f1)
    [ -z "${FAKE_WRONG_SUM-}" ] || sum=0000000000000000000000000000000000000000000000000000000000000000
    version=${url##*/tofu_}; version=${version%_SHA256SUMS}
    for system in linux_amd64 linux_arm64 darwin_amd64 darwin_arm64; do
      echo "$sum  tofu_${version}_$system.tar.gz"
      echo "1111111111111111111111111111111111111111111111111111111111111111  tofu_${version}_$system.zip"
    done > "$out" ;;
  *.tar.gz) cp "$FAKE_ARCHIVE" "$out" ;;
  *) exit 22 ;;
esac
"#;

/// Run `tofu-install.sh` for OpenTofu 1.12.6 in `dir`, with the stand-in of the release, and an
/// `unzip` that fails and logs its call. The archive holds a `tofu` that says its version.
fn tofu_install(dir: &Path, wrong_sum: bool) -> Output {
    let release = dir.join("release");
    std::fs::create_dir_all(&release).unwrap();
    executable(
        &release.join("tofu"),
        "#!/usr/bin/env bash\nprintf 'OpenTofu v1.12.6\\non linux_amd64\\n'\n",
    );
    let archive = dir.join("tofu.tar.gz");
    let o = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(&release)
        .arg("tofu")
        .output_locked()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let paths = [
        ("BIN_DIR", dir.join("installed")),
        ("CACHE_DIR", dir.join("cache")),
        ("FAKE_ARCHIVE", archive),
        ("FAKE_CURL_LOG", dir.join("curl.log")),
    ]
    .map(|(key, path)| (key, path.display().to_string()));
    let mut env: Vec<(&str, &str)> = paths.iter().map(|(k, v)| (*k, v.as_str())).collect();
    env.push(("TOFU_VERSION", "1.12.6"));
    if wrong_sum {
        env.push(("FAKE_WRONG_SUM", "1"));
    }
    let mut c = live_command(&live_script("tofu-install.sh"), &[], dir, &env);
    // the stand-ins of the release take the place of the curl of live_command
    fake_bin(
        dir,
        &[
            ("curl", FAKE_RELEASE_CURL),
            (
                "unzip",
                "#!/usr/bin/env bash\necho unzip >> \"$FAKE_CURL_LOG\"\nexit 9\n",
            ),
        ],
    );
    c.output_locked().unwrap()
}

/// #970: `tofu-install.sh` takes the `.tar.gz` of the release, which needs only `tar`, and calls no
/// `unzip`. It tests the checksum of the archive, and installs no binary when the checksum differs.
#[test]
fn tofu_install_sh_takes_the_tar_gz_of_the_release_and_tests_its_checksum() {
    let dir = tempfile::tempdir().unwrap();
    let o = tofu_install(dir.path(), false);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("checksum correct"),
        "{}",
        text(&o.stderr)
    );
    let installed = dir.path().join("installed/tofu");
    let version = Command::new(&installed).output_locked().unwrap();
    assert!(text(&version.stdout).starts_with("OpenTofu v1.12.6"));
    let calls = std::fs::read_to_string(dir.path().join("curl.log")).unwrap();
    assert!(
        !calls.contains("unzip") && !calls.contains(".zip"),
        "{calls}"
    );
    assert!(
        calls.lines().any(|l| l.ends_with(".tar.gz")),
        "the archive is the .tar.gz: {calls}"
    );

    let dir = tempfile::tempdir().unwrap();
    let o = tofu_install(dir.path(), true);
    assert_ne!(o.status.code(), Some(0));
    assert!(
        text(&o.stderr).contains("does not match the published checksum"),
        "{}",
        text(&o.stderr)
    );
    assert!(!dir.path().join("installed/tofu").exists());
}

/// A `curl` that answers from files: the status in `$FAKE_CURL_STATUS`, the body in
/// `$FAKE_CURL_BODY`.
/// It honors `-o <file>` and `-w '%{http_code}'`, the two options tenant.sh relies on, and logs
/// each URL.
const FAKE_CURL: &str = r#"#!/usr/bin/env bash
out=""; write=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    -w) write=$2; shift 2 ;;
    -H|-X|-d) shift 2 ;;
    -*) shift ;;
    *) echo "$1" >> "$FAKE_CURL_LOG"; shift ;;
  esac
done
if [ -n "$out" ]; then cp "$FAKE_CURL_BODY" "$out"; else cat "$FAKE_CURL_BODY"; fi
[ -n "$write" ] && printf '%s' "$(cat "$FAKE_CURL_STATUS")"
exit 0
"#;

fn tenant_cluster(status: &str, body: &str) -> (Output, String) {
    tenant_sh(&["cluster", "c-123"], status, body)
}

/// Run tenant.sh with one canned answer, and report what it asked for.
fn tenant_sh(args: &[&str], status: &str, body: &str) -> (Output, String) {
    tenant_run(args, status, body, false)
}

/// Run tenant.sh with one canned answer. When `old_jq` is true, `jq` acts as jq 1.6.
fn tenant_run(args: &[&str], status: &str, body: &str, old_jq: bool) -> (Output, String) {
    let dir = tempfile::tempdir().unwrap();
    let mut commands = vec![("curl", FAKE_CURL)];
    if old_jq {
        commands.push(("jq", JQ_1_6));
    }
    let bin = fake_bin(dir.path(), &commands);
    let (status_file, body_file, log) = (
        dir.path().join("status"),
        dir.path().join("body"),
        dir.path().join("curl.log"),
    );
    std::fs::write(&status_file, status).unwrap();
    std::fs::write(&body_file, body).unwrap();
    let o = Command::new("bash")
        .arg(live_script("tenant.sh"))
        .args(args)
        .env("PATH", path_with(&bin))
        .env("HOME", dir.path())
        .env("PALETTE_API_KEY", "k")
        .env("PALETTE_PROJECT_UID", "p-1")
        .env("FAKE_CURL_STATUS", &status_file)
        .env("FAKE_CURL_BODY", &body_file)
        .env("FAKE_CURL_LOG", &log)
        .output_locked()
        .unwrap();
    let urls = std::fs::read_to_string(&log).unwrap();
    (o, urls)
}

#[test]
fn tenant_sh_listing_prints_the_cluster_listing_palette_answers() {
    let body =
        r#"{"items":[{"metadata":{"name":"fred","uid":"c-123"},"status":{"state":"Running"}}]}"#;
    let (o, urls) = tenant_sh(&["listing"], "200", body);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        urls.contains(CLUSTER_LISTING),
        "the listing strata lists clusters from: {urls}"
    );
    let printed: serde_json::Value = serde_json::from_str(&text(&o.stdout)).unwrap();
    assert_eq!(
        printed["items"][0]["metadata"]["uid"], "c-123",
        "the answer reaches the caller unchanged, so a run records what Palette sent"
    );

    let (o, _) = tenant_sh(&["listing"], "403", "{}");
    assert_eq!(
        o.status.code(),
        Some(2),
        "a refusal is an error, not an empty listing"
    );
    assert!(text(&o.stderr).contains("HTTP 403"), "{}", text(&o.stderr));
}

#[test]
fn tenant_sh_reports_cluster_state_and_never_reads_a_gateway_404_as_deleted() {
    let (o, urls) = tenant_cluster(
        "200",
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"}}"#,
    );
    assert_eq!(o.status.code(), Some(1), "still there: {}", text(&o.stdout));
    assert_eq!(text(&o.stdout).trim(), "fred c-123: Running");
    assert!(urls.contains(&cluster_route("c-123")), "{urls}");
    assert!(
        urls.starts_with("https://api.spectrocloud.com/"),
        "SaaS by default: {urls}"
    );

    let (o, _) = tenant_cluster(
        "200",
        r#"{"metadata":{"name":"fred"},"status":{"state":"Deleted"}}"#,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "a deleted cluster answers 200 with state Deleted"
    );
    assert_eq!(text(&o.stdout).trim(), "fred c-123: Deleted");

    let (o, _) = tenant_cluster(
        "200",
        r#"{"metadata":{"name":"barney"},"status":{"state":"Provisioning","conditions":[
            {"type":"KubeConfigReady","status":"True","message":"Kubeconfig file is available."},
            {"type":"WorkerNodeAdditionDone","status":"False","message":"provision worker nodes"}]}}"#,
    );
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        text(&o.stdout),
        "barney c-123: Provisioning\n  not done: WorkerNodeAdditionDone: provision worker nodes\n",
        "a cluster that is not Running says which conditions hold it"
    );

    let (o, _) = tenant_cluster(
        "404",
        r#"{"code":"ResourceNotFound","message":"not found"}"#,
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("not found"), "{}", text(&o.stdout));

    let (o, _) = tenant_cluster("404", "404 page not found");
    assert_eq!(
        o.status.code(),
        Some(2),
        "a plain-text 404 is a gateway problem, not a deletion"
    );
    assert!(
        text(&o.stderr).contains("not proof of deletion"),
        "{}",
        text(&o.stderr)
    );

    let (o, _) = tenant_cluster("500", "boom");
    assert_eq!(o.status.code(), Some(2));
}

/// A `curl` that answers by path. It gives the body of `<api path with / as _>` under
/// `$FAKE_ROUTES`, with status 200, or 404 when there is no such file.
///
/// A `<key>.status` file overrides the status. A `<key>.keyed.status` file overrides it again for
/// a request with an `ApiKey` header. A `<key>.as-<ApiKey>.status` file overrides it for a request
/// whose `ApiKey` header holds that value, and the file `<key>.as-<ApiKey>` is the body of that
/// answer. When an executable `$FAKE_ROUTES/<route key>.sh` exists, its output is the body of each
/// answer.
///
/// It logs each request as `METHOD path` to `$FAKE_LOG`. It keeps each request body as
/// `$FAKE_ROUTES/sent/<METHOD>_<route key>`. It adds the body to
/// `$FAKE_ROUTES/sent/<METHOD>_<route key>.all`, in the order of the requests. It keeps the query
/// and the headers as `$FAKE_ROUTES/sent/<METHOD>_<route key>.request`. The line of the
/// `ApiKey` header holds `(hidden)` in place of the key.
///
/// It logs the arguments of each call as a line of `$FAKE_ROUTES/sent/curl.args`, as `/proc/<pid>/cmdline`
/// shows them. A config on standard input (`--config -`) holds the header `ApiKey`, as `palette_curl` sends
/// it. The stand-in appends that config to `$FAKE_ROUTES/sent/curl.config`, and it reads the header from it.
const FAKE_API_CURL: &str = r#"#!/usr/bin/env bash
out=""; write=""; url=""; method=GET; sent=""; headers=""; config=""
mkdir -p "$FAKE_ROUTES/sent"
echo "$*" >> "$FAKE_ROUTES/sent/curl.args"
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    -w) write=$2; shift 2 ;;
    -X) method=$2; shift 2 ;;
    --data-binary) sent=${2#@}; shift 2 ;;
    -H) headers="$headers$2"$'\n'; shift 2 ;;
    --config) [ "$2" = - ] || exit 9; config=$(cat); shift 2 ;;
    -d) shift 2 ;;
    -*) shift ;;
    *) url=$1; shift ;;
  esac
done
if [ -n "$config" ]; then
  printf '%s\n' "$config" >> "$FAKE_ROUTES/sent/curl.config"
  headers="$(printf '%s\n' "$config" | sed -n 's/^header = "\(.*\)"$/\1/p')"$'\n'"$headers"
fi
path=${url#*://*/}; query=""; [ "$path" != "${path#*\?}" ] && query=${path#*\?}; path=${path%%\?*}; key=${path//\//_}
echo "$method /$path" >> "$FAKE_LOG"
mkdir -p "$FAKE_ROUTES/sent"
[ -n "$sent" ] && cp "$sent" "$FAKE_ROUTES/sent/${method}_$key" && cat "$sent" >> "$FAKE_ROUTES/sent/${method}_$key.all"
printf 'query=%s\n%s' "$query" "$headers" | sed 's/^ApiKey:.*/ApiKey: (hidden)/' > "$FAKE_ROUTES/sent/${method}_$key.request"
body="$FAKE_ROUTES/$key"; status=404
[ -x "$body.sh" ] && "$body.sh" > "$body"
[ -f "$body" ] && status=200 || body=/dev/null
[ -f "$FAKE_ROUTES/$key.status" ] && status=$(cat "$FAKE_ROUTES/$key.status")
case "$headers" in *ApiKey:*) [ -f "$FAKE_ROUTES/$key.keyed.status" ] && status=$(cat "$FAKE_ROUTES/$key.keyed.status") ;; esac
apikey=$(printf '%s' "$headers" | sed -n 's/^ApiKey: //p')
if [ -n "$apikey" ] && [ -f "$FAKE_ROUTES/$key.as-$apikey.status" ]; then
  status=$(cat "$FAKE_ROUTES/$key.as-$apikey.status"); body="$FAKE_ROUTES/$key.as-$apikey"
  [ -f "$body" ] || body=/dev/null
fi
if [ -n "$out" ]; then cp "$body" "$out"; else cat "$body"; fi
[ -n "$write" ] && printf '%s' "$status"
exit 0
"#;

/// A `helm` whose `pull ... -d DIR` writes DIR/<name>-<version>.tgz with "chart archive\n".
///
/// It fails when `$FAKE_HELM_FAIL` has a value. It logs its arguments and the Helm home that it
/// gets to `$FAKE_TOOL_LOG`.
const FAKE_HELM: &str = r#"#!/usr/bin/env bash
echo "$* HELM_CONFIG_HOME=$HELM_CONFIG_HOME" >> "$FAKE_TOOL_LOG"
[ -z "${FAKE_HELM_FAIL:-}" ] || { echo "Error: chart not found" >&2; exit 1; }
name=""; version=""; dest=""
shift
while [ $# -gt 0 ]; do
  case "$1" in
    --repo) shift 2 ;;
    --version) version=$2; shift 2 ;;
    -d) dest=$2; shift 2 ;;
    *) name=$1; shift ;;
  esac
done
printf 'chart archive\n' > "$dest/$name-$version.tgz"
"#;

/// A `crane` whose `digest REF` prints a fixed digest.
///
/// It fails when `$FAKE_CRANE_FAIL` has a value, and logs its arguments to `$FAKE_TOOL_LOG`.
/// `$FAKE_CRANE_MISSING` is a list of images, with a space between them. For each one, the stand-in
/// answers as crane answers a tag that Docker Hub does not serve: a warning, then the error.
const FAKE_CRANE: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_TOOL_LOG"
[ -z "${FAKE_CRANE_FAIL:-}" ] || { echo "UNAUTHORIZED: authentication required" >&2; exit 1; }
case " ${FAKE_CRANE_MISSING:-} " in
  *" $2 "*)
    echo "HEAD request failed, falling back on GET: unexpected status code 404 Not Found" >&2
    echo "Error: GET https://index.docker.io/v2/$2: MANIFEST_UNKNOWN: manifest unknown" >&2
    exit 1 ;;
esac
echo "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
"#;

/// sha256 of "chart archive\n", the archive the fake helm writes.
const FAKE_CHART_SHA256: &str = "c7b3bbf2a53bd8a37070529402e843305d2cd0a95abd86cb31f9f3d2629382ed";

struct Digest {
    out: Output,
    /// What helm and crane logged.
    log: String,
    /// The TMPDIR tenant.sh ran with, and the entries it left there.
    tmp: String,
    tmp_left: usize,
}

/// Run `tenant.sh digest` with `args` against the `routes` of Palette and the stand-ins of helm
/// and crane, with `envs` in its environment.
fn tenant_digest(args: &[&str], routes: &[(&str, &str)], envs: &[(&str, &str)]) -> Digest {
    let dir = tempfile::tempdir().unwrap();
    fake_bin(dir.path(), &[("helm", FAKE_HELM), ("crane", FAKE_CRANE)]);
    let route_dir = dir.path().join("routes");
    std::fs::create_dir(&route_dir).unwrap();
    for (key, body) in routes {
        std::fs::write(route_dir.join(key), body).unwrap();
    }
    let log = dir.path().join("tools.log");
    // helm and crane write the log only when the script runs them. An empty log means no call, and
    // the `unwrap` below stops the test when the log is gone.
    std::fs::write(&log, "").unwrap();
    let log_path = log.display().to_string();
    let mut env = vec![("FAKE_TOOL_LOG", log_path.as_str())];
    env.extend_from_slice(envs);
    let args: Vec<&str> = std::iter::once("digest")
        .chain(args.iter().copied())
        .collect();
    let out = run_live("tenant.sh", &args, dir.path(), &env);
    let tmp = dir.path().join("tmp");
    Digest {
        out,
        log: std::fs::read_to_string(&log).unwrap(),
        tmp: tmp.display().to_string(),
        tmp_left: std::fs::read_dir(&tmp).unwrap().count(),
    }
}

/// The document of the Helm registry `r-helm`, at the route file of [`helm_registry_key`].
const HELM_REGISTRY: &str =
    r#"{"spec":{"endpoint":"https://charts.example.com/repo","auth":{"type":"noAuth"}}}"#;

/// The name of the route file of the Helm registry `r-helm`.
fn helm_registry_key() -> String {
    Stage::route_key(&registry_route(RegistryKind::Helm, "r-helm"))
}

/// The name of the route file of the OCI registry `r-oci` of the type `basic`.
fn oci_basic_key() -> String {
    Stage::route_key(&oci_registry_route("r-oci", "basic"))
}

/// The summary of the OCI registries: a registry of packs, `r-oci`, and a registry of charts,
/// `r-charts`.
const OCI_SUMMARY: &str = r#"{"items":[
        {"metadata":{"uid":"r-oci","name":"packs"},
         "spec":{"endpoint":"https://registry.example.com/","registryType":"basic","providerType":"pack"}},
        {"metadata":{"uid":"r-charts","name":"charts"},
         "spec":{"endpoint":"registry.example.com","registryType":"basic","providerType":"helm"}}]}"#;

/// The name of the route file of the summary of the OCI registries.
fn oci_summary_key() -> String {
    Stage::route_key(&registry_summary_route(RegistryKind::Oci))
}

#[test]
fn tenant_sh_digest_reads_the_chart_archive_and_the_pack_manifest_from_the_registry() {
    let summary = oci_summary_key();
    let (helm, basic) = (helm_registry_key(), oci_basic_key());
    let d = tenant_digest(
        &["helm", "r-helm", "nginx", "25.1.5"],
        &[(helm.as_str(), HELM_REGISTRY)],
        &[],
    );
    assert_eq!(d.out.status.code(), Some(0), "{}", text(&d.out.stderr));
    assert_eq!(
        text(&d.out.stdout).trim(),
        FAKE_CHART_SHA256,
        "the sha256 of the archive, bare hex as a Helm index records it"
    );
    assert!(
        d.log
            .contains("pull --repo https://charts.example.com/repo nginx --version 25.1.5 -d "),
        "{}",
        d.log
    );
    let home = d.log.split("HELM_CONFIG_HOME=").nth(1).unwrap_or("");
    assert!(
        home.starts_with(&format!("{}/", d.tmp)),
        "helm runs with a private home under TMPDIR, not the user's: {}",
        d.log
    );
    assert_eq!(d.tmp_left, 0, "the pulled chart is removed");

    let d = tenant_digest(
        &["oci", "r-oci", "argocd", "10.4.0.1"],
        &[
            (summary.as_str(), OCI_SUMMARY),
            (basic.as_str(), r#"{"spec":{"baseContentPath":"/team/"}}"#),
        ],
        &[],
    );
    assert_eq!(d.out.status.code(), Some(0), "{}", text(&d.out.stderr));
    assert_eq!(
        text(&d.out.stdout).trim(),
        "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    );
    assert_eq!(
        d.log.trim(),
        "digest registry.example.com/team/spectro-packs/archive/argocd:10.4.0.1"
    );
    assert_eq!(d.tmp_left, 0);

    let d = tenant_digest(
        &["oci", "r-oci", "argocd", "10.4.0.1"],
        &[
            (summary.as_str(), OCI_SUMMARY),
            (basic.as_str(), r#"{"spec":{}}"#),
        ],
        &[],
    );
    assert_eq!(d.out.status.code(), Some(0), "{}", text(&d.out.stderr));
    assert_eq!(
        d.log.trim(),
        "digest registry.example.com/spectro-packs/archive/argocd:10.4.0.1",
        "no base path"
    );
}

#[test]
fn tenant_sh_digest_exits_2_when_the_registry_cannot_be_read() {
    let summary = oci_summary_key();
    let (helm, basic) = (helm_registry_key(), oci_basic_key());
    let refused = format!("{helm}.status");
    let expect_2 = |d: &Digest, needle: &str| {
        assert_eq!(d.out.status.code(), Some(2), "{}", text(&d.out.stdout));
        assert!(
            text(&d.out.stderr).contains(needle),
            "wanted {needle:?}: {}",
            text(&d.out.stderr)
        );
        assert!(text(&d.out.stdout).trim().is_empty(), "no digest printed");
        assert_eq!(d.tmp_left, 0, "cleaned up after {needle:?}");
    };

    let d = tenant_digest(
        &["helm", "r-helm", "nginx", "25.1.5"],
        &[(
            helm.as_str(),
            r#"{"spec":{"endpoint":"https://charts.example.com","auth":{"type":"basic"}}}"#,
        )],
        &[],
    );
    expect_2(&d, "needs credentials");
    assert!(d.log.is_empty(), "helm is not run: {}", d.log);

    let d = tenant_digest(
        &["helm", "r-helm", "nginx", "25.1.5"],
        &[(helm.as_str(), HELM_REGISTRY)],
        &[("FAKE_HELM_FAIL", "1")],
    );
    expect_2(
        &d,
        "helm pull nginx 25.1.5 from https://charts.example.com/repo failed",
    );

    let d = tenant_digest(
        &["helm", "r-helm", "nginx", "25.1.5"],
        &[(helm.as_str(), HELM_REGISTRY), (refused.as_str(), "500")],
        &[],
    );
    expect_2(&d, "HTTP 500");

    let d = tenant_digest(
        &["oci", "r-charts", "podinfo", "6.0.0"],
        &[(summary.as_str(), OCI_SUMMARY)],
        &[],
    );
    expect_2(&d, "holds helm, not packs");
    assert!(d.log.is_empty(), "crane is not run: {}", d.log);

    let d = tenant_digest(
        &["oci", "r-missing", "argocd", "1.0.0"],
        &[(summary.as_str(), OCI_SUMMARY)],
        &[],
    );
    expect_2(&d, "no OCI registry r-missing");

    let d = tenant_digest(
        &["oci", "r-zot", "argocd", "1.0.0"],
        &[(
            summary.as_str(),
            r#"{"items":[{"metadata":{"uid":"r-zot"},
                "spec":{"endpoint":"zot.example.com","registryType":"zot","providerType":"pack"}}]}"#,
        )],
        &[],
    );
    expect_2(
        &d,
        "OCI registry r-zot has the type 'zot', not ecr or basic",
    );
    assert!(d.log.is_empty(), "crane is not run: {}", d.log);

    let d = tenant_digest(
        &["oci", "r-oci", "argocd", "10.4.0.1"],
        &[
            (summary.as_str(), OCI_SUMMARY),
            (basic.as_str(), r#"{"spec":{}}"#),
        ],
        &[("FAKE_CRANE_FAIL", "1")],
    );
    expect_2(&d, "log in to the registry first");

    expect_2(&tenant_digest(&["helm", "r-helm"], &[], &[]), "usage");
    expect_2(&tenant_digest(&["git", "r", "n", "1"], &[], &[]), "usage");
}

/// The sync of the ECR registry `reg-1`.
fn ecr_sync_route() -> String {
    registry_sync_route(&oci_registry_route("reg-1", "ecr"))
}

/// The sync route of `reg-1` for `FAKE_API_CURL`, at the route file `key`. Palette refuses the
/// first `$SYNC_REFUSALS` requests with HTTP 500 and `OciSyncInProgress`, and takes each request
/// after them.
fn fake_sync_route(key: &str) -> String {
    format!(
        r#"#!/usr/bin/env bash
key={key}
n=$(cat "$FAKE_ROUTES/$key.calls" 2>/dev/null || echo 0); n=$((n + 1)); echo "$n" > "$FAKE_ROUTES/$key.calls"
if [ "$n" -le "${{SYNC_REFUSALS:-0}}" ]; then
  echo 500 > "$FAKE_ROUTES/$key.status"
  echo '{{"code":"OciSyncInProgress","message":"another sync process is already in progress"}}'
else
  rm -f "$FAKE_ROUTES/$key.status"
  echo '{{}}'
fi
"#
    )
}

#[test]
fn api_sh_sync_waits_while_a_sync_of_the_registry_runs_and_asks_again() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir(&routes).unwrap();
    let key = Stage::route_key(&ecr_sync_route());
    executable(&routes.join(format!("{key}.sh")), &fake_sync_route(&key));
    // each read of the sync status gives a new run time, so the sync ends at once
    executable(
        &routes.join(format!(
            "{}.sh",
            Stage::route_key(&registry_sync_status_route(&oci_registry_route(
                "reg-1", "ecr"
            )))
        )),
        "#!/usr/bin/env bash\necho \"{\\\"status\\\":\\\"Completed\\\",\\\"lastRunTime\\\":\\\"$(date +%s%N)\\\"}\"\n",
    );
    let log = root.path().join("curl.log");
    let sync = |refusals: &str| {
        std::fs::write(&log, "").unwrap();
        let _ = std::fs::remove_file(routes.join(format!("{key}.calls")));
        run_live(
            "api.sh",
            &["sync-oci", "reg-1"],
            root.path(),
            &[("SYNC_WAIT", "0"), ("SYNC_REFUSALS", refusals)],
        )
    };
    let post = format!("{} {}", Method::Post, ecr_sync_route());
    let posts = || lines_of(&log).iter().filter(|l| **l == post).count();

    // two refusals: the third request is taken, and the sync ends
    let o = sync("2");
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(posts(), 3, "{}", std::fs::read_to_string(&log).unwrap());
    assert!(
        text(&o.stdout).contains(r#""status":"Completed""#),
        "{}",
        text(&o.stdout)
    );

    // Palette refuses each request for five minutes: exit 2, and the reason
    let o = sync("61");
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert_eq!(posts(), 60);
    assert!(
        text(&o.stderr).contains("a sync of registry reg-1 is in progress"),
        "{}",
        text(&o.stderr)
    );

    // each other refusal is an error at once
    std::fs::remove_file(routes.join(format!("{key}.sh"))).unwrap();
    std::fs::write(routes.join(&key), r#"{"code":"OciRegistryNotFound"}"#).unwrap();
    std::fs::write(routes.join(format!("{key}.status")), "500").unwrap();
    let o = sync("0");
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert_eq!(posts(), 1);
    assert!(
        text(&o.stderr).contains("answered HTTP 500"),
        "{}",
        text(&o.stderr)
    );
}

/// The routes of the add-on profile `prof-1` for the stand-in curl.
///
/// The profile has one pack `config` with one manifest `m-1`, whose content says `edited: "no"`.
/// The publish route answers.
fn addon_profile_routes(routes: &Path) {
    std::fs::create_dir_all(routes).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&profile_route("prof-1"))),
        r#"{"metadata":{"name":"addon","uid":"prof-1"},"spec":{"version":"1.0.0","published":{
            "type":"add-on","cloudType":"all","packs":[{"name":"config","tag":"1.0.0",
            "type":"manifest","layer":"addon","packUid":"pk-1","values":""}]}}}"#,
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&manifests_route("prof-1"))),
        r#"{"metadata":{},"spec":{"packs":[{"metadata":{},"spec":{"name":"config","manifests":[
            {"name":"config","uid":"m-1","digest":"d","content":"edited: \"no\"\n"}]}}]}}"#,
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&publish_route("prof-1"))),
        "{}",
    )
    .unwrap();
}

#[test]
fn api_sh_edit_keeps_each_manifest_uid_so_clusters_keep_their_copies() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    addon_profile_routes(&routes);
    let o = run_live(
        "api.sh",
        &["edit", "prof-1", r#"edited: "no""#, r#"edited: "yes""#],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let calls = std::fs::read_to_string(root.path().join("curl.log")).unwrap();
    assert!(
        calls.contains(&format!("PATCH {}", publish_route("prof-1"))),
        "{calls}"
    );
    let put = read_json(&routes.join(Stage::sent_key("PUT", &profile_route("prof-1"))));
    assert_eq!(
        put["spec"]["template"]["packs"][0]["manifests"],
        serde_json::json!([{"name": "config", "uid": "m-1", "content": "edited: \"yes\"\n"}]),
        "a manifest sent without its uid is a new manifest, and a cluster's copy of the old one is dropped when the cluster's update is accepted"
    );
}

#[test]
fn api_sh_draft_puts_the_change_with_no_publish_and_publish_publishes_it() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    addon_profile_routes(&routes);
    let log = root.path().join("curl.log");
    let api = |args: &[&str]| run_live("api.sh", args, root.path(), &[]);
    let o = api(&["draft", "prof-1", r#"edited: "no""#, r#"edited: "yes""#]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(
        calls.contains(&format!("PUT {}", profile_route("prof-1"))),
        "{calls}"
    );
    assert!(
        !calls.contains("publish"),
        "a draft is not published: {calls}"
    );
    let put = read_json(&routes.join(Stage::sent_key("PUT", &profile_route("prof-1"))));
    assert_eq!(
        put["spec"]["template"]["packs"][0]["manifests"],
        serde_json::json!([{"name": "config", "uid": "m-1", "content": "edited: \"yes\"\n"}]),
    );

    let o = api(&["publish", "prof-1"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(
        calls.ends_with(&format!("PATCH {}\n", publish_route("prof-1"))),
        "{calls}"
    );
}

#[test]
fn api_sh_delete_named_deletes_every_version_of_exactly_that_name() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir(&routes).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(PROFILE_LISTING)),
        r#"{"items":[
            {"metadata":{"name":"strata-live-addon","uid":"u1"},"spec":{"version":"1.0.0"}},
            {"metadata":{"name":"strata-live-addon","uid":"u2"},"spec":{"version":"1.0.1"}},
            {"metadata":{"name":"strata-live-addon-2","uid":"u3"},"spec":{"version":"1.0.0"}},
            {"metadata":{"name":"strata-live-profile","uid":"u4"},"spec":{"version":"1.0.0"}}
        ]}"#,
    )
    .unwrap();
    for uid in ["u1", "u2", "u3", "u4"] {
        std::fs::write(routes.join(Stage::route_key(&profile_route(uid))), "{}").unwrap();
    }
    let o = run_live(
        "api.sh",
        &["delete-named", "strata-live-addon", "strata-live-move"],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let deletes: Vec<String> = lines_of(&root.path().join("curl.log"))
        .into_iter()
        .filter(|l| l.starts_with("DELETE "))
        .collect();
    assert_eq!(
        deletes,
        ["u1", "u2"].map(|uid| format!("DELETE {}", profile_route(uid))),
        "only the exact name, never a name that starts with it"
    );
    assert!(
        text(&o.stdout).contains("strata-live-move: no versions"),
        "{}",
        text(&o.stdout)
    );
}

/// The routes of the pack listing for `api.sh packs-where`, with `count` packs in all. The page at
/// offset 0 holds `first`, and the page at offset 100 holds `second`. The listing logs each query
/// in `queries`.
fn packs_pages(routes: &Path, count: u32, first: serde_json::Value, second: serde_json::Value) {
    std::fs::create_dir_all(routes).unwrap();
    std::fs::write(routes.join("page-0.json"), first.to_string()).unwrap();
    std::fs::write(routes.join("page-100.json"), second.to_string()).unwrap();
    std::fs::write(
        routes.join("count"),
        serde_json::json!({"listmeta": {"count": count}}).to_string(),
    )
    .unwrap();
    let request = format!("{}.request", Stage::sent_key(Method::Get.as_str(), PACKS));
    executable(
        &routes.join(format!("{}.sh", Stage::route_key(PACKS))),
        &format!(
            r#"#!/usr/bin/env bash
request="$FAKE_ROUTES/{request}"
sed -n 's/^query=//p' "$request" >> "$FAKE_ROUTES/queries"
offset=$(sed -n 's/^query=.*offset=\([0-9]*\).*/\1/p' "$request")
jq -s '.[0] * {{listmeta: .[1].listmeta}}' "$FAKE_ROUTES/page-${{offset}}.json" "$FAKE_ROUTES/count"
"#
        ),
    );
}

/// The queries of the pages of the pack listing at `offsets`, one on each line, of the pack `name`
/// or of each pack. The stand-in of [`packs_pages`] keeps the queries in this form.
fn pack_page_queries(name: Option<&str>, offsets: &[usize]) -> String {
    offsets
        .iter()
        .map(|&offset| {
            let route = pack_page_route(name, offset);
            format!("{}\n", route.split_once('?').map_or("", |(_, query)| query))
        })
        .collect()
}

#[test]
fn api_sh_packs_where_reads_a_page_at_a_time_and_stops_at_the_first_pack_that_matches() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    packs_pages(
        &routes,
        250,
        serde_json::json!({"items": [listed_pack("gloo", "1.0.0", "reg-other")]}),
        serde_json::json!({"items": [
            listed_pack("gloo", "1.2.18", "reg-pub"), listed_pack("gloo", "1.2.19", "reg-pub")]}),
    );
    let filter = ".spec.registryUid == $r";
    let o = run_live(
        "api.sh",
        &["packs-where", "--arg", "r", "reg-pub", filter],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let found: serde_json::Value = serde_json::from_str(text(&o.stdout).trim()).unwrap();
    assert_eq!(
        found,
        listed_pack("gloo", "1.2.18", "reg-pub"),
        "one pack, the first that matches: {}",
        text(&o.stdout)
    );
    assert_eq!(
        text(&std::fs::read(routes.join("queries")).unwrap()),
        pack_page_queries(None, &[0, 100]),
        "the page at offset 200 is not read: the match is on the page at offset 100"
    );
}

#[test]
fn api_sh_packs_where_limits_the_listing_to_a_name_and_exits_1_when_no_pack_matches() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    packs_pages(
        &routes,
        101,
        serde_json::json!({"items": [listed_pack("gloo", "1.0.0", "reg-other")]}),
        serde_json::json!({"items": [listed_pack("gloo", "1.0.1", "reg-other")]}),
    );
    let o = run_live(
        "api.sh",
        &[
            "packs-where",
            "--name",
            "gloo",
            ".spec.registryUid == \"reg-pub\"",
        ],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), "", "no pack, no line");
    assert_eq!(
        text(&std::fs::read(routes.join("queries")).unwrap()),
        pack_page_queries(Some("gloo"), &[0, 100]),
        "the name goes to Palette, and each page is read"
    );
}

#[test]
fn api_sh_packs_where_exits_2_when_palette_refuses_a_page() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    packs_pages(
        &routes,
        1,
        serde_json::json!({"items": []}),
        serde_json::json!({}),
    );
    std::fs::write(
        routes.join(format!("{}.status", Stage::route_key(PACKS))),
        "500",
    )
    .unwrap();
    let o = run_live("api.sh", &["packs-where", "true"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    assert!(
        text(&o.stderr).contains(&format!(
            "{} {} answered HTTP 500",
            Method::Get,
            pack_page_route(None, 0)
        )),
        "{}",
        text(&o.stderr)
    );
}

/// The body of an add-on profile that `api.sh` sent to Palette has this shape, whichever command
/// built it. `pack` is its one pack.
fn assert_addon_body(sent: &serde_json::Value, name: &str, cloud: &str, pack: serde_json::Value) {
    assert_eq!(
        *sent,
        serde_json::json!({"metadata": {"name": name},
            "spec": {"version": "1.0.0", "template": {"type": "add-on", "cloudType": cloud,
                "packs": [pack]}}})
    );
}

#[test]
fn api_sh_pin_profile_and_probe_profile_send_the_same_shape_of_add_on_profile() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    packs_pages(
        &routes,
        1,
        serde_json::json!({"items": [listed_pack("gloo", "1.2.18", "reg-pub")]}),
        serde_json::json!({}),
    );
    std::fs::write(
        routes.join(Stage::route_key(PROFILES)),
        r#"{"uid":"prof-9"}"#,
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&publish_route("prof-9"))),
        "{}",
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&profile_route("prof-9"))),
        "{}",
    )
    .unwrap();
    let values = root.path().join("values.yaml");
    std::fs::write(&values, "a: 1\n").unwrap();
    let sent = || read_json(&routes.join(Stage::sent_key(Method::Post.as_str(), PROFILES)));

    // pin-profile: the pack that the registry lists gives its uid, and the profile has the cloud
    let o = run_live(
        "api.sh",
        &[
            "pin-profile",
            "pinned",
            "reg-pub",
            "spectro",
            "gloo",
            "1.2.18",
            values.to_str().unwrap(),
            "addon",
            "1.2.x",
            "aws",
        ],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), "prof-9\n");
    assert_addon_body(
        &sent(),
        "pinned",
        "aws",
        serde_json::json!({"name": "gloo", "tag": "1.2.x", "registryUid": "reg-pub",
            "type": "spectro", "layer": "addon", "values": "a: 1\n", "uid": "pk-gloo-1.2.18"}),
    );

    // the registry lists no such version: the pack has no uid
    let o = run_live(
        "api.sh",
        &["pin-profile", "pinned", "reg-pub", "oci", "gloo", "9.9.9"],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_addon_body(
        &sent(),
        "pinned",
        "all",
        serde_json::json!({"name": "gloo", "tag": "9.9.9", "registryUid": "reg-pub",
            "type": "oci", "layer": "addon", "values": ""}),
    );

    // probe-profile: the listing gives the whole pack, and Palette takes the profile
    let o = run_live(
        "api.sh",
        &["probe-profile", "gloo", "reg-pub", "1.2.18"],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), "accepted\n");
    assert_addon_body(
        &sent(),
        "strata-probe-gloo",
        "all",
        serde_json::json!({"name": "gloo", "tag": "1.2.18", "uid": "pk-gloo-1.2.18",
            "registryUid": "reg-pub", "type": "spectro", "layer": "addon",
            "values": "values of gloo\n"}),
    );
    let calls = std::fs::read_to_string(root.path().join("curl.log")).unwrap();
    assert!(
        calls.ends_with(&format!("DELETE {}\n", profile_route("prof-9"))),
        "{calls}"
    );

    // a registry that lists no such version: exit 2, and no profile
    let create = format!("{} {PROFILES}", Method::Post);
    let before = calls.matches(&create).count();
    let o = run_live(
        "api.sh",
        &["probe-profile", "gloo", "reg-pub", "9.9.9"],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("registry reg-pub lists no gloo@9.9.9"),
        "{}",
        text(&o.stderr)
    );
    let calls = std::fs::read_to_string(root.path().join("curl.log")).unwrap();
    assert_eq!(calls.matches(&create).count(), before);
}

/// A script that uses the helpers of lib.sh the way a script of the live example does. It prints
/// its usage, and then the heading of stage 1 and of stage 2, and writes summary.md.
fn lib_demo(dir: &Path, strata: &str, args: &[&str]) -> Output {
    let script = dir.join("demo.sh");
    executable(
        &script,
        &format!(
            r#"#!/usr/bin/env bash
# The demo of lib.sh.
#
#   demo.sh [FROM]
#
# It prints the usage.
set -uo pipefail
script=demo
from=${{1:-1}}
. '{lib}'
run=$PWD/runs/20260101T000000Z/demo
mkdir -p "$run" && cd "$run" || exit 2
usage
stage 1 "first" || echo "no heading for stage 1"
stage 2 "second" || echo "no heading for stage 2"
[ -z "${{2:-}}" ] || run_id=$2
check demo-ok 0 'it passes' -- true
write_summary "the demo" ", cluster $(md span "c\`1")," "add-on $(md span a-1)."
cat summary.md
echo "$addon_from -> $addon_to"
"#,
            lib = live_script("lib.sh").display()
        ),
    );
    Command::new("bash")
        .arg(&script)
        .args(args)
        .current_dir(dir)
        .env("STRATA_BIN", strata)
        .output_locked()
        .unwrap()
}

#[test]
fn lib_sh_prints_the_usage_and_the_heading_of_a_stage_and_writes_the_summary_of_a_run() {
    let dir = tempfile::tempdir().unwrap();
    let strata = dir.path().join("strata");
    executable(&strata, "#!/usr/bin/env bash\necho 'strata 9.9.9'\n");
    let o = lib_demo(dir.path(), strata.to_str().unwrap(), &["2"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        format!(
            "The demo of lib.sh.\n\
         \n\
         \x20 demo.sh [FROM]\n\
         \n\
         It prints the usage.\n\
         no heading for stage 1\n\
         == stage 2: second\n\
         PASS  {:<32} expected 0, got 0\n\
         # the demo\n\
         \n\
         Run `20260101T000000Z` with `strata 9.9.9`, cluster ``c`1``, add-on `a-1`.\n\
         \n\
         | result | check | expected exit | got | what it shows |\n\
         |---|---|---|---|---|\n\
         | PASS | `demo-ok` | 0 | 0 | it passes |\n\
         edited: \"no\" -> edited: \"yes\"\n",
            "demo-ok"
        ),
        "{}",
        text(&o.stderr)
    );
    let steps =
        std::fs::read_to_string(dir.path().join("runs/20260101T000000Z/demo/steps.log")).unwrap();
    assert!(steps.contains("== stage 2: second\n"), "{steps}");

    // a script that sets run_id names its own run, and a missing binary omits the version. The
    // run id and a value of the note hold a backtick, so each code span has a longer fence
    let o = lib_demo(dir.path(), "/no/such/strata", &["1", "custom`run"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains("\nRun ``custom`run``, cluster ``c`1``, add-on `a-1`.\n"),
        "{}",
        text(&o.stdout)
    );
}

/// The criterion of #890: `summary_table` of lib.sh writes each value of a row as a cell of
/// markdown. So a `|`, a tag, a mark of markdown, or a mention in a value shows as text. The row
/// keeps its five cells. The same holds for a SEEN line that a script writes itself, whose words
/// take the place of the exit codes.
#[test]
fn lib_sh_writes_each_value_of_a_row_of_the_summary_as_a_cell_of_markdown() {
    let dir = tempfile::tempdir().unwrap();
    let o = Command::new("bash")
        .arg("-c")
        .arg(format!(
            r#"script=demo; . '{lib}'
check odd-words 1 "$WHAT" -- false
printf '%-4s  %-32s %s\n' SEEN floating 'the *registry* lists no tag | for <version>' >> steps.log
summary_table"#,
            lib = live_script("lib.sh").display()
        ))
        .current_dir(dir.path())
        .env("STRATA_BIN", "/no/such/strata")
        .env(
            "WHAT",
            format!("{} | {}", common::ANSWER_MARKS, common::ANSWER_MENTIONS),
        )
        .output_locked()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let table = text(&o.stdout);
    let what = format!(
        "{} \\| {}",
        strata::text::markdown_cell(common::ANSWER_MARKS),
        strata::text::markdown_cell(common::ANSWER_MENTIONS)
    );
    assert_eq!(
        common::table_rows(&table, "| result |"),
        [
            ["PASS", "`odd-words`", "1", "1", what.as_str()],
            [
                "SEEN",
                "`floating`",
                "\\*registry\\*",
                "no tag \\| for &lt;version&gt;",
                ""
            ],
        ],
        "{table}"
    );
    common::assert_answer_marks_as_text(&table);
    common::assert_answer_mentions_as_text(&table);
}

/// The criterion of #894: each live script writes each value of the note of `write_summary` with
/// `md span`, and writes no code span by hand. The note is in the call of `write_summary`, and in
/// the function `summary` that calls it. The demo of lib.sh shows a value with a backtick.
#[test]
fn each_live_script_writes_each_value_of_the_note_of_its_summary_with_md_span() {
    let mut callers = 0;
    for path in walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/live")) {
        if path.extension().is_none_or(|e| e != "sh") {
            continue;
        }
        let script = std::fs::read_to_string(&path).unwrap();
        let (mut note, mut in_summary, mut in_call) = (Vec::new(), false, false);
        for line in script.lines() {
            in_summary = in_summary || line == "summary() {";
            in_call = in_call || line.trim_start().starts_with("write_summary \"");
            if in_summary || in_call {
                note.push(line);
            }
            in_call = in_call && line.ends_with('\\');
            in_summary = in_summary && line != "}";
        }
        if !note
            .iter()
            .any(|l| l.trim_start().starts_with("write_summary \""))
        {
            continue;
        }
        callers += 1;
        for line in note {
            assert!(
                !line.contains("\\`"),
                "{} writes a code span by hand in its note: {line}",
                path.display()
            );
        }
    }
    assert!(callers > 40, "{callers} scripts call write_summary");
}

#[test]
fn lib_sh_stops_the_send_of_the_report_whatever_the_machine_says() {
    let dir = tempfile::tempdir().unwrap();
    let probe = dir.path().join("probe.sh");
    executable(
        &probe,
        &format!(
            "#!/usr/bin/env bash\nset -uo pipefail\nscript=probe\n. '{lib}'\nprintf '%s' \"$STRATA_REPORT\"\n",
            lib = live_script("lib.sh").display()
        ),
    );
    // the environment and a file of the home both start the send. The script sets the variable,
    // and the environment has priority over the file.
    std::fs::write(dir.path().join(".palette.env"), "STRATA_REPORT=1\n").unwrap();
    for machine in [Some("1"), Some("yes"), None] {
        let mut c = Command::new("bash");
        c.arg(&probe)
            .env("HOME", dir.path())
            .env("STRATA_BIN", "/no/such/strata")
            .env_remove("STRATA_REPORT");
        if let Some(setting) = machine {
            c.env("STRATA_REPORT", setting);
        }
        let o = c.output_locked().unwrap();
        assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
        assert_eq!(text(&o.stdout), "0", "{machine:?}");
    }
}

/// `isolate_git` of lib.sh gives git the author that the script names, and removes each git
/// setting of the environment. So a git user of the machine does not hide the config of the
/// repository.
#[test]
fn lib_sh_gives_git_the_author_of_the_script_and_no_setting_of_the_machine() {
    let dir = tempfile::tempdir().unwrap();
    let probe = dir.path().join("probe.sh");
    executable(
        &probe,
        &format!(
            "#!/usr/bin/env bash\nset -uo pipefail\nscript=probe\n. '{lib}'\nisolate_git probe\n\
             git init -q repo && git -C repo config user.name local\n\
             git -C repo config user.name\n\
             git -C repo var GIT_AUTHOR_IDENT | cut -d' ' -f1-2\n",
            lib = live_script("lib.sh").display()
        ),
    );
    for machine in MACHINE_GIT_USER {
        let work = tempfile::tempdir().unwrap();
        let o = Command::new("bash")
            .arg(&probe)
            .current_dir(work.path())
            .env("STRATA_BIN", "/no/such/strata")
            .envs(machine.iter().copied())
            .output_locked()
            .unwrap();
        assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
        assert_eq!(
            text(&o.stdout),
            "local\nprobe <probe@example.com>\n",
            "{machine:?}"
        );
    }
}

/// lib.sh stops on a strata-preflight or a strata-tui that is older than its sources, as it stops on
/// such a strata. `strata preflight` runs the strata-preflight beside strata, so an older one tests old
/// rules (#822). `strata tui` runs the strata-tui beside it (#1163).
#[test]
fn live_scripts_refuse_a_strata_preflight_or_strata_tui_binary_older_than_the_sources() {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("examples/live");
    let release = root.path().join("target/release");
    let rules = root.path().join("crates/strata-preflight/rules");
    let tui_src = root
        .path()
        .join("crates")
        .join(strata::TUI_BINARY)
        .join("src");
    for d in [&live, &release, &rules, &tui_src, &root.path().join("src")] {
        std::fs::create_dir_all(d).unwrap();
    }
    copy_scripts(
        root.path(),
        &["examples/live/lib.sh", "examples/live/common.sh"],
    );
    executable(
        &live.join("probe.sh"),
        "script=probe\n. \"$(dirname \"$0\")/lib.sh\"\necho ran\n",
    );
    let now = std::time::SystemTime::now();
    let built_at = |binary: &Path, seconds: i64| {
        let at = if seconds < 0 {
            now - std::time::Duration::from_secs(seconds.unsigned_abs())
        } else {
            now + std::time::Duration::from_secs(seconds.unsigned_abs())
        };
        std::fs::File::options()
            .write(true)
            .open(binary)
            .unwrap()
            .set_modified(at)
            .unwrap();
    };
    let strata = release.join("strata");
    let preflight = release.join("strata-preflight");
    executable(&strata, "#!/bin/sh\n");
    executable(&preflight, "#!/bin/sh\n");
    let tui = release.join(strata::TUI_BINARY);
    executable(&tui, "#!/bin/sh\n");
    let screen = tui_src.join("app.rs");
    let changed = format!("// changed after the build of {}\n", strata::TUI_BINARY);
    std::fs::write(&screen, changed).unwrap();
    let rule = rules.join("compute.yaml");
    std::fs::write(&rule, "# changed after the build of strata-preflight\n").unwrap();
    // strata and strata-tui are newer than each source, and strata-preflight is older than a rule
    built_at(&strata, 5);
    built_at(&tui, 5);
    built_at(&preflight, -600);
    let probe = |strata_bin: Option<&Path>| {
        let mut c = Command::new("bash");
        c.arg(live.join("probe.sh")).env_remove("STRATA_BIN");
        if let Some(bin) = strata_bin {
            c.env("STRATA_BIN", bin);
        }
        c.output_locked().unwrap()
    };

    let o = probe(None);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    assert_eq!(
        text(&o.stderr),
        format!(
            "probe: {} is older than {}; run just build\n",
            preflight.display(),
            rule.display()
        )
    );

    // rebuilt: the binary is newer than each source
    built_at(&preflight, 5);
    let o = probe(None);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), "ran\n");

    // strata-tui is older than a source of its own
    built_at(&tui, -600);
    let o = probe(None);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    assert_eq!(
        text(&o.stderr),
        format!(
            "probe: {} is older than {}; run just build\n",
            tui.display(),
            screen.display()
        )
    );

    // each binary beside a strata of STRATA_BIN is the caller's to keep current
    built_at(&preflight, -600);
    let o = probe(Some(&strata));
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
}

#[test]
fn common_sh_defines_its_seven_functions_and_nothing_else_and_it_prints_nothing_when_a_script_sources_it()
 {
    // lib.sh stops on a stale binary of strata. common.sh is for a script that runs no strata, so
    // it holds no check
    let dir = tempfile::tempdir().unwrap();
    let demo = dir.path().join("demo.sh");
    executable(
        &demo,
        &format!(
            "#!/usr/bin/env bash\n# The demo of common.sh.\n#\n#   demo.sh\nset -uo pipefail\nscript=demo\n. '{common}'\ndeclare -F\nusage\ndie 'it failed'\n",
            common = live_script("common.sh").display()
        ),
    );
    // no variable of the machine, so that no exported function of the machine shows in the list
    let o = Command::new("bash")
        .arg(&demo)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap())
        .output_locked()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(
        text(&o.stdout),
        "declare -f aws_text\ndeclare -f die\ndeclare -f pages\ndeclare -f prefixed_name\ndeclare -f usage\n\
         declare -f var\ndeclare -f var_or_default\nThe demo of common.sh.\n\n  demo.sh\n"
    );
    assert_eq!(text(&o.stderr), "demo: it failed\n");
}

/// `pages` of `common.sh` reads a stand-in route of two pages, three times. The first run has a
/// limit of five pages, and the second a limit of one page. In the third, the second page fails.
#[test]
fn pages_of_common_sh_reads_each_page_by_its_continue_token_and_gives_the_items_as_one_list() {
    let dir = tempfile::tempdir().unwrap();
    let demo = dir.path().join("demo.sh");
    executable(
        &demo,
        &format!(
            r#"#!/usr/bin/env bash
set -uo pipefail
script=demo
. '{common}'
# page PATH: a route of two pages. With BROKEN, the second page fails.
page() {{
  echo "$1" >> "$LOG"
  case "$1" in
    '/v1/things?limit=2') echo '{{"items":[{{"n":1}},{{"n":2}}],"listmeta":{{"continue":"a b/="}}}}' ;;
    '/v1/things?limit=2&continue=a%20b%2F%3D')
      [ -z "${{BROKEN:-}}" ] || exit 1
      echo '{{"items":[{{"n":3}}],"listmeta":{{"continue":""}}}}' ;;
    *) echo "no route $1" >&2; exit 1 ;;
  esac
}}
pages "$MAX" '/v1/things?limit=2' page
"#,
            common = live_script("common.sh").display()
        ),
    );
    let log = dir.path().join("paths.log");
    let run = |max: &str, broken: bool| {
        let _ = std::fs::remove_file(&log);
        let mut c = Command::new(&demo);
        c.env("MAX", max).env("LOG", &log);
        if broken {
            c.env("BROKEN", "1");
        }
        let o = c.output_locked().unwrap();
        let paths = std::fs::read_to_string(&log).unwrap();
        (o, paths)
    };
    let both = "/v1/things?limit=2\n/v1/things?limit=2&continue=a%20b%2F%3D\n";

    let (o, paths) = run("5", false);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), "[{\"n\":1},{\"n\":2},{\"n\":3}]\n");
    assert_eq!(paths, both);

    let (o, paths) = run("1", false);
    assert_eq!(o.status.code(), Some(3));
    assert_eq!(text(&o.stdout), "[{\"n\":1},{\"n\":2}]\n");
    assert_eq!(
        text(&o.stderr),
        "demo: page 1 of /v1/things?limit=2 names a next page\n"
    );
    assert_eq!(paths, "/v1/things?limit=2\n");

    let (o, paths) = run("5", true);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(text(&o.stdout), "[{\"n\":1},{\"n\":2}]\n");
    assert_eq!(paths, both);
}

#[test]
fn the_functions_of_common_sh_are_defined_there_alone_and_the_scripts_that_use_them_source_it() {
    // the same two lines were in lib.sh, contract.sh, and contract-profiles.sh, and then in the
    // scripts that run no strata. aws-inventory.sh and aws-cleanup.sh each had a read of AWS, and
    // eks-nodegroups.sh had a read of terraform.tfvars
    let common = repo_file("examples/live/common.sh");
    let die = r#"die() { echo "$script: $*" >&2; exit 2; }"#;
    assert!(common.lines().any(|l| l == die), "common.sh has die");
    assert!(
        common
            .lines()
            .any(|l| l.starts_with("usage() { sed -n '2,/^set -uo/p'")),
        "common.sh has usage"
    );
    assert!(
        common.lines().any(|l| l == "aws_text() {"),
        "common.sh has aws_text"
    );
    for head in ["var() {", "var_or_default() {"] {
        assert!(common.lines().any(|l| l == head), "common.sh has {head}");
    }
    // any head of the functions is a copy, also one with another text or an indent
    for dir in ["examples/live", "deploy"] {
        for path in walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)) {
            if path.extension().is_none_or(|e| e != "sh")
                || path.ends_with("examples/live/common.sh")
            {
                continue;
            }
            let script = std::fs::read_to_string(&path).unwrap();
            assert!(
                !script.lines().any(|l| {
                    let l = l.trim_start();
                    [
                        "die()",
                        "usage()",
                        "aws_text()",
                        "var()",
                        "var_or_default()",
                    ]
                    .iter()
                    .any(|head| l.starts_with(head))
                }),
                "{} defines a function of common.sh again: source common.sh",
                path.display()
            );
        }
    }
    for (file, source) in [
        ("examples/live/lib.sh", ". \"$live/common.sh\"\n"),
        ("examples/live/contract.sh", ". \"$live/common.sh\"\n"),
        (
            "examples/live/contract-profiles.sh",
            ". \"$live/common.sh\"\n",
        ),
        ("examples/live/api.sh", ". \"$live/common.sh\"\n"),
        ("examples/live/tenant.sh", ". \"$live/common.sh\"\n"),
        ("examples/live/tofu-install.sh", ". \"$live/common.sh\"\n"),
        ("examples/live/aws-inventory.sh", ". \"$live/common.sh\"\n"),
        ("examples/live/aws-cleanup.sh", ". \"$live/common.sh\"\n"),
        ("examples/live/eks-nodegroups.sh", ". \"$live/common.sh\"\n"),
        ("examples/live/gcp-inventory.sh", ". \"$live/common.sh\"\n"),
        (
            "deploy/contract/timer.sh",
            ". \"$repo/examples/live/common.sh\"\n",
        ),
        (
            "deploy/report/deploy.sh",
            ". \"$repo/examples/live/common.sh\"\n",
        ),
    ] {
        assert!(repo_file(file).contains(source), "{file} sources common.sh");
    }
}

/// The route that gives the release, as Palette answers it. It gives the release to a call with no
/// key, and HTTP 500 to a call with an `ApiKey` header.
fn release_route(routes: &Path) {
    std::fs::create_dir_all(routes).unwrap();
    let key = Stage::route_key(PALETTE_RELEASE);
    std::fs::write(
        routes.join(&key),
        r#"{"version":{"installedVersion":"4.10.17-patch.1"}}"#,
    )
    .unwrap();
    std::fs::write(routes.join(format!("{key}.keyed.status")), "500").unwrap();
}

/// The key of Palette is in no argument of `curl`. A process shows its arguments in
/// `/proc/<pid>/cmdline`, so a call that sends the key puts the header in a config on standard input.
#[test]
fn the_key_of_palette_is_in_no_argument_of_curl() {
    const KEY: &str = "k-SECRET-0123456789";
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir_all(&routes).unwrap();
    for (route, body) in [
        (
            Stage::route_key(&profile_route("p-1")).as_str(),
            r#"{"metadata":{"uid":"p-1"}}"#,
        ),
        (
            Stage::route_key(&cluster_kubeconfig_route("c-1")).as_str(),
            "apiVersion: v1\n",
        ),
        (
            Stage::route_key(CLUSTER_LISTING).as_str(),
            r#"{"items":[]}"#,
        ),
        (
            Stage::route_key(&profile_route("prof-2")).as_str(),
            r#"{"metadata":{"uid":"prof-2"},"spec":{"published":{"packs":[
                {"name":"kubernetes","tag":"1.36.2","type":"spectro","layer":"k8s","values":"a: 1\n"}]}}}"#,
        ),
        (
            Stage::route_key(&cluster_validate_repave_route("c-1")).as_str(),
            no_repave().to_string().as_str(),
        ),
        (
            Stage::route_key(&cluster_route("c-1")).as_str(),
            r#"{"spec":{"clusterProfileTemplates":[{"uid":"prof-1"}]}}"#,
        ),
    ] {
        std::fs::write(routes.join(route), body).unwrap();
    }
    let profile = profile_route("p-1");
    let calls: [(&str, &[&str]); 6] = [
        ("api.sh", &["get", profile.as_str()]),
        ("api.sh", &["get-status", profile.as_str()]),
        ("api.sh", &["get-kubeconfig", "c-1"]),
        ("api.sh", &["delete", "p-1"]),
        ("tenant.sh", &["listing"]),
        ("tenant.sh", &["repave", "c-1", "prof-1", "prof-2"]),
    ];
    for (script, args) in calls {
        let o = run_live(script, args, root.path(), &[("PALETTE_API_KEY", KEY)]);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{script} {args:?}: {}",
            text(&o.stderr)
        );
    }
    let arguments = std::fs::read_to_string(routes.join("sent/curl.args")).unwrap();
    // Each call runs curl once. The repave reads a profile and the cluster, and asks Palette, so
    // it runs curl three times.
    let curls = calls.len() + 2;
    assert_eq!(
        arguments.lines().count(),
        curls,
        "the calls of curl: {arguments}"
    );
    assert!(
        !arguments.contains(KEY),
        "the key is in an argument of curl: {arguments}"
    );
    assert!(
        !arguments.contains("ApiKey"),
        "the header is in an argument of curl: {arguments}"
    );
    for line in arguments.lines() {
        assert!(
            line.starts_with("--config - "),
            "a call reads its config from standard input: {line}"
        );
    }
    // The key reached each call through the config, so the stand-in saw the header.
    let config = std::fs::read_to_string(routes.join("sent/curl.config")).unwrap();
    let header = format!("header = \"ApiKey: {KEY}\"");
    assert_eq!(
        config.lines().filter(|l| *l == header).count(),
        curls,
        "{config}"
    );
    let request = format!(
        "{}.request",
        Stage::sent_key(Method::Get.as_str(), CLUSTER_LISTING)
    );
    let request = std::fs::read_to_string(routes.join(request)).unwrap();
    assert!(request.contains("ApiKey: (hidden)"), "{request}");
}

/// A key with a quote or a backslash reaches curl as the config reads it.
/// A key with a line break stops the script before any call, because it could add a line to the config.
#[test]
fn palette_curl_escapes_the_key_for_the_config_and_refuses_a_line_break() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir_all(&routes).unwrap();
    let profile = profile_route("p-1");
    std::fs::write(routes.join(Stage::route_key(&profile)), "{}").unwrap();
    let o = run_live(
        "api.sh",
        &["get", profile.as_str()],
        root.path(),
        &[("PALETTE_API_KEY", "a\"b\\c")],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let config = std::fs::read_to_string(routes.join("sent/curl.config")).unwrap();
    assert_eq!(config, "header = \"ApiKey: a\\\"b\\\\c\"\n");
    assert!(
        !std::fs::read_to_string(routes.join("sent/curl.args"))
            .unwrap()
            .contains("a\"b")
    );

    let again = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(again.path().join("routes")).unwrap();
    let o = run_live(
        "api.sh",
        &["get", profile.as_str()],
        again.path(),
        &[("PALETTE_API_KEY", "ab\nheader = \"X: y\"")],
    );
    assert_ne!(o.status.code(), Some(0));
    assert!(
        text(&o.stderr).contains("the key of Palette holds a line break"),
        "{}",
        text(&o.stderr)
    );
    assert!(
        !again.path().join("routes/sent/curl.config").exists(),
        "no call sent the key"
    );
}

/// Only `palette-curl.sh` names the header. A script that puts `ApiKey:` in a line of its own sends the key in
/// an argument again.
#[test]
fn only_palette_curl_sh_names_the_api_key_header_in_the_scripts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut named = Vec::new();
    for dir in ["examples", "scripts", "deploy", "crates"] {
        for path in walk(&root.join(dir)) {
            if path.extension().is_none_or(|e| e != "sh") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            if code_lines(&code).any(|l| l.contains("ApiKey:")) {
                named.push(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    assert_eq!(named, ["examples/live/palette-curl.sh"]);
}

/// True when the script line `line` builds a path under one of `folders`: the folder, then a `$`.
/// A quote can close the text before the `$`, as in `"/v1/registries/oci/"$uid`.
fn builds_a_path_under(line: &str, folders: &[String]) -> bool {
    folders.iter().any(|folder| {
        line.match_indices(folder.as_str()).any(|(at, _)| {
            line[at + folder.len()..]
                .trim_start_matches(['"', '\''])
                .starts_with('$')
        })
    })
}

/// True when the script line `line` builds the path of one registry of Palette: a folder of a
/// kind of registry, then a `$`.
fn builds_a_registry_path(line: &str) -> bool {
    let folders: Vec<String> = RegistryKind::ALL
        .iter()
        .map(|kind| format!("{}/", registries_route(*kind)))
        .collect();
    builds_a_path_under(line, &folders)
}

/// The folders of the routes of the notifications and of the events of a cluster. Each is a route
/// of the tests with no uid and no query.
fn cluster_route_folders() -> [String; 2] {
    let events = cluster_events_route("");
    let events = events.split('?').next().unwrap_or_default();
    [cluster_notifications_route(""), events.to_string()]
}

/// True when the script line `line` builds the route of the notifications or of the events of a
/// cluster: a folder of [`cluster_route_folders`], then a `$`.
fn builds_a_cluster_route(line: &str) -> bool {
    builds_a_path_under(line, &cluster_route_folders())
}

/// The scripts of the tree `root` with a code line that `builds` finds, by their path from `root`.
fn path_builders(root: &Path, builds: fn(&str) -> bool) -> Vec<String> {
    let mut built = Vec::new();
    for dir in ["examples", "scripts", "deploy", "crates"] {
        for path in walk(&root.join(dir)) {
            if path.extension().is_none_or(|e| e != "sh") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            if code_lines(&code).any(builds) {
                built.push(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    built
}

/// Only `registry_base` of `palette-curl.sh` builds the path of one registry of Palette. A script
/// that writes `/v1/registries/oci/$uid/...` by hand makes a second copy of the route (#732).
#[test]
fn only_palette_curl_sh_builds_the_path_of_a_registry_in_the_scripts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(
        path_builders(root, builds_a_registry_path),
        ["examples/live/palette-curl.sh"]
    );
}

/// Only `notifications_route` and `events_route` of `palette-curl.sh` build the route of the
/// notifications or of the events of a cluster. A script that writes such a route by hand makes a
/// second copy of the route (#1087).
#[test]
fn only_palette_curl_sh_builds_the_route_of_the_notifications_or_the_events_of_a_cluster() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(
        path_builders(root, builds_a_cluster_route),
        ["examples/live/palette-curl.sh"]
    );
}

/// The check of the routes of a cluster finds a route of the notifications or of the events with a
/// `$` after its folder. A quote can come before the `$`. A call of the helper builds no route.
#[test]
fn the_check_of_the_routes_of_a_cluster_finds_a_route_by_hand_and_no_call_of_the_helper() {
    let [notifications, events] = cluster_route_folders();
    for (line, builds) in [
        (format!(r#""$live/api.sh" get {notifications}$C"#), true),
        (format!(r#""$live/api.sh" get "{notifications}"$C"#), true),
        (format!(r#"get "{events}${{uid}}?limit=100""#), true),
        (format!(r#"get "{events}" "$uid""#), false),
        (
            r#""$live/api.sh" get "$(notifications_route "$C")""#.to_string(),
            false,
        ),
        (
            r#"pages 10 "$(events_route "$uid")" events_page"#.to_string(),
            false,
        ),
    ] {
        assert_eq!(builds_a_cluster_route(&line), builds, "{line}");
    }
}

/// The check of the registry paths finds a path with a `$` after the folder of the kind, also
/// after a quote that closes the text. A route with no uid, and a comment, build no path (#822).
#[test]
fn the_check_of_the_registry_paths_finds_a_quoted_path_outside_palette_curl_sh() {
    for (line, builds) in [
        (r#"palette_curl "/v1/registries/oci/$uid""#, true),
        (r#"palette_curl "/v1/registries/oci/"$uid"#, true),
        (r#"palette_curl '/v1/registries/helm/'"$uid""#, true),
        (r#"palette_curl "/v1/registries/pack/${uid}/sync""#, true),
        (r#"palette_curl "/v1/registries/oci/summary""#, false),
        (r#"palette_curl "/v1/registries/oci/" "$uid""#, false),
    ] {
        assert_eq!(builds_a_registry_path(line), builds, "{line}");
    }

    let tree = tempfile::tempdir().unwrap();
    let live = tree.path().join("examples/live");
    std::fs::create_dir_all(&live).unwrap();
    std::fs::write(
        live.join("tenant.sh"),
        "# \"/v1/registries/oci/\"$uid in a comment\nuid=r-1\npalette_curl \"/v1/registries/oci/\"$uid\n",
    )
    .unwrap();
    assert_eq!(
        path_builders(tree.path(), builds_a_registry_path),
        ["examples/live/tenant.sh"]
    );
}

#[test]
fn api_sh_app_version_sends_no_key_and_no_project_header_with_no_key() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    release_route(&routes);
    let file = format!(
        "{}.request",
        Stage::sent_key(Method::Get.as_str(), PALETTE_RELEASE)
    );
    let request = || std::fs::read_to_string(routes.join(&file)).unwrap();

    let o = run_live("api.sh", &["app-version", "--no-key"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains(r#""installedVersion":"4.10.17-patch.1""#),
        "{}",
        text(&o.stdout)
    );
    let sent = request();
    assert!(!sent.contains("ApiKey"), "no key: {sent}");
    assert!(!sent.contains(PROJECT_UID_HEADER), "no project: {sent}");

    let o = run_live("api.sh", &["app-version"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    assert!(
        text(&o.stderr).contains(&format!(
            "{} {PALETTE_RELEASE} answered HTTP 500",
            Method::Get
        )),
        "{}",
        text(&o.stderr)
    );
    let sent = request();
    assert!(sent.contains("ApiKey: (hidden)"), "the key: {sent}");
    assert!(!sent.contains(PROJECT_UID_HEADER), "no project: {sent}");

    let o = run_live("api.sh", &["app-version", "--key"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("usage: api.sh app-version [--no-key]"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn api_sh_get_status_prints_the_status_and_the_body_of_each_answer_and_exits_0() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir_all(&routes).unwrap();
    std::fs::write(routes.join("v1_x_found"), r#"{"items":[]}"#).unwrap();
    std::fs::write(
        routes.join("v1_x_refused"),
        error_body(Denial::Project.as_str(), &project_denied_message("p-1")),
    )
    .unwrap();
    std::fs::write(routes.join("v1_x_refused.status"), "500").unwrap();

    let o = run_live("api.sh", &["get-status", "/v1/x/found"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), "HTTP 200\n{\"items\":[]}");

    // a refusal is an answer to read: the status, then the body, and no error line
    let o = run_live("api.sh", &["get-status", "/v1/x/refused"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        format!(
            "HTTP 500\n{}",
            error_body(Denial::Project.as_str(), &project_denied_message("p-1"))
        )
    );
    assert_eq!(text(&o.stderr), "");

    // `get` keeps its contract: exit 2 and the error line for the same refusal
    let o = run_live("api.sh", &["get", "/v1/x/refused"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    assert!(
        text(&o.stderr).contains("GET /v1/x/refused answered HTTP 500"),
        "{}",
        text(&o.stderr)
    );

    for args in [
        &["get-status"][..],
        &["get-status", "/v1/x/a", "/v1/x/b"][..],
    ] {
        let o = run_live("api.sh", args, root.path(), &[]);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(
            text(&o.stderr).contains("usage: api.sh get-status PATH"),
            "{}",
            text(&o.stderr)
        );
    }
}

#[test]
fn api_sh_registry_path_prints_the_path_of_each_kind_and_refuses_another_kind() {
    let root = tempfile::tempdir().unwrap();
    for (kind, path) in [
        ("oci-ecr", oci_registry_route("r-1", "ecr")),
        ("oci-basic", oci_registry_route("r-1", "basic")),
        (
            RegistryKind::Helm.as_str(),
            registry_route(RegistryKind::Helm, "r-1"),
        ),
        (
            RegistryKind::Pack.as_str(),
            registry_route(RegistryKind::Pack, "r-1"),
        ),
    ] {
        let o = run_live("api.sh", &["registry-path", kind, "r-1"], root.path(), &[]);
        assert_eq!(o.status.code(), Some(0), "{kind}: {}", text(&o.stderr));
        assert_eq!(text(&o.stdout).trim_end(), path, "{kind}");
    }
    for args in [
        &["registry-path", "git", "r-1"][..],
        &["registry-path", "oci-basic"][..],
    ] {
        let o = run_live("api.sh", args, root.path(), &[]);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(
            text(&o.stderr).contains(
                "usage: api.sh registry-path KIND REGISTRY_UID, where KIND is oci-ecr, oci-basic, helm, or pack"
            ),
            "{}",
            text(&o.stderr)
        );
    }
}

#[test]
fn release_sh_expects_the_release_with_no_key_and_a_refusal_with_the_key() {
    let ids = [
        "release-no-key",
        "release-no-key-says",
        "release-with-key",
        "release-with-key-says",
    ];
    let stage = Stage::new(baseline_outputs());
    release_route(&stage.path("routes"));
    let (o, steps) = stage.run("release.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}");
    passed(&steps, &ids);

    // Palette answers a call with the key too: the run fails on the refusal
    let stage = Stage::new(baseline_outputs());
    release_route(&stage.path("routes"));
    std::fs::remove_file(stage.answer_file(PALETTE_RELEASE, ".keyed.status")).unwrap();
    let (o, steps) = stage.run("release.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["release-with-key"]);

    // Palette refuses a call with no key: the run fails on the release
    let stage = Stage::new(baseline_outputs());
    release_route(&stage.path("routes"));
    std::fs::write(stage.answer_file(PALETTE_RELEASE, ".status"), "500").unwrap();
    let (o, steps) = stage.run("release.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["release-no-key"]);

    let o = stage.run("release.sh", &["--help"]).0;
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stdout).contains("The release test (#146)"),
        "{}",
        text(&o.stdout)
    );
}

/// The screen of `strata tui --print :records --json` with one document of each command, and the
/// time `at` in each field of a time.
fn tui_screen(at: &str) -> serde_json::Value {
    let document = |schema: &str| serde_json::json!({"schema": schema, "generatedAt": at, "records": [{"checkedAt": at, "path": "releases/a.json"}]});
    serde_json::json!({
        "schema": "strata-tui-screen/1",
        "screen": ":records",
        "documents": [
            {"args": ["verify", "releases/*.json", "--summary", "--json"], "document": document("v")},
            {"args": ["verify", "releases/a.json", "--who", "--summary", "--json"], "document": document("w")},
            {"args": ["behind", "releases/a.json", "--json"], "document": document("b")},
            {"args": ["same-release", "releases/a.json", "releases/b.json", "--json"], "document": document("s")},
        ],
    })
}

/// The screen of `strata tui --print :profiles --json` with one document of each command, and the
/// time `at` in each field of a time. Its `behind` is the `behind` of [`tui_screen`], because the
/// stand-in of the test gives one answer to each `behind`.
fn tui_profiles_screen(at: &str) -> serde_json::Value {
    let document = |schema: &str| serde_json::json!({"schema": schema, "generatedAt": at, "profiles": [{"uid": "u1"}]});
    serde_json::json!({
        "schema": "strata-tui-screen/1",
        "screen": ":profiles",
        "documents": [
            {"args": ["list", "profiles", "--detail", "--json"], "document": document("l")},
            {"args": ["behind", "releases/*.json", "--json"], "document": tui_screen(at)["documents"][2]["document"]},
            {"args": ["consumers", "u1", "--json"], "document": document("c")},
        ],
    })
}

/// The screen of `strata tui --print :clusters --json`, with one document of `list` and one of
/// `compare`. Each field of a time holds the time `at`.
fn tui_clusters_screen(at: &str) -> serde_json::Value {
    let document = |schema: &str| serde_json::json!({"schema": schema, "generatedAt": at, "a": {"fetchedAt": at}});
    serde_json::json!({
        "schema": "strata-tui-screen/1",
        "screen": ":clusters",
        "documents": [
            {"args": ["list", "clusters", "filters", "--detail", "--json"], "document": document("l")},
            {"args": ["compare", "cluster:a", "cluster:a@pending", "--json"], "document": document("c")},
        ],
    })
}

/// The screen of `strata tui --print :packs --json` with one document of each command, and the
/// time `at` in each field of a time. Its `list` and its `behind` are those of
/// [`tui_profiles_screen`], because the stand-in of the test gives one answer to each command.
fn tui_packs_screen(at: &str) -> serde_json::Value {
    let profiles = tui_profiles_screen(at);
    let document = |schema: &str| serde_json::json!({"schema": schema, "generatedAt": at});
    serde_json::json!({
        "schema": "strata-tui-screen/1",
        "screen": ":packs",
        "documents": [
            profiles["documents"][0],
            profiles["documents"][1],
            {"args": ["packs", "kubernetes", "--registry", "Public Repo", "--json"], "document": document("p")},
        ],
    })
}

/// The records of the diff of `tui.sh`: the records of the two versions of `PROFILES` of
/// [`tui_stage`].
const TUI_DIFF_RECORDS: [&str; 2] = [
    "releases/aws-stack@1.0.0.json",
    "releases/aws-stack@1.1.0.json",
];

/// The screen of `strata tui --print ':compare A B' --json` on [`TUI_DIFF_RECORDS`], with the time
/// `at` in each field of a time. Its `compare` is that of [`tui_clusters_screen`], because the
/// stand-in of the test gives one answer to each command.
fn tui_compare_screen(at: &str) -> serde_json::Value {
    let [a, b] = TUI_DIFF_RECORDS;
    serde_json::json!({
        "schema": "strata-tui-screen/1",
        "screen": format!(":compare {a} {b}"),
        "documents": [
            {"args": ["compare", a, b, "--json"], "document": tui_clusters_screen(at)["documents"][1]["document"]},
        ],
    })
}

/// The document of the command of the place `index` in `screen`, a screen of [`tui_screen`],
/// [`tui_profiles_screen`], [`tui_clusters_screen`], or [`tui_packs_screen`].
fn tui_document(screen: &serde_json::Value, index: usize) -> String {
    screen["documents"][index]["document"].to_string()
}

/// The uid of the user of the key in a stage of `tui.sh`.
const TUI_USER: &str = "u-lab";

/// The check of `tui.sh` that finds each role of the key in the header of the UI.
const TUI_HEADER_ROLES: &str = "tui-header-roles";

/// The check of `tui.sh` that finds the uid of the user of the key in the answer of Palette.
const TUI_KEY_USER_SAYS: &str = "tui-key-user-says";

/// The checks of `tui.sh` for the roles of the key in the header (#1169).
const TUI_ROLE_CHECKS: [&str; 8] = [
    "tui-key-user",
    TUI_KEY_USER_SAYS,
    "tui-tenant-roles",
    "tui-tenant-roles-says",
    "tui-project-roles",
    "tui-expected-roles",
    "tui-header",
    TUI_HEADER_ROLES,
];

/// Palette gives the user [`TUI_USER`] of the key the role Tenant Viewer in the tenant. In the
/// project `p-1` of the stage, it gives the role Project Editor. With `projects_refused`, Palette refuses
/// the roles in each project with HTTP 403, as to a key with no `user.get` in the tenant.
fn tui_user_routes(stage: &Stage, projects_refused: bool) {
    let none: &[&str] = &[];
    stage.route(USER_INFO, &user_info_answer(TUI_USER, "t-1").to_string());
    let tenant = UserRoles {
        own: &["Tenant Viewer"],
        teams: none,
    };
    stage.route(
        &user_roles_route(TUI_USER),
        &user_roles_answer(tenant).to_string(),
    );
    let projects = user_projects_route(TUI_USER);
    if projects_refused {
        stage.route(&projects, &user_projects_denied());
        std::fs::write(stage.answer_file(&projects, ".status"), "403").unwrap();
    } else {
        let p1 = ProjectRoles {
            name: "lab",
            uid: "p-1",
            roles: UserRoles {
                own: &["Project Editor"],
                teams: none,
            },
        };
        stage.route(&projects, &user_projects_answer(&[p1]).to_string());
    }
}

/// The header that the stand-in of the UI shows for the roles of [`tui_user_routes`].
const TUI_HEADER: &str = "roles: Project Editor (project), Tenant Viewer (tenant)";

/// A stage of `tui.sh`: strata answers each command of the screen, `behind` with `behind`, and the
/// UI on a terminal with `header`. Palette answers the routes of the user, as
/// [`tui_user_routes`] gives them with `projects_refused`.
fn tui_stage(behind: &str, header: &str, projects_refused: bool) -> Stage {
    let screen = tui_screen("2026-09-17T09:30:00Z");
    let profiles = tui_profiles_screen("2026-09-17T09:30:00Z");
    let clusters = tui_clusters_screen("2026-09-17T09:30:00Z");
    let packs = tui_packs_screen("2026-09-17T09:30:00Z");
    // the commands run later than the screen: their times differ, and nothing else does
    let later = tui_screen("2026-09-17T09:31:00Z");
    let profiles_later = tui_profiles_screen("2026-09-17T09:31:00Z");
    let clusters_later = tui_clusters_screen("2026-09-17T09:31:00Z");
    let packs_later = tui_packs_screen("2026-09-17T09:31:00Z");
    let mut stage = Stage::new(baseline_outputs());
    stage.env("PROFILES", "aws-stack@1.0.0 aws-stack@1.1.0");
    stage.strata("snapshot *", 0, "{}");
    stage.strata("tui --print :records *", 0, &screen.to_string());
    stage.strata("tui --print :profiles *", 0, &profiles.to_string());
    stage.strata("list profiles *", 0, &tui_document(&profiles_later, 0));
    stage.strata("consumers *", 1, &tui_document(&profiles_later, 2));
    stage.strata("tui --print :clusters *", 0, &clusters.to_string());
    stage.strata("list clusters *", 0, &tui_document(&clusters_later, 0));
    stage.strata("compare *", 1, &tui_document(&clusters_later, 1));
    stage.strata("tui --records *", 0, header);
    stage.strata(
        "verify * --who --summary --json",
        1,
        &tui_document(&later, 1),
    );
    stage.strata("verify * --summary --json", 1, &tui_document(&later, 0));
    stage.strata("behind *", 2, behind);
    stage.strata("same-release *", 0, &tui_document(&later, 3));
    stage.strata("tui --print :packs *", 0, &packs.to_string());
    stage.strata("packs *", 0, &tui_document(&packs_later, 2));
    let compare = tui_compare_screen("2026-09-17T09:30:00Z");
    stage.strata("tui --print :compare * --json", 0, &compare.to_string());
    stage.strata("tui --print :compare *", 0, "diff: strata compare A B\n");
    tui_user_routes(&stage, projects_refused);
    stage
}

/// The document of `behind` of [`tui_stage`], with the time of the commands.
fn tui_behind() -> String {
    tui_document(&tui_screen("2026-09-17T09:31:00Z"), 2)
}

#[test]
fn tui_sh_compares_each_document_of_the_screen_with_the_json_of_its_command() {
    let ids = [
        "tui-records",
        "tui-screen",
        "tui-screen-holds",
        "tui-documents-same",
        "tui-profiles",
        "tui-profiles-holds",
        "tui-profiles-same",
        "tui-clusters",
        "tui-clusters-holds",
        "tui-clusters-same",
        "tui-packs",
        "tui-packs-holds",
        "tui-packs-same",
        "tui-diff",
        "tui-diff-json",
        "tui-diff-holds",
        "tui-diff-same",
    ];
    let stage = tui_stage(&tui_behind(), TUI_HEADER, false);
    let (o, steps) = stage.run("tui.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}");
    passed(&steps, &ids);
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    for call in [
        "snapshot aws-stack@1.0.0 -o releases/aws-stack@1.0.0.json -q",
        "tui --print :records --records releases/*.json --json",
        "behind releases/a.json --json",
        "tui --print :profiles --records releases/*.json --json",
        "list profiles --detail --json",
        "behind releases/*.json --json",
        "consumers u1 --json",
        "tui --print :clusters --records releases/*.json --json",
        "list clusters filters --detail --json",
        "tui --print :packs --records releases/*.json --json",
        "packs kubernetes --registry Public Repo --json",
    ] {
        assert!(calls.lines().any(|l| l == call), "{call}:\n{calls}");
    }
    // the diff of the records of the first two versions of PROFILES, as text and as JSON
    let [a, b] = TUI_DIFF_RECORDS;
    for call in [
        format!("tui --print :compare {a} {b} --records releases/*.json"),
        format!("tui --print :compare {a} {b} --records releases/*.json --json"),
        format!("compare {a} {b} --json"),
    ] {
        assert!(calls.lines().any(|l| l == call), "{call}:\n{calls}");
    }

    // a document of behind holds another value than the screens: the run fails on each screen that
    // holds a document of behind
    let other = tui_behind().replace("releases/a.json", "releases/c.json");
    let (o, steps) = tui_stage(&other, TUI_HEADER, false).run("tui.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    passed(
        &steps,
        &[&ids[..3], &ids[4..6], &ids[7..12], &ids[13..]].concat(),
    );
    failed(
        &steps,
        &["tui-documents-same", "tui-profiles-same", "tui-packs-same"],
    );

    let o = stage.run("tui.sh", &["--help"]).0;
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stdout).contains("The terminal UI test (#1163, #1164, #1165, #1166, #1167)"),
        "{}",
        text(&o.stdout)
    );
    assert_page_names_each_check("tui.sh");
}

/// `tui.sh` writes a record of the first version of `PROFILES` with the key `s` of `:profiles`,
/// through `--keys`, into the folder of its glob (#1168). Then `strata verify` must pass on it.
#[test]
fn tui_sh_writes_a_record_with_the_key_s_and_verify_passes_on_it() {
    let ids = ["tui-key-record", "tui-key-verify"];
    let stage = tui_stage(&tui_behind(), TUI_HEADER, false);
    let (o, steps) = stage.run("tui.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}");
    passed(&steps, &ids);
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    for call in [
        "tui --print :profiles --records tui-record/*.json --keys /aws-stack@1.0.0\ns\n",
        "verify tui-record/aws-stack@1.0.0.json\n",
    ] {
        assert!(calls.contains(call), "{call}:\n{calls}");
    }

    // a record that verify does not pass fails the run
    let mut drifted = tui_stage(&tui_behind(), TUI_HEADER, false);
    drifted.strata("verify tui-record/*", 1, "");
    let (o, steps) = drifted.run("tui.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    passed(&steps, &ids[..1]);
    failed(&steps, &ids[1..]);
}

/// `tui.sh` reads the user of the key and its roles with no project (#1169). It opens the UI on a
/// terminal, and finds each role in the header. The stand-in of the UI prints the header.
#[cfg(target_os = "linux")]
#[test]
fn tui_sh_finds_each_role_of_the_key_or_the_code_of_the_refusal_in_the_header_of_the_ui() {
    let stage = tui_stage(&tui_behind(), TUI_HEADER, false);
    let (o, steps) = stage.run("tui.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}");
    passed(&steps, &TUI_ROLE_CHECKS);
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    assert!(
        calls.lines().any(|l| l == "tui --records releases/*.json"),
        "{calls}"
    );
    // the three reads of the user go with no project
    for route in [
        USER_INFO.to_string(),
        user_roles_route(TUI_USER),
        user_projects_route(TUI_USER),
    ] {
        let sent = std::fs::read_to_string(stage.path("routes").join(format!(
            "{}.request",
            Stage::sent_key(Method::Get.as_str(), &route)
        )))
        .unwrap();
        assert!(!sent.contains(PROJECT_UID_HEADER), "{route}: {sent}");
    }

    // a key with no user.get in the tenant: the header shows the code of the refusal alone
    let header = format!(
        "roles: Palette refused 'user.get' (HTTP 403 {})",
        Denial::Route.as_str()
    );
    let refused = tui_stage(&tui_behind(), &header, true);
    let (o, steps) = refused.run("tui.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}");
    passed(&steps, &TUI_ROLE_CHECKS);
    let expected = std::fs::read_to_string(refused.path("out/expected-roles.txt")).unwrap();
    assert_eq!(expected, format!("{}\n", Denial::Route.as_str()));

    // a header that does not show a role of the key fails, after the wait of the UI
    let mut lacks = tui_stage(&tui_behind(), "roles: Tenant Viewer (tenant)", false);
    lacks.env("UI_WAIT", "2");
    let (o, steps) = lacks.run("tui.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &[TUI_HEADER_ROLES]);

    // a key that Palette does not know: the answer of the user keeps the code of the 401
    let unknown = tui_stage(&tui_behind(), TUI_HEADER, false);
    unknown.route(USER_INFO, &key_unknown());
    std::fs::write(unknown.answer_file(USER_INFO, ".status"), "401").unwrap();
    let (o, steps) = unknown.run("tui.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &[TUI_KEY_USER_SAYS]);
    let answer = std::fs::read_to_string(unknown.path("out/tui-key-user.out")).unwrap();
    assert!(
        answer.starts_with("HTTP 401") && answer.contains(KEY_UNKNOWN_CODE),
        "{answer}"
    );
}

/// A `curl` for `public.sh`. It answers each address that a line `<glob> <status> <file>` of
/// `$FAKE_WEB/routes` names, and any other address with 404. It logs each address, with the header
/// `Authorization` when the request has one. `-w` prints the status, and `-f` fails on a status of
/// 400 or more.
const FAKE_WEB_CURL: &str = r#"#!/usr/bin/env bash
out=""; url=""; write=""; fail=""; auth=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    -w) write=$2; shift 2 ;;
    -H) case "$2" in Authorization:*) auth=" ($2)" ;; esac; shift 2 ;;
    -*f*) fail=1; shift ;;
    -*) shift ;;
    *) url=$1; shift ;;
  esac
done
echo "$url$auth" >> "$FAKE_WEB/curl.log"
status=404; body=/dev/null
while read -r glob code file; do
  [[ "$url" == $glob ]] || continue
  status=$code; body="$FAKE_WEB/$file"; break
done < "$FAKE_WEB/routes"
if [ -n "$out" ]; then cat "$body" > "$out"; else cat "$body"; fi
[ -z "$write" ] || printf '%s' "$status"
[ -z "$fail" ] || [ "$status" -lt 400 ] || exit 22
"#;

/// The installer of a release, for `public.sh`. It adds a line with the tokens that it got to
/// `install.tokens`, and writes two binaries that print their versions into `--dir`.
///
/// [`public_web`] puts the variables of [`INSTALLER_TOKENS`] in the place of `@TOKENS@`.
const FAKE_PUBLIC_INSTALLER: &str = r#"#!/usr/bin/env bash
dir=""
while [ $# -gt 0 ]; do case "$1" in --dir) dir=$2; shift 2 ;; *) shift ;; esac; done
mkdir -p "$dir"
echo "@TOKENS@" >> "$FAKE_WEB/install.tokens"
printf '#!/bin/sh\necho strata 9.9.9\n' > "$dir/strata"
printf '#!/bin/sh\necho strata-preflight 9.9.9\n' > "$dir/strata-preflight"
chmod +x "$dir/strata" "$dir/strata-preflight"
"#;

/// The answers of GitHub and of its registry for the repository `o/r` to a reader with no login.
/// The repository and its packages are public. `book` is the status of the book.
fn public_web(dir: &Path, book: u16) {
    let web = dir.join("web");
    std::fs::create_dir_all(&web).unwrap();
    let tokens = INSTALLER_TOKENS
        .map(|name| format!("${{{name}-}}"))
        .concat();
    let files = [
        ("book.html", "<html>the book</html>".to_string()),
        (
            "installer.sh",
            FAKE_PUBLIC_INSTALLER.replace("@TOKENS@", &tokens),
        ),
        ("token.json", r#"{"token":"anonymous"}"#.to_string()),
        ("manifest.json", r#"{"schemaVersion":2}"#.to_string()),
        (
            "repo.json",
            r#"{"private":false,"description":"d","topics":["palette"]}"#.to_string(),
        ),
        ("advisories.json", r#"{"enabled":true}"#.to_string()),
    ];
    for (name, body) in files {
        std::fs::write(web.join(name), body).unwrap();
    }
    let routes = [
        format!("https://o.github.io/r/ {book} book.html"),
        format!(
            "{}/releases/latest/download/install-strata.sh 200 installer.sh",
            env!("CARGO_PKG_REPOSITORY")
        ),
        format!(
            "https://github.com/o/r/releases/download/{}/install-strata.sh 200 installer.sh",
            gitlab_drop_in_variable(&gitlab_drop_in(), VERSION_VARIABLE)
        ),
        "https://ghcr.io/token* 200 token.json".into(),
        "https://ghcr.io/v2/o/strata-observer/manifests/v9.9.9 200 manifest.json".into(),
        "https://ghcr.io/v2/o/charts/strata-observer/manifests/9.9.9 200 manifest.json".into(),
        "https://api.github.com/repos/o/r 200 repo.json".into(),
    ];
    std::fs::write(web.join("routes"), routes.join("\n") + "\n").unwrap();
}

/// Run `public.sh` with `args` for the repository `o/r`, against the answers of `public_web`, with a
/// token of GitHub in the environment. Gives the output and steps.log.
fn run_public(dir: &Path, args: &[&str]) -> (Output, String) {
    let bin = fake_bin(
        dir,
        &[
            ("curl", FAKE_WEB_CURL),
            (
                "gh",
                "#!/usr/bin/env bash\ncat \"$FAKE_WEB/advisories.json\"\n",
            ),
            (
                "fake-strata",
                "#!/usr/bin/env bash\ncase \"$1\" in --help) echo 'The book: https://o.github.io/r/' ;; *) echo strata 9.9.9 ;; esac\n",
            ),
        ],
    );
    let o = Command::new("bash")
        .arg(live_script("public.sh"))
        .args(args)
        .env("PATH", path_with(&bin))
        .env("HOME", dir)
        .env("STRATA_BIN", bin.join("fake-strata"))
        .env("OUT", dir.join("out"))
        .env("REPO", "o/r")
        .env("FAKE_WEB", dir.join("web"))
        .env("GH_TOKEN", "the-token-of-gh")
        .output_locked()
        .unwrap();
    let steps = std::fs::read_to_string(dir.join("out/steps.log")).unwrap_or_default();
    (o, steps)
}

#[test]
fn public_sh_shows_what_a_reader_with_no_login_gets_from_the_public_repository() {
    let ids = [
        "book-opens",
        "install-no-token",
        "install-runs",
        "gitlab-install-no-token",
        "image-no-login",
        "chart-no-login",
        "repository-public",
        "advisory-form",
    ];
    let dir = tempfile::tempdir().unwrap();
    public_web(dir.path(), 200);
    let (o, steps) = run_public(dir.path(), &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(&steps, &ids);

    // the job of the drop-in runs the binary that its install lines wrote
    let gitlab =
        std::fs::read_to_string(dir.path().join("out/gitlab-install-no-token.out")).unwrap();
    assert_eq!(gitlab.lines().last(), Some("strata 9.9.9"), "{gitlab}");
    assert!(dir.path().join("out/gitlab/.strata/strata").exists());

    // the two installs get no token, and the registry gets the anonymous token alone
    let web = dir.path().join("web");
    let tokens = std::fs::read_to_string(web.join("install.tokens")).unwrap();
    assert_eq!(tokens, "\n\n", "an installer got a token");
    let log = std::fs::read_to_string(web.join("curl.log")).unwrap();
    assert!(!log.contains("the-token-of-gh"), "{log}");
    for line in log.lines().filter(|l| l.contains("Authorization")) {
        assert!(
            line.ends_with("(Authorization: Bearer anonymous)"),
            "{line}"
        );
    }
}

/// The routes of `public_web` in `dir` without each route whose line holds one of `gone`. GitHub
/// answers such an address with 404.
fn drop_routes(dir: &Path, gone: &[&str]) {
    let file = dir.join("web/routes");
    let routes = std::fs::read_to_string(&file).unwrap();
    let kept: Vec<&str> = routes
        .lines()
        .filter(|l| !gone.iter().any(|g| l.contains(g)))
        .collect();
    std::fs::write(file, kept.join("\n") + "\n").unwrap();
}

#[test]
fn public_sh_fails_the_checks_of_a_reader_while_the_repository_or_its_packages_are_private() {
    // a private repository: the book sends a reader to a login, and the release and the API
    // answer 404
    let dir = tempfile::tempdir().unwrap();
    public_web(dir.path(), 302);
    drop_routes(dir.path(), &["/releases/", "https://api.github.com/"]);
    let (o, steps) = run_public(dir.path(), &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(
        &steps,
        &[
            "book-opens",
            "install-no-token",
            "install-runs",
            "gitlab-install-no-token",
            "repository-public",
        ],
    );

    // a public repository with private packages: the registry refuses the anonymous token
    let dir = tempfile::tempdir().unwrap();
    public_web(dir.path(), 200);
    drop_routes(dir.path(), &["/manifests/"]);
    let (o, steps) = run_public(dir.path(), &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["image-no-login", "chart-no-login"]);
    passed(
        &steps,
        &[
            "book-opens",
            "install-runs",
            "gitlab-install-no-token",
            "repository-public",
        ],
    );

    let (o, _) = run_public(dir.path(), &["--help"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stdout).contains("The public repository (#65)"),
        "{}",
        text(&o.stdout)
    );
}

/// A `kubectl` that logs its arguments and the kubeconfig it was given, and answers only when
/// that kubeconfig is the one the fake Palette serves. With `$FAKE_KUBE_PUT`, it answers as a
/// cluster that runs the Deployment in the body of that PUT of a profile. The image field is the
/// first `image:` line, and the cluster has a pod. A body with no such line gives no Deployment.
/// With `$FAKE_KUBE_ORPHAN`, the Deployment stays after a body drops it, until `delete deployment`.
const FAKE_KUBECTL: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_KUBECTL_LOG"
grep -q 'fake-kubeconfig' "${KUBECONFIG:-/dev/null}" 2>/dev/null || { echo "no kubeconfig" >&2; exit 1; }
if [ -n "${FAKE_KUBE_PUT:-}" ]; then
  # The cluster runs the Deployment that the last PUT of the profile holds: the first image: line.
  image=$(jq -r '[.spec.template.packs[].manifests[].content] | join("\n") | capture("image: (?<i>[^\n]*)\n") | .i' "$FAKE_KUBE_PUT" 2>/dev/null)
  # With $FAKE_KUBE_ORPHAN, a Deployment that the content once named stays after the content drops it.
  # Palette leaves it so, until a delete. The marker files sit beside the path that the variable names.
  if [ -n "${FAKE_KUBE_ORPHAN:-}" ]; then
    [ -z "$image" ] || touch "$FAKE_KUBE_ORPHAN.seen"
    case "$*" in *"delete deployment"*) touch "$FAKE_KUBE_ORPHAN.deleted"; echo deleted; exit 0 ;; esac
    if [ -z "$image" ] && [ -f "$FAKE_KUBE_ORPHAN.seen" ] && [ ! -f "$FAKE_KUBE_ORPHAN.deleted" ]; then image=orphan; fi
  fi
  case "$*" in
    *"get pods"*) [ -z "$image" ] || echo "registry.k8s.io/pause@sha256:aaaa" ;;
    *"get deployment"*)
      [ -n "$image" ] || { echo "Error from server (NotFound): deployments.apps not found"; exit 1; }
      case "$*" in *jsonpath*) echo "$image" ;; esac ;;
  esac
  exit 0
fi
echo "kubectl says: $*"
"#;

/// The fake Palette routes for one stuck cluster, `c-1` named barney.
fn stuck_cluster_routes(routes: &Path, kubeconfig: bool) {
    std::fs::create_dir_all(routes).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&cluster_route("c-1"))),
        r#"{"metadata":{"name":"barney"},"status":{"state":"Provisioning","conditions":[
            {"type":"WorkerNodeAdditionDone","status":"False","message":"provision worker nodes"}]}}"#,
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&cluster_events_route("c-1"))),
        r#"{"items":[{"reason":"CSIInstallFailed","message":"CSI install failed"}]}"#,
    )
    .unwrap();
    if kubeconfig {
        std::fs::write(
            routes.join(Stage::route_key(&cluster_kubeconfig_route("c-1"))),
            "apiVersion: v1 # fake-kubeconfig\n",
        )
        .unwrap();
    }
}

/// The stand-in `curl` with the routes `routes` got the GET of the events of the cluster `uid`,
/// with a page of 100 events.
fn assert_asked_a_page_of_100_events(routes: &Path, uid: &str) {
    let key = Stage::route_key(&cluster_events_route(uid));
    let request = std::fs::read_to_string(routes.join(format!("sent/GET_{key}.request"))).unwrap();
    assert!(
        request.contains("query=limit=100"),
        "Palette answers 500 for more than 100 events a page: {request}"
    );
}

fn run_live(script: &str, args: &[&str], root: &Path, extra: &[(&str, &str)]) -> Output {
    run_live_at(&live_script(script), args, root, extra)
}

/// [`run_live`] for the script at `path`, such as a script of [`Stage::copy_live`].
fn run_live_at(path: &Path, args: &[&str], root: &Path, extra: &[(&str, &str)]) -> Output {
    live_command(path, args, root, extra)
        .output_locked()
        .unwrap()
}

/// The command of [`run_live_at`], before its run.
fn live_command(path: &Path, args: &[&str], root: &Path, extra: &[(&str, &str)]) -> Command {
    let bin = fake_bin(root, &[("curl", FAKE_API_CURL), ("kubectl", FAKE_KUBECTL)]);
    let tmp = root.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let mut c = Command::new("bash");
    c.arg(path)
        .args(args)
        .env("PATH", path_with(&bin))
        .env("HOME", root)
        .env("TMPDIR", &tmp)
        .env("PALETTE_API_KEY", "k")
        .env("PALETTE_PROJECT_UID", "p-1")
        .env("FAKE_ROUTES", root.join("routes"))
        .env("FAKE_LOG", root.join("curl.log"))
        .env("FAKE_KUBECTL_LOG", root.join("kubectl.log"))
        .env_remove("AWS_PROFILE");
    for (k, v) in extra {
        c.env(k, v);
    }
    c
}

/// Every file under `dir`, as (path relative to dir, contents).
fn files_under(dir: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = walk(dir)
        .into_iter()
        .map(|p| {
            let rel = p.strip_prefix(dir).unwrap().display().to_string();
            (rel, std::fs::read_to_string(&p).unwrap())
        })
        .collect();
    out.sort();
    out
}

#[test]
fn tenant_sh_diagnose_saves_what_holds_a_cluster_without_keeping_its_kubeconfig() {
    let root = tempfile::tempdir().unwrap();
    stuck_cluster_routes(&root.path().join("routes"), true);
    let out = root.path().join("diag");
    let o = run_live(
        "tenant.sh",
        &["diagnose", "c-1", out.to_str().unwrap()],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let files = files_under(&out);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    for want in [
        "cluster.json",
        "events.json",
        "state.txt",
        "nodes.txt",
        "machines.txt",
        "pods.txt",
        "kube-events.txt",
        "logs/palette-controller-manager.txt",
        "logs/cluster-management-agent.txt",
    ] {
        assert!(names.contains(&want), "missing {want}: {names:?}");
    }
    let state = &files.iter().find(|(n, _)| n == "state.txt").unwrap().1;
    assert!(
        state.contains("not done: WorkerNodeAdditionDone: provision worker nodes"),
        "{state}"
    );
    let events = &files.iter().find(|(n, _)| n == "events.json").unwrap().1;
    let events: serde_json::Value = serde_json::from_str(events).unwrap();
    assert_eq!(events["items"][0]["reason"], "CSIInstallFailed", "{events}");
    assert!(
        files
            .iter()
            .all(|(_, body)| !body.contains("fake-kubeconfig")),
        "the kubeconfig carries credentials and is never saved: {names:?}"
    );
    assert!(!names.contains(&"errors.txt"), "nothing failed: {names:?}");
    let sent =
        |key: &str| std::fs::read_to_string(root.path().join("routes/sent").join(key)).unwrap();
    let kubeconfig_request = sent(&format!(
        "GET_{}.request",
        Stage::route_key(&cluster_kubeconfig_route("c-1"))
    ));
    assert!(
        !kubeconfig_request.contains(JSON_TYPE),
        "asked for JSON, Palette answers {{\"Reader\":{{}}}} instead of the kubeconfig: {kubeconfig_request}"
    );
    assert_asked_a_page_of_100_events(&root.path().join("routes"), "c-1");
    let kubectl = std::fs::read_to_string(root.path().join("kubectl.log")).unwrap();
    assert!(
        kubectl.contains("-n cluster-c-1 logs deploy/palette-controller-manager --all-containers"),
        "{kubectl}"
    );
    assert_eq!(
        std::fs::read_dir(root.path().join("tmp")).unwrap().count(),
        0,
        "the temporary kubeconfig is removed"
    );
}

#[test]
fn tenant_sh_diagnose_keeps_what_palette_gives_when_the_cluster_cannot_be_read_from_inside() {
    let root = tempfile::tempdir().unwrap();
    stuck_cluster_routes(&root.path().join("routes"), false);
    let out = root.path().join("diag");
    let o = run_live(
        "tenant.sh",
        &["diagnose", "c-1", out.to_str().unwrap()],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let files = files_under(&out);
    let errors = &files
        .iter()
        .find(|(n, _)| n == "errors.txt")
        .expect("errors.txt names what could not be read")
        .1;
    assert!(errors.contains("kubeconfig: HTTP 404"), "{errors}");
    assert!(files.iter().any(|(n, _)| n == "cluster.json"));
    assert!(
        !root.path().join("kubectl.log").exists(),
        "kubectl is not run without a kubeconfig"
    );

    let o = run_live(
        "tenant.sh",
        &["diagnose", "c-missing", out.to_str().unwrap()],
        root.path(),
        &[],
    );
    assert_eq!(
        o.status.code(),
        Some(2),
        "a cluster Palette cannot read is an error"
    );
}

/// A `tofu` whose `show -json` holds clusters A and B.
const FAKE_TOFU_STATE: &str = r#"#!/usr/bin/env bash
case "$*" in
  *"show -json"*) cat <<'JSON'
{"values":{"outputs":{"project_uid":{"value":"p-1"}},"root_module":{"resources":[
  {"type":"spectrocloud_cluster_profile","values":{"id":"prof-1","name":"strata-live-profile"}},
  {"type":"spectrocloud_cluster_aws","values":{"id":"c-1","name":"barney","cloud_config":[{"region":"us-east-2"}]}},
  {"type":"spectrocloud_cluster_aws","values":{"id":"c-2","name":"fred","cloud_config":[{"region":"us-east-2"}]}}
]}}}
JSON
  ;;
  *) exit 1 ;;
esac
"#;

#[test]
fn diagnose_sh_saves_diagnostics_for_every_cluster_in_the_tofu_state() {
    let root = tempfile::tempdir().unwrap();
    stuck_cluster_routes(&root.path().join("routes"), true);
    std::fs::write(
        root.path()
            .join("routes")
            .join(Stage::route_key(&cluster_route("c-2"))),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"}}"#,
    )
    .unwrap();
    fake_bin(root.path(), &[("tofu", FAKE_TOFU_STATE)]);
    let out = root.path().join("diag");
    let o = run_live("diagnose.sh", &[out.to_str().unwrap()], root.path(), &[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(out.join("barney/cluster.json").exists());
    assert!(out.join("fred/cluster.json").exists());
    let barney = std::fs::read_to_string(out.join("barney/state.txt")).unwrap();
    assert!(barney.contains("barney c-1: Provisioning"), "{barney}");
}

/// A `tofu` for baseline.sh. It gives outputs for cluster A `c-a` and four profile versions. Its
/// plan exits `$FAKE_PLAN_EXIT`. Its state manages r-1, r-2, g-1, and ad-1.
const FAKE_TOFU_BASELINE: &str = r#"#!/usr/bin/env bash
case "$*" in
  *"output -json"*) cat <<'JSON'
{"project_uid":{"value":"p-1"},"cluster_uid":{"value":"c-a"},"cluster_b_uid":{"value":""},
 "profile_name":{"value":"strata-live-profile"},"release_profile_uid":{"value":"r-1"},
 "addon_profile_uid":{"value":"ad-1"},"addon_profile_name":{"value":"strata-live-addon"},
 "profile_names":{"value":["strata-live-profile","strata-live-addon","strata-live-move"]},
 "cluster_names":{"value":{"a":"fred","b":"barney"}}}
JSON
  ;;
  *"plan"*)
    code=${FAKE_PLAN_EXIT:-0}
    [ "$code" = 2 ] && echo "  # spectrocloud_cluster_profile.addon will be updated in-place"
    [ "$code" = 0 ] && echo "No changes."
    exit "$code" ;;
  *"show -json"*) cat <<'JSON'
{"values":{"root_module":{"resources":[
  {"type":"spectrocloud_cluster_profile","values":{"id":"r-1","name":"strata-live-profile"}},
  {"type":"spectrocloud_cluster_profile","values":{"id":"r-2","name":"strata-live-profile"}},
  {"type":"spectrocloud_cluster_profile","values":{"id":"ad-1","name":"strata-live-addon"}},
  {"type":"spectrocloud_cluster_aws","values":{"id":"c-a","name":"fred"}}
]}}}
JSON
  ;;
  *) exit 1 ;;
esac
"#;

/// A `strata` for baseline.sh: listings from the test's environment, and a compare that exits
/// `$FAKE_COMPARE_EXIT`.
const FAKE_STRATA_BASELINE: &str = r#"#!/usr/bin/env bash
case "$*" in
  "list clusters --json") echo "{\"clusters\":[{\"name\":\"fred\",\"uid\":\"c-a\"}${FAKE_CLUSTER_B:+,{\"name\":\"barney\",\"uid\":\"c-b\"\}}]}" ;;
  "list profiles --json") echo "{\"profiles\":[{\"name\":\"strata-live-profile\",\"uid\":\"r-1\"},{\"name\":\"strata-live-profile\",\"uid\":\"r-2\"},{\"name\":\"strata-live-addon\",\"uid\":\"ad-1\"}${FAKE_EXTRA_ADDON:+,{\"name\":\"strata-live-addon\",\"uid\":\"ad-2\"\}}]}" ;;
  compare*) echo "x -> y"; echo "root       aaa -> bbb   CHANGED"; exit "${FAKE_COMPARE_EXIT:-0}" ;;
  *) exit 1 ;;
esac
"#;

fn run_baseline(extra: &[(&str, &str)]) -> Output {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir_all(&routes).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&cluster_route("c-a"))),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"}}"#,
    )
    .unwrap();
    let bin = fake_bin(
        root.path(),
        &[
            ("tofu", FAKE_TOFU_BASELINE),
            ("fake-strata", FAKE_STRATA_BASELINE),
        ],
    );
    let strata = bin.join("fake-strata").display().to_string();
    let mut env = vec![("STRATA_BIN", strata.as_str())];
    env.extend_from_slice(extra);
    run_live("baseline.sh", &[], root.path(), &env)
}

#[test]
fn baseline_sh_passes_only_when_every_condition_holds_and_names_each_that_does_not() {
    let o = run_baseline(&[]);
    let out = text(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{out}{}", text(&o.stderr));
    for name in [
        "plan",
        "cluster-a",
        "no-cluster-b",
        "versions",
        "runs-release",
        "runs-addon",
    ] {
        assert!(
            out.lines().any(|l| l.starts_with("ok") && l.contains(name)),
            "{name} holds: {out}"
        );
    }
    assert!(!out.contains("differs"), "{out}");

    let o = run_baseline(&[
        ("FAKE_PLAN_EXIT", "2"),
        ("FAKE_EXTRA_ADDON", "1"),
        ("FAKE_CLUSTER_B", "1"),
        ("FAKE_COMPARE_EXIT", "1"),
    ]);
    let out = text(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "{out}{}", text(&o.stderr));
    for want in [
        "spectrocloud_cluster_profile.addon will be updated in-place",
        "barney exists: c-b",
        "strata-live-addon: Palette has ad-1 ad-2, OpenTofu manages ad-1",
        "root       aaa -> bbb   CHANGED",
    ] {
        assert!(
            out.lines()
                .any(|l| l.starts_with("differs") && l.contains(want)),
            "names {want:?}: {out}"
        );
    }
    assert!(
        out.contains("ok       versions      strata-live-profile: r-1 r-2"),
        "a name that matches still passes: {out}"
    );

    let o = run_baseline(&[("FAKE_PLAN_EXIT", "1")]);
    assert_eq!(
        o.status.code(),
        Some(2),
        "a plan that fails means it cannot tell"
    );
}

/// An `aws` for the AWS scripts of the live example. It logs each call, and answers `<service>
/// <operation>` with the ids in `$FAKE_AWS/<operation>`, or nothing when that file is absent. With
/// the file `$FAKE_AWS/<operation>.error`, it prints that error and fails, as the AWS CLI does.
const FAKE_AWS: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_AWS/calls.log"
if [ -f "$FAKE_AWS/$2.error" ]; then cat "$FAKE_AWS/$2.error" >&2; exit 254; fi
[ -f "$FAKE_AWS/$2" ] && cat "$FAKE_AWS/$2"
exit 0
"#;

/// Run aws-inventory.sh for fred in us-east-2 with `options`, against [`FAKE_AWS`] with `answers`.
/// Gives what it printed, and each call to `aws`.
fn aws_inventory(options: &[&str], answers: &[(&str, &str)]) -> (Output, String) {
    aws_script("aws-inventory.sh", options, answers)
}

/// Run the AWS script `script` of the live example for fred in us-east-2 with `options`, against
/// [`FAKE_AWS`] with `answers`. Gives what it printed, and each call to `aws`.
fn aws_script(script: &str, options: &[&str], answers: &[(&str, &str)]) -> (Output, String) {
    let root = tempfile::tempdir().unwrap();
    let bin = fake_bin(root.path(), &[("aws", FAKE_AWS)]);
    let fake = root.path().join("aws");
    std::fs::create_dir_all(&fake).unwrap();
    for (op, ids) in answers {
        std::fs::write(fake.join(op), ids).unwrap();
    }
    let o = Command::new("bash")
        .arg(live_script(script))
        .args(["fred", "us-east-2"])
        .args(options)
        .env("PATH", path_with(&bin))
        .env("FAKE_AWS", &fake)
        .output_locked()
        .unwrap();
    let calls = std::fs::read_to_string(fake.join("calls.log")).unwrap();
    (o, calls)
}

#[test]
fn aws_inventory_counts_what_a_cluster_deletion_removes_last() {
    let (o, _) = aws_inventory(&[], &[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    for label in [
        "instances",
        "load balancers",
        "security groups",
        "subnets",
        "route tables",
        "internet gateways",
        "network interfaces",
        "vpcs",
    ] {
        assert!(
            text(&o.stdout)
                .lines()
                .any(|l| l.starts_with(label) && l.trim_end().ends_with(" 0")),
            "{label}: {}",
            text(&o.stdout)
        );
    }

    // after the instances, NAT gateway, and load balancer are gone, the network is still there
    let (o, calls) = aws_inventory(
        &[],
        &[
            ("describe-vpcs", "vpc-1\n"),
            ("describe-security-groups", "sg-1\tsg-2\n"),
            ("describe-subnets", "subnet-1\n"),
            ("describe-route-tables", "rtb-1\n"),
            ("describe-internet-gateways", "igw-1\n"),
            ("describe-network-interfaces", "eni-1\n"),
        ],
    );
    assert_eq!(
        o.status.code(),
        Some(1),
        "anything left is not gone: {}",
        text(&o.stdout)
    );
    let out = text(&o.stdout);
    assert!(
        out.lines()
            .any(|l| l.starts_with("security groups") && l.trim_end().ends_with(" 2")),
        "{out}"
    );
    assert!(
        calls.contains("describe-network-interfaces --filters Name=vpc-id,Values=vpc-1"),
        "interfaces are found in the cluster's VPC, since they are not all tagged: {calls}"
    );
    assert!(
        calls.contains("describe-security-groups --filters Name=tag-key,Values=sigs.k8s.io/cluster-api-provider-aws/cluster/fred"),
        "{calls}"
    );
}

#[test]
fn tenant_sh_cluster_shows_the_latest_events_of_a_cluster_that_is_not_settled() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir_all(&routes).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&cluster_route("c-1"))),
        r#"{"metadata":{"name":"barney"},"status":{"state":"Deleting","conditions":[
            {"type":"DeProvisionDone","status":"False","message":"ApplyingClusterSpec"}]}}"#,
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&cluster_events_route("c-1"))),
        r#"{"items":[
            {"metadata":{"creationTimestamp":"2026-09-17T03:44:39.000Z"},"reason":"Deleted","message":"Cluster barney has been deleted"},
            {"metadata":{"creationTimestamp":"2026-09-17T03:44:36.000Z"},"reason":"SuccessfulDeleteSecurityGroup","message":"Deleted cluster managed SecurityGroup \"sg-1\""},
            {"metadata":{"creationTimestamp":"2026-09-17T03:33:20.000Z"},"reason":"Deleting","message":"Cluster barney is Deleting"},
            {"metadata":{"creationTimestamp":"2026-09-17T03:44:39.500Z"},"reason":"SuccessfulDeleteVPC","message":"Deleted managed VPC \"vpc-1\""}
        ]}"#,
    )
    .unwrap();
    let o = run_live("tenant.sh", &["cluster", "c-1"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        "barney c-1: Deleting\n  not done: DeProvisionDone: ApplyingClusterSpec\n  event 03:44:36 SuccessfulDeleteSecurityGroup: Deleted cluster managed SecurityGroup \"sg-1\"\n  event 03:44:39 Deleted: Cluster barney has been deleted\n  event 03:44:39 SuccessfulDeleteVPC: Deleted managed VPC \"vpc-1\"\n",
        "the three latest events, oldest first, show a deletion that is moving"
    );
    assert_asked_a_page_of_100_events(&routes, "c-1");
}

/// `api.sh events` reads the events of a cluster from `events_route` of `palette-curl.sh`: one page
/// of 100 events. With no cluster, it prints its usage and exits 2.
#[test]
fn api_sh_events_gets_a_page_of_100_events_of_the_cluster_from_events_route() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir_all(&routes).unwrap();
    let events = r#"{"items":[{"reason":"one event"}]}"#;
    std::fs::write(
        routes.join(Stage::route_key(&cluster_events_route("c-1"))),
        events,
    )
    .unwrap();

    let o = run_live("api.sh", &["events", "c-1"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), events);
    assert_asked_a_page_of_100_events(&routes, "c-1");

    let o = run_live("api.sh", &["events"], root.path(), &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    assert!(
        text(&o.stderr).contains("usage: api.sh events CLUSTER_UID"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn api_sh_retag_renames_one_pack_tag_in_place_and_keeps_everything_else() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir(&routes).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&profile_route("prof-1"))),
        r#"{"metadata":{"name":"release","uid":"prof-1"},"spec":{"version":"1.0.2","published":{
            "type":"cluster","cloudType":"aws","packs":[
            {"name":"ubuntu-aws","tag":"LTS__24.04","type":"spectro","layer":"os","packUid":"pk-os","registryUid":"reg-1","values":"os: values\n"},
            {"name":"kubernetes","tag":"1.36.2","type":"spectro","layer":"k8s","packUid":"pk-k8s","registryUid":"reg-1","values":"k8s: values\n"}]}}}"#,
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&manifests_route("prof-1"))),
        r#"{"spec":{"packs":[{"spec":{"name":"ubuntu-aws","manifests":[]}},{"spec":{"name":"kubernetes","manifests":[]}}]}}"#,
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&publish_route("prof-1"))),
        "{}",
    )
    .unwrap();
    let run = |args: &[&str]| run_live("api.sh", args, root.path(), &[]);
    let o = run(&["retag", "prof-1", "ubuntu-aws", "LTS__24.04", "24.04"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let put = read_json(&routes.join(Stage::sent_key("PUT", &profile_route("prof-1"))));
    let packs = &put["spec"]["template"]["packs"];
    assert_eq!(
        (
            packs[0]["name"].as_str(),
            packs[0]["tag"].as_str(),
            packs[0]["uid"].as_str()
        ),
        (Some("ubuntu-aws"), Some("24.04"), Some("pk-os")),
        "the tag changes and the pack uid stays: {put}"
    );
    assert_eq!(packs[0]["values"], "os: values\n");
    assert_eq!(packs[1]["tag"], "1.36.2", "other packs keep their tags");
    let calls = std::fs::read_to_string(root.path().join("curl.log")).unwrap();
    assert!(
        calls.contains(&format!("PATCH {}", publish_route("prof-1"))),
        "{calls}"
    );

    let o = run(&["retag", "prof-1", "ubuntu-aws", "9.9", "24.04"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("no pack ubuntu-aws with tag 9.9"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn api_sh_app_profile_order_puts_the_first_tier_with_the_order_and_reads_the_order_again() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir(&routes).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&app_tiers_route("ap-1"))),
        r#"{"spec":{"appTiers":[
            {"metadata":{"name":"web","uid":"t-1"},"spec":{"type":"container","version":"1.0.0",
              "values":"replicas: 2\n","containerRegistryUid":"cr-1","installOrder":2,
              "properties":[{"name":"port","type":"number","value":"80"}]}},
            {"metadata":{"name":"config","uid":"t-2"},"spec":{"type":"manifest","version":"1.0.0"}}]}}"#,
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&app_tier_route("ap-1", "t-1"))),
        "{}",
    )
    .unwrap();
    let run = |args: &[&str]| run_live("api.sh", args, root.path(), &[]);
    let o = run(&["app-profile-order", "ap-1", "2"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let put = read_json(&routes.join(Stage::sent_key("PUT", &app_tier_route("ap-1", "t-1"))));
    assert_eq!(
        put,
        serde_json::json!({"name": "web", "version": "1.0.0", "values": "replicas: 2\n",
            "installOrder": 2, "manifests": [], "containerRegistryUid": "cr-1",
            "properties": [{"name": "port", "value": "80"}]}),
        "the order changes, and the values, the properties, and the registry stay"
    );

    // the tier route still gives the order 2 after the update to 3, as Palette does
    let o = run(&["app-profile-order", "ap-1", "3"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("tier t-1 of app profile ap-1 keeps the install order 2"),
        "{}",
        text(&o.stderr)
    );

    let o = run(&["app-profile-order", "ap-1", "first"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("usage"), "{}", text(&o.stderr));
}

#[test]
fn tenant_sh_repave_asks_palette_whether_a_move_to_another_profile_version_repaves() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir_all(&routes).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&profile_route("prof-2"))),
        r#"{"metadata":{"uid":"prof-2"},"spec":{"version":"1.0.2","published":{"packs":[
            {"name":"ubuntu-aws","tag":"LTS__24.04","type":"spectro","layer":"os","values":"os: values\n"},
            {"name":"kubernetes","tag":"1.36.2","type":"spectro","layer":"k8s","values":"postKubeadmCommands:\n  - chmod\n"}]}}}"#,
    )
    .unwrap();
    // the cluster runs prof-1 between two add-on profiles
    std::fs::write(
        routes.join(Stage::route_key(&cluster_route("c-1"))),
        r#"{"metadata":{"uid":"c-1"},"spec":{"clusterProfileTemplates":[
            {"uid":"addon-1","type":"add-on"},{"uid":"prof-1","type":"cluster"},{"uid":"addon-2","type":"add-on"}]}}"#,
    )
    .unwrap();
    let key = Stage::route_key(&cluster_validate_repave_route("c-1"));
    let validate = routes.join(&key);
    std::fs::write(&validate, no_repave().to_string()).unwrap();
    let sent = || read_json(&routes.join(format!("sent/POST_{key}")));
    let repave = |env: &[(&str, &str)]| {
        run_live(
            "tenant.sh",
            &["repave", "c-1", "prof-1", "prof-2"],
            root.path(),
            env,
        )
    };
    let pack_values = serde_json::json!([
        {"name": "ubuntu-aws", "tag": "LTS__24.04", "type": "spectro", "values": "os: values\n", "manifests": []},
        {"name": "kubernetes", "tag": "1.36.2", "type": "spectro", "values": "postKubeadmCommands:\n  - chmod\n", "manifests": []}
    ]);

    let o = repave(&[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        "cluster c-1, profile prof-1 -> prof-2: no repave\n"
    );
    assert_eq!(
        sent(),
        serde_json::json!({"profiles": [
            {"uid": "addon-1"},
            {"uid": "prof-2", "variables": [], "packValues": pack_values},
            {"uid": "addon-2"}
        ]}),
        "the body names each profile of the cluster, with the target and its packs in place of the current version"
    );

    // the body of the earlier script, for the live check that compares the two bodies
    let o = repave(&[("REPAVE_FORM", "replace")]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(
        sent(),
        serde_json::json!({"profiles": [{"uid": "prof-1", "replaceWithProfile": "prof-2",
            "variables": [], "packValues": pack_values}]}),
        "the earlier body names the current version alone, with replaceWithProfile"
    );
    let o = repave(&[("REPAVE_FORM", "both")]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("REPAVE_FORM is swap or replace, not both"),
        "{}",
        text(&o.stderr)
    );

    // a current version that the cluster does not run is no swap
    let o = run_live(
        "tenant.sh",
        &["repave", "c-1", "prof-9", "prof-2"],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("cluster c-1 runs no profile prof-9"),
        "{}",
        text(&o.stderr)
    );

    // the control: a change to the values that Palette repaves for
    std::fs::write(
        &validate,
        r#"{"isRepaveRequired":true,"reasons":[{"code":"PackValuesUpdated","message":"Pack 'kubernetes' values are updated",
            "pack":{"diffConfigKeys":["kubeadmconfig.postKubeadmCommands"]}}]}"#,
    )
    .unwrap();
    let o = run_live(
        "tenant.sh",
        &[
            "repave",
            "c-1",
            "prof-1",
            "prof-2",
            "kubernetes",
            "postKubeadmCommands:\n",
            "postKubeadmCommands:\n  - echo strata\n",
        ],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        "cluster c-1, profile prof-1 -> prof-2 with kubernetes values edited: repave\n  PackValuesUpdated: Pack 'kubernetes' values are updated (kubeadmconfig.postKubeadmCommands)\n"
    );
    assert_eq!(
        sent()["profiles"][1]["packValues"][1]["values"],
        "postKubeadmCommands:\n  - echo strata\n  - chmod\n"
    );

    let o = run_live(
        "tenant.sh",
        &[
            "repave",
            "c-1",
            "prof-1",
            "prof-2",
            "kubernetes",
            "absent",
            "x",
        ],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr)
            .contains("pack kubernetes of prof-2 has no values containing the text to replace"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn tenant_sh_takes_an_empty_answer_of_palette_as_no_answer_with_each_jq() {
    for old_jq in [false, true] {
        let case = format!("old jq: {old_jq}");

        // a 404 with no body is a gateway problem, not a deleted cluster
        let (o, _) = tenant_run(&["cluster", "c-123"], "404", "", old_jq);
        assert_eq!(o.status.code(), Some(2), "{case}: {}", text(&o.stdout));
        assert!(
            text(&o.stderr).contains("not proof of deletion"),
            "{case}: {}",
            text(&o.stderr)
        );

        // a 200 with no body to the check of the repave has no isRepaveRequired
        let root = tempfile::tempdir().unwrap();
        let routes = root.path().join("routes");
        std::fs::create_dir_all(&routes).unwrap();
        let commands: &[(&str, &str)] = if old_jq { &[("jq", JQ_1_6)] } else { &[] };
        fake_bin(root.path(), commands);
        std::fs::write(
            routes.join(Stage::route_key(&profile_route("prof-2"))),
            r#"{"metadata":{"uid":"prof-2"},"spec":{"published":{"packs":[]}}}"#,
        )
        .unwrap();
        std::fs::write(
            routes.join(Stage::route_key(&cluster_route("c-1"))),
            r#"{"spec":{"clusterProfileTemplates":[{"uid":"prof-1"}]}}"#,
        )
        .unwrap();
        std::fs::write(
            routes.join(Stage::route_key(&cluster_validate_repave_route("c-1"))),
            "",
        )
        .unwrap();
        let o = run_live(
            "tenant.sh",
            &["repave", "c-1", "prof-1", "prof-2"],
            root.path(),
            &[],
        );
        assert_eq!(o.status.code(), Some(2), "{case}: {}", text(&o.stdout));
        assert!(
            text(&o.stderr).contains("Palette's answer has no isRepaveRequired"),
            "{case}: {}",
            text(&o.stderr)
        );
    }
}

// ---- preflight.sh and preflight-plan.sh ------------------------------------------------------------

fn preflight_script(name: &str, args: &[&str]) -> Output {
    // a strata binary that is newer than the sources, so lib.sh does not stop the script
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("strata");
    executable(&bin, "#!/usr/bin/env bash\necho strata 0.0.0\n");
    Command::new("bash")
        .arg(live_script(name))
        .args(args)
        .env("STRATA_BIN", &bin)
        .env("OUT", dir.path().join("out"))
        .output_locked()
        .unwrap()
}

#[test]
fn preflight_scripts_print_their_usage_and_refuse_an_engine_they_have_no_plan_for() {
    let o = preflight_script("preflight.sh", &["--help"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        text(&o.stdout).contains("The checks of the lab itself"),
        "{}",
        text(&o.stdout)
    );
    let o = preflight_script("preflight.sh", &["--cloud", "mars"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("no lab for the cloud 'mars'"),
        "{}",
        text(&o.stderr)
    );

    let o = preflight_script("preflight-plan.sh", &["--help"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        text(&o.stdout).contains("The test plan of #91"),
        "{}",
        text(&o.stdout)
    );
    let o = preflight_script("preflight-plan.sh", &["mars"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("no plan for the engine 'mars'"),
        "{}",
        text(&o.stderr)
    );
    let o = preflight_script("preflight-plan.sh", &[]);
    assert_eq!(o.status.code(), Some(2), "no engine is usage, exit 2");
}

#[test]
fn the_entities_of_the_test_plan_are_the_shape_of_a_create_for_each_engine() {
    let dir = live_script("preflight");
    for engine in ["aws", "eks", "gcp", "gke"] {
        let doc = read_json(&dir.join(format!("{engine}.json")));
        assert_eq!(
            doc["spec"]["cloudAccountUid"], "__ACCOUNT_UID__",
            "{engine}"
        );
        assert_eq!(
            doc["spec"]["profiles"][0]["uid"], "__PROFILE_UID__",
            "{engine}"
        );
        let pools = doc["spec"]["machinepoolconfig"].as_array().unwrap();
        assert!(!pools.is_empty(), "{engine} has a pool");
        // preflight-plan.sh edits the first pool for the faults of size and type, and on gke and
        // eks that pool is the one worker pool
        if engine == "gke" || engine == "eks" {
            assert_eq!(pools[0]["poolConfig"]["isControlPlane"], false, "{engine}");
        }
    }
}

/// An `aws` that answers every query with nothing, and records each call.
const FAKE_AWS_EMPTY: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_AWS_LOG"
exit 0
"#;

/// Run the live script `script` with `args` and the variables `envs`, against an `aws` that answers
/// every query with nothing. Gives what it printed, and each call to `aws`.
fn with_empty_aws(script: &str, args: &[&str], envs: &[(&str, &str)]) -> (Output, String) {
    let dir = tempfile::tempdir().unwrap();
    let bin = fake_bin(dir.path(), &[("aws", FAKE_AWS_EMPTY)]);
    let log = dir.path().join("aws.log");
    let o = Command::new("bash")
        .arg(live_script(script))
        .args(args)
        .env("PATH", path_with(&bin))
        .env("FAKE_AWS_LOG", &log)
        .envs(envs.iter().copied())
        .output_locked()
        .unwrap();
    let calls = std::fs::read_to_string(&log).unwrap();
    (o, calls)
}

/// Run aws-cleanup.sh with `args` against an `aws` that answers every query with nothing. Gives
/// what it printed, and each call to `aws`.
fn aws_cleanup(args: &[&str]) -> (Output, String) {
    with_empty_aws("aws-cleanup.sh", args, &[])
}

#[test]
fn aws_cleanup_takes_yes_in_any_position_and_keeps_the_name_and_the_region() {
    let (o, calls) = aws_cleanup(&["--yes", "barney"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        calls.contains("--region us-east-2"),
        "the region stays the default: {calls}"
    );
    assert!(
        calls.contains("cluster/barney"),
        "the name is the first word: {calls}"
    );
    let o = Command::new("bash")
        .arg(live_script("aws-cleanup.sh"))
        .args(["barney", "us-west-2", "--yes", "one-more"])
        .output_locked()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("too many arguments"),
        "{}",
        text(&o.stderr)
    );
}

/// `aws-inventory.sh` and `aws-cleanup.sh` read AWS through `aws_text` of `common.sh`. When AWS
/// refuses the first read, each script stops with exit 2. The message names the script, the label
/// of the read, and the error of AWS.
#[test]
fn aws_inventory_and_aws_cleanup_stop_with_exit_2_at_the_first_read_that_aws_refuses() {
    let error = "An error occurred (UnauthorizedOperation)";
    for (script, read, label) in [
        ("aws-inventory.sh", "describe-instances", "instances"),
        ("aws-cleanup.sh", "list-clusters", "eks cluster"),
    ] {
        let refusal = format!("{read}.error");
        let (o, calls) = aws_script(script, &[], &[(refusal.as_str(), error)]);
        assert_eq!(o.status.code(), Some(2), "{script}: {}", text(&o.stdout));
        let name = script.trim_end_matches(".sh");
        assert_eq!(text(&o.stderr), format!("{name}: {label}: {error}\n"));
        assert_eq!(calls.lines().count(), 1, "{script}: {calls}");
        assert!(
            calls
                .trim_end()
                .ends_with("--region us-east-2 --output text"),
            "{script}: {calls}"
        );
    }
}

/// `record` of preflight-plan.sh keeps a result the ledger does not know out of the entry. The
/// ledger schema has caught, missed, passed, and false-fail. An entry with another word makes the
/// whole file unreadable.
#[test]
fn preflight_plan_keeps_a_result_the_ledger_does_not_know_out_of_the_entry() {
    let script = std::fs::read_to_string(live_script("preflight-plan.sh")).unwrap();
    let start = script.find("\nrecord() {").unwrap() + 1;
    let end = start + script[start..].find("\n}\n").unwrap() + 3;
    let record = &script[start..end];
    let dir = tempfile::tempdir().unwrap();
    let o = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "{record}\nresults=()\nrecord a caught n\nrecord b not-made 'the edit failed'\nrecord c passed n\nprintf '%s\\n' \"${{results[@]}}\""
        ))
        .current_dir(dir.path())
        .output_locked()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(
        out.contains("not in the ledger: b not-made: the edit failed"),
        "{out}"
    );
    assert_eq!(
        out.lines().filter(|l| l.contains('|')).collect::<Vec<_>>(),
        vec!["a|caught|n", "c|passed|n"]
    );
    assert!(
        std::fs::read_to_string(dir.path().join("steps.log"))
            .unwrap()
            .contains("b not-made"),
        "steps.log names it"
    );
}

/// The criterion of #872: the summary of preflight-plan.sh puts the ledger entry in a fenced
/// block. The fence is longer than each run of backticks in the entry, as `text::code_block` writes
/// it. So a note with three backticks does not end the block.
#[test]
fn preflight_plan_keeps_a_ledger_entry_with_three_backticks_in_its_block() {
    let script = std::fs::read_to_string(live_script("preflight-plan.sh")).unwrap();
    let start = script.find("\nsummary() {").unwrap() + 1;
    let end = start + script[start..].find("\n}\n").unwrap() + 3;
    let summary = &script[start..end];
    let dir = tempfile::tempdir().unwrap();
    let strata = dir.path().join("strata");
    executable(&strata, "#!/usr/bin/env bash\necho strata 0.0.0\n");
    // `record` keeps the line breaks of a note, so a note can hold a line of three backticks
    let entry = "  - run: r1\n    results:\n      - {rule: a, result: missed, note: \"it said:\n```\n<b>x</b>\"}\n";
    for (case, written) in [("an entry", Some(entry)), ("no entry", None)] {
        let run = dir.path().join(case.replace(' ', "-"));
        std::fs::create_dir(&run).unwrap();
        if let Some(entry) = written {
            std::fs::write(run.join("ledger-entry.yaml"), entry).unwrap();
        }
        let o = Command::new("bash")
            .arg("-c")
            .arg(format!(
                "script=plan; . '{lib}'\nrun_id=r1; engine=aws; R=p1; release=\n{summary}\nsummary",
                lib = live_script("lib.sh").display()
            ))
            .current_dir(&run)
            .env("STRATA_BIN", &strata)
            .output_locked()
            .unwrap();
        assert!(o.status.success(), "{case}: {}", text(&o.stderr));
        let md = std::fs::read_to_string(run.join("summary.md")).unwrap();
        assert_eq!(
            common::code_blocks(&md, "yaml"),
            [written.unwrap_or("").trim_end_matches('\n')],
            "{case}: {md}"
        );
        let fence = if written.is_some() { "````" } else { "```" };
        assert!(
            md.ends_with(&format!(
                "\n{fence}yaml\n{}{fence}\n",
                written.unwrap_or("")
            )),
            "{case}: {md}"
        );
    }
}

/// The criterion of #890: the digest table of verify.sh writes each text of a pack as a cell of
/// markdown. It writes the start of each digest in a code span of strata. So a name with a `|`, a
/// mark of markdown, or a mention shows as text, and each row keeps its seven cells.
#[test]
fn verify_writes_the_name_of_a_pack_with_a_mark_of_markdown_as_text_in_the_digest_table() {
    let script = std::fs::read_to_string(live_script("verify.sh")).unwrap();
    let start = script.find("\ndigest_table() {").unwrap() + 1;
    let end = start + script[start..].find("\n}\n").unwrap() + 3;
    let digest_table = &script[start..end];
    let dir = tempfile::tempdir().unwrap();
    let helm = format!("{} | x", common::ANSWER_MARKS);
    let pack = |name: &str, kind: &str, reference: &str, listed: &str, source: &str| {
        serde_json::json!({"packs": [{
            "name": name, "type": kind, "refDigest": reference, "registryDigest": listed,
            "hash": {"upstreamSource": source}
        }]})
        .to_string()
    };
    let digest = format!("sha256:{}", "a".repeat(64));
    let files = [
        (
            "release.json",
            pack(&helm, "helm", &digest, &digest, "packRef.digest"),
        ),
        (
            "registries.json",
            pack(
                common::ANSWER_MENTIONS,
                "oci",
                "",
                &"b".repeat(64),
                "packSummary.digest",
            ),
        ),
        ("registry-digest-helm.out", format!("{digest}\n")),
        ("registry-digest-oci.out", format!("{}\n", "c".repeat(64))),
    ];
    for (file, body) in files {
        std::fs::write(dir.path().join(file), body).unwrap();
    }
    let o = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "script=verify; . '{lib}'\n{digest_table}\ndigest_table",
            lib = live_script("lib.sh").display()
        ))
        .current_dir(dir.path())
        .env("STRATA_BIN", "/no/such/strata")
        .output_locked()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let table = text(&o.stdout);
    let start = |s: &str, n: usize| strata::text::code_cell(&s[..n]);
    assert_eq!(
        common::table_rows(&table, "| pack |"),
        [
            [
                strata::text::markdown_cell(&helm),
                "helm".into(),
                start(&digest, 19),
                start(&digest, 19),
                start(&digest, 19),
                "packRef.digest".into(),
                "equal".into()
            ],
            [
                strata::text::markdown_cell(common::ANSWER_MENTIONS),
                "oci".into(),
                "-".into(),
                start(&"b".repeat(64), 12),
                start(&"c".repeat(64), 12),
                "packSummary.digest".into(),
                "no ref digest".into()
            ],
        ],
        "{table}"
    );
    common::assert_answer_marks_as_text(&table);
    common::assert_answer_mentions_as_text(&table);
}

/// Run `offering_edit` of preflight-plan.sh for `engine`, with the `account_kind` that `create_body`
/// sets, against an `api.sh` that answers every `get` with the file `answer`. Gives the output, and
/// the path that the function asked for.
fn offering_edit(engine: &str, account_kind: &str, region: &str, answer: &str) -> (Output, String) {
    let script = std::fs::read_to_string(live_script("preflight-plan.sh")).unwrap();
    let start = script.find("\noffering_edit() {").unwrap() + 1;
    let end = start + script[start..].find("\n}\n").unwrap() + 3;
    let function = &script[start..end];
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("answer.json"), answer).unwrap();
    executable(
        &dir.path().join("api.sh"),
        "#!/usr/bin/env bash\necho \"$*\" > asked.txt\ncat answer.json\n",
    );
    let o = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "live={live}; engine={engine}; account_kind={account_kind}; region={region}; A=acc-1\n{function}\noffering_edit",
            live = dir.path().display()
        ))
        .current_dir(dir.path())
        .output_locked()
        .unwrap();
    let asked = std::fs::read_to_string(dir.path().join("asked.txt")).unwrap_or_default();
    (o, asked.trim().to_string())
}

/// The fault of `instance-offering` in the plan of the lab (#143) comes from the instance type
/// route. It is the first type that has a zone in `nonSupportedZones`, for the region and the
/// account of the entity. The type comes from the route of the cloud of the engine. A type with
/// `null` has no such zone (#411).
#[test]
fn preflight_plan_makes_the_fault_of_instance_offering_from_the_instance_type_route() {
    let answer = r#"{"instanceTypes":[
        {"type":"t3.large","nonSupportedZones":[]},
        {"type":"c5.large","nonSupportedZones":null},
        {"type":"t3.xlarge","nonSupportedZones":["us-east-2c","us-east-2d"]},
        {"type":"m5.large","nonSupportedZones":["us-east-2a"]}]}"#;
    for (engine, account_kind, region) in [
        ("aws", "aws", "us-east-2"),
        ("eks", "aws", "us-east-2"),
        ("gcp", "gcp", "us-east1"),
        ("gke", "gcp", "us-east1"),
    ] {
        let path = format!(
            "get /v1/clouds/{account_kind}/regions/{region}/instancetypes?cloudAccountUid=acc-1&cpuGtEq=0&memoryGtEq=0"
        );
        let (o, asked) = offering_edit(engine, account_kind, region, answer);
        assert!(o.status.success(), "{engine}: {}", text(&o.stderr));
        assert_eq!(asked, path, "{engine}");
        // the edit puts the first pool of the clean entity in the first zone that the type lacks
        let edit = text(&o.stdout);
        let pool = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(
            pool.path(),
            r#"{"spec":{"machinepoolconfig":[{"cloudConfig":{"instanceType":"t3.small","azs":["us-east-2a"]}}]}}"#,
        )
        .unwrap();
        let made = Command::new("jq")
            .args(["-c", edit.trim()])
            .arg(pool.path())
            .output_locked()
            .unwrap();
        assert_eq!(
            text(&made.stdout).trim(),
            r#"{"spec":{"machinepoolconfig":[{"cloudConfig":{"instanceType":"t3.xlarge","azs":["us-east-2c"]}}]}}"#,
            "{engine}"
        );
    }
}

/// The check `instance-types-shape` of the plan tests the field `type`, as Palette names the type
/// of an entry (#404). It takes `nonSupportedZones` as an array or `null` (#411). The answer of
/// the live run passes it. An entry with `name` and no `type` fails it, and so does a field of
/// another type.
#[test]
fn preflight_plan_tests_the_shape_of_the_instance_type_route_by_type() {
    let script = std::fs::read_to_string(live_script("preflight-plan.sh")).unwrap();
    let line = script
        .lines()
        .skip_while(|l| !l.contains("check instance-types-shape"))
        .nth(1)
        .unwrap();
    let filter = &line[line.find('\'').unwrap() + 1..line.rfind('\'').unwrap()];
    let dir = tempfile::tempdir().unwrap();
    for (answer, status) in [
        (
            r#"{"instanceTypes":[{"category":"GPU instance","cpu":32,"memory":488,"price":7.2,"type":"p2.8xlarge","cost":{"price":[{"onDemand":7.2,"os":"linux"}]},"nonSupportedZones":["us-east-2a","us-east-2b","us-east-2c"],"supportedArchitectures":["x86_64"]}]}"#,
            Some(0),
        ),
        // most types of Palette give null: each zone offers the type
        (
            r#"{"instanceTypes":[{"category":"General purpose","cpu":2,"memory":8,"price":0.0832,"type":"t3.large","cost":{"price":[{"onDemand":0.0832,"os":"linux"}]},"nonSupportedZones":null,"supportedArchitectures":["x86_64"]}]}"#,
            Some(0),
        ),
        (
            r#"{"instanceTypes":[{"type":"t3.large","nonSupportedZones":null},{"type":"p2.8xlarge","nonSupportedZones":["us-east-2a"]},{"type":"t3.xlarge","nonSupportedZones":[]}]}"#,
            Some(0),
        ),
        (
            r#"{"instanceTypes":[{"name":"p2.8xlarge","nonSupportedZones":[]}]}"#,
            Some(1),
        ),
        (
            r#"{"instanceTypes":[{"name":"t3.large","nonSupportedZones":null}]}"#,
            Some(1),
        ),
        (
            r#"{"instanceTypes":[{"type":"t3.large","nonSupportedZones":"us-east-2a"}]}"#,
            Some(1),
        ),
        (r#"{"instanceTypes":[]}"#, Some(1)),
    ] {
        std::fs::write(dir.path().join("instancetypes.json"), answer).unwrap();
        let o = Command::new("jq")
            .args(["-e", filter])
            .arg(dir.path().join("instancetypes.json"))
            .output_locked()
            .unwrap();
        assert_eq!(o.status.code(), status, "{answer}");
    }
}

/// The jq filter of the check `id` in the plan: the line after the line of `check id`, between the
/// single quotes.
fn plan_filter(id: &str) -> String {
    let script = std::fs::read_to_string(live_script("preflight-plan.sh")).unwrap();
    let line = script
        .lines()
        .skip_while(|l| !l.contains(&format!("check {id} ")))
        .nth(1)
        .unwrap_or_else(|| panic!("no check {id} in the plan"));
    line[line.find('\'').unwrap() + 1..line.rfind('\'').unwrap()].to_string()
}

/// The exit code of `jq -e filter` on `answer`.
fn jq_exit(filter: &str, answer: &str) -> Option<i32> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("answer.json"), answer).unwrap();
    Command::new("jq")
        .args(["-e", filter])
        .arg(dir.path().join("answer.json"))
        .output_locked()
        .unwrap()
        .status
        .code()
}

/// The check `vpcs-route-keys` of the plan reads the exact keys of the VPC route (#393). The answer
/// of the route passes it. These answers fail it: a subnet without a zone, a subnet with a tag, a VPC
/// with another key, and an answer with no subnet.
#[test]
fn preflight_plan_reads_the_exact_keys_of_the_vpc_route() {
    let filter = plan_filter("vpcs-route-keys");
    let subnet = r#"{"subnetId":"subnet-1","az":"us-east-2a","isPrivate":true,"mapPublicIpOnLaunch":false,"name":"a"}"#;
    for (answer, status) in [
        (
            format!(
                r#"{{"vpcs":[{{"vpcId":"vpc-1","name":"a","cidrBlock":"10.0.0.0/16","subnets":[{subnet}]}}]}}"#
            ),
            Some(0),
        ),
        // a public subnet has no isPrivate, and the answer omits an empty name
        (
            r#"{"vpcs":[{"vpcId":"vpc-1","subnets":[{"subnetId":"subnet-1","az":"us-east-2a","mapPublicIpOnLaunch":true}]}]}"#.to_string(),
            Some(0),
        ),
        (
            r#"{"vpcs":[{"vpcId":"vpc-1","subnets":[{"subnetId":"subnet-1","isPrivate":true,"name":"a"}]}]}"#.to_string(),
            Some(1),
        ),
        (
            r#"{"vpcs":[{"vpcId":"vpc-1","subnets":[{"subnetId":"subnet-1","az":"us-east-2a","tags":[]}]}]}"#.to_string(),
            Some(1),
        ),
        (
            r#"{"vpcs":[{"vpcId":"vpc-1","subnets":[{"subnetId":"subnet-1","az":"us-east-2a","availableIpAddressCount":9}]}]}"#.to_string(),
            Some(1),
        ),
        (
            r#"{"vpcs":[{"subnets":[{"subnetId":"subnet-1","az":"us-east-2a"}]}]}"#.to_string(),
            Some(1),
        ),
        (
            r#"{"vpcs":[{"vpcId":"vpc-1","tags":{},"subnets":[{"subnetId":"subnet-1","az":"us-east-2a"}]}]}"#.to_string(),
            Some(1),
        ),
        (r#"{"vpcs":[{"vpcId":"vpc-1","subnets":[]}]}"#.to_string(), Some(1)),
        // the list is under `vpcs`, and not at any other depth
        (format!(r#"[{{"vpcId":"vpc-1","subnets":[{subnet}]}}]"#), Some(5)),
        ("{}".to_string(), Some(1)),
    ] {
        assert_eq!(jq_exit(&filter, &answer), status, "{answer}");
    }
}

/// The check `zones-route-keys` needs the name, the state, and the id of each zone, and no other
/// key. The route lists no zone type, and `eks-unsupported-zone` reads it.
#[test]
fn preflight_plan_reads_the_exact_keys_of_the_zone_route() {
    let filter = plan_filter("zones-route-keys");
    for (answer, status) in [
        (
            r#"{"zones":[{"name":"us-east-2a","state":"available","zoneId":"use2-az1"}]}"#,
            Some(0),
        ),
        (
            r#"{"zones":[{"name":"us-east-2a","state":"available","zoneId":"use2-az1","zoneType":"availability-zone"}]}"#,
            Some(1),
        ),
        (
            r#"{"zones":[{"name":"us-east-2a","zoneId":"use2-az1"}]}"#,
            Some(1),
        ),
        (
            r#"{"zones":[{"name":"us-east-2a","state":"available"}]}"#,
            Some(1),
        ),
        (r#"{"zones":[]}"#, Some(1)),
        // the list is under `zones`, and under no other name
        (
            r#"{"azs":[{"name":"us-east-2a","state":"available","zoneId":"use2-az1"}]}"#,
            Some(1),
        ),
    ] {
        assert_eq!(jq_exit(&filter, answer), status, "{answer}");
    }
}

/// The check `sgs-route-keys` needs the id and the name of each group. It allows `ownerId` and no
/// other key.
#[test]
fn preflight_plan_reads_the_exact_keys_of_the_security_group_route() {
    let filter = plan_filter("sgs-route-keys");
    for (answer, status) in [
        (
            r#"{"groups":[{"groupId":"sg-1","groupName":"default","ownerId":"123456789012"}]}"#,
            Some(0),
        ),
        (
            r#"{"groups":[{"groupId":"sg-1","groupName":"default"}]}"#,
            Some(0),
        ),
        (r#"{"groups":[{"groupName":"default"}]}"#, Some(1)),
        (r#"{"groups":[{"groupId":"sg-1"}]}"#, Some(1)),
        (
            r#"{"groups":[{"groupId":"sg-1","groupName":"default","tags":[]}]}"#,
            Some(1),
        ),
        (r#"{"groups":[]}"#, Some(1)),
    ] {
        assert_eq!(jq_exit(&filter, answer), status, "{answer}");
    }
}

/// The check `instancetypes-cpu` needs each pool type of the entity in the list, with `cpu` as a
/// number above 0. It also needs a type under 2 vCPUs or 4 GiB with `cpu` above 0. A type that the
/// list lacks, a type with no `cpu`, and a list with no small type fail it. The query of the rules
/// lifts the default filter of Palette, so the list holds the small types.
#[test]
fn preflight_plan_needs_the_cpu_of_each_pool_type_in_the_instance_type_route() {
    let filter = plan_filter("instancetypes-cpu");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("clean.json"),
        r#"{"spec":{"machinepoolconfig":[{"cloudConfig":{"instanceType":"t3.xlarge"}},{"cloudConfig":{"instanceType":"m5.large"}}]}}"#,
    )
    .unwrap();
    for (answer, status) in [
        (
            r#"{"instanceTypes":[{"type":"t3.xlarge","cpu":4,"memory":16},{"type":"m5.large","cpu":2,"memory":8},{"type":"t3.small","cpu":2,"memory":2}]}"#,
            Some(0),
        ),
        // a type under 2 vCPUs is small too
        (
            r#"{"instanceTypes":[{"type":"t3.xlarge","cpu":4,"memory":16},{"type":"m5.large","cpu":2,"memory":8},{"type":"e2-micro","cpu":1,"memory":8}]}"#,
            Some(0),
        ),
        // the default filter of Palette: no type under 2 vCPUs or 4 GiB is in the list
        (
            r#"{"instanceTypes":[{"type":"t3.xlarge","cpu":4,"memory":16},{"type":"m5.large","cpu":2,"memory":8}]}"#,
            Some(1),
        ),
        // a pool type that the list lacks
        (
            r#"{"instanceTypes":[{"type":"t3.xlarge","cpu":4,"memory":16},{"type":"t3.small","cpu":2,"memory":2}]}"#,
            Some(1),
        ),
        // a small type with no cpu, or with 0
        (
            r#"{"instanceTypes":[{"type":"t3.xlarge","cpu":4,"memory":16},{"type":"m5.large","cpu":2,"memory":8},{"type":"t3.small","memory":2}]}"#,
            Some(1),
        ),
        (
            r#"{"instanceTypes":[{"type":"t3.xlarge","cpu":4,"memory":16},{"type":"m5.large","cpu":2,"memory":8},{"type":"t3.small","cpu":0,"memory":2}]}"#,
            Some(1),
        ),
        (
            r#"{"instanceTypes":[{"type":"t3.xlarge","cpu":4,"memory":16},{"type":"m5.large","memory":8},{"type":"t3.small","cpu":2,"memory":2}]}"#,
            Some(1),
        ),
        (
            r#"{"instanceTypes":[{"type":"t3.xlarge","cpu":4,"memory":16},{"type":"m5.large","cpu":"2","memory":8},{"type":"t3.small","cpu":2,"memory":2}]}"#,
            Some(1),
        ),
        (
            r#"{"instanceTypes":[{"type":"t3.xlarge","cpu":4,"memory":16},{"type":"m5.large","cpu":0,"memory":8},{"type":"t3.small","cpu":2,"memory":2}]}"#,
            Some(1),
        ),
    ] {
        std::fs::write(dir.path().join("instancetypes.json"), answer).unwrap();
        let out = Command::new("jq")
            .arg("-e")
            .arg("--slurpfile")
            .arg("e")
            .arg(dir.path().join("clean.json"))
            .arg(&filter)
            .arg(dir.path().join("instancetypes.json"))
            .output_locked()
            .unwrap();
        assert_eq!(out.status.code(), status, "{answer}");
    }
}

/// The check `instancetypes-default-filter` expects the answer of the route with no query to hold
/// no type under 2 vCPUs or 4 GiB. It expects the answer with the query `cpuGtEq=0&memoryGtEq=0`
/// to hold one, and to be longer. A route that ignores the filter, and a query that lifts nothing,
/// fail it.
#[test]
fn preflight_plan_shows_the_default_filter_of_the_instance_type_route() {
    let filter = plan_filter("instancetypes-default-filter");
    let list = |types: &[&str]| format!(r#"{{"instanceTypes":[{}]}}"#, types.join(","));
    let big = r#"{"type":"t3.xlarge","cpu":4,"memory":16}"#;
    let small_memory = r#"{"type":"t3.small","cpu":2,"memory":2}"#;
    let small_cpu = r#"{"type":"e2-micro","cpu":1,"memory":8}"#;
    let dir = tempfile::tempdir().unwrap();
    for (default, all, status) in [
        (list(&[big]), list(&[big, small_memory]), Some(0)),
        (list(&[big]), list(&[big, small_cpu]), Some(0)),
        // the route ignores the filter: the answer with no query holds a small type
        (
            list(&[big, small_memory]),
            list(&[big, small_memory]),
            Some(1),
        ),
        (list(&[big, small_cpu]), list(&[big, small_cpu]), Some(1)),
        // the query lifts nothing
        (list(&[big]), list(&[big]), Some(1)),
        // the answer with the query is not longer
        (list(&[big, big]), list(&[big, small_memory]), Some(1)),
        // an empty answer
        (list(&[]), list(&[big, small_memory]), Some(1)),
    ] {
        std::fs::write(dir.path().join("instancetypes-default.json"), &default).unwrap();
        std::fs::write(dir.path().join("instancetypes.json"), &all).unwrap();
        let out = Command::new("jq")
            .arg("-e")
            .arg("--slurpfile")
            .arg("all")
            .arg(dir.path().join("instancetypes.json"))
            .arg(&filter)
            .arg(dir.path().join("instancetypes-default.json"))
            .output_locked()
            .unwrap();
        assert_eq!(out.status.code(), status, "{default} against {all}");
    }
}

/// The five checks of the routes expect an exit code of 0. A key beside the known keys is a fault
/// of the run, and not a note.
#[test]
fn preflight_plan_judges_each_check_of_the_routes() {
    let checks = script_checks("preflight-plan.sh");
    for id in [
        "instancetypes-cpu",
        "instancetypes-default-filter",
        "vpcs-route-keys",
        "zones-route-keys",
        "sgs-route-keys",
    ] {
        let (_, want) = checks
            .iter()
            .find(|(check, _)| check == id)
            .unwrap_or_else(|| panic!("no check {id}: {checks:?}"));
        assert_eq!(want, "0", "{id}");
    }
}

/// `preflight-plan.sh` names each check one time, so the summary of a run and the page of the live
/// runs name it one time. The inventory of the teardown is one check, and the engine gives its
/// command (#1087).
#[test]
fn preflight_plan_names_each_check_one_time() {
    let ids = script_check_ids("preflight-plan.sh");
    let mut seen = std::collections::BTreeSet::new();
    let again: Vec<&String> = ids.iter().filter(|id| !seen.insert(*id)).collect();
    assert!(again.is_empty(), "named again: {again:?}");
    assert!(ids.iter().any(|id| id == "inventory"), "{ids:?}");
}

/// The route checks of AWS run for the engines on AWS only, and the plan for GCP never calls them.
/// The instance type check runs for every engine.
#[test]
fn preflight_plan_asks_the_list_routes_of_aws_for_aws_and_eks_only() {
    let script = std::fs::read_to_string(live_script("preflight-plan.sh")).unwrap();
    let start = script
        .find("  aws|eks)\n    \"$live/api.sh\" get \"/v1/clouds/aws/regions/$region/keypairs")
        .expect("the case of aws and eks");
    let end = script[start..].find("\n  gcp)").expect("the case of gcp") + start;
    let aws = &script[start..end];
    for route in [
        "/vpcs?cloudAccountUid=",
        "/availabilityzones?cloudAccountUid=",
        "/securitygroups?cloudAccountUid=",
    ] {
        assert!(aws.contains(route), "{route}");
        assert!(!script[end..].contains(route), "{route} is asked for GCP");
    }
    assert!(
        !script[start..].contains("vpcs-route-shape") && !script.contains("zones-route-shape"),
        "the checks of the shape at any depth are gone"
    );
    assert!(
        script[..start].contains("check instancetypes-cpu "),
        "every engine runs the instance type check"
    );
}

#[test]
fn preflight_plan_makes_no_fault_of_instance_offering_when_the_route_lists_no_zone_that_a_type_lacks()
 {
    for answer in [
        r#"{"instanceTypes":[{"type":"t3.large","nonSupportedZones":[]}]}"#,
        "{}",
    ] {
        let (o, _) = offering_edit("aws", "aws", "us-east-2", answer);
        assert_eq!(o.status.code(), Some(1), "{answer}");
        assert!(
            text(&o.stderr).contains("the route lists no type with a zone in nonSupportedZones"),
            "{}",
            text(&o.stderr)
        );
        assert!(text(&o.stdout).is_empty(), "no edit: {}", text(&o.stdout));
    }
}

/// `create_body` of lib.sh is the one place of the scripts that maps an engine to the kind of its
/// cloud account. It sets `$account_kind`, and `offering_edit` of the plan reads it (#430). The
/// kind picks the account in the summary, so an EKS cluster takes the account of kind `aws`.
#[test]
fn create_body_sets_the_kind_of_the_cloud_account_of_each_engine() {
    let dir = tempfile::tempdir().unwrap();
    let strata = dir.path().join("strata");
    executable(&strata, "#!/usr/bin/env bash\necho 'strata 9.9.9'\n");
    let live = dir.path().join("live");
    std::fs::create_dir(&live).unwrap();
    std::os::unix::fs::symlink(live_script("preflight"), live.join("preflight")).unwrap();
    // the default of name_prefix names the account of eks
    std::os::unix::fs::symlink(live_script("terraform"), live.join("terraform")).unwrap();
    executable(
        &live.join("api.sh"),
        r#"#!/usr/bin/env bash
echo '{"items":[
  {"metadata":{"name":"lab-aws","uid":"acc-aws"},"kind":"aws"},
  {"metadata":{"name":"strata-live-eks","uid":"acc-eks"},"kind":"aws"},
  {"metadata":{"name":"lab-gcp","uid":"acc-gcp"},"kind":"gcp"}]}'
"#,
    );
    let tfvars = dir.path().join("terraform.tfvars");
    std::fs::write(
        &tfvars,
        "cloud_account_name = \"lab-aws\"\ngcp_cloud_account_name = \"lab-gcp\"\n",
    )
    .unwrap();
    for (engine, kind, account) in [
        ("aws", "aws", "acc-aws"),
        ("eks", "aws", "acc-eks"),
        ("gcp", "gcp", "acc-gcp"),
        ("gke", "gcp", "acc-gcp"),
    ] {
        let o = Command::new("bash")
            .arg("-c")
            .arg(format!(
                ". '{lib}'\nlive={live}\ncreate_body {engine} p-1 fred body.json || exit 1\necho \"$account_kind $A\"",
                lib = live_script("lib.sh").display(),
                live = live.display()
            ))
            .current_dir(dir.path())
            .env("STRATA_BIN", &strata)
            .env("TFVARS", &tfvars)
            .output_locked()
            .unwrap();
        assert!(o.status.success(), "{engine}: {}", text(&o.stderr));
        assert_eq!(text(&o.stdout), format!("{kind} {account}\n"), "{engine}");
        let body = read_json(&dir.path().join("body.json"));
        assert_eq!(body["spec"]["cloudAccountUid"], account, "{engine}");
    }
}

/// The plan puts the fault of the key pair in the check `iaas-pod-identity` on aws, and in
/// `ssh-key-pair` on eks alone (#430). On aws, the property route refuses a key pair that the
/// region lacks, and `iaas-pod-identity` sends it the key pair.
#[test]
fn preflight_plan_sends_the_missing_key_pair_to_iaas_pod_identity_on_aws_and_to_ssh_key_pair_on_eks()
 {
    let script = std::fs::read_to_string(live_script("preflight-plan.sh")).unwrap();
    let lines: Vec<&str> = script.lines().map(str::trim).collect();
    let edit = r#"'.spec.cloudConfig.sshKeyName = "strata-no-such-key"'"#;
    let faults: Vec<&&str> = lines
        .iter()
        .filter(|l| l.contains("sshKeyName = \"strata-no-such-key\""))
        .collect();
    assert_eq!(
        faults,
        [
            &format!("fault iaas-pod-identity {edit}").as_str(),
            &format!("eks) fault ssh-key-pair {edit} ;;").as_str(),
        ]
    );
    // the edit changes the key pair of the entity of aws, and nothing else
    for engine in ["aws", "eks"] {
        let entity = read_json(&live_script("preflight").join(format!("{engine}.json")));
        assert_eq!(
            entity["spec"]["cloudConfig"]["sshKeyName"], "__SSH_KEY__",
            "{engine}"
        );
    }
    // the check passes on a report that names the code of Palette in a failed rule. An error is no
    // catch: the rule reads the HTTP 500 through `refusal_codes` (#546)
    let line = lines
        .iter()
        .skip_while(|l| !l.contains("check properties-key-pair"))
        .nth(1)
        .unwrap();
    let filter = &line[line.find('\'').unwrap() + 1..line.rfind('\'').unwrap()];
    let dir = tempfile::tempdir().unwrap();
    let properties = post(&aws_properties_route());
    let message = format!(r#"{properties} failed with HTTP 500: {{"code":"AwsKeyPairNotFound"}}"#);
    let error = serde_json::json!({"checks": [{"id": "iaas-pod-identity", "verdict": "error",
        "messages": [message]}]})
    .to_string();
    for (report, status) in [
        (
            r#"{"checks":[{"id":"iaas-pod-identity","verdict":"failed","messages":["Palette refuses the properties of the AWS cluster: AwsKeyPairNotFound: Aws KeyPair 'strata-no-such-key' not found for region us-east-2"]}]}"#,
            Some(0),
        ),
        (error.as_str(), Some(1)),
        (
            r#"{"checks":[{"id":"iaas-pod-identity","verdict":"failed","messages":["Palette refuses the properties of the AWS cluster: FeatureNotSupported"]}]}"#,
            Some(1),
        ),
        (
            r#"{"checks":[{"id":"iaas-pod-identity","verdict":"passed"}]}"#,
            Some(1),
        ),
        (
            r#"{"checks":[{"id":"ssh-key-pair","verdict":"failed","messages":["AwsKeyPairNotFound"]}]}"#,
            Some(1),
        ),
    ] {
        std::fs::write(dir.path().join("report.json"), report).unwrap();
        let o = Command::new("jq")
            .args(["-e", filter])
            .arg(dir.path().join("report.json"))
            .output_locked()
            .unwrap();
        assert_eq!(o.status.code(), status, "{report}");
    }
}

#[test]
fn aws_cleanup_deletes_nothing_without_yes_and_names_what_it_would() {
    let (o, calls) = aws_cleanup(&["fred", "us-east-2"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.contains("nothing deleted; add --yes"), "{out}");
    assert!(out.contains("eks cluster"), "{out}");
    assert!(
        !calls.contains("delete-")
            && !calls.contains("release-address")
            && !calls.contains("detach-"),
        "no delete without --yes: {calls}"
    );
    assert!(calls.contains("describe-nat-gateways"), "{calls}");
}

// ---- the stages of the live checks -----------------------------------------------------------------

/// A `tofu` for a stage: `output -json` prints `$FAKE_OUTPUTS`, a plan changes nothing, and each
/// other command passes. It logs each command to `$FAKE_TOFU_LOG`.
const FAKE_TOFU_STAGE: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_TOFU_LOG"
case "$*" in
  *"output -json"*) cat "$FAKE_OUTPUTS" ;;
  *"show -json"*) echo '{}' ;;
  *plan*) echo "No changes." ;;
  *apply*) echo "Apply complete! Resources: 0 added, 1 changed, 0 destroyed." ;;
esac
"#;

/// A `strata` for a stage. It logs its arguments to `$FAKE_STRATA/calls` and `XDG_STATE_HOME` to
/// `$FAKE_STRATA/state`. It answers from `$FAKE_STRATA/rules`. In that file, the first line
/// `GLOB<TAB>EXIT<TAB>FILE` whose GLOB matches the arguments prints FILE, or writes it to the file
/// of `-o`, and exits EXIT. A fourth field `err` prints FILE to standard error and writes no file.
/// With no match it exits 0.
///
/// It refuses `--packs` and `--applied` as strata does since release 0.35.0: the exit code `2`,
/// and `unexpected argument` on standard error.
const FAKE_STRATA_STAGE: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_STRATA/calls"
echo "${XDG_STATE_HOME-}" >> "$FAKE_STRATA/state"
out=""; prev=""
for a in "$@"; do
  case $a in --packs | --applied) echo "error: unexpected argument '$a' found" >&2; exit 2 ;; esac
  [ "$prev" = -o ] && out=$a; prev=$a
done
while IFS=$'\t' read -r glob code file stream; do
  [[ "$*" == $glob ]] || continue
  if [ "$stream" = err ]; then cat "$FAKE_STRATA/$file" >&2
  elif [ -n "$out" ]; then cp "$FAKE_STRATA/$file" "$out"; else cat "$FAKE_STRATA/$file"; fi
  exit "$code"
done < "$FAKE_STRATA/rules"
exit 0
"#;

/// The text of `tofu output -json` for the outputs `outputs`, a JSON object of values.
fn tofu_output_json(outputs: &serde_json::Value) -> String {
    let outputs: serde_json::Map<String, serde_json::Value> = outputs
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), serde_json::json!({ "value": v })))
        .collect();
    serde_json::Value::Object(outputs).to_string()
}

/// One run of a stage of a live script against the stand-ins. A test gives the OpenTofu outputs,
/// the answers of strata, and the routes of Palette.
///
/// The stage puts two stand-ins on the `PATH`: a `sleep` that returns at once, and
/// [`FAKE_PORT_FORWARD`]. So a wait that counts its looks ends in less than a second. A wait for a
/// process that runs in the background limits its time, as `pf_start` of `lib.sh` does.
struct Stage {
    root: tempfile::TempDir,
    answers: usize,
    /// More variables of the environment of the script.
    env: Vec<(String, String)>,
    /// The copy of `examples/live` that the scripts run from, after [`Stage::copy_live`].
    live: Option<PathBuf>,
}

impl Stage {
    fn new(outputs: serde_json::Value) -> Self {
        let root = tempfile::tempdir().unwrap();
        fake_bin(
            root.path(),
            &[
                ("tofu", FAKE_TOFU_STAGE),
                ("fake-strata", FAKE_STRATA_STAGE),
                ("sleep", "#!/usr/bin/env bash\nexit 0\n"),
                ("fake-port-forward", FAKE_PORT_FORWARD),
            ],
        );
        for d in ["routes", "strata", "aws"] {
            std::fs::create_dir_all(root.path().join(d)).unwrap();
        }
        std::fs::write(root.path().join("outputs.json"), tofu_output_json(&outputs)).unwrap();
        std::fs::write(root.path().join("strata/rules"), "").unwrap();
        Stage {
            root,
            answers: 0,
            env: Vec::new(),
            live: None,
        }
    }

    /// Copy the scripts of `examples/live` and the bodies of `preflight/` into the stage, and run
    /// the scripts from the copy. Gives the directory of the copy, so that a test can change a file
    /// that a script reads.
    fn copy_live(&mut self) -> PathBuf {
        let from = live_script("");
        let to = self.path("live");
        let top = std::fs::read_dir(&from)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file());
        for path in top.chain(walk(&from.join("preflight"))) {
            let copy = to.join(path.strip_prefix(&from).unwrap());
            std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
            executable(&copy, &std::fs::read_to_string(&path).unwrap());
        }
        self.live = Some(to.clone());
        to
    }

    /// The name of the route file of `path`: the path without its first `/` and its query, with `_`
    /// for each other `/`. The `curl` of the stand-in finds the file of a request by the same name.
    fn route_key(path: &str) -> String {
        let path = path.split('?').next().unwrap_or_default();
        path.trim_start_matches('/').replace('/', "_")
    }

    /// The name of the file under `routes` where the `curl` of the stand-in keeps the last body of
    /// `METHOD path`. With `.request` it holds the query and the headers, and with `.all` each body.
    fn sent_key(method: &str, path: &str) -> String {
        format!("sent/{method}_{}", Self::route_key(path))
    }

    /// The file under `routes` of the route `path`, with `end` after its key. With the end `.sh`, a
    /// script writes the answer. With `.status`, the file holds the status of the answer.
    fn answer_file(&self, path: &str, end: &str) -> PathBuf {
        self.path("routes")
            .join(format!("{}{end}", Self::route_key(path)))
    }

    /// Palette answers `path`, such as `/v1/spectroclusters/c-a`, with `body` and status 200.
    fn route(&self, path: &str, body: &str) {
        std::fs::write(
            self.root.path().join("routes").join(Self::route_key(path)),
            body,
        )
        .unwrap();
    }

    /// Palette answers the GET of `path`, a route of a file such as the download of a profile, with
    /// status 200. A request with `Accept: application/json` gets `for_json`, and each other
    /// request gets the bytes `file`.
    fn route_file(&self, path: &str, file: &[u8], for_json: &[u8]) {
        let routes = self.root.path().join("routes");
        let key = Self::route_key(path);
        std::fs::write(routes.join(format!("{key}.file")), file).unwrap();
        std::fs::write(routes.join(format!("{key}.for-json")), for_json).unwrap();
        executable(
            &routes.join(format!("{key}.sh")),
            &format!(
                r#"#!/usr/bin/env bash
if grep -qix 'Accept: {JSON_TYPE}' "$FAKE_ROUTES/sent/GET_{key}.request"; then
  cat "$FAKE_ROUTES/{key}.for-json"
else
  cat "$FAKE_ROUTES/{key}.file"
fi
"#
            ),
        );
    }

    /// Palette answers the GET of the list route `path` a page at a time, from the JSON list in the
    /// file `routes/$list`. A page holds the `limit` of the query, from the offset that `continue`
    /// gives, and `listmeta.continue` gives the offset of the next page. `pick`, lines of bash, sets
    /// `list`.
    fn paged_route(&self, path: &str, pick: &str) {
        let key = Self::route_key(path);
        executable(
            &self.path("routes").join(format!("{key}.sh")),
            &format!(
                r#"#!/usr/bin/env bash
query=$(sed -n 's/^query=//p' "$FAKE_ROUTES/sent/GET_{key}.request")
offset=$(sed -n 's/.*continue=\([0-9]*\).*/\1/p' <<<"$query")
limit=$(sed -n 's/.*limit=\([0-9]*\).*/\1/p' <<<"$query")
{pick}
jq --argjson o "${{offset:-0}}" --argjson l "$limit" '{{items: .[$o:$o + $l],
  listmeta: {{continue: (if length - $o >= $l then "\($o + $l)" else "" end)}}}}' "$FAKE_ROUTES/$list"
"#
            ),
        );
    }

    /// Palette answers `path` with `status` and `body` to a request whose `ApiKey` is `key`.
    fn route_as(&self, path: &str, key: &str, status: u16, body: &str) {
        let route = self.root.path().join("routes");
        let name = format!("{}.as-{key}", Self::route_key(path));
        std::fs::write(route.join(&name), body).unwrap();
        std::fs::write(route.join(format!("{name}.status")), status.to_string()).unwrap();
    }

    /// Palette holds the published version `uid`, with the packs `packs` (a JSON list) and the
    /// manifests `manifests`, and takes its publish. After a PUT of the version, Palette gives the
    /// packs of that PUT.
    fn published(&self, uid: &str, packs: &str, manifests: &str) {
        let route = self.root.path().join("routes");
        let key = Self::route_key(&profile_route(uid));
        std::fs::write(
            route.join(format!("{key}.first")),
            format!(
                r#"{{"metadata":{{"name":"p","uid":"{uid}"}},"spec":{{"version":"1.0.0","published":{{
                    "type":"cluster","cloudType":"all","packs":{packs}}}}}}}"#
            ),
        )
        .unwrap();
        executable(
            &route.join(format!("{key}.sh")),
            &format!(
                r#"#!/usr/bin/env bash
sent="$FAKE_ROUTES/sent/PUT_{key}"
if [ -f "$sent" ]; then
  jq '{{metadata: {{name: "p", uid: "{uid}"}}, spec: {{version: "1.0.0", published: {{type: "cluster",
    cloudType: "all", packs: [.spec.template.packs[] | . + {{packUid: .uid}}]}}}}}}' "$sent"
else
  cat "$FAKE_ROUTES/{key}.first"
fi
"#
            ),
        );
        self.route(&manifests_route(uid), manifests);
        self.route(&publish_route(uid), "{}");
    }

    /// `body` is the stand-in for the command `name`, in place of the one that the stage has.
    fn command(&self, name: &str, body: &str) {
        executable(&self.path("bin").join(name), body);
    }

    /// `wrapper` is the stand-in for strata. A call that it does not answer goes to the answers
    /// that `strata` gave.
    fn wrap_strata(&self, wrapper: &str) {
        let bin = self.path("bin");
        std::fs::rename(bin.join("fake-strata"), bin.join("fake-strata-rules")).unwrap();
        self.command("fake-strata", wrapper);
    }

    /// strata answers the arguments that match `glob` with `stdout` and the exit `code`.
    fn strata(&mut self, glob: &str, code: i32, stdout: &str) {
        self.answers += 1;
        let file = format!("answer-{}", self.answers);
        let dir = self.root.path().join("strata");
        std::fs::write(dir.join(&file), stdout).unwrap();
        let mut rules = std::fs::read_to_string(dir.join("rules")).unwrap();
        rules.push_str(&format!("{glob}\t{code}\t{file}\n"));
        std::fs::write(dir.join("rules"), rules).unwrap();
    }

    /// strata answers the arguments that match `glob` with `stderr`, no record, and the exit
    /// `code`.
    fn strata_err(&mut self, glob: &str, code: i32, stderr: &str) {
        self.strata(glob, code, stderr);
        // the rule that `strata` added is the last line
        let rules = self.path("strata/rules");
        let text = std::fs::read_to_string(&rules).unwrap();
        let text = format!("{}\terr\n", text.trim_end_matches('\n'));
        std::fs::write(&rules, text).unwrap();
    }

    /// The script runs with the variable `key` set to `value`.
    fn env(&mut self, key: &str, value: &str) {
        self.env.push((key.to_string(), value.to_string()));
    }

    /// The script finds each command of `bin` before the stand-ins of the stage.
    fn bin_first(&mut self, bin: &Path) {
        let path = format!("{}:{}", bin.display(), path_with(&self.path("bin")));
        self.env("PATH", &path);
    }

    /// A file that the stage reads, under the root.
    fn path(&self, rel: &str) -> PathBuf {
        self.root.path().join(rel)
    }

    /// Run `script` with `args`, and the results in out/. Gives the output and steps.log.
    fn run(&self, script: &str, args: &[&str]) -> (Output, String) {
        let root = self.root.path();
        let env = [
            ("STRATA_BIN", root.join("bin/fake-strata")),
            ("OUT", root.join("out")),
            ("FAKE_OUTPUTS", root.join("outputs.json")),
            ("FAKE_TOFU_LOG", root.join("tofu.log")),
            ("FAKE_STRATA", root.join("strata")),
            ("FAKE_AWS", root.join("aws")),
        ]
        .map(|(k, v)| (k, v.display().to_string()));
        let env: Vec<(&str, &str)> = env
            .iter()
            .map(|(k, v)| (*k, v.as_str()))
            .chain(self.env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .collect();
        // a script that runs no stage writes no steps.log. An empty log means no step, and the
        // `unwrap` below stops the test when the log is gone.
        std::fs::create_dir_all(root.join("out")).unwrap();
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join("out/steps.log"))
            .unwrap();
        let path = match &self.live {
            Some(live) => live.join(script),
            None => live_script(script),
        };
        // a stand-in of strata can give a call to the binary of the tests, as
        // [`FAKE_STRATA_NO_REGISTRY`] does
        let mut command = live_command(&path, args, root, &env);
        let o = give_strata(&mut command, "REAL_STRATA")
            .output_locked()
            .unwrap();
        let steps = std::fs::read_to_string(root.join("out/steps.log")).unwrap();
        // the harness shows the standard output of a test that fails, so its log holds the output
        // of each step that failed
        print!("{}", failed_outputs(&root.join("out"), &steps));
        (o, steps)
    }

    /// Run `script` of the tree of its own of the stage, `tree/examples/live`, with `args`. Gives the
    /// output and steps.log, as [`Stage::run`] does.
    fn run_in_tree(&self, script: &str, args: &[&str]) -> (Output, String) {
        let path = self.path("tree/examples/live").join(script);
        self.run(path.to_str().unwrap(), args)
    }

    /// Each body of `METHOD path` that the script sent, in order. The list is empty when the
    /// script sent none to that route. This holds only after the script sent a request to some
    /// route. The stand-in makes the directory `routes/sent` at its first request.
    fn sent(&self, method: &str, path: &str) -> Vec<serde_json::Value> {
        let routes = self.path("routes");
        assert!(
            routes.join("sent").is_dir(),
            "the script sent no request to any route"
        );
        let all = routes.join(format!("{}.all", Self::sent_key(method, path)));
        let sent = if all.exists() {
            std::fs::read_to_string(all).unwrap()
        } else {
            String::new()
        };
        serde_json::Deserializer::from_str(&sent)
            .into_iter::<serde_json::Value>()
            .map(Result::unwrap)
            .collect()
    }

    /// Each command that OpenTofu ran, one line each.
    fn tofu_calls(&self) -> String {
        std::fs::read_to_string(self.path("tofu.log")).unwrap()
    }
}

/// The output and the errors of each check that failed in `steps`, a `steps.log`. They are the
/// files `<id>.out` and `<id>.err` that `check` of `lib.sh` writes in `out`.
fn failed_outputs(out: &Path, steps: &str) -> String {
    let mut shown = String::new();
    for id in ids_with(steps, &["FAIL"]) {
        for file in [format!("{id}.out"), format!("{id}.err")] {
            let body = std::fs::read_to_string(out.join(&file)).unwrap_or_default();
            shown.push_str(&format!("---- the failed check {id}: {file}\n{body}"));
            if !body.is_empty() && !body.ends_with('\n') {
                shown.push('\n');
            }
        }
    }
    shown
}

#[test]
fn the_log_of_a_test_shows_the_output_and_the_errors_of_each_check_that_failed() {
    let out = tempfile::tempdir().unwrap();
    for (file, body) in [
        ("alert-route.out", "the port-forward ended"),
        ("alert-route.err", "error: lost connection to pod\n"),
        ("alert-edit.out", "the output of a check that passed\n"),
    ] {
        std::fs::write(out.path().join(file), body).unwrap();
    }
    let steps = "== stage 8: the alerts\n\
        FAIL  alert-route                      expected 0, got 1\n\
        PASS  alert-edit                       expected 0, got 0\n\
        FAIL  alert-open                       expected 0, got 1\n";
    assert_eq!(
        failed_outputs(out.path(), steps),
        "---- the failed check alert-route: alert-route.out\n\
         the port-forward ended\n\
         ---- the failed check alert-route: alert-route.err\n\
         error: lost connection to pod\n\
         ---- the failed check alert-open: alert-open.out\n\
         ---- the failed check alert-open: alert-open.err\n"
    );
    assert_eq!(
        failed_outputs(out.path(), "PASS  alert-edit  expected 0, got 0\n"),
        ""
    );
}

/// The words that `check` of `lib.sh` writes at the start of the line of a check in `steps.log`.
const VERDICTS: [&str; 3] = ["PASS", "FAIL", "SEEN"];

/// The verdict and the id of `line` of a `steps.log`, or `None` when it is not the line of a check.
fn verdict_and_id(line: &str) -> Option<(&str, &str)> {
    let mut words = line.split_whitespace();
    let verdict = words.next().filter(|w| VERDICTS.contains(w))?;
    Some((verdict, words.next()?))
}

/// True when `steps` has a line of the check `id` with `verdict`, one of [`VERDICTS`].
fn has_verdict(steps: &str, verdict: &str, id: &str) -> bool {
    ids_with(steps, &[verdict]).any(|i| i == id)
}

/// The id of each check in `steps` with one of `verdicts`, in the order of the lines.
fn ids_with<'a>(steps: &'a str, verdicts: &'a [&str]) -> impl Iterator<Item = &'a str> {
    steps
        .lines()
        .filter_map(verdict_and_id)
        .filter(move |(verdict, _)| verdicts.contains(verdict))
        .map(|(_, id)| id)
}

/// The ids of the checks in `steps`, in the order that they ran.
fn check_ids(steps: &str) -> Vec<&str> {
    ids_with(steps, &VERDICTS).collect()
}

/// The line of `steps` for the check `id`.
fn step_line<'a>(steps: &'a str, id: &str) -> &'a str {
    steps
        .lines()
        .find(|l| verdict_and_id(l).is_some_and(|(_, i)| i == id))
        .unwrap_or_else(|| panic!("no line for {id}:\n{steps}"))
}

/// Each check of `ids` passed.
fn passed(steps: &str, ids: &[&str]) {
    for id in ids {
        assert!(has_verdict(steps, "PASS", id), "{id} passed:\n{steps}");
    }
}

/// Each check of `ids` failed.
fn failed(steps: &str, ids: &[&str]) {
    for id in ids {
        assert!(has_verdict(steps, "FAIL", id), "{id} failed:\n{steps}");
    }
}

/// Each check of `ids` ran and judged nothing: its verdict is the last word of [`VERDICTS`].
fn seen(steps: &str, ids: &[&str]) {
    let [.., verdict] = VERDICTS;
    for id in ids {
        assert!(has_verdict(steps, verdict, id), "{id} seen:\n{steps}");
    }
}

/// No check of `ids` ran.
fn not_run(steps: &str, ids: &[&str]) {
    let ran: std::collections::BTreeSet<&str> = ids_with(steps, &VERDICTS).collect();
    for id in ids {
        assert!(!ran.contains(id), "{id} ran:\n{steps}");
    }
}

#[test]
fn a_verdict_line_matches_its_verdict_and_the_whole_id_of_the_check() {
    let steps = "PASS  a-b      expected 0, got 0\nFAIL  a        expected 0, got 1\n";
    assert!(has_verdict(steps, "PASS", "a-b"));
    assert!(has_verdict(steps, "FAIL", "a"));
    assert!(!has_verdict(steps, "PASS", "a"));
    assert!(!has_verdict(steps, "FAIL", "a-b"));
    assert!(!has_verdict(steps, "FAIL", "a-"));
    // the heading of a stage is not the line of a check, also when its second word is an id
    let steps = "== stage 1: the checks\n\
        PASS  a-b      expected 0, got 0\n\
        SEEN  stage    expected ?, got 2\n";
    assert_eq!(check_ids(steps), ["a-b", "stage"]);
    assert_eq!(
        step_line(steps, "stage"),
        "SEEN  stage    expected ?, got 2"
    );
}

/// The outputs of the live example at its baseline, with cluster A `c-a` named fred.
fn baseline_outputs() -> serde_json::Value {
    serde_json::json!({
        "project_uid": "p-1", "cluster_uid": "c-a", "cluster_b_uid": "",
        "cluster_names": {"a": "fred", "b": "barney"},
        "profile_name": "strata-live-profile", "release_profile_uid": "r-1",
        "addon_profile_uid": "ad-1", "addon_profile_name": "strata-live-addon",
    })
}

/// A stage at the baseline: cluster A is Running, and the baseline checks pass.
fn baseline_stage() -> Stage {
    let stage = Stage::new(baseline_outputs());
    stage.route(
        &cluster_route("c-a"),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"}}"#,
    );
    stage
}

/// Release 0.35.0 removes `--packs` and `--applied` of `strata list` (#862), and the stand-in
/// refuses each one as strata does. The test runs five of the steps of the live scripts that call
/// `--detail`, and each one passes against the stand-in. The steps are `list-packs` of packs.sh,
/// `addon-list` and `addon-list-says` of stage 2 of pending.sh, and `list-applied` and
/// `list-applied-json` of verify.sh. For verify.sh, the stand-in answers `list clusters` only with
/// `--detail`, so a call with no `--detail` fails its step.
#[test]
fn the_list_steps_of_packs_pending_and_verify_call_detail_and_pass_against_the_stand_in() {
    let mut stage = Stage::new(serde_json::json!({
        "csi_pack_name": "csi-aws-ebs", "csi_previous_version": "1.63.0",
        "csi_version": "1.64.0", "profile_name": "strata-live-profile",
    }));
    stage.strata(
        "list profiles --detail --json",
        0,
        r#"{"profiles":[{"name":"strata-live-profile","packs":[{"name":"csi-aws-ebs"}]}]}"#,
    );
    let (_, steps) = stage.run("packs.sh", &[]);
    passed(&steps, &["list-packs"]);

    let mut stage = baseline_stage();
    stage.strata(
        "list clusters --detail",
        0,
        "fred  c-a  Running\n    strata-live-addon@1.0.0  ad-1  add-on  behind: an update waits\n",
    );
    let (_, steps) = stage.run("pending.sh", &["2"]);
    passed(&steps, &["addon-list", "addon-list-says"]);

    let mut outputs = baseline_outputs();
    outputs["next_profile_uid"] = "r-2".into();
    outputs["registries_profile_uid"] = "rg-1".into();
    let mut stage = Stage::new(outputs);
    // cluster A is at the baseline
    let live = stage.copy_live();
    executable(&live.join("baseline.sh"), "#!/usr/bin/env bash\nexit 0\n");
    stage.strata(
        "list clusters --detail",
        0,
        "1 cluster\n  cluster:c-a  fred  Running  aws\n    strata-live-profile@1.0.0  r-1  cluster\n",
    );
    stage.strata(
        "list clusters --detail --json",
        0,
        r#"{"clusters":[{"uid":"c-a","name":"fred","profiles":[{"uid":"r-1","name":"strata-live-profile","version":"1.0.0"}]}]}"#,
    );
    // the first rule that matches gives the answer, so this rule takes each other `list clusters`
    stage.strata_err(
        "list clusters*",
        1,
        "the stand-in answers list clusters only with --detail\n",
    );
    let (_, steps) = stage.run("verify.sh", &[]);
    passed(&steps, &["list-applied", "list-applied-json"]);
}

/// The stand-in of strata refuses `--packs` and `--applied` before it reads its rules, as strata
/// does since release 0.35.0 (#862). It takes the same call with `--detail`.
#[test]
fn the_stand_in_of_strata_refuses_the_old_names_of_list_with_the_exit_code_2_and_takes_detail() {
    let mut stage = Stage::new(serde_json::json!({}));
    // a rule that matches each call, so only the refusal gives the exit code 2
    stage.strata("list*", 0, "the rows\n");
    let call = |args: &[&str]| {
        Command::new(stage.path("bin/fake-strata"))
            .args(args)
            .env("FAKE_STRATA", stage.path("strata"))
            .output_locked()
            .unwrap()
    };
    for args in [
        &["list", "--packs"][..],
        &["list", "clusters", "--applied", "--json"],
    ] {
        let o = call(args);
        let stderr = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains("unexpected argument"), "{args:?}: {stderr}");
        assert!(o.stdout.is_empty(), "{args:?}: no answer of a rule");
    }
    let o = call(&["list", "clusters", "--detail", "--json"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "the rows\n");
}

/// A stage of `packs.sh` whose release profile has an OS pack ref with `annotations`, and whose
/// record of that profile is `record`.
fn packs_os_stage(annotations: &str, record: &str) -> Stage {
    let mut stage = Stage::new(serde_json::json!({
        "csi_pack_name": "csi-aws-ebs", "csi_previous_version": "1.63.0",
        "csi_version": "1.64.0", "release_profile_uid": "r-1", "os_pack_name": "ubuntu-aws",
    }));
    stage.route(
        &profile_route("r-1"),
        &format!(
            r#"{{"spec":{{"published":{{"packs":[{{"name":"ubuntu-aws","layer":"os",
                "packUid":"os-1","annotations":{annotations}}}]}}}}}}"#
        ),
    );
    stage.route(
        &pack_route("os-1"),
        &format!(r#"{{"packValues":[{{"packUid":"os-1","annotations":{annotations}}}]}}"#),
    );
    stage.strata("snapshot r-1 -o release.json", 0, record);
    stage
}

#[test]
fn packs_sh_stage_5_finds_no_annotation_of_the_os_pack_in_a_record_and_each_one_on_the_pack_ref() {
    let annotations = r#"{"osName":"ubuntu","os_version":"24.04"}"#;
    let ids = [
        "os-record",
        "os-annotations",
        "os-profile",
        "os-annotations-ref",
        "os-pack-registry",
        "os-annotations-registry",
    ];
    let stage = packs_os_stage(
        annotations,
        r#"{"packs":[{"layer":"os","name":"ubuntu-aws","packUid":"os-1"}]}"#,
    );
    let (_, steps) = stage.run("packs.sh", &[]);
    passed(&steps, &ids);

    // a record that keeps each annotation, as strata 0.19 wrote it, fails the check
    let stage = packs_os_stage(
        annotations,
        &format!(
            r#"{{"packs":[{{"layer":"os","name":"ubuntu-aws","packUid":"os-1","annotations":{annotations}}}]}}"#
        ),
    );
    let (_, steps) = stage.run("packs.sh", &[]);
    failed(&steps, &["os-annotations"]);
}

#[test]
fn tiers_sh_stage_5_edits_the_subjects_of_a_binding_of_cluster_a_and_puts_the_bindings_back() {
    let mut stage = baseline_stage();
    let rbacs = &cluster_rbacs_route("c-a");
    stage.route(
        rbacs,
        r#"{"items":[{"metadata":{"name":"ops"},"spec":{"bindings":[{"type":"RoleBinding","namespace":"ops",
            "role":{"kind":"Role","name":"edit"},"subjects":[{"type":"Group","name":"ops"}]}]}}]}"#,
    );
    stage.strata(
        "snapshot cluster:c-a -o rbac.json",
        0,
        r#"{"source":{"cluster":{"tiers":{"policy":{"fields":{"rbacs":[{"role":{"kind":"ClusterRole","name":"view"},
            "subjects":[{"name":"barney@example.com","namespace":"","type":"User"}],"type":"ClusterRoleBinding"}]}}}}}}"#,
    );
    stage.strata(
        "compare rbac.json cluster:c-a --json",
        0,
        r#"{"clusterTiers":[{"tier":"policy","same":false,"diff":[
            {"op":"removed","path":"rbacs[0].subjects[name=barney@example.com].name"},
            {"op":"added","path":"rbacs[0].subjects[name=fred@example.com].name"}]}]}"#,
    );
    stage.strata(
        "compare rbac.json cluster:c-a",
        0,
        "  cluster tiers applied unchanged, policy CHANGED\n        + policy.rbacs[0].subjects[name=fred@example.com].name: \"fred@example.com\"\n",
    );
    stage.strata(
        "verify rbac.json",
        0,
        "  cluster tiers applied unchanged, policy CHANGED\nOK: cluster fred\n",
    );

    let (o, steps) = stage.run("tiers.sh", &["5"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "rbac-add",
            "rbac-in-record",
            "rbac-edit",
            "rbac-compare",
            "rbac-compare-policy",
            "rbac-compare-says",
            "rbac-verify",
            "rbac-verify-says",
            "rbac-undo",
            "rbac-after",
        ],
    );
    assert!(!steps.contains("== stage 4"), "stage 5 runs alone: {steps}");
    assert!(
        !steps.contains("== stage 7"),
        "stage 7 writes a pool, so it runs only when asked: {steps}"
    );
    assert!(
        !steps.contains("== stage 6"),
        "stage 6 needs a second key, so it runs only when asked: {steps}"
    );
    assert!(
        !steps.contains("== stage 8"),
        "stage 8 needs a third key, so it runs only when asked: {steps}"
    );

    let ops = serde_json::json!({"spec": {"bindings": [{"type": "RoleBinding", "namespace": "ops",
        "role": {"kind": "Role", "name": "edit"}, "subjects": [{"type": "Group", "name": "ops"}]}]}});
    let view = |s: &str| {
        serde_json::json!({"spec": {"bindings": [{"type": "ClusterRoleBinding",
        "role": {"kind": "ClusterRole", "name": "view"}, "subjects": [{"type": "User", "name": s}]}]}})
    };
    assert_eq!(
        stage.sent("PUT", rbacs),
        vec![
            serde_json::json!({"rbacs": [ops.clone(), view("barney@example.com")]}),
            serde_json::json!({"rbacs": [ops.clone(), view("fred@example.com")]}),
            serde_json::json!({"rbacs": [ops]}),
        ],
        "the PUTs keep the binding of the cluster, add one, edit its subject, and take it away"
    );
    assert!(
        stage.tofu_calls().contains("plan"),
        "stage 5 alone checks the baseline first: {}",
        stage.tofu_calls()
    );
}

#[test]
fn tiers_sh_stage_5_reads_a_404_of_the_bindings_as_a_cluster_with_none() {
    let mut stage = baseline_stage();
    stage.strata(
        "snapshot cluster:c-a -o rbac.json",
        0,
        r#"{"source":{"cluster":{"tiers":{"policy":{"fields":{"rbacs":[{"role":{"kind":"ClusterRole","name":"view"},
            "subjects":[{"name":"barney@example.com","type":"User"}],"type":"ClusterRoleBinding"}]}}}}}}"#,
    );
    let (_, steps) = stage.run("tiers.sh", &["5"]);
    passed(&steps, &["rbac-before", "rbac-after"]);
    // no route answers the PUT here
    failed(&steps, &["rbac-add"]);
}

/// A `strata` for the stages of tiers.sh that read cluster A with another key, given to
/// [`Stage::wrap_strata`]. `snapshot cluster:c-a -o FILE` writes `record`, a JSON object, to FILE.
///
/// The record gets the field `readWith`: `second` for the key `key`, and `first` for another key.
/// So the record names the key and does not hold it. Any other call goes to the answers of the
/// stage.
fn fake_strata_keyed(key: &str, record: &str) -> String {
    format!(
        r#"#!/usr/bin/env bash
case "$*" in
  "snapshot cluster:c-a -o "*)
    with=first; [ "${{PALETTE_API_KEY:-}}" = {key} ] && with=second
    jq -c --arg with "$with" '{{readWith: $with}} + .' <<< '{record}' > "${{@: -1}}"
    exit 0 ;;
esac
exec "$(dirname "$0")/fake-strata-rules" "$@"
"#
    )
}

#[test]
fn tiers_sh_stage_6_reads_the_role_bindings_with_a_second_key_and_records_the_refusal() {
    let mut stage = baseline_stage();
    stage.wrap_strata(&fake_strata_keyed(
        "limited-k",
        r#"{"source":{"cluster":{"tiers":{"policy":{"errors":{"rbacs":"HTTP 500"}}}}}}"#,
    ));
    let rbacs = &cluster_rbacs_route("c-a");
    stage.route(rbacs, r#"{"items":[]}"#);
    // an active user with no role in the project: Palette answers HTTP 500, and not 403
    stage.route_as(
        rbacs,
        "limited-k",
        500,
        &error_body(Denial::Project.as_str(), &project_denied_message("p-1")),
    );
    stage.env("STRATA_LIVE_LIMITED_KEY", "limited-k");

    let (o, steps) = stage.run("tiers.sh", &["6"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "limited-control",
            "limited-read",
            "limited-status",
            "limited-code-says",
            "limited-message",
        ],
    );
    seen(
        &steps,
        &["limited-code", "limited-record", "limited-record-errors"],
    );
    assert_eq!(
        std::fs::read_to_string(stage.path("out/limited-code.out")).unwrap(),
        format!("{}\n", Denial::Project.as_str()),
        "the check records the error code of the body"
    );
    assert!(
        std::fs::read_to_string(stage.path("out/limited-record.json"))
            .unwrap()
            .contains(r#""readWith":"second""#),
        "strata reads the record with the second key"
    );

    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert_eq!(
        calls
            .lines()
            .filter(|l| l.ends_with(rbacs.as_str()))
            .count(),
        2,
        "one read with each key: {calls}"
    );
    assert!(
        !calls.contains("PUT") && !calls.contains("POST") && !calls.contains("PATCH"),
        "the stage writes nothing: {calls}"
    );
    let request = last_request(&stage, Method::Get.as_str(), &cluster_rbacs_route("c-a"));
    assert!(request.contains("ApiKey: (hidden)"), "{request}");
    let printed = format!("{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        !printed.contains("limited-k"),
        "the key is not printed: {printed}"
    );
    for (name, content) in files_under(&stage.path("out")) {
        assert!(!content.contains("limited-k"), "{name} holds the key");
    }
}

#[test]
fn tiers_sh_stage_6_fails_the_status_check_when_palette_answers_403_in_place_of_500() {
    let mut stage = baseline_stage();
    let rbacs = &cluster_rbacs_route("c-a");
    stage.route(rbacs, r#"{"items":[]}"#);
    stage.route_as(
        rbacs,
        "limited-k",
        403,
        &error_body(
            Denial::Route.as_str(),
            &access_denied_message("cluster.get", "project"),
        ),
    );
    stage.env("STRATA_LIVE_LIMITED_KEY", "limited-k");
    let (o, steps) = stage.run("tiers.sh", &["6"]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(
        &steps,
        &["limited-status", "limited-code-says", "limited-message"],
    );
    passed(&steps, &["limited-read"]);
}

#[test]
fn tiers_sh_stage_6_says_could_not_check_and_exits_2_without_the_second_key() {
    let stage = baseline_stage();
    let (o, steps) = stage.run("tiers.sh", &["6"]);
    assert_eq!(o.status.code(), Some(2), "{steps}{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("could not check")
            && text(&o.stderr).contains("STRATA_LIVE_LIMITED_KEY"),
        "{}",
        text(&o.stderr)
    );
    assert!(!steps.contains("limited-"), "no check ran: {steps}");
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap_or_default();
    assert!(
        !calls.contains(&cluster_rbacs_route("c-a")),
        "no request: {calls}"
    );
}

/// The routes of cluster A that tiers.sh stage 8 reads with the third key, by the name of their
/// checks. Each one needs the permission `cluster.get`.
fn narrow_routes() -> [(&'static str, String); 3] {
    [
        ("rbacs", cluster_rbacs_route("c-a")),
        ("namespaces", cluster_namespaces_route("c-a")),
        ("repave", cluster_repave_route("c-a")),
    ]
}

/// A `strata` for tiers.sh stage 8. `strata list` with the third key and its progress notes prints
/// `list.out`, writes `list.err` to standard error, and exits with `list.code`. With another key, or
/// with no notes, it prints nothing. Any other call goes to the answers of the stage.
const FAKE_STRATA_NARROW: &str = r#"#!/usr/bin/env bash
if [ "$*" = list ]; then
  { [ "${PALETTE_API_KEY:-}" = narrow-k ] && [ -z "${STRATA_QUIET+set}" ]; } || exit 0
  cat "$FAKE_STRATA/list.out"
  cat "$FAKE_STRATA/list.err" >&2
  exit "$(cat "$FAKE_STRATA/list.code")"
fi
exec "$(dirname "$0")/fake-strata-rules" "$@"
"#;

/// What `strata list` of tiers.sh stage 8 prints and exits with: `stdout`, `stderr`, and `code`.
fn narrow_list(stage: &Stage, stdout: &str, stderr: &str, code: i32) {
    std::fs::write(stage.path("strata/list.out"), stdout).unwrap();
    std::fs::write(stage.path("strata/list.err"), stderr).unwrap();
    std::fs::write(stage.path("strata/list.code"), code.to_string()).unwrap();
}

/// The listing of the project with the third key: the release profile, and the clusters as not
/// read. The answer of the clusters is the one that the code of Palette shows.
fn narrow_listing() -> String {
    format!(
        "project p-1\n\n1 profile\n  strata-live-profile@1.0.0  r-1  aws\n\n\
         clusters: not read (GET {CLUSTER_LISTING} failed with HTTP 500: {}; \
         no role of the key in the project gives the access of the request)\n",
        clusters_denied()
    )
}

/// A stage of tiers.sh stage 8. Each route of [`narrow_routes`] answers the third key with
/// `status` and the code `code`, with a message that names `cluster.get`. `strata list` with the
/// third key prints [`narrow_listing`] and exits 2.
fn narrow_stage(status: u16, code: &str) -> Stage {
    let mut stage = baseline_stage();
    stage.wrap_strata(FAKE_STRATA_NARROW);
    narrow_list(&stage, &narrow_listing(), "", 2);
    stage.route(&cluster_rbacs_route("c-a"), r#"{"items":[]}"#);
    let refusal = error_body(code, &operation_forbidden_message("cluster.get"));
    for (_, route) in narrow_routes() {
        stage.route_as(&route, "narrow-k", status, &refusal);
    }
    stage.env("STRATA_LIVE_NARROW_KEY", "narrow-k");
    stage
}

/// The checks of `strata list` of tiers.sh stage 8.
const NARROW_LIST_CHECKS: [&str; 4] = [
    "narrow-list",
    "narrow-list-profiles",
    "narrow-list-says",
    "narrow-list-once",
];

#[test]
fn tiers_sh_stage_8_reads_three_routes_with_a_key_without_cluster_get_and_records_each_refusal() {
    // the answer that the code of Palette shows for a role without cluster.get
    let stage = narrow_stage(500, OPERATION_FORBIDDEN_CODE);
    let (o, steps) = stage.run("tiers.sh", &["8"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(&steps, &["narrow-control"]);
    // strata lists the profiles that the role reads, and names the clusters, with no retry
    passed(&steps, &NARROW_LIST_CHECKS);
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    for (name, route) in narrow_routes() {
        passed(
            &steps,
            &[&format!("narrow-{name}"), &format!("narrow-{name}-says")],
        );
        let code = format!("narrow-{name}-code");
        seen(&steps, &[&code]);
        assert_eq!(
            std::fs::read_to_string(stage.path(&format!("out/{code}.out"))).unwrap(),
            format!("{OPERATION_FORBIDDEN_CODE}\n"),
            "the check records the error code of the body"
        );
        let answer =
            std::fs::read_to_string(stage.path(&format!("out/narrow-{name}.out"))).unwrap();
        assert_eq!(answer.lines().next(), Some("HTTP 500"), "{answer}");
        let reads = calls
            .lines()
            .filter(|l| l.ends_with(route.as_str()))
            .count();
        // the control reads the role bindings with the key of the example
        let want = if name == "rbacs" { 2 } else { 1 };
        assert_eq!(reads, want, "{route}: {calls}");
    }
    assert!(
        !calls.contains("PUT") && !calls.contains("POST") && !calls.contains("PATCH"),
        "the stage writes nothing: {calls}"
    );
    assert!(!steps.contains("== stage 6"), "stage 8 runs alone: {steps}");
    assert!(!steps.contains("== stage 7"), "stage 8 runs alone: {steps}");
    let printed = format!("{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        !printed.contains("narrow-k"),
        "the key is not printed: {printed}"
    );
    for (name, content) in files_under(&stage.path("out")) {
        assert!(!content.contains("narrow-k"), "{name} holds the key");
    }
}

#[test]
fn tiers_sh_stage_8_fails_each_judged_check_when_palette_answers_403_with_access_denied() {
    // the answer that the stand-in gave before #665
    let (o, steps) = narrow_stage(403, Denial::Route.as_str()).run("tiers.sh", &["8"]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    for (name, _) in narrow_routes() {
        passed(&steps, &[&format!("narrow-{name}")]);
        failed(&steps, &[&format!("narrow-{name}-says")]);
    }
}

#[test]
fn tiers_sh_stage_8_fails_the_checks_of_list_when_strata_retries_and_prints_no_profile() {
    // the strata of before #620: it sends the read again, and one refused kind loses each kind
    let stage = narrow_stage(500, OPERATION_FORBIDDEN_CODE);
    let error = format!(
        "strata: GET {CLUSTER_LISTING} failed with HTTP 500: {{\"code\":\"{}\"}}; retry 1 of 3 in 1s\n",
        Denial::Project.as_str()
    );
    narrow_list(&stage, "", &error, 2);
    let (o, steps) = stage.run("tiers.sh", &["8"]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    passed(&steps, &["narrow-list"]);
    failed(
        &steps,
        &[
            "narrow-list-profiles",
            "narrow-list-says",
            "narrow-list-once",
        ],
    );
}

/// The key that tiers.sh stage 9 makes: no tenant has it.
fn unknown_key() -> String {
    format!("strata-unknown-key-{}", "0".repeat(381))
}

/// A stage of tiers.sh stage 9. The project listing gives an error status for each key. strata
/// prints `stderr` and exits 2 for `list projects`, as text and as JSON.
fn unknown_key_stage(stderr: &str) -> Stage {
    let mut stage = baseline_stage();
    let body = error_body(
        "ResourceNotFound",
        &format!("API Key '{}' is not found", unknown_key()),
    );
    // a file of the stand-in has no room for the key in its name, so each key gets the answer
    let route = Stage::route_key(PROJECT_LISTING);
    std::fs::write(stage.path(&format!("routes/{route}")), body).unwrap();
    std::fs::write(stage.path(&format!("routes/{route}.keyed.status")), "401").unwrap();
    stage.strata_err("list projects", 2, stderr);
    stage.strata_err("list projects --json", 2, stderr);
    stage
}

#[test]
fn tiers_sh_stage_9_reads_with_a_key_that_no_tenant_has_and_finds_no_copy_of_it_in_strata() {
    let masked = format!(
        "strata: GET {PROJECT_LISTING} failed with HTTP 401: {{\"code\":\"ResourceNotFound\",\
         \"message\":\"API Key '********' is not found\"}}\n"
    );
    let stage = unknown_key_stage(&masked);
    let (o, steps) = stage.run("tiers.sh", &["9"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(
        &steps,
        &["unknown-key-read", "unknown-key-list", "unknown-key-masked"],
    );
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        !calls.contains("PUT") && !calls.contains("POST") && !calls.contains("PATCH"),
        "the stage writes nothing: {calls}"
    );
    for stage_name in ["== stage 6", "== stage 7", "== stage 8"] {
        assert!(!steps.contains(stage_name), "stage 9 runs alone: {steps}");
    }
}

#[test]
fn tiers_sh_stage_9_fails_the_check_of_the_mask_when_strata_prints_the_key() {
    let printed = format!(
        "strata: GET {PROJECT_LISTING} failed with HTTP 401: {}\n",
        unknown_key()
    );
    let (o, steps) = unknown_key_stage(&printed).run("tiers.sh", &["9"]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    passed(&steps, &["unknown-key-read", "unknown-key-list"]);
    failed(&steps, &["unknown-key-masked"]);
}

#[test]
fn tiers_sh_stage_8_says_could_not_check_and_exits_2_without_the_third_key() {
    let stage = baseline_stage();
    let (o, steps) = stage.run("tiers.sh", &["8"]);
    assert_eq!(o.status.code(), Some(2), "{steps}{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("could not check")
            && text(&o.stderr).contains("STRATA_LIVE_NARROW_KEY"),
        "{}",
        text(&o.stderr)
    );
    assert!(!steps.contains("narrow-"), "no check ran: {steps}");
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap_or_default();
    for (_, route) in narrow_routes() {
        assert!(!calls.contains(&route), "no request: {calls}");
    }
}

/// A stage of tiers.sh stage 10. The role bindings of cluster A answer `first` to the key of the
/// example, and `second` to the second key. Each record names a binding of the system, and compare
/// of the two records names the policy tier as the same.
fn second_key_stage(first: &serde_json::Value, second: &serde_json::Value) -> Stage {
    let record = r#"{"source":{"cluster":{"tiers":{"policy":{"systemRbacs":[{"type":"x"}]}}}}}"#;
    keyed_stage(first, second, record, true)
}

/// The stage of [`second_key_stage`], where the fake `strata` writes `record` with each key.
/// `compare` of the two records gives the policy tier as the same when `same` is true.
fn keyed_stage(
    first: &serde_json::Value,
    second: &serde_json::Value,
    record: &str,
    same: bool,
) -> Stage {
    let mut stage = baseline_stage();
    stage.wrap_strata(&fake_strata_keyed("second-k", record));
    let rbacs = &cluster_rbacs_route("c-a");
    stage.route(rbacs, &first.to_string());
    stage.route_as(rbacs, "second-k", 200, &second.to_string());
    let compare = serde_json::json!({"clusterTiers": [{"tier": "policy", "same": same}]});
    stage.strata(
        "compare first-key.json second-key.json --json",
        0,
        &compare.to_string(),
    );
    stage.env("STRATA_LIVE_SECOND_KEY", "second-k");
    stage
}

/// The checks of tiers.sh stage 10 that judge the answers of Palette to the two keys.
const SECOND_KEY_CHECKS: [&str; 4] = [
    "second-system",
    "second-own-subject",
    "second-system-differs",
    "second-others-same",
];

#[test]
fn tiers_sh_stage_10_reads_a_role_binding_of_the_system_with_the_keys_of_two_users() {
    // the answer that the code of Palette shows: each user reads only its own subject
    let fred = rbacs_answer(system_rbacs(), "fred@example.com");
    let wilma = rbacs_answer(system_rbacs(), "wilma@example.com");
    let stage = second_key_stage(&fred, &wilma);
    let (o, steps) = stage.run("tiers.sh", &["10"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "second-first",
            "second-read",
            "second-status",
            "second-record-first",
            "second-record-second",
            "second-policy-same",
            "second-system-recorded",
        ],
    );
    passed(&steps, &SECOND_KEY_CHECKS);
    seen(
        &steps,
        &[
            "second-system-first",
            "second-system-second",
            "second-compare",
            "second-policy",
        ],
    );
    let out = |name: &str| std::fs::read_to_string(stage.path(&format!("out/{name}"))).unwrap();
    assert_eq!(
        out("second-system-first.out"),
        "[{\"role\":\"cluster-admin\",\"subjects\":[\"fred@example.com\"]}]\n"
    );
    assert_eq!(
        out("second-system-second.out"),
        "[{\"role\":\"view\",\"subjects\":[\"wilma@example.com\"]}]\n"
    );
    assert_eq!(out("second-policy.out"), "same\n");
    assert!(out("first-key.json").contains(r#""readWith":"first""#));
    assert!(
        out("second-key.json").contains(r#""readWith":"second""#),
        "strata reads the second record with the second key"
    );

    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    let rbacs = cluster_rbacs_route("c-a");
    assert_eq!(
        calls
            .lines()
            .filter(|l| l.ends_with(rbacs.as_str()))
            .count(),
        2,
        "one read with each key: {calls}"
    );
    assert!(
        !calls.contains("PUT") && !calls.contains("POST") && !calls.contains("PATCH"),
        "the stage writes nothing: {calls}"
    );
    for stage_name in ["== stage 6", "== stage 8", "== stage 9"] {
        assert!(!steps.contains(stage_name), "stage 10 runs alone: {steps}");
    }
    let printed = format!("{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        !printed.contains("second-k"),
        "the key is not printed: {printed}"
    );
    for (name, content) in files_under(&stage.path("out")) {
        assert!(!content.contains("second-k"), "{name} holds the key");
    }
}

#[test]
fn tiers_sh_stage_10_fails_the_checks_of_the_system_binding_when_both_keys_read_each_subject() {
    // an answer with each subject of the binding of the system, the same to both keys
    let all = system_rbacs();
    let (o, steps) = second_key_stage(&all, &all).run("tiers.sh", &["10"]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    passed(&steps, &["second-system", "second-others-same"]);
    failed(&steps, &["second-own-subject", "second-system-differs"]);

    // a cluster with no binding of the system
    let mut none = system_rbacs();
    none["items"].as_array_mut().unwrap().remove(0);
    let (o, steps) = second_key_stage(&none, &none).run("tiers.sh", &["10"]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["second-system", "second-system-differs"]);
}

#[test]
fn tiers_sh_stage_10_fails_the_checks_of_the_records_when_the_policy_tier_holds_the_bindings_of_the_system()
 {
    // a strata that keeps the bindings of the system in the fields, as 0.33.0 does. The policy
    // tier differs between the keys, and no record names them in systemRbacs
    let fred = rbacs_answer(system_rbacs(), "fred@example.com");
    let wilma = rbacs_answer(system_rbacs(), "wilma@example.com");
    let record = r#"{"source":{"cluster":{"tiers":{"policy":{"fields":{"rbacs":[]}}}}}}"#;
    let (o, steps) = keyed_stage(&fred, &wilma, record, false).run("tiers.sh", &["10"]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    passed(&steps, &SECOND_KEY_CHECKS);
    failed(&steps, &["second-policy-same", "second-system-recorded"]);
}

#[test]
fn tiers_sh_stage_10_says_could_not_check_and_exits_2_without_the_second_key() {
    let stage = baseline_stage();
    let (o, steps) = stage.run("tiers.sh", &["10"]);
    assert_eq!(o.status.code(), Some(2), "{steps}{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("could not check")
            && text(&o.stderr).contains("STRATA_LIVE_SECOND_KEY"),
        "{}",
        text(&o.stderr)
    );
    assert!(!steps.contains("second-"), "no check ran: {steps}");
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap_or_default();
    assert!(
        !calls.contains(&cluster_rbacs_route("c-a")),
        "no request: {calls}"
    );
}

/// A `strata` for tiers.sh stage 7. strata-preflight writes the create body of cluster A into the
/// directory of `--out` and exits 1, as it does when a rule fails. Any other call goes to the
/// answers of the stage.
const FAKE_STRATA_POOL: &str = r#"#!/usr/bin/env bash
if [ "$1" = preflight ]; then
  echo "$*" >> "$FAKE_STRATA/calls"
  dir=""; prev=""
  for a in "$@"; do [ "$prev" = --out ] && dir=$a; prev=$a; done
  mkdir -p "$dir" && cp "$FAKE_STRATA/entity.json" "$dir/entity.json"
  exit 1
fi
exec "$(dirname "$0")/fake-strata-rules" "$@"
"#;

/// The text that tiers.sh stage 7 sets as both overrides of the worker pool.
const POOL_OVERRIDE: &str = "# strata tiers.sh stage 7: this text sets no value\n";

/// The worker pool of cluster A as the create body holds it, and as strata-preflight writes it.
fn pool_entity() -> serde_json::Value {
    serde_json::json!({
        "cloudConfig": {"instanceType": "t3.xlarge", "azs": ["us-east-2a"]},
        "poolConfig": {"name": "worker-pool", "size": 2, "minSize": 2, "maxSize": 2,
            "isControlPlane": false, "labels": ["worker"]}})
}

/// The pool `worker-pool` of the cloud config `cc-1` of [`pool_stage`].
fn worker_pool_route() -> String {
    machine_pool_route(Cloud::Aws.as_str(), "cc-1", "worker-pool")
}

/// A stage of tiers.sh stage 7. Cluster A has the cloud config `cc-1`, whose worker pool takes
/// the `poolConfig` of each PUT when `takes` is true, and ignores the PUT otherwise.
fn pool_stage(takes: bool) -> Stage {
    let mut stage = baseline_stage();
    stage.wrap_strata(FAKE_STRATA_POOL);
    stage.route(
        &cluster_route("c-a"),
        r#"{"metadata":{"name":"fred"},"spec":{"cloudType":"aws","cloudConfigRef":{"kind":"aws","uid":"cc-1"}},
            "status":{"state":"Running"}}"#,
    );
    stage.route(&worker_pool_route(), "{}");
    let routes = stage.path("routes");
    std::fs::write(
        routes.join("base"),
        r#"{"spec":{"clusterConfig":{"region":"us-east-2"},"machinePoolConfig":[
            {"name":"cp-pool","isControlPlane":true,"size":1},
            {"name":"worker-pool","isControlPlane":false,"size":2,"instanceType":"t3.xlarge"}]}}"#,
    )
    .unwrap();
    let applied = if takes {
        r#"jq --slurpfile e "$sent" '(.spec.machinePoolConfig[] | select(.name == "worker-pool")) |= (. + $e[0].poolConfig)' "$FAKE_ROUTES/base""#
    } else {
        r#"cat "$FAKE_ROUTES/base""#
    };
    let put = Stage::sent_key("PUT", &worker_pool_route());
    executable(
        &routes.join(format!(
            "{}.sh",
            Stage::route_key(&cloud_config_route(Cloud::Aws.as_str(), "cc-1"))
        )),
        &format!(
            r#"#!/usr/bin/env bash
sent="$FAKE_ROUTES/{put}"
if [ -f "$sent" ]; then {applied}; else cat "$FAKE_ROUTES/base"; fi
"#
        ),
    );
    std::fs::write(
        stage.path("strata/entity.json"),
        serde_json::json!({"spec": {"machinepoolconfig": [
            {"cloudConfig": {"instanceType": "t3.xlarge"}, "poolConfig": {"name": "cp-pool", "size": 1}},
            pool_entity()]}})
        .to_string(),
    )
    .unwrap();
    let record = |worker: serde_json::Value| {
        serde_json::json!({"source": {"cluster": {"tiers": {"shape": {"fields": {
            "cloudType": "aws", "cloud": {"region": "us-east-2"},
            "pools": [{"name": "cp-pool", "size": 1}, worker]}}}}}})
        .to_string()
    };
    stage.strata(
        "snapshot cluster:c-a --shape -o pool-before.json",
        0,
        &record(serde_json::json!({"name": "worker-pool", "size": 2})),
    );
    stage.strata(
        "snapshot cluster:c-a --shape -o pool-after.json",
        0,
        &record(serde_json::json!({"name": "worker-pool", "size": 2,
            "overrideClusterAPIConfig": POOL_OVERRIDE,
            "overrideHealthCheckConfiguration": POOL_OVERRIDE})),
    );
    let added = |field: &str| serde_json::json!({"op": "added", "path": format!("pools[name=worker-pool].{field}")});
    stage.strata(
        "compare pool-before.json pool-after.json --json",
        0,
        &serde_json::json!({"clusterTiers": [{"tier": "shape", "same": false, "diff": [
            added("overrideClusterAPIConfig"), added("overrideHealthCheckConfiguration")]}]})
        .to_string(),
    );
    stage.strata(
        "compare pool-before.json pool-after.json",
        0,
        "  cluster tiers applied unchanged, shape CHANGED\n        + shape.pools[name=worker-pool].overrideHealthCheckConfiguration: \"#\"\n",
    );
    stage.strata(
        "verify pool-before.json",
        0,
        "  cluster tiers applied unchanged, shape CHANGED\nOK: cluster fred\n",
    );
    stage.strata(
        "compare pool-before.json cluster:c-a",
        0,
        "  cluster tiers unchanged\nOK: IDENTICAL\n",
    );
    stage
}

#[test]
fn tiers_sh_stage_7_sets_both_overrides_on_the_worker_pool_records_them_and_puts_the_pool_back() {
    let stage = pool_stage(true);
    let (o, steps) = stage.run("tiers.sh", &["7"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "pool-before-none",
            "pool-entity",
            "pool-body",
            "pool-set",
            "pool-in-cloud-config",
            "pool-in-record",
            "pool-compare",
            "pool-compare-shape",
            "pool-compare-says",
            "pool-verify",
            "pool-verify-says",
            "pool-undo",
            "pool-undone",
            "pool-restored",
            "pool-restored-says",
        ],
    );
    seen(&steps, &["pool-world", "pool-cluster-level"]);
    assert!(!steps.contains("== stage 6"), "stage 7 runs alone: {steps}");

    let mut set = pool_entity();
    set["poolConfig"]["overrideClusterAPIConfig"] = POOL_OVERRIDE.into();
    set["poolConfig"]["overrideHealthCheckConfiguration"] = POOL_OVERRIDE.into();
    assert_eq!(
        stage.sent("PUT", &worker_pool_route()),
        vec![set, pool_entity()],
        "the PUTs set both overrides in poolConfig and then send the pool as it was"
    );
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    assert!(
        calls.contains("preflight cluster:c-a --tier static"),
        "the entity comes from the static tier, with no probe: {calls}"
    );
    let pool_cloud_config = std::fs::read_to_string(stage.path("out/pool-read.out")).unwrap();
    assert!(
        pool_cloud_config.contains("overrideHealthCheckConfiguration"),
        "{pool_cloud_config}"
    );
}

#[test]
fn tiers_sh_stage_7_fails_the_checks_of_the_override_when_palette_drops_it() {
    let stage = pool_stage(false);
    let (o, steps) = stage.run("tiers.sh", &["7"]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["pool-in-cloud-config"]);
    // the record is a canned answer here, so only the check of the cloud config sees the drop
    passed(&steps, &["pool-set", "pool-undone"]);
}

/// Issue #892. Stage 1 asks `consumers` of the app profile, which lists the app deployments of its
/// project. The checks fail when strata could not list them.
#[test]
fn app_profile_sh_stage_1_checks_that_consumers_lists_the_app_deployments_of_the_project() {
    for (code, unread) in [
        (0, ""),
        (2, r#","unread":[{"uid":"p-1","name":"lab","denied":true}]"#),
    ] {
        let mut stage = Stage::new(serde_json::json!({"project_uid": "p-1"}));
        stage.strata(
            "consumers appprofile:strata-live-app@1.0.0 --json",
            code,
            &format!(
                r#"{{"profile":{{"uid":"ap-1","type":"app","scope":"project","projectUid":"p-1",
                    "projectName":"lab"}},"count":0,"projectsRead":{{"read":1{unread}}}}}"#
            ),
        );
        let (_, steps) = stage.run("app-profile.sh", &["1"]);
        let checks = ["consumers-project", "consumers-scope"];
        if code == 0 {
            passed(&steps, &checks);
        } else {
            failed(&steps, &checks);
        }
    }
}

#[test]
fn app_profile_sh_stage_3_makes_two_app_profiles_whose_tiers_differ_in_the_install_order() {
    let mut stage = Stage::new(serde_json::json!({"project_uid": "p-1"}));
    // each create gives the next uid: ap-1, then ap-2
    executable(
        &stage.answer_file(APP_PROFILES, ".sh"),
        "#!/usr/bin/env bash\nn=$(( $(cat \"$FAKE_ROUTES/n\" 2> /dev/null || echo 0) + 1 ))\necho $n > \"$FAKE_ROUTES/n\"\necho \"{\\\"uid\\\":\\\"ap-$n\\\"}\"\n",
    );
    stage.route(
        &app_tiers_route("ap-1"),
        r#"{"spec":{"appTiers":[
            {"metadata":{"name":"tier1","uid":"t-1"},"spec":{"type":"manifest","version":"1.0.0","installOrder":2}},
            {"metadata":{"name":"tier2","uid":"t-2"},"spec":{"type":"manifest","version":"1.0.0","installOrder":5}}]}}"#,
    );
    stage.route(&app_tier_route("ap-1", "t-1"), "{}");
    stage.route(&app_profile_route("ap-1"), "{}");
    stage.route(&app_profile_route("ap-2"), "{}");
    stage.strata(
        "snapshot appprofile:ap-1 -o order-a.json",
        0,
        r#"{"packs":[{"key":"app/tier1","params":{"installOrder":2}},{"key":"app/tier2","params":{"installOrder":5}}]}"#,
    );
    stage.strata(
        "snapshot appprofile:ap-2 -o order-b.json",
        0,
        r#"{"packs":[{"key":"app/tier2","params":{"installOrder":2}},{"key":"app/tier1","params":{"installOrder":5}}]}"#,
    );
    stage.strata(
        "compare order-a.json order-b.json",
        1,
        "~ [app  ] tier1                      1.0.0              AUTHORED\n      ~ param installOrder: 2 -> 5\n",
    );

    let (_, steps) = stage.run("app-profile.sh", &["3"]);
    passed(
        &steps,
        &[
            "order-a-create",
            "order-b-create",
            "order-a-tiers",
            "order-a-record",
            "order-a-params",
            "order-b-record",
            "order-b-params",
            "order-compare",
            "order-compare-says",
            "order-update",
            "order-update-verify",
            "order-a-delete",
            "order-b-delete",
        ],
    );
    let creates: Vec<_> = stage
        .sent(Method::Post.as_str(), APP_PROFILES)
        .iter()
        .map(|b| {
            b["spec"]["template"]["appTiers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| (t["name"].clone(), t["installOrder"].clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        creates,
        [
            [("tier1".into(), 2.into()), ("tier2".into(), 5.into())],
            [("tier1".into(), 5.into()), ("tier2".into(), 2.into())],
        ],
        "the same two tiers, with the orders in the other order"
    );
    let bodies = stage.sent(Method::Post.as_str(), APP_PROFILES);
    assert_eq!(
        bodies[0]["spec"]["template"]["appTiers"],
        bodies[1]["spec"]["template"]["appTiers"]
            .as_array()
            .unwrap()
            .iter()
            .zip([2, 5])
            .map(|(t, o)| {
                let mut t = t.clone();
                t["installOrder"] = o.into();
                t
            })
            .collect::<serde_json::Value>(),
        "the tiers differ in the install order alone"
    );
}

/// A stage 1 of `cluster-group.sh`: the group `g-1` with the virtual cluster `m-1`, named
/// `fred-member`, whose record strata gives.
fn cluster_group_stage_1() -> Stage {
    let mut outputs = baseline_outputs();
    outputs["cluster_group_uid"] = "g-1".into();
    outputs["cluster_group_name"] = "fred-group".into();
    outputs["member_cluster_uid"] = "m-1".into();
    let mut stage = Stage::new(outputs);
    stage.route(
        &cluster_route("c-a"),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"}}"#,
    );
    stage.strata(
        "snapshot cluster:m-1 -o member.json",
        0,
        r#"{"source":{"cluster":{"uid":"m-1","name":"fred-member"}}}"#,
    );
    stage
}

#[test]
fn cluster_group_sh_stage_1_lists_the_virtual_cluster_and_resolves_its_name() {
    let mut stage = cluster_group_stage_1();
    stage.strata(
        "list clusters --json",
        0,
        r#"{"includesVirtual":true,"clusters":[{"name":"fred","uid":"c-a"},
            {"name":"fred-member","uid":"m-1","state":"Running","cloudType":"nested",
             "virtual":{"clusterGroup":{"uid":"g-1","name":"fred-group"}}}]}"#,
    );
    stage.strata(
        "snapshot cluster:fred-member",
        0,
        r#"{"source":{"cluster":{"uid":"m-1","name":"fred-member"}}}"#,
    );
    let (_, steps) = stage.run("cluster-group.sh", &["1"]);
    passed(
        &steps,
        &["member-listed", "member-listed-group", "member-by-name"],
    );
    let calls = lines_of(&stage.path("strata/calls"));
    assert!(
        calls.iter().any(|l| l == "snapshot cluster:fred-member"),
        "the name of the member, from its record: {calls:?}"
    );

    // a list that omits the virtual cluster, as before #116, fails the check
    let mut stage = cluster_group_stage_1();
    stage.strata(
        "list clusters --json",
        0,
        r#"{"includesVirtual":false,"clusters":[{"name":"fred","uid":"c-a"}]}"#,
    );
    let (_, steps) = stage.run("cluster-group.sh", &["1"]);
    passed(&steps, &["member-listed"]);
    // the check sees a list with no virtual cluster
    failed(&steps, &["member-listed-group"]);
}

#[test]
fn cluster_group_sh_stage_3_changes_the_cpu_limit_of_the_group_and_puts_it_back() {
    let mut outputs = baseline_outputs();
    outputs["cluster_group_uid"] = "g-1".into();
    outputs["member_cluster_uid"] = "m-1".into();
    let mut stage = Stage::new(outputs);
    stage.strata(
        "snapshot clustergroup:g-1 -o limit.json",
        0,
        r#"{"source":{"cluster":{"tiers":{"policy":{"fields":{"limitConfig":{"cpu":6,"cpuMilliCore":6000}}}}}}}"#,
    );
    stage.strata(
        "verify limit.json",
        0,
        "  cluster tiers policy CHANGED, labels unchanged\n",
    );
    stage.strata(
        "compare limit.json clustergroup:g-1 --json",
        0,
        r#"{"clusterTiers":[{"tier":"policy","same":false,"diff":[
            {"op":"changed","path":"limitConfig.cpu"},{"op":"changed","path":"limitConfig.cpuMilliCore"}]}]}"#,
    );
    stage.strata(
        "compare limit.json clustergroup:g-1",
        0,
        "        ~ policy.limitConfig.cpuMilliCore: 6000 -> 4000\n",
    );

    let (_, steps) = stage.run("cluster-group.sh", &["3"]);
    passed(
        &steps,
        &[
            "limit-record",
            "limit-before",
            "limit-verify",
            "limit-verify-says",
            "limit-compare",
            "limit-compare-says",
            "limit-compare-tier",
        ],
    );
    // the stand-in still gives a changed tier after the undo, and the check sees it
    failed(&steps, &["limit-undone"]);
    let applies: Vec<String> = stage
        .tofu_calls()
        .lines()
        .filter(|l| l.contains("apply"))
        .map(String::from)
        .collect();
    assert!(
        applies[0].contains("-var cluster_group=true -var group_cpu_millicore=4000"),
        "{applies:?}"
    );
    assert!(
        applies[1].contains("-var cluster_group=true") && !applies[1].contains("group_cpu"),
        "the second apply gives the default limit again: {applies:?}"
    );
}

/// An `oras` that logs its arguments to `$FAKE_AWS/oras.log`, and prints a digest for a push.
const FAKE_ORAS: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_AWS/oras.log"
[ "$1" = push ] && echo "Digest: sha256:$(printf '%s' "$*" | sha256sum | cut -c1-64)"
exit 0
"#;

/// A stage of `registry.sh`: the outputs of the example's own registry and pack, and `more`. Each
/// sync ends at once. The wait for the clear of the flag ends at once. The profile that pins the
/// pack under a floating tag moves at once.
fn registry_stage(more: serde_json::Value) -> Stage {
    let outputs = serde_json::json!({
        "project_uid": "p-1", "cluster_uid": "c-a", "region": "us-east-2",
        "aws_profile": "spectro-admin", "owned_registry_uid": "reg-1",
        "owned_registry_name": "strata-live-registry", "owned_registry_host": "host.example",
        "owned_repository": "host.example/strata/strata-live-pack",
        "owned_pack_name": "strata-live-pack", "owned_profile_uid": "own-1",
    });
    let mut stage = Stage::new(merged(outputs, more));
    fake_bin(stage.root.path(), &[("aws", FAKE_AWS), ("oras", FAKE_ORAS)]);
    std::fs::write(stage.path("aws/list-images"), "[]\n").unwrap();
    // the profile route of the stand-in keeps the flag, so the wait for the clear ends at once
    stage.env("INVALID_MINUTES", "0");
    // each read of the sync status gives a new run time, so each sync ends at once
    stage.route(&ecr_sync_route(), "{}");
    let status = registry_sync_status_route(&oci_registry_route("reg-1", "ecr"));
    executable(
        &stage.path(&format!("routes/{}.sh", Stage::route_key(&status))),
        "#!/usr/bin/env bash\necho \"{\\\"status\\\":\\\"Completed\\\",\\\"lastRunTime\\\":\\\"$(date +%s%N)\\\"}\"\n",
    );
    stage.route(
        &profile_route("own-1"),
        r#"{"spec":{"published":{"packs":[{"name":"strata-live-pack","tag":"1.0.9",
            "isInvalid":true,"inValidReason":"strata-live-pack 1.0.9 tag is deleted"}]}}}"#,
    );
    stage.strata("verify profile-1.json*", 1, "DRIFT\n");
    stage
}

#[test]
fn registry_sh_step_3b_deletes_the_tag_that_the_profile_pins_and_pushes_it_again() {
    let mut stage = registry_stage(serde_json::json!({}));
    stage.strata(
        "snapshot own-1 -o deleted-before.json",
        0,
        r#"{"root":"aaa","packs":[{"key":"addon/strata-live-pack"}]}"#,
    );
    stage.strata(
        "snapshot own-1 -o deleted-now.json",
        0,
        r#"{"root":"aaa","packs":[{"key":"addon/strata-live-pack","invalid":true,
            "invalidReason":"strata-live-pack 1.0.9 tag is deleted"}]}"#,
    );
    stage.strata(
        "verify deleted-before.json",
        0,
        "INVALID: Palette marks pack addon/strata-live-pack invalid now (strata-live-pack 1.0.9 tag is deleted)\n",
    );

    let (o, steps) = stage.run("registry.sh", &[]);
    // the stand-ins give no OCI Helm registry, so the script stops at step 5
    assert_eq!(o.status.code(), Some(2), "{steps}{}", text(&o.stderr));
    assert!(steps.contains("== 3b."), "{steps}");
    passed(
        &steps,
        &[
            "push-del",
            "sync-del-1",
            "del-record",
            "del-tag",
            "sync-del-2",
            "del-doc",
            "del-record-now",
            "del-record-flag",
            "del-record-root",
            "del-verify-says",
            "push-del-again",
            "sync-del-3",
            "del-doc-after",
            "del-tag-end",
            "sync-del-4",
        ],
    );
    seen(
        &steps,
        &["del-flag", "del-doc-fields", "del-verify", "del-cleared"],
    );
    let fields = std::fs::read_to_string(stage.path("out/del-doc-fields.out")).unwrap();
    assert!(
        fields.contains(r#""isInvalid":true"#) && fields.contains("tag is deleted"),
        "{fields}"
    );

    let aws = lines_of(&stage.path("aws/calls.log"));
    let deletes: Vec<&String> = aws
        .iter()
        .filter(|l| l.contains("batch-delete-image"))
        .collect();
    assert_eq!(
        deletes.len(),
        2,
        "the delete, then the delete at the end: {aws:?}"
    );
    assert!(
        deletes
            .iter()
            .all(|l| l
                .contains("--repository-name strata/strata-live-pack --image-ids imageTag=1.0.9")),
        "{aws:?}"
    );
    let oras = std::fs::read_to_string(stage.path("aws/oras.log")).unwrap();
    assert_eq!(
        oras.matches("push host.example/strata/strata-live-pack:1.0.9 ")
            .count(),
        2,
        "the push, then the push again: {oras}"
    );
    let tofu = stage.tofu_calls();
    let pins: Vec<&str> = tofu
        .lines()
        .filter(|l| l.contains("owned_pack_profile=true"))
        .collect();
    assert!(
        pins.iter().any(|l| l.contains(
            "-var owned_pack_profile=true -var owned_pack_version=1.0.9 -var owned_pack_tag=1.0.9"
        )),
        "{tofu}"
    );
    let back = pins
        .iter()
        .rposition(|l| !l.contains("owned_pack_version"))
        .unwrap();
    let pin = pins
        .iter()
        .position(|l| l.contains("owned_pack_version=1.0.9"))
        .unwrap();
    assert!(
        back > pin,
        "the profile goes back to 1.0.0 after the step: {tofu}"
    );
}

#[test]
fn registry_sh_step_4b_pins_a_profile_with_values_of_its_own_under_the_floating_tag_and_runs_behind()
 {
    let mut stage = registry_stage(serde_json::json!({}));
    stage.route(PROFILES, r#"{"uid":"fm-1"}"#);
    stage.route(&publish_route("fm-1"), "{}");
    let pack = PackFixture::new(
        "strata-live-pack",
        "addon",
        "1.0.1",
        "pk-101",
        "reg-1",
        "",
        "",
    );
    stage.route(
        PACKS,
        &pack_listing_answer(serde_json::json!([pack.summary(&[])])).to_string(),
    );
    stage.strata(
        "packs strata-live-pack --json",
        0,
        r#"{"registries":[{"registry":"strata-live-registry","versions":[
            {"version":"1.0.1","tags":["1.0.1","1.0.x","1.x"]},{"version":"1.0.0","tags":["1.0.0"]}]}]}"#,
    );
    stage.strata("verify profile-3.json*", 1, "DRIFT\n");
    stage.strata(
        "behind floating-mod-1.json --no-impact --json",
        1,
        r#"{"pins":[{"version":"1.0.1","tag":"1.0.x","floating":true,"resolved":"1.0.2",
            "newer":[{"version":"1.0.2"}],"behind":true}]}"#,
    );

    let (_, steps) = stage.run("registry.sh", &[]);
    assert!(steps.contains("== 4b. the floating tag 1.0.x"), "{steps}");
    passed(
        &steps,
        &[
            "pin-floating-modified",
            "floating-mod",
            "floating-mod-keeps",
            "floating-mod-behind",
            "floating-mod-behind-names",
            "delete-floating-modified",
        ],
    );
    // the profile pins the build of 1.0.1 under the floating tag, with the changed values
    let sent = read_json(
        &stage
            .path("routes")
            .join(Stage::sent_key(Method::Post.as_str(), PROFILES)),
    );
    let pack = &sent["spec"]["template"]["packs"][0];
    assert_eq!(pack["tag"], "1.0.x", "{sent}");
    assert_eq!(pack["uid"], "pk-101", "{sent}");
    assert_eq!(pack["layer"], "addon", "{sent}");
    assert!(
        pack["values"]
            .as_str()
            .unwrap()
            .contains("strataModified: true"),
        "{sent}"
    );
    let calls = lines_of(&stage.path("strata/calls"));
    let kept = calls.iter().position(|l| l == "verify floating-mod-1.json");
    let moved = calls.iter().position(|l| l == "verify profile-3.json");
    assert!(
        moved.is_some() && kept > moved,
        "the check of the profile with changed values comes after the wait for the move: {calls:?}"
    );
}

/// A `helm` that passes each command, and prints a digest for a push.
const FAKE_HELM_PUSH: &str = r#"#!/usr/bin/env bash
[ "$1" = push ] && echo "Digest: sha256:$(printf '%s' "$*" | sha256sum | cut -c1-64)"
exit 0
"#;

#[test]
fn registry_sh_step_6_lists_the_required_pack_with_the_cloud_type_all_for_the_cloud_aws() {
    let mut stage = registry_stage(serde_json::json!({
        "owned_helm_registry_uid": "reg-helm", "owned_helm_registry_name": "strata-live-charts",
        "owned_chart_repository": "host.example/strata/charts/strata-live-chart",
        "owned_chart_name": "strata-live-chart", "owned_helm_profile_uid": "hp-1",
        "dep_pack_name": "strata-live-dep",
        "owned_dep_repository": "host.example/strata/strata-live-dep",
        "dep_profile_uid": "dp-1",
    }));
    executable(&stage.path("bin/helm"), FAKE_HELM_PUSH);
    stage.strata(
        "packs strata-live-dep --registry strata-live-registry --cloud aws --json",
        0,
        r#"{"cloud":"aws","registries":[{"registry":"strata-live-registry",
            "versions":[{"version":"1.0.0","cloudTypes":["all"]}]}]}"#,
    );

    let (_, steps) = stage.run("registry.sh", &[]);
    assert!(steps.contains("== 6."), "{steps}");
    passed(&steps, &["dep-packs-cloud", "dep-packs-cloud-version"]);
    let calls = lines_of(&stage.path("strata/calls"));
    assert!(
        calls.iter().any(
            |l| l == "packs strata-live-dep --registry strata-live-registry --cloud aws --json"
        ),
        "{calls:?}"
    );
}

/// A run of packs.sh whose listing of kubernetes holds `count` entries, and whose
/// `strata packs kubernetes` prints `headings`. Gives steps.log.
fn packs_paged(count: u32, headings: &str) -> String {
    let mut stage = Stage::new(serde_json::json!({
        "csi_pack_name": "csi-aws-ebs", "csi_previous_version": "1.63.1",
        "csi_version": "1.65.0", "cloud": "aws",
    }));
    stage.route(PACKS, &format!(r#"{{"listmeta":{{"count":{count}}}}}"#));
    stage.strata("packs kubernetes", 0, headings);
    let (_, steps) = stage.run("packs.sh", &[]);
    let calls = lines_of(&stage.path("strata/calls"));
    assert!(calls.iter().any(|l| l == "packs kubernetes"), "{calls:?}");
    steps
}

#[test]
fn packs_sh_counts_the_versions_of_all_registries_against_the_100_of_one_page() {
    let steps = packs_paged(
        266,
        "registry Palette Registry, pack kubernetes: 169 versions\n  1.36.2  1.36.x\n\
         registry Public Repo, pack kubernetes: 97 versions\n  1.36.2  1.36.x\n",
    );
    passed(
        &steps,
        &["packs-paged-listing", "packs-paged", "packs-paged-count"],
    );

    let steps = packs_paged(
        97,
        "registry Public Repo, pack kubernetes: 97 versions\n  1.36.2  1.36.x\n",
    );
    failed(&steps, &["packs-paged-listing"]);
    failed(&steps, &["packs-paged-count"]);
}

/// A run of packs.sh whose `strata list registries --json` prints `registries`. Gives steps.log.
fn packs_registries(registries: &str) -> String {
    let mut stage = Stage::new(serde_json::json!({
        "csi_pack_name": "csi-aws-ebs", "csi_previous_version": "1.63.1",
        "csi_version": "1.65.0", "cloud": "aws",
    }));
    stage.strata("list registries --json", 0, registries);
    let (_, steps) = stage.run("packs.sh", &[]);
    steps
}

#[test]
fn packs_sh_checks_that_list_registries_names_the_public_repo_one_time_with_its_uid_and_kind() {
    let steps = packs_registries(
        r#"{"registries":[{"name":"Palette Registry","uid":"r2","kind":"oci"},
            {"name":"Public Repo","uid":"r1","kind":"pack"}]}"#,
    );
    passed(&steps, &["list-registries"]);
    for wrong in [
        // the registry of the script is not in the list
        r#"{"registries":[{"name":"Palette Registry","uid":"r2","kind":"oci"}]}"#,
        // two registries have its name
        r#"{"registries":[{"name":"Public Repo","uid":"r1","kind":"pack"},
            {"name":"Public Repo","uid":"r3","kind":"pack"}]}"#,
        // the listing names no kind
        r#"{"registries":[{"name":"Public Repo","uid":"r1"}]}"#,
        // no uid
        r#"{"registries":[{"name":"Public Repo","uid":"","kind":"pack"}]}"#,
    ] {
        failed(&packs_registries(wrong), &["list-registries"]);
    }
}

/// A run of packs.sh whose `strata packs <name> --registry ... --json` prints `kubernetes` for
/// kubernetes and `cert_manager` for cert-manager. Gives steps.log.
fn packs_newest(kubernetes: &str, cert_manager: &str) -> String {
    let mut stage = Stage::new(serde_json::json!({
        "csi_pack_name": "csi-aws-ebs", "csi_previous_version": "1.63.1",
        "csi_version": "1.65.0", "cloud": "aws",
    }));
    stage.strata("packs kubernetes --registry * --json", 0, kubernetes);
    stage.strata("packs cert-manager --registry * --json", 0, cert_manager);
    let (_, steps) = stage.run("packs.sh", &[]);
    steps
}

#[test]
fn packs_sh_checks_that_the_newest_version_of_a_pack_is_the_version_that_palette_marks() {
    let marked = r#"{"registries":[{"versions":[
        {"version":"1.19.3","latest":true,"paletteLatest":true},
        {"version":"1.19.3-rev1","latest":false},
        {"version":"1.19.2","latest":false}]}]}"#;
    let steps = packs_newest(marked, marked);
    passed(&steps, &["packs-palette-latest"]);

    // the rebuild is the newest for strata, and Palette marks its base: the order of strata
    // differs from the order of Palette
    let rebuild_first = r#"{"registries":[{"versions":[
        {"version":"1.19.3-rev1","latest":true},
        {"version":"1.19.3","latest":false,"paletteLatest":true}]}]}"#;
    let steps = packs_newest(marked, rebuild_first);
    failed(&steps, &["packs-palette-latest"]);
    let steps = packs_newest(rebuild_first, marked);
    failed(&steps, &["packs-palette-latest"]);

    // Palette marks no version
    let unmarked = r#"{"registries":[{"versions":[{"version":"1.19.3","latest":true}]}]}"#;
    let steps = packs_newest(marked, unmarked);
    failed(&steps, &["packs-palette-latest"]);
}

/// A run of packs.sh whose Helm summary listing gives the Bitnami registry the sync `sync`. Its
/// `strata behind` on the record of the newest nginx of Bitnami prints `line` and `json`.
/// Gives steps.log.
fn packs_stale(sync: &str, line: &str, json: &str) -> String {
    packs_listing(&[("Bitnami", sync)], line, json)
}

/// A run of packs.sh whose Helm summary listing gives a registry for each pair of `registries`:
/// its name and its sync.
///
/// Its `strata behind` on the record of the newest nginx of Bitnami prints `line` and `json`.
/// Gives steps.log.
fn packs_listing(registries: &[(&str, &str)], line: &str, json: &str) -> String {
    let items: Vec<String> = registries
        .iter()
        .map(|(name, sync)| {
            format!(
                r#"{{"metadata":{{"name":"{name}","uid":"reg-{name}"}},"status":{{"sync":{sync}}}}}"#
            )
        })
        .collect();
    let mut stage = Stage::new(serde_json::json!({
        "csi_pack_name": "csi-aws-ebs", "csi_previous_version": "1.63.1",
        "csi_version": "1.65.0", "cloud": "aws",
    }));
    stage.route(
        &registry_summary_route(RegistryKind::Helm),
        &format!(r#"{{"items":[{}]}}"#, items.join(",")),
    );
    stage.strata(
        "packs nginx --registry Bitnami --latest --json",
        0,
        r#"{"registries":[{"versions":[{"version":"25.1.5"}]}]}"#,
    );
    stage.strata("snapshot pack:Bitnami/nginx@25.1.5 -o nginx.json", 0, "{}");
    stage.strata("behind nginx.json --no-impact", 0, line);
    stage.strata("behind nginx.json --no-impact --json", 0, json);
    let (_, steps) = stage.run("packs.sh", &[]);
    steps
}

#[test]
fn packs_sh_stage_8_checks_the_sync_note_of_a_pin_that_is_current_against_an_older_copy() {
    // the sync of Bitnami stays in progress: the line names the sync, and the JSON carries it
    let steps = packs_stale(
        r#"{"status":"InProgress","lastSyncedTime":"2026-08-29T00:00:11.032Z","lastRunTime":"2026-10-05T18:04:27.776Z","isSyncSupported":true}"#,
        "1 pin from 1 record: 0 behind, 1 current\n  [addon] nginx  25.1.5  Bitnami  current; a sync of the \
         registry is in progress since 2026-10-05T18:04:27.776Z, and the last complete sync of \
         the registry started 2026-08-29T00:00:11.032Z\n",
        r#"{"pins":[{"registrySync":{"status":"InProgress"}}]}"#,
    );
    passed(
        &steps,
        &[
            "bitnami-sync",
            "stale-record",
            "stale-current",
            "stale-note",
            "stale-json",
        ],
    );
    assert!(!steps.contains("stale-no-note"), "{steps}");

    // the last sync failed: the line names the last complete sync and the failure
    let steps = packs_stale(
        r#"{"status":"Failed","lastSyncedTime":"2025-10-16T00:00:11.742Z","message":"invalid helm registry http status 404","isSyncSupported":true}"#,
        "1 pin from 1 record: 0 behind, 1 current\n  [addon] nginx  25.1.5  Bitnami  current; the last \
         complete sync of the registry started 2025-10-16T00:00:11.742Z; the last sync of the \
         registry failed: invalid helm registry http status 404\n",
        r#"{"pins":[{"registrySync":{"status":"Failed"}}]}"#,
    );
    passed(&steps, &["stale-note", "stale-json"]);

    // the last sync completed: the pin has no note
    let steps = packs_stale(
        r#"{"status":"Completed","lastSyncedTime":"2026-10-05T00:00:14.200Z","lastRunTime":"2026-10-05T00:00:14.200Z","isSyncSupported":true}"#,
        "1 pin from 1 record: 0 behind, 1 current\n  [addon] nginx  25.1.5  Bitnami  current\n",
        r#"{"pins":[{}]}"#,
    );
    passed(&steps, &["stale-current", "stale-no-note"]);
    assert!(!steps.contains("stale-note"), "{steps}");

    // a line with no note while the last sync did not complete fails the check
    let steps = packs_stale(
        r#"{"status":"Failed","lastSyncedTime":"2025-10-16T00:00:11.742Z","isSyncSupported":true}"#,
        "1 pin from 1 record: 0 behind, 1 current\n  [addon] nginx  25.1.5  Bitnami  current\n",
        r#"{"pins":[{}]}"#,
    );
    failed(&steps, &["stale-note"]);
}

/// The ids of the checks of stage 8 of packs.sh for a registry with no sync status (#928).
const NO_STATUS_CHECKS: [&str; 3] = [
    "bitnami-no-status",
    "stale-no-status",
    "stale-no-status-json",
];

#[test]
fn packs_sh_stage_8_checks_that_a_pin_has_no_sync_note_when_palette_gives_its_registry_no_sync_status()
 {
    let [listing, line, json] = NO_STATUS_CHECKS;
    // the listing gives Bitnami a lastSyncedTime and no status: Palette does not sync the
    // registry, so strata reads no sync, and the pin names none
    let no_status = r#"{"lastSyncedTime":"2026-08-29T00:00:11.032Z","lastRunTime":"0001-01-01T00:00:00.000Z","isSyncSupported":false}"#;
    let current = "1 pin from 1 record: 0 behind, 1 current\n  [addon] 'pack:Bitnami/nginx@25.1.5'  \
                   current\n      pinned by nginx.json (pack nginx@25.1.5)\n";
    let no_sync = r#"{"pins":[{}]}"#;
    let steps = packs_stale(no_status, current, no_sync);
    passed(&steps, &["bitnami-sync", "stale-record", "stale-current"]);
    passed(&steps, &NO_STATUS_CHECKS);
    not_run(&steps, &["stale-note", "stale-json", "stale-no-note"]);

    // a line or a JSON that names a sync fails the checks
    let noted = "1 pin from 1 record: 0 behind, 1 current\n  [addon] 'pack:Bitnami/nginx@25.1.5'  \
                 current; the last complete sync of the registry started 2026-08-29T00:00:11.032Z\n";
    let steps = packs_stale(
        no_status,
        noted,
        r#"{"pins":[{"registrySync":{"status":""}}]}"#,
    );
    failed(&steps, &[line, json]);
    let steps = packs_stale(
        no_status,
        current,
        r#"{"pins":[{"registrySyncError":"HTTP 500: {}"}]}"#,
    );
    failed(&steps, &[json]);
    // no line of the pin fails the check
    let steps = packs_stale(no_status, "0 pins from 1 record\n", no_sync);
    failed(&steps, &[line]);

    // a listing that syncs the registry with no status fails the check of Palette
    let steps = packs_stale(
        r#"{"lastSyncedTime":"2026-08-29T00:00:11.032Z","isSyncSupported":true}"#,
        current,
        no_sync,
    );
    failed(&steps, &[listing]);
    // so does a listing with no Bitnami registry, or with two: the check reads one sync
    let steps = packs_listing(&[("Public Repo", no_status)], current, no_sync);
    failed(&steps, &[listing]);
    let steps = packs_listing(
        &[("Bitnami", no_status), ("Bitnami", no_status)],
        current,
        no_sync,
    );
    failed(&steps, &[listing]);

    // a sync that completed or that runs keeps its own checks
    let completed = r#"{"status":"Completed","lastSyncedTime":"2026-10-05T00:00:14.200Z","isSyncSupported":true}"#;
    let running = r#"{"status":"InProgress","lastSyncedTime":"2026-08-29T00:00:11.032Z","isSyncSupported":true}"#;
    for sync in [completed, running] {
        let steps = packs_stale(sync, current, no_sync);
        not_run(&steps, &NO_STATUS_CHECKS);
    }

    // the page of live runs names each check, and gives the result of the live run (#1005)
    let in_script: std::collections::BTreeSet<String> =
        script_check_ids("packs.sh").into_iter().collect();
    let section = page_section(&book_file(LIVE_RUNS_PAGE), "## packs.sh");
    let rows = table_rows(&section, "| Check |");
    let row_of: std::collections::BTreeMap<&str, &[String]> = rows
        .iter()
        .flat_map(|row| {
            code_spans(&row[0])
                .into_iter()
                .map(move |id| (id, row.as_slice()))
        })
        .collect();
    for id in NO_STATUS_CHECKS {
        assert!(in_script.contains(id), "packs.sh has no check {id}");
        let row = row_of
            .get(id)
            .unwrap_or_else(|| panic!("live-runs.md has no row for {id}"));
        assert!(row[2].contains(LIVE_RUN_PASSED), "{row:?}");
    }
}

#[test]
fn validate_packs_sh_stage_4_makes_a_profile_whose_pack_has_another_layer_than_its_registry() {
    let mut stage = Stage::new(serde_json::json!({}));
    stage.route(PROFILE_VALIDATE_PACKS, &no_pack_results().to_string());
    let pack = PackFixture::new("cert-manager", "addon", "1.21.1", "pk-1", "reg-pub", "", "");
    stage.route(
        PACKS,
        &pack_listing_answer(serde_json::json!([pack.summary(&[])])).to_string(),
    );
    stage.route(PROFILE_LISTING, r#"{"items":[]}"#);
    stage.route(PROFILES, r#"{"uid":"lp-1"}"#);
    stage.route(&publish_route("lp-1"), "{}");
    stage.route(
        &profile_route("lp-1"),
        r#"{"spec":{"published":{"packs":[{"name":"cert-manager","layer":"addon"}]}}}"#,
    );
    let record = r#"{"packs":[{"key":"addon/cert-manager","registryUid":"reg-pub",
        "type":"spectro","packUid":"pk-1","tag":"1.21.1","values":"installCRDs: true"}]}"#;
    stage.strata(
        "snapshot --from-candidate strata-live-layer.yaml*",
        0,
        record,
    );
    stage.strata(
        "snapshot --from-candidate strata-validate-wilma.yaml*",
        2,
        "",
    );
    stage.strata("snapshot lp-1 -o layer.json", 0, record);

    let (_, steps) = stage.run("validate-packs.sh", &["4"]);
    passed(
        &steps,
        &[
            "layer-registry",
            "layer-refused",
            "layer-validate",
            "layer-validate-says",
            "layer-create",
            "layer-profile",
            "layer-published",
            "layer-record",
            "layer-record-key",
            "layer-root",
            "layer-delete",
        ],
    );
    let wilma = std::fs::read_to_string(stage.path("out/strata-validate-wilma.yaml")).unwrap();
    assert!(wilma.contains("    layer: csi\n"), "{wilma}");
    let validate = &stage.sent(Method::Post.as_str(), PROFILE_VALIDATE_PACKS)[0];
    assert_eq!(validate["packs"][0]["layer"], "csi", "{validate}");
    let create = &stage.sent(Method::Post.as_str(), PROFILES)[0]["spec"]["template"]["packs"][0];
    assert_eq!(
        (
            &create["name"],
            &create["layer"],
            &create["uid"],
            &create["values"]
        ),
        (
            &"cert-manager".into(),
            &"csi".into(),
            &"pk-1".into(),
            &"installCRDs: true".into()
        ),
        "the pack of the candidate, with the values of the candidate and the layer csi"
    );
    let log = lines_of(&stage.path("curl.log"));
    let delete = format!("DELETE {}", profile_route("lp-1"));
    assert!(log.contains(&delete), "{log:?}");
}

#[test]
fn validate_packs_sh_creates_no_profile_unless_stage_4_is_given() {
    let stage = Stage::new(serde_json::json!({}));
    stage.route(PROFILES, r#"{"uid":"lp-1"}"#);

    let (_, steps) = stage.run("validate-packs.sh", &[]);
    assert!(!steps.contains("layer"), "{steps}");
    assert!(stage.sent(Method::Post.as_str(), PROFILES).is_empty());
}

#[test]
fn repave_sh_stage_8_asks_palette_about_a_variable_in_a_repave_key_with_and_without_its_value() {
    let mut stage = Stage::new(stage_10_outputs());
    stage.route(
        &cluster_route("c-a"),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"},
            "spec":{"clusterProfileTemplates":[{"uid":"r-1"},{"uid":"ad-1"}]}}"#,
    );
    // the run reaches stage 10, which edits 1.0.1 through the API
    answer_stage_10(&mut stage);
    let validate = cluster_validate_repave_route("c-a");
    stage.route(
        &validate,
        r#"{"isRepaveRequired":true,"reasons":[{"code":"PackValuesUpdated","message":"Pack 'kubernetes' values are updated",
            "pack":{"diffConfigKeys":["kubeadmconfig.postKubeadmCommands"]}}]}"#,
    );
    stage.strata(
        "snapshot n-1 -o next-before.json",
        0,
        r#"{"packs":[{"layer":"k8s","values":"- 'chmod 600 /var/lib/kubelet/config.yaml'\n"}]}"#,
    );
    stage.strata(
        "snapshot n-1 -o next-variable.json",
        0,
        r#"{"packs":[{"layer":"k8s","values":"- 'chmod {{.spectro.var.strata_mode}} /var/lib/kubelet/config.yaml'\n"}]}"#,
    );
    stage.strata(
        "compare cluster:c-a/strata-live-profile n-1 --repave --json",
        1,
        r#"{"paletteRepave":{"required":true}}"#,
    );

    let (o, steps) = stage.run("repave.sh", &["8"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "var-command",
            "var-record",
            "var-in-values",
            "var-control",
            "var-control-says",
            "var-undone",
        ],
    );
    seen(
        &steps,
        &[
            "var-strata",
            "var-strata-answer",
            "var-none",
            "var-default",
            "var-swap",
        ],
    );
    let sent = stage.sent(Method::Post.as_str(), &validate);
    let variables: Vec<_> = sent
        .iter()
        .map(|b| b["profiles"][0]["variables"].clone())
        .collect();
    assert_eq!(
        variables,
        [
            serde_json::json!([]),
            serde_json::json!([{"name": "strata_mode", "value": "600"}]),
            serde_json::json!([{"name": "strata_mode", "value": "644"}]),
            serde_json::json!([]),
        ],
        "no variables, the default, the control, and the swap"
    );
    // the three questions of #132 send the earlier body, and the last one the body of a swap
    let uids: Vec<Vec<&str>> = sent
        .iter()
        .map(|b| {
            b["profiles"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["uid"].as_str().unwrap())
                .collect()
        })
        .collect();
    assert_eq!(
        uids,
        [vec!["r-1"], vec!["r-1"], vec!["r-1"], vec!["n-1", "ad-1"]]
    );
    for body in &sent[..3] {
        assert_eq!(body["profiles"][0]["replaceWithProfile"], "n-1");
    }
    assert_eq!(sent[3]["profiles"][1], serde_json::json!({"uid": "ad-1"}));
    let applies: Vec<String> = stage
        .tofu_calls()
        .lines()
        .filter(|l| l.contains("apply"))
        .map(|l| {
            l.split(" -var ")
                .skip(1)
                .filter(|v| !v.starts_with("immutable_profiles"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert_eq!(
        applies,
        [
            "next_variable=true",
            "next_variable=true next_variable_in_values=true",
            "next_variable=true",
            "",
        ],
        "the variable before its use, and its use away before the variable"
    );
}

/// The outputs of the live example for a run of `repave.sh` that reaches stage 10: the baseline,
/// with version 1.0.1 as `n-1`.
fn stage_10_outputs() -> serde_json::Value {
    let mut outputs = baseline_outputs();
    outputs["next_profile_uid"] = "n-1".into();
    outputs
}

/// The answers of stage 10 of `repave.sh`, which each run from an earlier stage reaches too.
/// Version 1.0.1 takes the edits of the stage. strata says no repave for 1.0.1, and repave at the
/// kubeadm key for the edited 1.0.1. The stage puts 1.0.1 first, so the stage 8 question of strata,
/// with cluster A first, gets its own answer.
fn answer_stage_10(stage: &mut Stage) {
    stage.published("n-1", KUBERNETES_PACK, "{}");
    let compare = format!("compare n-1 {CLUSTER_PREFIX}c-a/strata-live-profile --repave");
    stage.strata(
        &format!("{compare} --json"),
        1,
        r#"{"paletteRepave":{"clusterUid":"c-a","required":false,"agrees":true}}"#,
    );
    stage.strata(
        &compare,
        1,
        "root       aaa -> bbb   CHANGED\n\
         palette    repave: PackValuesUpdated kubernetes (kubeadmconfig.postKubeadmCommands)\n",
    );
}

#[test]
fn repave_sh_stage_10_asks_palette_about_a_move_to_a_version_with_the_same_os_and_kubernetes_text()
{
    let mut stage = Stage::new(stage_10_outputs());
    stage.route(
        &cluster_route("c-a"),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"},
            "spec":{"clusterProfileTemplates":[{"uid":"r-1"},{"uid":"ad-1"}]}}"#,
    );
    answer_stage_10(&mut stage);

    let (o, steps) = stage.run("repave.sh", &["10"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "move-record-before",
            "move-same",
            "move-same-says",
            "move-key-edit",
            "move-key",
            "move-key-says",
            "move-key-undo",
            "move-undone",
        ],
    );
    // the edit adds one kubeadm command to 1.0.1, and the undo takes it away
    let commands: Vec<serde_json::Value> = stage
        .sent("PUT", &profile_route("n-1"))
        .iter()
        .map(|b| b["spec"]["template"]["packs"][0]["values"].clone())
        .collect();
    assert_eq!(commands.len(), 2, "{commands:?}");
    assert!(
        commands[0]
            .as_str()
            .unwrap()
            .contains("- 'echo strata-repave-test'"),
        "{commands:?}"
    );
    assert!(
        !commands[1].as_str().unwrap().contains("strata-repave-test"),
        "{commands:?}"
    );
}

/// Stage 2 of `tag-only.sh` asks the repave route about each move to a version with another tag of
/// the OS pack. It sends the body of a swap, and then the earlier body of `tenant.sh` (#864).
#[test]
fn tag_only_sh_stage_2_asks_the_repave_route_with_each_body_about_the_change_of_a_pack_tag() {
    let mut outputs = baseline_outputs();
    outputs["tagged_profile_uids"] = serde_json::json!({"1.0.2": "x-2", "1.0.3": "f-3"});
    let stage = Stage::new(outputs);
    std::fs::create_dir_all(stage.path("out")).unwrap();
    std::fs::write(
        stage.path("out/ids.env"),
        "PALETTE_PROJECT_UID=p-1\nC=c-a\nCN=fred\nN=strata-live-profile\nP=r-1\n",
    )
    .unwrap();
    stage.route(
        &cluster_route("c-a"),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"},
            "spec":{"clusterProfileTemplates":[{"uid":"r-1"},{"uid":"ad-1"}]}}"#,
    );
    for (uid, tag) in [
        ("r-1", "24.04"),
        ("x-2", "LTS__24.04"),
        ("f-3", "LTS__24.x"),
    ] {
        stage.route(
            &profile_route(uid),
            &format!(
                r#"{{"metadata":{{"uid":"{uid}"}},"spec":{{"published":{{"packs":[
                    {{"name":"ubuntu-aws","tag":"{tag}","type":"spectro","layer":"os","values":"os: 1\n"}},
                    {{"name":"kubernetes","tag":"1.35.6","type":"spectro","layer":"k8s",
                        "values":"postKubeadmCommands:\n"}}]}}}}}}"#
            ),
        );
    }
    let validate = cluster_validate_repave_route("c-a");
    stage.route(&validate, &no_repave().to_string());

    let (_, steps) = stage.run("tag-only.sh", &["2"]);
    passed(&steps, &["palette-repave-exact", "palette-repave-floating"]);
    seen(
        &steps,
        &[
            "palette-repave-exact-replace",
            "palette-repave-floating-replace",
            "palette-repave-back-replace",
        ],
    );
    // each move goes as a swap, and then as the earlier body. The control is a swap of 1.0.0 with
    // itself. In stage 4, the cluster of the stand-in still runs 1.0.0, so the swap of the move
    // back stops. The last question is the earlier body of the move back
    let bodies: Vec<serde_json::Value> = stage
        .sent(Method::Post.as_str(), &validate)
        .iter()
        .map(|b| {
            let profiles = b["profiles"].as_array().unwrap();
            let uids: Vec<_> = profiles.iter().map(|p| p["uid"].clone()).collect();
            serde_json::json!({"uids": uids, "replaces": profiles[0]["replaceWithProfile"]})
        })
        .collect();
    let swap = |first: &str| serde_json::json!({"uids": [first, "ad-1"], "replaces": null});
    let replace =
        |current: &str, target: &str| serde_json::json!({"uids": [current], "replaces": target});
    assert_eq!(
        bodies,
        [
            swap("x-2"),
            replace("r-1", "x-2"),
            swap("f-3"),
            replace("r-1", "f-3"),
            swap("r-1"),
            replace("x-2", "r-1"),
        ]
    );
}

/// The forward of the console address of the VM Orchestrator pack in stage 9 of `repave.sh`. The
/// record answers 502 after a question whose body holds the mark: Palette saved the mark, and it
/// has no host. It answers 200 before such a question, and after a question with the values of the
/// cluster. The forward keeps the status that it read for `FORWARD_KEEPS` more reads, as the
/// forward of Palette keeps the address that it read.
fn fake_console_forward() -> String {
    let asked = Stage::sent_key(Method::Post.as_str(), &cluster_validate_repave_route("v-1"));
    let forward = Stage::route_key(&tenant_app_route("f-1"));
    format!(
        r#"#!/usr/bin/env bash
sent="$FAKE_ROUTES/{asked}"
status=200
[ -f "$sent" ] && grep -q 'consoleBaseAddress: https://strata-live-check.invalid' "$sent" && status=502
kept="$FAKE_ROUTES/forward.kept"
if [ -s "$kept" ] && read -r was left < "$kept" && [ "$left" -gt 0 ]; then
  status=$was left=$((left - 1))
else
  left=${{FORWARD_KEEPS:-0}}
fi
echo "$status $left" > "$kept"
echo "$status" > "$FAKE_ROUTES/{forward}.status"
echo console
"#
    )
}

/// A cluster for stage 9 of `repave.sh`, with three profiles. One has no pack of virtual machines.
/// One has `cert-manager` and `virtual-machine-orchestrator`, whose values hold
/// `consoleBaseAddress`. One has `vm-migration-assistant`, whose console address Palette saves too.
const VMO_CLUSTER: &str = r#"{"spec":{"clusterProfileTemplates":[
    {"uid":"p-k8s","packs":[{"name":"kubernetes","tag":"1.36.2","type":"spectro","values":"a: 1\n"}]},
    {"uid":"p-vmo","packs":[
        {"name":"virtual-machine-orchestrator","tag":"4.6.0","type":"spectro",
         "values":"charts:\n  virtual-machine-orchestrator:\n    appConfig:\n      clusterInfo:\n        consoleBaseAddress: \"\"\n"},
        {"name":"cert-manager","tag":"1.17.0","type":"oci","values":"b: 2\n"}]},
    {"uid":"p-vma","packs":[{"name":"vm-migration-assistant","tag":"1.2.0","type":"spectro","values":"c: 3\n"}]}]}}"#;

/// A stage for stage 9 of `repave.sh` on the cluster `v-1`, with the document `cluster`. The
/// summary gives the console address, and [`fake_console_forward`] answers at it. The run reaches
/// stage 10 too: see [`answer_stage_10`].
fn vmo_stage(cluster: &str) -> Stage {
    let mut stage = Stage::new(stage_10_outputs());
    answer_stage_10(&mut stage);
    stage.env("VMO_CLUSTER", "v-1");
    stage.env("VMO_WAIT", "0");
    stage.route(&cluster_route("v-1"), cluster);
    let endpoint = format!(
        "https://console.example{}",
        tenant_app_route("f-1").trim_end_matches('/')
    );
    stage.route(
        &cluster_summary_route("v-1"),
        &serde_json::json!({"status": {"addOnServices": [{"name": "vm-dashboard", "endpoint": endpoint}]}})
            .to_string(),
    );
    stage.route(
        &cluster_validate_repave_route("v-1"),
        &no_repave().to_string(),
    );
    executable(
        &stage.answer_file(&tenant_app_route("f-1"), ".sh"),
        &fake_console_forward(),
    );
    stage
}

/// Each read of the console address that the stage sent, as the arguments of `curl`.
fn console_reads(stage: &Stage) -> Vec<String> {
    std::fs::read_to_string(stage.path("routes/sent/curl.args"))
        .unwrap()
        .lines()
        .filter(|l| l.contains(&tenant_app_route("f-1")))
        .map(str::to_string)
        .collect()
}

#[test]
fn repave_sh_stage_9_reads_the_console_address_before_and_after_a_question_with_a_mark() {
    let mut stage = Stage::new(stage_10_outputs());
    answer_stage_10(&mut stage);
    let (o, steps) = stage.run("repave.sh", &["9"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(
        steps.contains("== stage 9 skipped: give VMO_CLUSTER="),
        "no cluster, no question: {steps}"
    );

    let stage = vmo_stage(VMO_CLUSTER);
    let (o, steps) = stage.run("repave.sh", &["9"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "vmo-cluster",
            "vmo-runs",
            "vmo-clear",
            "vmo-summary",
            "vmo-mark-body",
            "vmo-before",
            "vmo-ask",
            "vmo-ask-ok",
            "vmo-saved",
            "vmo-own",
            "vmo-own-ok",
            "vmo-back",
        ],
    );
    let sent = stage.sent(Method::Post.as_str(), &cluster_validate_repave_route("v-1"));
    assert_eq!(
        sent[0],
        serde_json::json!({"profiles": [
            {"uid": "p-k8s"},
            {"uid": "p-vmo", "packValues": [
                {"name": "virtual-machine-orchestrator", "tag": "4.6.0", "type": "spectro",
                 "values": "charts:\n  virtual-machine-orchestrator:\n    appConfig:\n      clusterInfo:\n        consoleBaseAddress: https://strata-live-check.invalid\n"},
                {"name": "cert-manager", "tag": "1.17.0", "type": "oci", "values": "b: 2\n"},
            ]},
            {"uid": "p-vma", "packValues": [
                {"name": "vm-migration-assistant", "tag": "1.2.0", "type": "spectro", "values": "c: 3\n"},
            ]},
        ]}),
        "each profile with a pack of virtual machines names each of its packs, so the target keeps \
         them, and the console of vm-migration-assistant does not move"
    );
    assert_eq!(
        sent[1],
        serde_json::json!({"profiles": [
            {"uid": "p-k8s"},
            {"uid": "p-vmo", "packValues": [
                {"name": "virtual-machine-orchestrator", "tag": "4.6.0", "type": "spectro",
                 "values": "charts:\n  virtual-machine-orchestrator:\n    appConfig:\n      clusterInfo:\n        consoleBaseAddress: \"\"\n"},
                {"name": "cert-manager", "tag": "1.17.0", "type": "oci", "values": "b: 2\n"},
            ]},
            {"uid": "p-vma", "packValues": [
                {"name": "vm-migration-assistant", "tag": "1.2.0", "type": "spectro", "values": "c: 3\n"},
            ]},
        ]}),
        "the second question sends the values of the cluster, and not the profile by its uid alone"
    );
    assert_eq!(sent.len(), 2);
    let forwards = console_reads(&stage);
    assert_eq!(
        forwards.len(),
        3,
        "a read before and after each question: {forwards:?}"
    );
    assert!(
        forwards.iter().all(|l| !l.contains("--config")),
        "a read of the console sends no key: {forwards:?}"
    );
}

/// The forward of Palette keeps the address that it read, usually for at most 15 minutes, and in
/// some cases until Palette starts it again. So stage 9 reads the console again after each
/// question, for at most `VMO_WAIT` seconds. When no read passes, it names the forward as a cause.
#[test]
fn repave_sh_stage_9_reads_the_console_again_while_the_forward_keeps_the_address_that_it_read() {
    let mut stage = vmo_stage(VMO_CLUSTER);
    stage.env("VMO_WAIT", "10");
    stage.env("FORWARD_KEEPS", "2");
    let (o, steps) = stage.run("repave.sh", &["9"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(&steps, &["vmo-before", "vmo-saved", "vmo-back"]);
    let saved = std::fs::read_to_string(stage.path("out/vmo-saved.out")).unwrap();
    assert_eq!(
        saved, "200\n200\n502\n",
        "the forward keeps the host for two reads"
    );
    let back = std::fs::read_to_string(stage.path("out/vmo-back.out")).unwrap();
    assert_eq!(
        back, "502\n502\n200\n",
        "the forward keeps the mark for two reads"
    );
    assert_eq!(console_reads(&stage).len(), 7);
    assert!(!steps.contains("The forward of Palette"), "{steps}");

    let mut stage = vmo_stage(VMO_CLUSTER);
    stage.env("VMO_WAIT", "10");
    stage.env("FORWARD_KEEPS", "99");
    let (o, steps) = stage.run("repave.sh", &["9"]);
    assert_ne!(o.status.code(), Some(0), "{steps}");
    failed(&steps, &["vmo-saved"]);
    assert!(
        steps.contains(
            "== vmo-saved: no read in 10 seconds reached the mark. The forward of Palette can keep \
             the address that it read before the question. Then the console forwards there until \
             Palette starts the forward service again"
        ),
        "{steps}"
    );
    let saved = std::fs::read_to_string(stage.path("out/vmo-saved.out")).unwrap();
    assert_eq!(saved, "200\n200\n200\n", "three reads in 10 seconds");
}

/// Stage 9 of `repave.sh` asks Palette nothing when a check before the first question fails.
/// Palette saves no record for a cluster that a cluster template governs. A cluster whose document
/// holds a mask over the console address does not show the fact of #741. A body for a cluster
/// with no `virtual-machine-orchestrator` holds no mark, so the question shows nothing. A console
/// that reaches no host before the question shows nothing after it.
#[test]
fn repave_sh_stage_9_stops_before_the_first_question_when_a_check_before_it_fails() {
    let template = VMO_CLUSTER.replacen(
        r#"{"spec":{"#,
        r#"{"spec":{"clusterTemplate":{"uid":"t-1"},"#,
        1,
    );
    let dashboard = VMO_CLUSTER.replace(
        r#""name":"virtual-machine-orchestrator""#,
        r#""name":"spectro-vm-dashboard""#,
    );
    // a mask over the console address in the document of the cluster
    let masked = VMO_CLUSTER.replace(r#"consoleBaseAddress: \"\""#, &console_address_line(MASKED));
    assert_ne!(masked, VMO_CLUSTER);
    let console = fake_console_forward();
    let gone = format!(
        "#!/usr/bin/env bash\necho 404 > \"$FAKE_ROUTES/{}.status\"\necho '{{\"message\":\"foreq not found for hash\"}}'\n",
        Stage::route_key(&tenant_app_route("f-1"))
    );
    for (cluster, forward, fails, reads) in [
        (template.as_str(), console.as_str(), "vmo-runs", 0),
        (dashboard.as_str(), console.as_str(), "vmo-runs", 0),
        (masked.as_str(), console.as_str(), "vmo-clear", 0),
        (VMO_CLUSTER, gone.as_str(), "vmo-before", 1),
    ] {
        let stage = vmo_stage(cluster);
        executable(&stage.answer_file(&tenant_app_route("f-1"), ".sh"), forward);
        let (o, steps) = stage.run("repave.sh", &["9"]);
        assert_ne!(o.status.code(), Some(0), "{steps}");
        failed(&steps, &[fails]);
        assert!(
            steps.contains(
                "== stage 9 stopped: a check failed before the first question, so the stage asks \
                 Palette nothing"
            ),
            "{steps}"
        );
        assert!(
            stage
                .sent(Method::Post.as_str(), &cluster_validate_repave_route("v-1"))
                .is_empty(),
            "{fails}: no question"
        );
        assert_eq!(console_reads(&stage).len(), reads, "{fails}: {steps}");
        assert!(!steps.contains("vmo-ask"), "{steps}");
    }
}

/// A `strata` for pending.sh. An update waits for cluster A while the log of the stand-in curl
/// holds an odd number of PUTs of a profile. An edit in place opens an update. The edit that
/// undoes it closes the update. A call it does not answer goes to the answers of the stage.
fn fake_strata_pending() -> String {
    // the route of a profile ends with its uid
    let profiles = profile_route("");
    format!(
        r#"#!/usr/bin/env bash
if [ "$*" = "snapshot {CLUSTER_PREFIX}c-a -o settle.json" ]; then
  puts=$(grep -c '^PUT {profiles}' "$FAKE_LOG" 2> /dev/null)
  waiting=false; [ $(( ${{puts:-0}} % 2 )) = 1 ] && waiting=true
  echo "{{\"source\":{{\"cluster\":{{\"updatesPending\":$waiting}}}}}}" > settle.json
  exit 0
fi
exec "$(dirname "$0")/fake-strata-rules" "$@"
"#
    )
}

/// The one pack of the Kubernetes layer that a profile holds in these tests, with the kubeadm
/// command that `lib.sh` edits.
const KUBERNETES_PACK: &str = r#"[{"name":"kubernetes","tag":"1.36.2","type":"spectro","layer":"k8s",
    "packUid":"k-1","values":"kubeadmconfig:\n  postKubeadmCommands:\n    - 'chmod 600 /var/lib/kubelet/config.yaml'\n"}]"#;

#[test]
fn pending_sh_stage_2_asks_palette_about_the_update_of_an_add_on_manifest_and_it_says_no_repave() {
    let mut stage = baseline_stage();
    stage.wrap_strata(&fake_strata_pending());
    stage.published(
        "ad-1",
        r#"[{"name":"config","tag":"1.0.0","type":"manifest","layer":"addon","packUid":"pk-1","values":""}]"#,
        r#"{"spec":{"packs":[{"spec":{"name":"config","manifests":[
            {"name":"config","uid":"m-1","content":"edited: \"no\"\n"}]}}]}}"#,
    );
    stage.strata(
        "compare cluster:c-a cluster:c-a@pending --repave",
        1,
        "root       aaa -> bbb   CHANGED\npalette    no repave\n",
    );
    stage.strata(
        "compare cluster:c-a cluster:c-a@pending --repave --json",
        1,
        r#"{"paletteRepave":{"clusterUid":"c-a","required":false,"agrees":true}}"#,
    );

    let (_, steps) = stage.run("pending.sh", &["2"]);
    passed(
        &steps,
        &[
            "addon-edit",
            "addon-pending",
            "addon-repave",
            "addon-repave-says",
            "addon-repave-json",
        ],
    );
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    assert!(
        calls.contains("compare cluster:c-a cluster:c-a@pending --repave\n"),
        "the question names the update that waits: {calls}"
    );
}

#[test]
fn pending_sh_stage_6_asks_palette_about_a_kubeadm_command_that_waits_and_closes_the_update() {
    let mut stage = baseline_stage();
    stage.wrap_strata(&fake_strata_pending());
    stage.published("r-1", KUBERNETES_PACK, "{}");
    stage.strata(
        "compare cluster:c-a cluster:c-a@pending --repave",
        1,
        "root       aaa -> bbb   CHANGED\npalette    repave: PackValuesUpdated kubernetes (kubeadmconfig.postKubeadmCommands)\n",
    );
    stage.strata(
        "compare cluster:c-a cluster:c-a@pending --repave --json",
        1,
        r#"{"paletteRepave":{"clusterUid":"c-a","required":true,"agrees":true,"reasons":[
            {"code":"PackValuesUpdated","pack":"kubernetes","keys":["kubeadmconfig.postKubeadmCommands"]}]}}"#,
    );

    let (o, steps) = stage.run("pending.sh", &["6"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "k8s-edit",
            "k8s-pending",
            "k8s-repave",
            "k8s-repave-says",
            "k8s-repave-json",
            "k8s-undo",
            "k8s-undo-none",
            "k8s-baseline-none",
        ],
    );
    let values: Vec<String> = stage
        .sent("PUT", &profile_route("r-1"))
        .iter()
        .map(|b| {
            b["spec"]["template"]["packs"][0]["values"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(values.len(), 2, "the edit and its undo: {values:?}");
    assert!(
        values[0].contains("    - 'echo strata-repave-test'\n") && !values[1].contains("echo"),
        "one more kubeadm command, and then the command as before: {values:?}"
    );
    assert!(
        stage.tofu_calls().contains("apply"),
        "the apply of the baseline writes the text again: {}",
        stage.tofu_calls()
    );
}

/// A `tofu` for template.sh. `output -json` prints `$FAKE_OUTPUTS`. An apply with `cluster=false`
/// copies `$FAKE_OUTPUTS.none` over it, and each other apply copies `$FAKE_OUTPUTS.cluster` over
/// it.
/// The apply of a cluster outside the template fails, as Palette refuses it.
const FAKE_TOFU_TEMPLATE: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_TOFU_LOG"
case "$*" in
  *"output -json"*) cat "$FAKE_OUTPUTS" ;;
  *apply*"template=true -var second_addon=true"*) echo "ClusterCreateWithTemplateProfileForbidden" >&2; exit 1 ;;
  *apply*"cluster=false"*) cp "$FAKE_OUTPUTS.none" "$FAKE_OUTPUTS"; echo "Apply complete! Resources: 0 added." ;;
  *apply*) cp "$FAKE_OUTPUTS.cluster" "$FAKE_OUTPUTS"; echo "Apply complete! Resources: 1 added." ;;
esac
"#;

#[test]
fn template_sh_stage_4_builds_a_cluster_in_the_template_and_asks_the_route_of_the_cluster_and_of_the_template()
 {
    let outputs = |cluster: &str| {
        serde_json::json!({
            "project_uid": "p-1", "cluster_uid": cluster, "template_uid": "t-1",
            "release_profile_uid": "r-1", "addon_profile_uid": "ad-1", "next_profile_uid": "n-1",
            "profile_name": "strata-live-profile", "profile_names": ["strata-live-profile"],
            "csi_reclaim_delete": "reclaimPolicy: Delete",
        })
    };
    let mut stage = Stage::new(outputs(""));
    stage.command("tofu", FAKE_TOFU_TEMPLATE);
    std::fs::write(
        stage.path("outputs.json.none"),
        tofu_output_json(&outputs("")),
    )
    .unwrap();
    std::fs::write(
        stage.path("outputs.json.cluster"),
        tofu_output_json(&outputs("c-t")),
    )
    .unwrap();
    stage.route(
        &cluster_route("c-t"),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"},
            "spec":{"clusterTemplate":{"uid":"t-1","projectUid":"p-1"},
                "clusterProfileTemplates":[{"uid":"r-1"},{"uid":"ad-1"}]}}"#,
    );
    stage.published("n-1", KUBERNETES_PACK, "{}");
    let validate = cluster_validate_repave_route("c-t");
    stage.route(&validate, &no_repave().to_string());
    stage.strata(
        "compare cluster:c-t/strata-live-profile n-1 --repave",
        1,
        "root       aaa -> bbb   CHANGED\n\
         palette    the cluster template t-1 governs the cluster: Palette answers for the template, by profile uid\n\
         palette    repave: PackValuesUpdated kubernetes (kubeadmconfig.postKubeadmCommands)\n",
    );
    stage.strata(
        "compare cluster:c-t/strata-live-profile n-1 --repave --json",
        1,
        r#"{"paletteRepave":{"clusterUid":"c-t","required":true,"agrees":true,
            "reasons":[{"code":"PackValuesUpdated","pack":"kubernetes","keys":["kubeadmconfig.postKubeadmCommands"]}],
            "clusterTemplate":{"uid":"t-1","projectUid":"p-1"}}}"#,
    );

    let (_, steps) = stage.run("template.sh", &[]);
    passed(
        &steps,
        &[
            "in-template-names",
            "in-template-edit",
            "cluster-route",
            "cluster-route-says",
            "template-route",
            "template-route-names",
            "template-route-says",
            "template-route-json",
            "in-template-undo",
        ],
    );

    let applies: Vec<String> = stage
        .tofu_calls()
        .lines()
        .filter(|l| l.contains("apply"))
        .map(str::to_string)
        .collect();
    let built = applies
        .iter()
        .position(|l| l.contains("cluster_in_template=true"))
        .unwrap_or_else(|| panic!("an apply builds the cluster in the template: {applies:?}"));
    assert!(
        applies[built].contains("template=true"),
        "the template must exist: {}",
        applies[built]
    );
    assert!(
        applies[built + 1].contains("cluster=false")
            && applies[built + 1].contains("template=true"),
        "the cluster goes before the next stage, and the template stays: {applies:?}"
    );

    let asked = stage.sent(Method::Post.as_str(), &validate);
    assert_eq!(asked.len(), 1, "the route of the cluster, once: {asked:?}");
    assert_eq!(
        (
            asked[0]["profiles"][0]["uid"].as_str(),
            &asked[0]["profiles"][1]
        ),
        (Some("n-1"), &serde_json::json!({"uid": "ad-1"})),
        "the move from the release version to the next one, with the add-on profile of the cluster"
    );
    let edits: Vec<String> = stage
        .sent("PUT", &profile_route("n-1"))
        .iter()
        .map(|b| {
            b["spec"]["template"]["packs"][0]["values"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(edits.len(), 2, "the edit and its undo: {edits:?}");
    assert!(
        edits[0].contains("echo strata-repave-test") && !edits[1].contains("echo"),
        "one more kubeadm command, then as before: {edits:?}"
    );
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    assert!(
        calls.contains("compare cluster:c-t/strata-live-profile n-1 --repave\n"),
        "strata asks about the move from the cluster: {calls}"
    );
}

/// How the stand-in of a cluster stores the order of its profiles after a `PUT` or a `PATCH` of
/// `/v1/spectroclusters/{uid}/profiles`.
#[derive(Clone, Copy)]
enum StoredOrder {
    /// As the code of Palette does: the profiles that the cluster has keep their order, and each
    /// new uid goes to the end. A `PUT` drops each profile that its body does not name, and a
    /// `PATCH` drops the profile that `replaceWithProfile` names.
    AsPalette,
    /// The order of the body: a `PUT` stores the order of its body. A `PATCH` puts the new uid in
    /// the place of the profile that it replaces.
    AsTheBody,
}

/// The stand-in of the cluster `uid`, named `name`, with the profiles `first` in that order. It
/// answers the document, the summary, and each `PUT` and `PATCH` of the profiles, with `order`. A
/// uid that starts with `r-` is a profile of the type `cluster`, and each other uid an add-on.
fn ordered_cluster(stage: &Stage, uid: &str, name: &str, first: &[&str], order: StoredOrder) {
    let routes = stage.path("routes");
    std::fs::write(
        routes.join(format!("{uid}.uids")),
        serde_json::json!(first).to_string(),
    )
    .unwrap();
    let templates =
        r#"map({uid: ., name: ., type: (if startswith("r-") then "cluster" else "add-on" end)})"#;
    let route = |path: &str| routes.join(format!("{}.sh", Stage::route_key(path)));
    executable(
        &route(&cluster_route(uid)),
        &format!(
            r#"#!/usr/bin/env bash
jq -c '{{metadata: {{uid: "{uid}", name: "{name}"}}, spec: {{clusterProfileTemplates: {templates}}},
  status: {{state: "Running"}}}}' "$FAKE_ROUTES/{uid}.uids"
"#
        ),
    );
    executable(
        &route(&cluster_summary_route(uid)),
        &format!(
            r#"#!/usr/bin/env bash
jq -c '{templates} as $t
  | {{spec: ({{clusterProfileTemplates: $t}} + if $t == [] then {{}} else {{clusterProfileTemplate: $t[0]}} end)}}' \
  "$FAKE_ROUTES/{uid}.uids"
"#
        ),
    );
    let stored = match order {
        StoredOrder::AsPalette => {
            r#"($old | map(select(. as $u | ($gone | index($u)) == null))
         | if $method == "PUT" then map(select(. as $u | ($in | index($u)) != null)) else . end)
       + ($in - $old)"#
        }
        StoredOrder::AsTheBody => {
            r#"if $method == "PUT" then $in
       else ($old | map(. as $u | ([$body.profiles[] | select(.replaceWithProfile == $u) | .uid][0] // $u)))
         + [$body.profiles[] | select((.replaceWithProfile // "") == "") | .uid | select(. as $n | ($old | index($n)) == null)]
       end"#
        }
    };
    let profiles = cluster_profiles_route(uid);
    let key = Stage::route_key(&profiles);
    // the stand-in of curl logs the method of the request before it runs the route
    executable(
        &route(&profiles),
        &format!(
            r#"#!/usr/bin/env bash
method=$(tail -n 1 "$FAKE_LOG" | cut -d' ' -f1)
state="$FAKE_ROUTES/{uid}.uids"
jq -c --arg method "$method" --slurpfile old "$state" '
  . as $body | $old[0] as $old | [.profiles[].uid] as $in | [.profiles[] | .replaceWithProfile // empty] as $gone
  | {stored}' "$FAKE_ROUTES/sent/${{method}}_{key}" > "$state.next" && mv "$state.next" "$state"
echo '{{}}'
"#
        ),
    );
}

/// A stage of `order.sh` 4: cluster A and cluster B run the release version `r-1` and the add-on
/// version `ad-1`. The apply gives cluster B `c-b` and the release version 1.0.2 `r-2`, and the
/// profile of the add is `x-1`.
fn order_append_stage(order: StoredOrder) -> Stage {
    let mut outputs = baseline_outputs();
    outputs["cluster_b_uid"] = serde_json::json!("c-b");
    outputs["registries_profile_uid"] = serde_json::json!("rg-1");
    outputs["os_pack_name"] = serde_json::json!("ubuntu-aws");
    outputs["tagged_profile_uids"] = serde_json::json!({"1.0.2": "r-2"});
    let stage = Stage::new(outputs);
    ordered_cluster(&stage, "c-a", "fred", &["r-1", "ad-1"], order);
    ordered_cluster(
        &stage,
        "c-b",
        "barney",
        &["r-1", "ad-1"],
        StoredOrder::AsPalette,
    );
    for uid in ["r-1", "r-2", "ad-1", "x-1"] {
        let (kind, pack) = if uid.starts_with("r-") {
            ("cluster", "ubuntu-aws")
        } else {
            ("add-on", "strata-live-order")
        };
        stage.route(
            &profile_route(uid),
            &format!(
                r#"{{"metadata":{{"uid":"{uid}","name":"{uid}"}},"spec":{{"published":{{"type":"{kind}",
                    "packs":[{{"name":"{pack}","tag":"24.04","type":"spectro","values":""}}]}}}}}}"#
            ),
        );
        stage.route(&manifests_route(uid), "{}");
    }
    stage.route(&cluster_manifests_route("c-a"), "{}");
    stage.route(PROFILES, r#"{"uid":"x-1"}"#);
    stage.route(&publish_route("x-1"), "{}");
    stage.route(PROFILE_LISTING, r#"{"items":[]}"#);
    stage
}

/// #844: stage 4 of `order.sh` adds a profile to cluster A with a `PUT` that gives it first. Then
/// it sends the `PATCH` of an upgrade of the release version. Against a Palette that keeps the
/// stored order, each judged check passes. The stage returns cluster A to its baseline profiles.
#[test]
fn order_sh_stage_4_adds_a_profile_and_a_new_release_version_and_reads_each_cluster_after_each_step()
 {
    let stage = order_append_stage(StoredOrder::AsPalette);
    let (o, steps) = stage.run("order.sh", &["4"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "append-release",
            "append-profile",
            "append-add",
            "added-last",
            "append-upgrade",
            "upgraded-last",
            "summary-first",
            "summary-addon",
            "control-kept",
            "append-back",
            "append-detach",
            "append-delete",
            "append-baseline",
        ],
    );
    for step in ["before", "added", "upgraded"] {
        for read in ["order-a", "summary-a", "order-b", "summary-b"] {
            passed(&steps, &[format!("{read}-{step}").as_str()]);
        }
    }
    // the add gives the new profile first in the body, and Palette puts it last
    let puts = stage.sent("PUT", &cluster_profiles_route("c-a"));
    let uids = |body: &serde_json::Value| -> Vec<String> {
        body["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["uid"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(uids(&puts[0]), ["x-1", "r-1", "ad-1"]);
    assert_eq!(uids(&puts[1]), ["ad-1", "r-1"], "the detach of the profile");
    // the upgrade and its undo name one profile, and the profile that it replaces
    let patches = stage.sent("PATCH", &cluster_profiles_route("c-a"));
    let replaces: Vec<(Vec<String>, &str)> = patches
        .iter()
        .map(|p| {
            (
                uids(p),
                p["profiles"][0]["replaceWithProfile"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        replaces,
        [
            (vec!["r-2".to_string()], "r-1"),
            (vec!["r-1".to_string()], "r-2")
        ]
    );
    let said = |id: &str| std::fs::read_to_string(stage.path(&format!("out/{id}.out"))).unwrap();
    assert_eq!(
        said("summary-a-upgraded"),
        "{\"spec\":{\"clusterProfileTemplates\":[\
         {\"uid\":\"ad-1\",\"name\":\"ad-1\",\"type\":\"add-on\"},\
         {\"uid\":\"x-1\",\"name\":\"x-1\",\"type\":\"add-on\"},\
         {\"uid\":\"r-2\",\"name\":\"r-2\",\"type\":\"cluster\"}],\
         \"clusterProfileTemplate\":{\"uid\":\"ad-1\",\"name\":\"ad-1\",\"type\":\"add-on\"}}}\n"
    );
    // the apply makes cluster B and 1.0.2 with the content of 1.0.0, and the last one removes both
    let applies: Vec<String> = stage
        .tofu_calls()
        .lines()
        .filter(|l| l.contains("apply"))
        .map(str::to_string)
        .collect();
    assert!(
        applies
            .iter()
            .any(|l| l
                .contains(r#"-var second_cluster=true -var tag_only_versions={"1.0.2"="24.04"}"#)),
        "{applies:?}"
    );
    let last = applies.last().unwrap();
    assert!(
        !last.contains("second_cluster") && !last.contains("tag_only_versions"),
        "{applies:?}"
    );
    let stored = std::fs::read_to_string(stage.path("routes/c-a.uids")).unwrap();
    assert_eq!(
        stored.trim(),
        r#"["ad-1","r-1"]"#,
        "cluster A has its baseline profiles again, with the release profile last"
    );
}

/// #844: against a Palette that stores the order of the body, the two checks of the stored order
/// fail. The checks of the summary and of the control read no order of a body, so they pass.
#[test]
fn order_sh_stage_4_fails_the_checks_of_the_stored_order_when_palette_keeps_the_order_of_the_body()
{
    let stage = order_append_stage(StoredOrder::AsTheBody);
    let (o, steps) = stage.run("order.sh", &["4"]);
    assert_eq!(o.status.code(), Some(1), "{steps}\n{}", text(&o.stderr));
    failed(&steps, &["added-last", "upgraded-last"]);
    passed(
        &steps,
        &["summary-first", "control-kept", "append-baseline"],
    );
}

/// With no argument, `order.sh` runs stages 1 to 3, and stage 4 builds no cluster B. It refuses a
/// stage other than 1 and 4.
#[test]
fn order_sh_runs_stage_4_only_when_its_number_is_given_and_refuses_another_stage() {
    let stage = order_append_stage(StoredOrder::AsPalette);
    let (_, steps) = stage.run("order.sh", &[]);
    for heading in ["== stage 1: ", "== stage 2: ", "== stage 3: "] {
        assert!(steps.contains(heading), "{heading}:\n{steps}");
    }
    assert!(!steps.contains("== stage 4"), "{steps}");
    assert!(
        !stage.tofu_calls().contains("second_cluster"),
        "{}",
        stage.tofu_calls()
    );
    let (o, _) = stage.run("order.sh", &["2"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stdout).contains("examples/live/order.sh [4]"),
        "{}",
        text(&o.stdout)
    );
}

/// The text of a file of the OpenTofu configuration of the live example.
fn terraform_file(name: &str) -> String {
    std::fs::read_to_string(live_script("terraform").join(name)).unwrap()
}

/// The text of the declaration of the variable `name` in `variables.tf` of the module `module` of
/// `examples/live`, such as `terraform`, after its opening brace.
fn variable_declaration(module: &str, name: &str) -> String {
    std::fs::read_to_string(live_script(module).join("variables.tf"))
        .unwrap()
        .split(&format!("variable \"{name}\" {{"))
        .nth(1)
        .unwrap_or_else(|| panic!("variables.tf of {module} declares {name}"))
        .split("\n}\n")
        .next()
        .unwrap()
        .to_string()
}

/// The default of the variable `name` in `variables.tf` of the module `module`, without the quotes
/// of a text. `None` when the variable has no default.
fn variable_default(module: &str, name: &str) -> Option<String> {
    variable_declaration(module, name)
        .lines()
        .find_map(|l| assigned(l, "default"))
        .map(|e| e.trim_matches('"').to_string())
}

/// The values that `var_or_default` of `common.sh` gives for `names`, one on each line, with the file
/// of variables `tfvars`.
fn vars_or_defaults(tfvars: &Path, names: &[&str]) -> String {
    let calls: Vec<String> = names
        .iter()
        .map(|name| format!("var_or_default {name}"))
        .collect();
    common_sh(tfvars, &calls)
}

/// The output of the lines `calls`, which call the functions of `common.sh`, with the file of
/// variables `tfvars`.
fn common_sh(tfvars: &Path, calls: &[String]) -> String {
    let o = Command::new("bash")
        .arg("-c")
        .arg(format!(
            ". '{common}'\n{calls}",
            common = live_script("common.sh").display(),
            calls = calls.join("\n")
        ))
        .env("TFVARS", tfvars)
        .output_locked()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(o.stderr.is_empty(), "{}", text(&o.stderr));
    text(&o.stdout)
}

/// `var_or_default` of `common.sh` gives the value of `terraform.tfvars`, or else the default of
/// `terraform/variables.tf`. So the scripts read the name of each cluster and the region of GCP
/// there, and keep no copy of a default (#1087).
#[test]
fn var_or_default_gives_the_value_of_the_variables_file_or_else_the_default_of_the_module() {
    let dir = tempfile::tempdir().unwrap();
    let names = [
        "cluster_name",
        "second_cluster_name",
        "gcp_region",
        "name_prefix",
    ];
    let tfvars = dir.path().join("terraform.tfvars");
    std::fs::write(&tfvars, "cloud = \"aws\"\n").unwrap();
    let defaults: Vec<String> = names
        .iter()
        .map(|name| variable_default("terraform", name).expect("a default"))
        .collect();
    assert_eq!(
        vars_or_defaults(&tfvars, &names),
        format!("{}\n", defaults.join("\n"))
    );

    std::fs::write(
        &tfvars,
        "cluster_name = \"wilma\"\ngcp_region = \"europe-west1\"\n",
    )
    .unwrap();
    assert_eq!(
        vars_or_defaults(&tfvars, &["cluster_name", "gcp_region"]),
        "wilma\neurope-west1\n"
    );
}

/// The variables that the shell line `line` reads with `var`, such as `cluster_name` of
/// `$(var cluster_name)`. A flag such as `-var cloud=aws` reads none.
fn vars_read_in(line: &str) -> Vec<&str> {
    line.match_indices("var ")
        .filter(|(at, _)| line[..*at].ends_with(['(', ' ', '{']))
        .filter_map(|(at, word)| {
            let name = line[at + word.len()..].split(|c| !name_char(c)).next()?;
            (!name.is_empty()).then_some(name)
        })
        .collect()
}

/// No live script gives a variable that it reads with `var` the default of `terraform/variables.tf`
/// on that line or the next, such as `${cluster_a:-fred}`. `var_or_default` reads the default
/// (#1087).
#[test]
fn no_live_script_copies_the_default_of_a_variable_that_it_reads_with_var() {
    assert_eq!(
        vars_read_in(
            r#"a=$(var cluster_name); b="$( { var name_prefix; } | grep .)" -var cloud=x"#
        ),
        ["cluster_name", "name_prefix"]
    );
    let mut copies = Vec::new();
    for path in walk(&live_script("")) {
        if path.extension().is_none_or(|e| e != "sh") {
            continue;
        }
        let code = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = code_lines(&code).collect();
        for (at, line) in lines.iter().enumerate() {
            let near = [Some(line), lines.get(at + 1)];
            for name in vars_read_in(line) {
                let Some(default) = variable_default("terraform", name).filter(|d| !d.is_empty())
                else {
                    continue;
                };
                let copied = |text: &&str| {
                    text.contains(&format!(":-{default}}}"))
                        || text.contains(&format!("echo {default}"))
                };
                if near.into_iter().flatten().any(copied) {
                    copies.push(format!("{}: {line}", path.display()));
                }
            }
        }
    }
    assert!(copies.is_empty(), "{copies:#?}");
}

/// True when the shell line `line` gives `value` to a variable, as `name=fred` or `${name:-fred}`
/// does. A longer word that starts with `value`, such as `fred-b`, is another value.
fn gives_value(line: &str, value: &str) -> bool {
    ["=", ":-"].iter().any(|op| {
        line.match_indices(&format!("{op}{value}"))
            .any(|(at, found)| {
                line[at + found.len()..]
                    .chars()
                    .next()
                    .is_none_or(|c| !name_char(c) && !['-', '.', '@'].contains(&c))
            })
    })
}

/// No live script gives a variable the default name of a cluster in `terraform/variables.tf`, such
/// as `name=${1:-fred}`. Each script reads the name with `var_or_default` of `common.sh` (#1105).
#[test]
fn no_live_script_gives_a_variable_the_default_name_of_a_cluster_of_the_variables_of_opentofu() {
    assert!(gives_value("name=${1:-fred}", "fred"));
    assert!(gives_value("  name=fred", "fred"));
    assert!(gives_value("echo \"${fred:-fred}\"", "fred"));
    assert!(!gives_value("name=fred-b", "fred"));
    assert!(!gives_value("fred=$(out cluster_names)", "fred"));
    let mut copies = Vec::new();
    for variable in ["cluster_name", "second_cluster_name"] {
        let name = variable_default("terraform", variable).expect("a default");
        for dir in ["examples/live", "deploy"] {
            for path in walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)) {
                if path.extension().is_none_or(|e| e != "sh") {
                    continue;
                }
                let code = std::fs::read_to_string(&path).unwrap();
                for line in code_lines(&code).filter(|line| gives_value(line, &name)) {
                    copies.push(format!("{}: {line}", path.display()));
                }
            }
        }
    }
    assert!(copies.is_empty(), "{copies:#?}");
}

/// The end of each name that OpenTofu builds from `name_prefix` in `terraform/`, after the prefix,
/// such as `-addon` of `${var.name_prefix}-addon`. A name that holds another expression, such as
/// `-oci-${each.key}`, is out.
fn names_after_prefix() -> std::collections::BTreeSet<String> {
    let mark = "${var.name_prefix}";
    let mut names = std::collections::BTreeSet::new();
    for path in walk(&live_script("terraform")) {
        if path.extension().is_none_or(|e| e != "tf") {
            continue;
        }
        let code = std::fs::read_to_string(&path).unwrap();
        for (at, _) in code.match_indices(mark) {
            let rest = &code[at + mark.len()..];
            let end = rest
                .find(|c: char| !name_char(c) && !['-', '/'].contains(&c))
                .unwrap_or(rest.len());
            if end > 0 && !rest[end..].starts_with("${") {
                names.insert(rest[..end].to_string());
            }
        }
    }
    names
}

/// `prefixed_name` of `common.sh` builds a name that OpenTofu builds from `name_prefix`: from the
/// prefix of `terraform.tfvars`, or else from the default of `terraform/variables.tf` (#1120).
#[test]
fn prefixed_name_builds_a_name_of_opentofu_from_name_prefix() {
    let default = variable_default("terraform", "name_prefix").expect("a default");
    let dir = tempfile::tempdir().unwrap();
    let tfvars = dir.path().join("terraform.tfvars");
    for (vars, prefix) in [
        ("", default.as_str()),
        ("name_prefix = \"pebbles\"\n", "pebbles"),
    ] {
        std::fs::write(&tfvars, vars).unwrap();
        let calls = ["prefixed_name addon", "prefixed_name eks"].map(str::to_string);
        assert_eq!(
            common_sh(&tfvars, &calls),
            format!("{prefix}-addon\n{prefix}-eks\n"),
            "{vars:?}"
        );
    }
}

/// With the prefix `pebbles` in `terraform.tfvars`, who.sh names its add-on `pebbles-addon`, as
/// OpenTofu does. So a script takes the name from `prefixed_name`, and not from a copy (#1120).
#[test]
fn who_sh_names_the_add_on_from_the_prefix_of_the_variables_of_opentofu() {
    let mut stage = no_audit_stage();
    let tfvars = stage.path("terraform.tfvars");
    std::fs::write(&tfvars, "name_prefix = \"pebbles\"\n").unwrap();
    stage.env("TFVARS", tfvars.to_str().unwrap());
    stage.run("who.sh", &["3"]);
    let summary = std::fs::read_to_string(stage.path("out/summary.md")).unwrap();
    assert!(summary.contains("`pebbles-addon@1.0.0`"), "{summary}");
}

/// No live script writes a name that OpenTofu builds from `name_prefix`, such as
/// `strata-live-addon`. Each script builds the name with `prefixed_name` of `common.sh` (#1120).
#[test]
fn no_live_script_writes_a_name_that_opentofu_builds_from_name_prefix() {
    let prefix = variable_default("terraform", "name_prefix").expect("a default");
    let names: Vec<String> = names_after_prefix()
        .iter()
        .map(|name| format!("{prefix}{name}"))
        .collect();
    for end in ["-addon", "-profile", "-registries", "-eks"] {
        assert!(names.contains(&format!("{prefix}{end}")), "{names:?}");
    }
    let mut copies = Vec::new();
    for dir in ["examples/live", "deploy"] {
        for path in walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)) {
            if path.extension().is_none_or(|e| e != "sh") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            for line in code_lines(&code) {
                if names.iter().any(|name| whole_word(line, name, &['-'])) {
                    copies.push(format!("{}: {line}", path.display()));
                }
            }
        }
    }
    assert!(copies.is_empty(), "{copies:#?}");
}

/// The inventory scripts and the recovery script of an EKS cluster run no strata, so they source
/// `common.sh` alone. With no name, each one takes the name of cluster A from `terraform.tfvars`,
/// or else from the default of `cluster_name` in `terraform/variables.tf` (#1105).
#[test]
fn the_inventory_and_recovery_scripts_take_the_name_of_cluster_a_from_the_variables_of_opentofu() {
    let default = variable_default("terraform", "cluster_name").expect("a default");
    for (tfvars, name) in [
        ("", default.as_str()),
        ("cluster_name = \"wilma\"\n", "wilma"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let vars = dir.path().join("terraform.tfvars");
        std::fs::write(&vars, tfvars).unwrap();
        let vars = vars.display().to_string();
        for (script, call) in [
            ("aws-inventory.sh", format!("cluster/{name}")),
            ("aws-cleanup.sh", format!("cluster/{name}")),
            ("eks-nodegroups.sh", format!("--cluster-name {name} ")),
        ] {
            let (o, calls) = with_empty_aws(script, &[], &[("TFVARS", &vars)]);
            assert!(
                calls.contains(&call),
                "{script} with {tfvars:?} does not call {call:?}: {}\n{calls}",
                text(&o.stderr)
            );
        }
        let bin = fake_bin(dir.path(), &[("gcloud", LOGGING_TOOL)]);
        let log = dir.path().join("gcloud.log");
        let o = Command::new("bash")
            .arg(live_script("gcp-inventory.sh"))
            .arg("p-1")
            .env("PATH", path_with(&bin))
            .env("TFVARS", &vars)
            .env("FAKE_LOG", &log)
            .output_locked()
            .unwrap();
        let calls = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(
            calls.contains(&format!("^{name} ")),
            "gcp-inventory.sh with {tfvars:?} does not read {name}: {}\n{calls}",
            text(&o.stderr)
        );
    }
}

/// The start of the block of the provider `spectrocloud/spectrocloud` in `required_providers` of a
/// module of the live example.
const REQUIRED_PROVIDER: &str = "spectrocloud = {";
/// The start of the block of the provider `spectrocloud/spectrocloud` in a lock file of OpenTofu.
const LOCKED_PROVIDER: &str = "provider \"registry.opentofu.org/spectrocloud/spectrocloud\" {";
/// The file of the module of `version-states.sh` that pins the provider.
const VERSION_MODULE_MAIN: &str = "terraform-version/main.tf";

/// The text that the block of the provider in `text` gives to `key`, with no quotes. `start` is
/// the start of the block: [`REQUIRED_PROVIDER`] or [`LOCKED_PROVIDER`].
fn provider_setting(text: &str, start: &str, key: &str) -> Option<String> {
    let block = text.split(start).nth(1)?.split('}').next()?;
    block
        .lines()
        .find_map(|l| assigned(l, key))
        .map(|value| value.trim_matches('"').to_string())
}

/// The test reads the version of the provider `spectrocloud/spectrocloud` in `terraform/`,
/// `terraform-platform/`, and `terraform-version/`, and in each lock file that the repository
/// holds. It also reads the section of the provider in `live-runs.md`.
#[test]
fn each_module_of_the_live_example_pins_the_provider_version_that_live_runs_md_names() {
    let pins = [
        ("terraform/versions.tf", REQUIRED_PROVIDER, "version"),
        (
            "terraform-platform/versions.tf",
            REQUIRED_PROVIDER,
            "version",
        ),
        (VERSION_MODULE_MAIN, REQUIRED_PROVIDER, "version"),
        ("terraform/.terraform.lock.hcl", LOCKED_PROVIDER, "version"),
        (
            "terraform/.terraform.lock.hcl",
            LOCKED_PROVIDER,
            "constraints",
        ),
        (
            "terraform-platform/.terraform.lock.hcl",
            LOCKED_PROVIDER,
            "version",
        ),
        (
            "terraform-platform/.terraform.lock.hcl",
            LOCKED_PROVIDER,
            "constraints",
        ),
    ];
    let found: Vec<String> = pins
        .iter()
        .map(|(file, start, key)| {
            let text = std::fs::read_to_string(live_script(file)).unwrap();
            provider_setting(&text, start, key)
                .unwrap_or_else(|| panic!("{file} gives no {key} to the provider"))
        })
        .collect();
    let version = &found[0];
    for ((file, _, key), pin) in pins.iter().zip(&found) {
        assert_eq!(pin, version, "the {key} of the provider in {file}");
    }

    let section = page_section(&book_file(LIVE_RUNS_PAGE), "## The release of the provider");
    assert!(
        section.contains(&format!("pins the Spectro Cloud provider at {version}.")),
        "{section}"
    );
}

/// A `tofu` that keeps the lock file of a module as `tofu init` does. `init` refuses a lock file of
/// another version than `$FAKE_PIN` with exit 1, unless the command has `-upgrade`. Then it writes
/// `$FAKE_PIN` in the lock file that the test gives the module. `output -json` prints
/// `$FAKE_OUTPUTS`, and each other command passes with no output. It logs each command to
/// `$FAKE_TOFU_LOG`.
const FAKE_TOFU_LOCK: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_TOFU_LOG"
lock=${1#-chdir=}/.terraform.lock.hcl
case "${2-}" in
  output) [ "${3-}" != -json ] || cat "$FAKE_OUTPUTS" ;;
  init)
    locked=$(sed -n 's/^  version *= "\(.*\)"$/\1/p' "$lock")
    if [ "$locked" != "$FAKE_PIN" ] && [[ " $* " != *" -upgrade "* ]]; then
      echo "Error: the locked provider $locked does not match the version constraint $FAKE_PIN" >&2
      exit 1
    fi
    sed -E 's/^(  (version|constraints) *= )".*"$/\1"'"$FAKE_PIN"'"/' "$lock" > "$lock.new"
    mv "$lock.new" "$lock"
    ;;
esac
"#;

/// #1155: Git ignores the lock file of `terraform-version/`, so a lab keeps the lock file of its
/// last run. After a change of the pin, that file holds an older version of the provider. The
/// stand-in refuses it to a plain `tofu init`, as `tofu` does. `version-states.sh` gets past its
/// `tofu init` and applies, and the lock file then holds the version that the module pins.
#[test]
fn version_states_sh_installs_the_pinned_provider_over_a_lock_file_of_an_older_version() {
    let pin = provider_setting(
        &std::fs::read_to_string(live_script(VERSION_MODULE_MAIN)).unwrap(),
        REQUIRED_PROVIDER,
        "version",
    )
    .expect("the module pins the provider");
    let older = "0.1.0";
    assert_ne!(pin, older);

    let mut stage = Stage::new(serde_json::json!({"project_uid": "p-1", "cluster_uid": "c-a"}));
    let tfvars = stage.path("terraform.tfvars");
    std::fs::write(&tfvars, "palette_project = \"lab\"\n").unwrap();
    stage.env("TFVARS", tfvars.to_str().unwrap());
    stage.env("FAKE_PIN", &pin);
    stage.command("tofu", FAKE_TOFU_LOCK);
    let live = stage.copy_live();
    executable(&live.join("baseline.sh"), "#!/usr/bin/env bash\nexit 0\n");
    let module = live
        .join(VERSION_MODULE_MAIN)
        .parent()
        .unwrap()
        .to_path_buf();
    std::fs::create_dir_all(&module).unwrap();
    let lock = module.join(".terraform.lock.hcl");
    std::fs::write(
        &lock,
        format!(
            "{LOCKED_PROVIDER}\n  version     = \"{older}\"\n  constraints = \"{older}\"\n}}\n"
        ),
    )
    .unwrap();
    let locked = |key: &str| {
        provider_setting(
            &std::fs::read_to_string(&lock).unwrap(),
            LOCKED_PROVIDER,
            key,
        )
    };

    let plain = Command::new(stage.path("bin/tofu"))
        .arg(format!("-chdir={}", module.display()))
        .args(["init", "-input=false"])
        .env("FAKE_PIN", &pin)
        .env("FAKE_TOFU_LOG", stage.path("plain.log"))
        .output_locked()
        .unwrap();
    assert_eq!(plain.status.code(), Some(1), "{}", text(&plain.stderr));
    assert_eq!(locked("version").as_deref(), Some(older));

    let (_, steps) = stage.run("version-states.sh", &[]);
    passed(&steps, &["init", "apply-1"]);
    for key in ["version", "constraints"] {
        assert_eq!(locked(key).as_deref(), Some(pin.as_str()), "{key}");
    }
}

/// The scripts name the registry of the lab with `public_repo` in `lib.sh`, and OpenTofu makes the
/// registry with the default of the variable `registry_name`. A lab that names its registry in
/// another way changes both, and this test fails when only one changes.
#[test]
fn the_registry_of_the_lab_has_one_name_in_lib_sh_and_in_the_variables_of_the_configuration() {
    let lib = std::fs::read_to_string(live_script("lib.sh")).unwrap();
    let in_lib = lib
        .lines()
        .find_map(|l| l.strip_prefix("public_repo="))
        .map(|name| name.trim_matches('"'))
        .expect("lib.sh names the registry of the lab");
    assert!(!in_lib.is_empty());
    assert_eq!(
        variable_default("terraform", "registry_name").as_deref(),
        Some(in_lib),
        "lib.sh and variables.tf name the registry of the lab in two ways"
    );
}

/// #1053: `terraform/` and `terraform-platform/` each declare `packs_from_oci` and
/// `move_registry_name`. `platform-lib.sh` gives `terraform/terraform.tfvars` to each command of the
/// platform, so one line in that file sets a variable in both. The test reads the default of each
/// variable in both modules. It also reads the file that `platform-lib.sh` gives.
#[test]
fn both_modules_give_packs_from_oci_and_its_registry_one_default() {
    for name in ["packs_from_oci", "move_registry_name"] {
        let lab = variable_default("terraform", name);
        assert!(lab.as_deref().is_some_and(|d| !d.is_empty()), "{name}");
        assert_eq!(
            variable_default("terraform-platform", name),
            lab,
            "{name} has two defaults"
        );
    }
    assert_eq!(
        variable_default("terraform", "packs_from_oci").as_deref(),
        Some("false")
    );
    let lib = std::fs::read_to_string(live_script("platform-lib.sh")).unwrap();
    assert!(
        lib.contains("-var-file=$live/terraform/terraform.tfvars"),
        "platform-lib.sh gives the platform no terraform/terraform.tfvars"
    );
}

#[test]
fn a_cluster_in_the_cluster_template_gets_a_time_zone_because_palette_refuses_it_without_one() {
    let default =
        variable_default("terraform", "cluster_timezone").expect("cluster_timezone has a default");
    let default = default.as_str();
    assert!(
        !default.is_empty() && !default.contains(' '),
        "the default is a name of the IANA time zone database: {default:?}"
    );

    // The clouds whose cluster resource takes a cluster template: variables.tf says aws and gcp.
    let templated: Vec<String> = terraform_files()
        .into_iter()
        .filter(|(name, text)| {
            name.starts_with("cloud-") && text.contains("dynamic \"cluster_template\"")
        })
        .map(|(name, _)| name)
        .collect();
    assert_eq!(templated, ["cloud-aws.tf", "cloud-gcp.tf"]);
    for name in templated {
        assert!(
            terraform_file(&name).contains(
                "cluster_timezone = var.cluster_in_template ? var.cluster_timezone : null"
            ),
            "{name}: the cluster in the template has a time zone, and the other clusters keep theirs"
        );
    }
}

// ---- the standing profiles of the contract run (#531) ----------------------------------------

/// One `resource` or `data` block of the OpenTofu module of the live example.
struct TfBlock {
    file: String,
    is_data: bool,
    ty: String,
    name: String,
    body: String,
}

impl TfBlock {
    /// The address of the block, such as `aws_ecr_repository.pack` or `data.aws_ami.ubuntu`.
    fn address(&self) -> String {
        let address = format!("{}.{}", self.ty, self.name);
        if self.is_data {
            format!("data.{address}")
        } else {
            address
        }
    }

    /// The expression of the `count` or of the `for_each` of the block, if the block has one.
    fn selector(&self) -> Option<&str> {
        self.body.lines().find_map(|line| {
            let line = line.strip_prefix("  ").filter(|l| !l.starts_with(' '))?;
            assigned(line, "count").or_else(|| assigned(line, "for_each"))
        })
    }

    /// Whether the body of the block names the object at `address`, and not another object whose
    /// address starts with the same text.
    fn names(&self, address: &str) -> bool {
        self.body.match_indices(address).any(|(at, _)| {
            let before = self.body[..at].chars().next_back();
            let after = self.body[at + address.len()..].chars().next();
            !before.is_some_and(|c| name_char(c) || c == '.') && !after.is_some_and(name_char)
        })
    }
}

/// The `resource` and `data` blocks of one file. A block starts at a line such as
/// `resource "type" "name" {`. It ends at the next line that is a `}` alone, as `tofu fmt` writes
/// it.
fn tf_blocks(file: &str, text: &str) -> Vec<TfBlock> {
    let mut blocks = Vec::new();
    let mut open: Option<TfBlock> = None;
    for line in text.lines() {
        if let Some(block) = open.as_mut() {
            if line == "}" {
                blocks.extend(open.take());
            } else {
                block.body.push_str(line);
                block.body.push('\n');
            }
        } else if let [kind @ ("resource" | "data"), ty, name, "{"] =
            line.split_whitespace().collect::<Vec<_>>().as_slice()
        {
            open = Some(TfBlock {
                file: file.to_string(),
                is_data: *kind == "data",
                ty: ty.trim_matches('"').to_string(),
                name: name.trim_matches('"').to_string(),
                body: String::new(),
            });
        }
    }
    blocks
}

/// The name and the text of each file of the module, in the order of the names.
fn terraform_files() -> Vec<(String, String)> {
    let mut names: Vec<String> = std::fs::read_dir(live_script("terraform"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".tf"))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let text = terraform_file(&name);
            (name, text)
        })
        .collect()
}

/// The expression of a line `name = expression`, when the line gives a value to `name`.
fn assigned<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let (key, expression) = line.split_once('=')?;
    (key.trim() == name).then(|| expression.trim())
}

/// The expression that a line `  name = expression` gives to the local `name`.
fn local_expression<'a>(files: &'a [(String, String)], name: &str) -> Option<&'a str> {
    files
        .iter()
        .flat_map(|(_, text)| text.lines())
        .find_map(|line| assigned(line.strip_prefix("  ")?, name))
}

/// Whether `expression` reads the variable `own_registries`, itself or through a local.
fn reads_the_switch(files: &[(String, String)], expression: &str, seen: &mut Vec<String>) -> bool {
    if expression.contains("var.own_registries") {
        return true;
    }
    for (at, _) in expression.match_indices("local.") {
        let local: String = expression[at + "local.".len()..]
            .chars()
            .take_while(|c| name_char(*c))
            .collect();
        if seen.contains(&local) {
            continue;
        }
        seen.push(local.clone());
        if local_expression(files, &local).is_some_and(|e| reads_the_switch(files, e, seen)) {
            return true;
        }
    }
    false
}

/// The blocks that make an AWS object or a Palette registry. The cloud account of an EKS cluster
/// is the one exception: `cloud-eks.tf` counts it by `var.cloud`, and the standing set sets the
/// cloud `aws`.
fn registry_blocks(files: &[(String, String)]) -> Vec<TfBlock> {
    files
        .iter()
        .flat_map(|(file, text)| tf_blocks(file, text))
        .filter(|b| {
            let makes = b.ty.starts_with("aws_")
                || (!b.is_data && b.ty.starts_with("spectrocloud_registry_"));
            makes && !(b.file == "cloud-eks.tf" && b.selector().is_some())
        })
        .collect()
}

/// The addresses of the blocks that make an AWS object or a Palette registry, and the faults. A
/// fault is a block that does not count by the switch `own_registries`.
fn registry_blocks_by_the_switch(files: &[(String, String)]) -> (Vec<String>, Vec<String>) {
    let blocks = registry_blocks(files);
    let faults = blocks
        .iter()
        .filter(|b| {
            !b.selector()
                .is_some_and(|s| reads_the_switch(files, s, &mut Vec::new()))
        })
        .map(|b| format!("{} ({})", b.address(), b.file))
        .collect();
    (blocks.iter().map(TfBlock::address).collect(), faults)
}

/// The addresses of the other blocks that name an object of `registry_blocks`, and the faults: a
/// block that does not count by the switch.
fn blocks_that_need_a_registry(files: &[(String, String)]) -> (Vec<String>, Vec<String>) {
    let own: Vec<String> = registry_blocks(files)
        .iter()
        .map(TfBlock::address)
        .collect();
    let mut needing = Vec::new();
    let mut faults = Vec::new();
    for block in files.iter().flat_map(|(file, text)| tf_blocks(file, text)) {
        if own.contains(&block.address()) || !own.iter().any(|a| block.names(a)) {
            continue;
        }
        needing.push(block.address());
        let by_the_switch = block
            .selector()
            .is_some_and(|s| reads_the_switch(files, s, &mut Vec::new()));
        if !by_the_switch {
            faults.push(format!("{} ({})", block.address(), block.file));
        }
    }
    (needing, faults)
}

/// The files of the module with the first `from` of `file` changed to `to`.
fn mutated(file: &str, from: &str, to: &str) -> Vec<(String, String)> {
    terraform_files()
        .into_iter()
        .map(|(name, text)| {
            let text = if name == file {
                assert!(text.contains(from), "{file} holds {from:?}");
                text.replacen(from, to, 1)
            } else {
                text
            };
            (name, text)
        })
        .collect()
}

#[test]
fn each_aws_object_and_each_palette_registry_of_the_live_module_counts_by_own_registries() {
    let (made, faults) = registry_blocks_by_the_switch(&terraform_files());
    assert!(faults.is_empty(), "no count by the switch: {faults:?}");
    for address in [
        "data.aws_caller_identity.this",
        "aws_ecr_repository.pack",
        "aws_ecr_repository.dep",
        "aws_ecr_repository.chart",
        "aws_iam_user.registry",
        "aws_iam_access_key.registry",
        "aws_iam_user_policy.registry_read",
        "data.aws_iam_policy_document.registry_read",
        "spectrocloud_registry_oci.pack",
        "spectrocloud_registry_oci.helm",
        "aws_instance.kinds",
        "spectrocloud_registry_helm.kinds_charts",
        "spectrocloud_registry_oci.kinds",
    ] {
        assert!(made.iter().any(|a| a == address), "{address} in {made:?}");
    }
}

#[test]
fn a_resource_with_no_count_by_the_switch_fails_the_check_of_the_live_module() {
    let files = mutated("registry.tf", "  count                = local.own\n", "");
    let (_, faults) = registry_blocks_by_the_switch(&files);
    assert_eq!(faults, ["aws_ecr_repository.pack (registry.tf)"]);

    // the registry kinds count by `local.kinds`, which must read the switch too
    let files = mutated(
        "registry-kinds.tf",
        "var.registry_kinds && var.own_registries",
        "var.registry_kinds",
    );
    let (_, faults) = registry_blocks_by_the_switch(&files);
    assert!(
        faults.contains(&"aws_vpc.kinds (registry-kinds.tf)".to_string())
            && faults.contains(&"spectrocloud_registry_oci.kinds (registry-kinds.tf)".to_string()),
        "{faults:?}"
    );
}

#[test]
fn each_profile_that_needs_an_own_registry_counts_by_own_registries() {
    let (needing, faults) = blocks_that_need_a_registry(&terraform_files());
    assert!(faults.is_empty(), "no count by the switch: {faults:?}");
    for address in [
        "spectrocloud_cluster_profile.owned",
        "spectrocloud_cluster_profile.dep",
        "spectrocloud_cluster_profile.owned_helm",
        "data.spectrocloud_pack.owned",
        "data.spectrocloud_pack.requiring",
        "data.spectrocloud_pack.dep",
        "data.spectrocloud_pack.owned_chart",
    ] {
        assert!(
            needing.iter().any(|a| a == address),
            "{address} in {needing:?}"
        );
    }

    let files = mutated(
        "main.tf",
        "count        = var.owned_chart_profile ? local.own : 0",
        "count        = var.owned_chart_profile ? 1 : 0",
    );
    let (_, faults) = blocks_that_need_a_registry(&files);
    assert_eq!(faults, ["data.spectrocloud_pack.owned_chart (main.tf)"]);
}

#[test]
fn the_switch_own_registries_defaults_to_true_and_no_recipe_of_the_live_example_sets_it() {
    let declaration = variable_declaration("terraform", "own_registries");
    assert!(declaration.contains("type        = bool"), "{declaration}");
    assert_eq!(
        variable_default("terraform", "own_registries").as_deref(),
        Some("true"),
        "the default makes the registries, as the module did before the switch"
    );

    // A recipe sets a variable with -var, in the justfile or in a script. Only the script of the
    // standing set sets the switch to `false`.
    assert!(
        !repo_file("justfile").contains("own_registries"),
        "the justfile sets no switch: the script does"
    );
    let mut setters = Vec::new();
    for entry in std::fs::read_dir(live_script("")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "sh")
            && std::fs::read_to_string(&path)
                .unwrap()
                .contains("own_registries")
        {
            setters.push(path.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    assert_eq!(setters, ["contract-profiles.sh"]);
    assert!(!terraform_file("terraform.tfvars.example").contains("own_registries"));
}

/// A tree with `contract-profiles.sh`, the `common.sh` that it sources, and `tf.sh`, and a `tofu`
/// that logs its arguments to `FAKE_LOG`. The state file of the set is where the script puts it in
/// this tree.
struct StandingSet {
    dir: tempfile::TempDir,
}

impl StandingSet {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let live = dir.path().join("tree/examples/live");
        std::fs::create_dir_all(live.join("terraform")).unwrap();
        copy_scripts(
            &dir.path().join("tree"),
            &[
                "examples/live/contract-profiles.sh",
                "examples/live/common.sh",
                "examples/live/tf.sh",
            ],
        );
        fake_bin(dir.path(), &[("tofu", LOGGING_TOOL)]);
        std::fs::create_dir(dir.path().join("home")).unwrap();
        StandingSet { dir }
    }

    fn terraform(&self) -> PathBuf {
        self.dir.path().join("tree/examples/live/terraform")
    }

    fn state(&self) -> PathBuf {
        self.terraform().join("contract.tfstate")
    }

    fn run(&self, argument: &str, envs: &[(&str, &str)]) -> Output {
        Command::new("bash")
            .arg(
                self.dir
                    .path()
                    .join("tree/examples/live/contract-profiles.sh"),
            )
            .arg(argument)
            .env("PATH", path_with(&self.dir.path().join("bin")))
            .env("HOME", self.dir.path().join("home"))
            .env("PALETTE_API_KEY", "a-key-that-no-line-shows")
            .env_remove("SPECTROCLOUD_APIKEY")
            .env_remove("SPECTROCLOUD_HOST")
            .env_remove("PALETTE_API")
            .env("FAKE_LOG", self.dir.path().join("calls.log"))
            .envs(envs.iter().copied())
            .output_locked()
            .unwrap()
    }

    fn calls(&self) -> Vec<String> {
        calls_in(&self.dir.path().join("calls.log"))
    }
}

/// The arguments that make the standing set: the prefix, the cloud, no cluster, and no own
/// registry.
const STANDING_VARIABLES: &str =
    "-var name_prefix=strata-contract -var cloud=aws -var cluster=false -var own_registries=false";

#[test]
fn contract_profiles_up_applies_the_module_with_the_prefix_no_cluster_no_own_registry_and_a_state_of_its_own()
 {
    let set = StandingSet::new();
    let o = set.run("up", &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let chdir = format!("-chdir={}", set.terraform().display());
    assert_eq!(
        set.calls(),
        [
            format!("tofu {chdir} init -input=false"),
            format!(
                "tofu {chdir} apply -parallelism=1 -state={} {STANDING_VARIABLES}",
                set.state().display()
            ),
        ]
    );
    for output in [&o.stdout, &o.stderr] {
        assert!(!text(output).contains("a-key-that-no-line-shows"));
    }

    // The state is not terraform.tfstate, the file that tofu reads with no -state. live-up and
    // live-down read that file, so they never read the set.
    assert_ne!(set.state().file_name().unwrap(), "terraform.tfstate");
    for name in ["live-up", "live-down", "live-profiles"] {
        for line in recipe(name) {
            assert!(
                !line.contains("-state") && !line.contains("contract"),
                "{name} reads the default state: {line}"
            );
        }
    }
    assert_eq!(
        recipe("contract-profiles action"),
        ["examples/live/contract-profiles.sh {{action}}"]
    );
}

#[test]
fn contract_profiles_down_destroys_what_up_made_with_the_same_variables_and_the_same_state() {
    let set = StandingSet::new();
    let o = set.run("down", &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(
        set.calls(),
        [format!(
            "tofu -chdir={} destroy -parallelism=1 -state={} {STANDING_VARIABLES}",
            set.terraform().display(),
            set.state().display()
        )]
    );
}

/// Run the lines of the recipe `live-down` in the root of the repository. The stand-in `tofu` gives
/// `outputs` to `output -json`, and the stand-in of Palette lists the profile `strata-live-addon`.
/// Gives the output, each command of OpenTofu, and each request to Palette.
fn run_live_down(outputs: &str) -> (Output, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let tofu = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_TOFU_LOG"
case "$*" in *"output -json"*) cat "$FAKE_OUTPUTS" ;; esac
"#;
    let routes = dir.path().join("routes");
    std::fs::create_dir_all(&routes).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(PROFILE_LISTING)),
        r#"{"items":[{"metadata":{"name":"strata-live-addon","uid":"ad-1"}}]}"#,
    )
    .unwrap();
    std::fs::write(dir.path().join("outputs.json"), outputs).unwrap();
    for file in ["tofu.log", "curl.log"] {
        std::fs::write(dir.path().join(file), "").unwrap();
    }
    let script = dir.path().join("live-down");
    std::fs::write(&script, recipe("live-down").join("\n") + "\n").unwrap();
    let files = [
        ("FAKE_OUTPUTS", dir.path().join("outputs.json")),
        ("FAKE_TOFU_LOG", dir.path().join("tofu.log")),
    ]
    .map(|(key, path)| (key, path.display().to_string()));
    let env: Vec<(&str, &str)> = files.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut c = live_command(&script, &[], dir.path(), &env);
    fake_bin(dir.path(), &[("tofu", tofu)]);
    let o = c
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output_locked()
        .unwrap();
    let read = |file: &str| std::fs::read_to_string(dir.path().join(file)).unwrap();
    (o, read("tofu.log"), read("curl.log"))
}

/// #970: after a full `--down`, the state holds no output. `just live-down` then destroys the empty
/// state, deletes no profile, and exits 0. With the outputs of the example, it deletes each version
/// of each profile name that the state names, in the project of the state.
#[test]
fn live_down_deletes_no_profile_when_the_state_names_none() {
    let (o, tofu, curl) = run_live_down("{}");
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        tofu.lines().any(|l| l.contains(" destroy ")),
        "the destroy runs: {tofu}"
    );
    assert_eq!(curl, "", "no request to Palette");

    let outputs = tofu_output_json(&serde_json::json!({
        "project_uid": "p-1", "profile_names": ["strata-live-addon"],
    }));
    let (o, _, curl) = run_live_down(&outputs);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(
        curl,
        format!(
            "{} {PROFILE_LISTING}\nDELETE {}\n",
            Method::Get.as_str(),
            profile_route("ad-1")
        ),
    );
}

#[test]
fn contract_profiles_status_lists_the_state_and_exits_1_while_the_set_holds_no_resource() {
    let set = StandingSet::new();
    let o = set.run("status", &[]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("holds no resource"));
    assert!(set.calls().is_empty(), "no state file: no call of tofu");

    std::fs::write(set.state(), "{}").unwrap();
    let o = set.run("status", &[("FAKE_OUT", "")]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("holds no resource"));

    let o = set.run(
        "status",
        &[(
            "FAKE_OUT",
            "spectrocloud_cluster_profile.release\nspectrocloud_cluster_profile.addon\n",
        )],
    );
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert_eq!(
        text(&o.stdout),
        "spectrocloud_cluster_profile.release\nspectrocloud_cluster_profile.addon\n"
    );
    assert_eq!(
        set.calls().last().unwrap(),
        &format!(
            "tofu -chdir={} state list -state={}",
            set.terraform().display(),
            set.state().display()
        )
    );
}

#[test]
fn contract_profiles_sh_refuses_an_argument_that_is_not_up_down_or_status() {
    let set = StandingSet::new();
    let o = set.run("destroy", &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("up, down, or status"),
        "{}",
        text(&o.stderr)
    );
    assert!(set.calls().is_empty());
}

/// The statements of the live scripts that list the profiles of the project. They are a call of
/// `strata list` for profiles and a request of the listing route of Palette. A statement ends at
/// the first line that does not end with a backslash.
fn listings_of_profiles() -> Vec<(String, String)> {
    // the path of the profile search is also the start of the profile listing
    let route = PROFILE_SEARCH.split('?').next().unwrap_or_default();
    let mut listings = Vec::new();
    for entry in std::fs::read_dir(live_script("")).unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|e| e == "sh") {
            continue;
        }
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let source = std::fs::read_to_string(&path).unwrap();
        let mut lines = code_lines(&source);
        while let Some(line) = lines.next() {
            let strata_list =
                line.contains("$strata\" list ") || line.contains("$strata\\\" list ");
            let others = ["list clusters", "list filters", "list projects"];
            if !(strata_list && !others.iter().any(|o| line.contains(o)) || line.contains(route)) {
                continue;
            }
            let mut statement = line.to_string();
            let mut last = line;
            while last.ends_with('\\') {
                let Some(next) = lines.next() else { break };
                statement.push('\n');
                statement.push_str(next);
                last = next;
            }
            listings.push((file.clone(), statement));
        }
    }
    listings
}

#[test]
fn each_live_script_that_lists_the_profiles_of_the_project_matches_them_by_name_or_uid() {
    // The script saves the listing, or checks it with an exit code. The next command reads it by
    // uid or by name. In baseline.sh, it selects by each name of the profile_names output. In
    // loop.sh, it selects by the uid of the release. In template.sh, it selects by the uid of the
    // linked version.
    let matched_later = [
        ("baseline.sh", "list profiles --json >"),
        ("loop.sh", "list --pack \"$pack\" --json"),
        ("template.sh", "list profiles --detail --json"),
    ];
    let matches = [".name ==", ".uid ==", "index(", "grep -qE '^  $"];
    let listings = listings_of_profiles();
    let mut unmatched = Vec::new();
    for (file, statement) in &listings {
        let later = matched_later
            .iter()
            .any(|(f, needle)| f == file && statement.contains(needle));
        if !later && !matches.iter().any(|m| statement.contains(m)) {
            unmatched.push(format!("{file}: {statement}"));
        }
    }
    assert!(
        unmatched.is_empty(),
        "no match by name or uid:\n{}",
        unmatched.join("\n")
    );
    for (file, needle) in matched_later {
        assert!(
            listings
                .iter()
                .any(|(f, s)| f == file && s.contains(needle)),
            "{file} lists the profiles with {needle:?}"
        );
    }
    // a script that lists each profile of the project and counts them has no place in this list
    assert!(listings.len() >= 20, "{} listings", listings.len());
}

#[test]
fn registry_move_nodes_sh_moves_the_os_pack_of_the_release_and_cluster_a_takes_it() {
    let mut stage = Stage::new(baseline_outputs());
    stage.env("WATCH_MINUTES", "0");
    stage.route(
        &cluster_route("c-a"),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"},"spec":{"cloudType":"aws",
            "cloudConfigRef":{"uid":"cc-1"},"clusterProfileTemplates":[{"uid":"r-1"}]}}"#,
    );
    stage.route(
        &cloud_config_route(Cloud::Aws.as_str(), "cc-1"),
        r#"{"spec":{"machinePoolConfig":[]}}"#,
    );
    stage.route(&cluster_manifests_route("c-a"), "{}");
    stage.route(&cluster_profiles_route("c-a"), "{}");
    stage.route(
        &profile_route("r-1"),
        r#"{"metadata":{"uid":"r-1"},"spec":{"published":{"packs":[{"name":"ubuntu-aws","tag":"24.04","type":"oci"}]}}}"#,
    );
    stage.route(&manifests_route("r-1"), "{}");
    std::fs::create_dir_all(stage.path("out")).unwrap();
    std::fs::write(
        stage.path("out/release-0.json"),
        r#"{"packs":[{"layer":"os","version":"24.04","values":"os: values\n","registryUid":"reg-a","type":"spectro"}]}"#,
    )
    .unwrap();
    stage.strata(
        "snapshot r-1 -o release-moved.json",
        0,
        r#"{"source":{"uid":"r-1"},"packs":[{"layer":"os","version":"24.04","values":"os: values\n","registryUid":"reg-b","type":"oci"}]}"#,
    );
    stage.strata(
        "compare cluster:c-a/strata-live-profile r-1 --repave --json",
        1,
        r#"{"packs":[{"key":"os/ubuntu-aws","impact":{"level":"repave"}}],"paletteRepave":{"required":false,"reasons":[]}}"#,
    );
    stage.strata(
        "snapshot cluster:c-a -o cluster-moved.json",
        0,
        r#"{"packs":[{"layer":"os","registryUid":"reg-b"}]}"#,
    );
    stage.strata(
        "snapshot cluster:c-a",
        0,
        r#"{"source":{"cluster":{"repavePending":false}}}"#,
    );

    let (o, steps) = stage.run("registry-move-nodes.sh", &["2"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "move-record",
            "move-same-uid",
            "move-identity",
            "take",
            "after-record",
            "after-runs",
            "undo-take",
            "undo-baseline",
        ],
    );
    seen(
        &steps,
        &[
            "move-compare",
            "move-impact",
            "move-palette",
            "move-reasons",
            "replaced",
            "waits",
        ],
    );
    let applies: Vec<&str> = stage
        .tofu_calls()
        .lines()
        .filter(|l| l.contains("apply"))
        .map(|l| {
            if l.contains("move_os_registry=true") {
                "move"
            } else {
                "back"
            }
        })
        .collect();
    assert_eq!(applies, ["move", "back"], "{}", stage.tofu_calls());
    assert_eq!(
        stage.sent("PUT", &cluster_profiles_route("c-a")).len(),
        2,
        "cluster A takes the move, then the release back"
    );
}

#[test]
fn registry_move_nodes_sh_stops_before_the_undo_when_a_repave_waits_for_approval() {
    let mut stage = Stage::new(baseline_outputs());
    stage.strata(
        "snapshot cluster:c-a",
        0,
        r#"{"source":{"cluster":{"repavePending":true}}}"#,
    );
    let (_, steps) = stage.run("registry-move-nodes.sh", &["4"]);
    assert!(
        steps.contains("a repave of cluster A waits for approval"),
        "{steps}"
    );
    assert!(
        !stage.tofu_calls().contains("apply"),
        "no apply: {}",
        stage.tofu_calls()
    );
}

/// The answer of `packs/manifests` for the add-on `ad-1` while its draft waits. Its metadata has
/// the uid of the profile and the name `name`. It has one pack summary with the name `summary`
/// and the manifest `m-1`.
fn draft_manifests(name: &str, summary: &str) -> String {
    serde_json::json!({"metadata": {"name": name, "uid": "ad-1"},
        "spec": {"packs": [{"metadata": {"name": summary, "uid": "pk-1"},
            "spec": {"name": summary, "manifests": [
                {"name": "config", "uid": "m-1", "digest": "d", "content": "edited: \"no\"\n"}]}}]}})
    .to_string()
}

/// A stage of draft.sh where Palette has the add-on `ad-1`, and the create of the copy with no
/// publish answers the uid `un-1`. strata says `published` for `un-1` in the JSON of the list.
/// The add-on has a draft with the pin `config`, and `packs/manifests` gives its two names.
fn unpublished_stage(un_published: bool) -> Stage {
    let mut stage = baseline_stage();
    stage.strata(
        "list --json",
        0,
        r#"{"profiles":[{"name":"strata-live-addon","version":"1.0.0","uid":"ad-1"}]}"#,
    );
    stage.strata(
        "list profiles --detail --json",
        0,
        &serde_json::json!({"profiles": [
            {"uid": "ad-1", "published": true, "packs": [{"name": "config"}]},
            {"uid": "un-1", "published": un_published, "packs": [{"name": "config"}]},
        ]})
        .to_string(),
    );
    stage.strata(
        "list profiles --detail --no-color",
        0,
        "  strata-live-addon@1.0.0        ad-1  all  add-on  no consumers\n  \
         strata-live-unpublished@1.0.0  un-1  all  add-on  no consumers  draft\n",
    );
    let pins = r#"[{"name":"config","tag":"1.0.0","type":"manifest","layer":"addon",
        "packUid":"pk-1","values":""}]"#;
    stage.route(
        &profile_route("ad-1"),
        &format!(
            r#"{{"metadata":{{"name":"strata-live-addon","uid":"ad-1"}},"spec":{{"version":"1.0.0",
                "published":{{"type":"add-on","cloudType":"all","packs":{pins}}},
                "draft":{{"type":"add-on","cloudType":"all","packs":{pins}}}}}}}"#
        ),
    );
    stage.route(
        &manifests_route("ad-1"),
        &draft_manifests("strata-live-addon", "config"),
    );
    stage.route(PROFILES, r#"{"uid":"un-1"}"#);
    stage.route(
        PROFILE_LISTING,
        r#"{"items":[{"metadata":{"name":"strata-live-unpublished","uid":"un-1"}}]}"#,
    );
    stage.route(&profile_route("un-1"), "{}");
    stage
}

#[test]
fn draft_sh_creates_a_version_with_no_publish_lists_it_as_a_draft_and_deletes_it() {
    let stage = unpublished_stage(false);
    let (_, steps) = stage.run("draft.sh", &[]);
    passed(
        &steps,
        &[
            "list-published",
            "unpublished-create",
            "unpublished-listed",
            "unpublished-mark",
            "unpublished-delete",
        ],
    );
    let posts = stage.sent(Method::Post.as_str(), PROFILES);
    assert_eq!(posts.len(), 1, "one create: {posts:?}");
    let post = &posts[0];
    assert_eq!(
        post["metadata"],
        serde_json::json!({"name": "strata-live-unpublished"})
    );
    assert_eq!(post["spec"]["version"], "1.0.0");
    assert_eq!(
        post["spec"]["template"]["packs"][0]["manifests"],
        serde_json::json!([{"name": "config", "content": "edited: \"no\"\n"}]),
        "a manifest goes with no uid, so the copy gets its own manifest"
    );
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        !calls.contains(&publish_route("un-1")),
        "nobody publishes the copy: {calls}"
    );
    assert!(
        calls.ends_with(&format!("DELETE {}\n", profile_route("un-1"))),
        "the last request deletes the copy: {calls}"
    );
}

#[test]
fn draft_sh_fails_the_check_when_list_says_that_the_copy_is_published() {
    let stage = unpublished_stage(true);
    let (o, steps) = stage.run("draft.sh", &[]);
    failed(&steps, &["unpublished-listed"]);
    assert_ne!(o.status.code(), Some(0));
}

#[test]
fn draft_sh_reads_the_two_names_of_packs_manifests_while_the_draft_waits() {
    let stage = unpublished_stage(false);
    let (_, steps) = stage.run("draft.sh", &[]);
    passed(&steps, &["route-list", "route-names"]);
    // the checks only read while the draft waits: each request between the PUT of the draft and
    // the publish is a GET
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    let (put, publish, manifests) = (
        format!("PUT {}", profile_route("ad-1")),
        format!("PATCH {}", publish_route("ad-1")),
        format!("{} {}", Method::Get, manifests_route("ad-1")),
    );
    let waits: Vec<&str> = calls
        .lines()
        .skip_while(|l| *l != put)
        .skip(1)
        .take_while(|l| *l != publish)
        .collect();
    assert!(waits.contains(&manifests.as_str()), "{calls}");
    assert!(waits.iter().all(|l| l.starts_with("GET ")), "{calls}");

    // a pack summary with a name that is not the name of its pin
    let stage = unpublished_stage(false);
    stage.route(
        &manifests_route("ad-1"),
        &draft_manifests("strata-live-addon", "config-pack"),
    );
    let (o, steps) = stage.run("draft.sh", &[]);
    failed(&steps, &["route-names"]);
    passed(&steps, &["route-list"]);
    assert_ne!(o.status.code(), Some(0));

    // an answer with the name of another profile
    let stage = unpublished_stage(false);
    stage.route(
        &manifests_route("ad-1"),
        &draft_manifests("strata-live-profile", "config"),
    );
    let (o, steps) = stage.run("draft.sh", &[]);
    failed(&steps, &["route-names"]);
    passed(&steps, &["route-list"]);
    assert_ne!(o.status.code(), Some(0));
}

/// A stage of `scope.sh`: the release profile `r-1` of the project, and its copy `t-1` that
/// Palette creates at tenant scope. The document of `t-1` gives the scope `tenant_scope`.
fn scope_stage(tenant_scope: &str) -> Stage {
    let mut stage = Stage::new(baseline_outputs());
    stage.route(
        &profile_route("r-1"),
        r#"{"metadata":{"name":"strata-live-profile","uid":"r-1","annotations":{"scope":"project"}},
            "spec":{"version":"1.0.0","published":{"type":"cluster","cloudType":"aws","packs":[
            {"name":"kubernetes","tag":"1.33.0","type":"spectro","layer":"k8s","packUid":"pk-1",
             "registryUid":"reg-1","values":""}]},
            "versions":[{"uid":"r-1","version":"1.0.0"},{"uid":"n-1","version":"1.0.1"}]}}"#,
    );
    stage.route(
        &manifests_route("r-1"),
        r#"{"metadata":{},"spec":{"packs":[]}}"#,
    );
    stage.route(PROFILES, r#"{"uid":"t-1"}"#);
    stage.route(&publish_route("t-1"), "{}");
    stage.route(
        &profile_route("t-1"),
        &format!(
            r#"{{"metadata":{{"name":"strata-live-profile","uid":"t-1","annotations":{{"scope":"{tenant_scope}"}}}},
                "spec":{{"version":"1.0.0","versions":[{{"uid":"t-1","version":"1.0.0"}}]}}}}"#
        ),
    );
    stage.route(
        PROFILE_LISTING,
        r#"{"items":[
            {"metadata":{"name":"strata-live-profile","uid":"r-1"},"spec":{"version":"1.0.0","cloudType":"aws"}},
            {"metadata":{"name":"strata-live-profile","uid":"t-1"},"spec":{"version":"1.0.0","cloudType":"aws"}}]}"#,
    );
    stage.route(
        PROFILE_SEARCH,
        r#"{"items":[{"metadata":{"name":"strata-live-profile","annotations":{"scope":"tenant"}},
            "specSummary":{"versions":[{"version":"1.0.0","uid":"t-1"}]}}],
            "listmeta":{"continue":"","count":1,"limit":50,"offset":0}}"#,
    );
    stage.strata(
        "list profiles --json",
        0,
        r#"{"profiles":[{"uid":"r-1","scope":"project"},{"uid":"t-1","scope":"tenant"}]}"#,
    );
    stage.strata(
        "list profiles --no-color",
        0,
        "  strata-live-profile@1.0.0  r-1  aws\n  strata-live-profile@1.0.0  t-1  aws  tenant\n",
    );
    stage.strata(
        "list profiles --detail --no-color",
        0,
        "  strata-live-profile@1.0.0  r-1  aws  cluster  no consumers\n  \
         strata-live-profile@1.0.0  t-1  aws  cluster  no consumers  tenant\n",
    );
    stage.strata_err(
        "snapshot strata-live-profile@1.0.0 -o ambiguous.json",
        2,
        "strata: several profiles in this scope are named 'strata-live-profile' with version \
         '1.0.0': r-1 (project), t-1 (tenant); give the uid in place of the name\n",
    );
    stage.strata("snapshot t-1 -o tenant.json", 0, "{}");
    stage.strata(
        "list profiles --project  --json",
        0,
        r#"{"profiles":[{"uid":"t-1","scope":"tenant"}]}"#,
    );
    stage.strata(
        "list profiles --project  --no-color",
        0,
        "  strata-live-profile@1.0.0  t-1  aws\n",
    );
    stage
}

/// The answers of `consumers` in `scope.sh`: for the tenant version `t-1`, its exit `code` and
/// `tenant`, and for the release `release`.
fn scope_consumers(stage: &mut Stage, code: i32, tenant: &str, release: &str) {
    stage.strata("consumers t-1 --json", code, tenant);
    stage.strata("consumers r-1 --json", 0, release);
}

#[test]
fn scope_sh_makes_a_tenant_profile_with_no_project_and_checks_each_answer_about_it() {
    let mut stage = scope_stage("tenant");
    // consumers searched both projects of the tenant for the tenant version, and the release names
    // its project
    scope_consumers(
        &mut stage,
        0,
        r#"{"profile":{"uid":"t-1","scope":"tenant"},"count":0,"projectsRead":{"read":2}}"#,
        r#"{"profile":{"uid":"r-1","scope":"project","projectUid":"p-1","projectName":"lab"},"count":0}"#,
    );
    let (o, steps) = stage.run("scope.sh", &[]);
    passed(
        &steps,
        &[
            "tenant-create",
            "listing-both",
            "search-tenant",
            "annotation-tenant",
            "annotation-project",
            "versions-tenant",
            "versions-project",
            "list-scope",
            "list-mark",
            "list-packs-mark",
            "ambiguous",
            "ambiguous-says",
            "by-uid",
            "tenant-list",
            "tenant-list-no-mark",
            "tenant-consumers",
            "tenant-consumers-projects",
            "release-consumers",
            "release-consumers-edge-hosts",
            "tenant-delete",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{steps}");

    // the create and the publish go to tenant scope: no ProjectUid header
    let publish = publish_route("t-1");
    for (method, path) in [
        (Method::Post.as_str(), PROFILES),
        ("PATCH", publish.as_str()),
    ] {
        let sent = last_request(&stage, method, path);
        assert!(
            !sent.contains(PROJECT_UID_HEADER),
            "{method} {path}: {sent}"
        );
    }
    let posts = stage.sent(Method::Post.as_str(), PROFILES);
    assert_eq!(posts.len(), 1, "one create: {posts:?}");
    assert_eq!(
        posts[0]["metadata"],
        serde_json::json!({"name": "strata-live-profile"})
    );
    assert_eq!(posts[0]["spec"]["version"], "1.0.0");
    // the search asks for the tenant versions, in the project
    let searches = stage.sent(Method::Post.as_str(), PROFILE_SEARCH);
    assert_eq!(searches.len(), 1, "{searches:?}");
    assert_eq!(searches[0]["filter"]["scope"], "tenant");
    let request = last_request(&stage, Method::Post.as_str(), PROFILE_SEARCH);
    assert!(
        request.contains(&format!("{PROJECT_UID_HEADER}: p-1")),
        "{request}"
    );
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        calls.ends_with(&format!("DELETE {}\n", profile_route("t-1"))),
        "the last request deletes the tenant profile: {calls}"
    );
}

/// Issue #707. The check of the versions fails when the document of the tenant version also lists
/// the version of the project.
#[test]
fn scope_sh_fails_the_versions_check_when_the_tenant_version_lists_the_project_version() {
    let stage = scope_stage("tenant");
    stage.route(
        &profile_route("t-1"),
        r#"{"metadata":{"name":"strata-live-profile","uid":"t-1","annotations":{"scope":"tenant"}},
            "spec":{"version":"1.0.0","versions":[{"uid":"t-1","version":"1.0.0"},{"uid":"r-1","version":"1.0.0"}]}}"#,
    );
    let (o, steps) = stage.run("scope.sh", &[]);
    failed(&steps, &["versions-tenant"]);
    passed(&steps, &["versions-project", "annotation-tenant"]);
    assert_ne!(o.status.code(), Some(0));
}

/// Issues #621 and #892. The check of the projects fails when strata could not read a project of
/// the tenant. The checks of the release fail when strata searched each project for it. They also
/// fail when strata could not search the edge hosts of the project of the release.
#[test]
fn scope_sh_fails_the_consumers_checks_when_a_project_is_not_read() {
    let mut stage = scope_stage("tenant");
    scope_consumers(
        &mut stage,
        2,
        r#"{"profile":{"uid":"t-1","scope":"tenant"},"count":0,
            "projectsRead":{"read":2,"unread":[{"uid":"p-2","name":"prod","denied":true}]}}"#,
        r#"{"profile":{"uid":"r-1","scope":"project","projectUid":"p-1"},"count":0,
            "projectsRead":{"read":2},"edgeHostsRead":{"read":0,"error":{"kind":"api"}}}"#,
    );
    let (o, steps) = stage.run("scope.sh", &[]);
    failed(
        &steps,
        &[
            "tenant-consumers",
            "tenant-consumers-projects",
            "release-consumers",
            "release-consumers-edge-hosts",
        ],
    );
    passed(&steps, &["by-uid", "tenant-delete"]);
    assert_ne!(o.status.code(), Some(0));
}

#[test]
fn scope_sh_fails_the_annotation_check_when_the_document_of_the_copy_says_project() {
    let stage = scope_stage("project");
    let (o, steps) = stage.run("scope.sh", &[]);
    failed(&steps, &["annotation-tenant"]);
    assert_ne!(o.status.code(), Some(0));
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        calls.ends_with(&format!("DELETE {}\n", profile_route("t-1"))),
        "the tenant profile goes also after a failed check: {calls}"
    );
}

/// A stage of `projects.sh`: the release profile `r-1` of the lab project `lab` (`p-1`), and the
/// second project `prod` (`p-2`). Palette gives the copy the uid `c-1`. strata answers as a
/// release with a project for each side does, and its chain names the projects `chain`.
fn projects_stage(chain: [&str; 2]) -> Stage {
    let mut stage = Stage::new(baseline_outputs());
    let tfvars = stage.path("terraform.tfvars");
    std::fs::write(&tfvars, "palette_project = \"lab\"\n").unwrap();
    stage.env("TFVARS", tfvars.to_str().unwrap());
    stage.env("STRATA_LIVE_SECOND_PROJECT", "prod");
    stage.route(
        &profile_route("r-1"),
        r#"{"metadata":{"name":"strata-live-profile","uid":"r-1"},
            "spec":{"version":"1.0.0","published":{"type":"cluster","cloudType":"aws","packs":[
            {"name":"kubernetes","tag":"1.33.0","type":"spectro","layer":"k8s","packUid":"pk-1",
             "registryUid":"reg-1","values":""}]}}}"#,
    );
    stage.route(
        &manifests_route("r-1"),
        r#"{"metadata":{},"spec":{"packs":[]}}"#,
    );
    stage.route(PROFILES, r#"{"uid":"c-1"}"#);
    stage.route(&publish_route("c-1"), "{}");
    stage.route(&profile_route("c-1"), "{}");
    stage.strata(
        "list projects --json",
        0,
        r#"{"projects":[{"name":"lab","uid":"p-1"},{"name":"prod","uid":"p-2"}]}"#,
    );
    let version = "strata-live-profile@1.0.0";
    stage.strata(
        &format!("snapshot {version} --project-name lab -o a.json"),
        0,
        r#"{"source":{"uid":"r-1","projectUid":"p-1"}}"#,
    );
    stage.strata(
        &format!("snapshot {version} --project-name prod -o b.json"),
        0,
        r#"{"source":{"uid":"c-1","projectUid":"p-2"}}"#,
    );
    let sides = format!("{version} {version} --project-name-a lab --project-name-b prod");
    let [a, b] = chain;
    stage.strata(
        &format!("same-release {sides} --json"),
        0,
        &format!(r#"{{"same":true,"records":[{{"projectUid":"{a}"}},{{"projectUid":"{b}"}}]}}"#),
    );
    stage.strata(
        &format!("same-release {sides} --no-color"),
        0,
        &format!(
            "IDENTICAL      {version} -> {version}   root 0123456789ab\n               \
             project {a} -> {b}\nSAME RELEASE: 1 pair passed\n"
        ),
    );
    stage.strata(
        &format!("compare {sides} --json"),
        0,
        r#"{"a":{"uid":"r-1","projectUid":"p-1"},"b":{"uid":"c-1","projectUid":"p-2"},"sameContent":true}"#,
    );
    let refs = [in_project("lab", version), in_project("prod", version)].join(" ");
    stage.strata(
        &format!("same-release {refs} --json"),
        0,
        &format!(r#"{{"same":true,"records":[{{"projectUid":"{a}"}},{{"projectUid":"{b}"}}]}}"#),
    );
    stage.strata(
        &format!("compare {refs} --json"),
        0,
        r#"{"a":{"uid":"r-1","projectUid":"p-1"},"b":{"uid":"c-1","projectUid":"p-2"},"sameContent":true}"#,
    );
    let by_uid = in_project("p-2", version);
    stage.strata(
        &format!("snapshot {by_uid} -o ref-b.json"),
        0,
        &format!(r#"{{"source":{{"uid":"c-1","projectUid":"p-2","ref":"{by_uid}"}}}}"#),
    );
    stage.strata(
        &format!("consumers {} --list-only", in_project("prod", version)),
        0,
        "",
    );
    stage.strata_err(
        &format!(
            "snapshot {} --json",
            in_project("strata-live-no-project", version)
        ),
        2,
        r#"{"error":{"kind":"project-not-found","available":["lab","prod"]}}"#,
    );
    stage
}

#[test]
fn projects_sh_copies_the_release_into_the_second_project_and_checks_each_side() {
    let stage = projects_stage(["p-1", "p-2"]);
    let (o, steps) = stage.run("projects.sh", &[]);
    passed(
        &steps,
        &[
            "copy-create",
            "record-a",
            "record-a-project",
            "record-b",
            "record-b-project",
            "verify-both",
            "same-release",
            "same-release-projects",
            "same-release-line",
            "compare-projects",
            "records-same",
            "ref-same-release",
            "ref-same-release-projects",
            "ref-compare",
            "ref-record",
            "ref-record-project",
            "ref-consumers",
            "ref-no-project",
            "ref-no-project-kind",
            "copy-delete",
        ],
    );
    seen(&steps, &["other-project-read"]);
    assert_eq!(o.status.code(), Some(0), "{steps}");

    // the source is read in the lab project, and the copy goes to the second project
    let read = last_request(&stage, Method::Get.as_str(), &profile_route("r-1"));
    assert!(
        read.contains(&format!("{PROJECT_UID_HEADER}: p-1")),
        "{read}"
    );
    // the read that the check records asks for the copy in the lab project
    let other = last_request(&stage, Method::Get.as_str(), &profile_route("c-1"));
    assert!(
        other.contains(&format!("{PROJECT_UID_HEADER}: p-1")),
        "{other}"
    );
    let (publish, copy) = (publish_route("c-1"), profile_route("c-1"));
    for (method, path) in [
        (Method::Post.as_str(), PROFILES),
        ("PATCH", publish.as_str()),
        ("DELETE", copy.as_str()),
    ] {
        let sent = last_request(&stage, method, path);
        assert!(
            sent.contains(&format!("{PROJECT_UID_HEADER}: p-2")),
            "{method} {path}: {sent}"
        );
    }
    let posts = stage.sent(Method::Post.as_str(), PROFILES);
    assert_eq!(posts.len(), 1, "one create: {posts:?}");
    assert_eq!(
        posts[0]["metadata"],
        serde_json::json!({"name": "strata-live-profile"})
    );
    assert_eq!(posts[0]["spec"]["version"], "1.0.0");
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        calls.ends_with(&format!("DELETE {}\n", profile_route("c-1"))),
        "the last request deletes the copy: {calls}"
    );
    assert!(
        !calls.contains("projects"),
        "no request touches a project: {calls}"
    );
}

#[test]
fn projects_sh_fails_the_checks_of_the_sides_when_the_chain_names_one_project_twice() {
    let stage = projects_stage(["p-1", "p-1"]);
    let (o, steps) = stage.run("projects.sh", &[]);
    failed(
        &steps,
        &[
            "same-release-projects",
            "same-release-line",
            "ref-same-release-projects",
        ],
    );
    passed(&steps, &["same-release", "compare-projects"]);
    assert_ne!(o.status.code(), Some(0));
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        calls.ends_with(&format!("DELETE {}\n", profile_route("c-1"))),
        "the copy goes also after a failed check: {calls}"
    );
}

#[test]
fn projects_sh_makes_no_copy_without_a_second_project_other_than_the_lab_project() {
    for second in [None, Some("lab")] {
        let mut stage = projects_stage(["p-1", "p-2"]);
        stage.env.retain(|(k, _)| k != "STRATA_LIVE_SECOND_PROJECT");
        if let Some(name) = second {
            stage.env("STRATA_LIVE_SECOND_PROJECT", name);
        }
        let (o, _) = stage.run("projects.sh", &[]);
        assert_eq!(o.status.code(), Some(2), "{second:?}");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(
            err.contains("STRATA_LIVE_SECOND_PROJECT"),
            "{second:?}: {err}"
        );
        let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap_or_default();
        assert!(!calls.contains("POST"), "{second:?}: no copy: {calls}");
    }
}

/// Stage 7 of `packs.sh` against a listing of `loki` whose 2.10.2 names `amd64,arm64` and whose
/// 3.6.7 names `amd64`. The `behind` of the record of 2.10.2 answers `line` and `json`.
fn packs_arch_stage(line: &str, json: &str) -> String {
    let mut stage = Stage::new(serde_json::json!({
        "csi_pack_name": "csi-aws-ebs", "csi_previous_version": "1.63.1",
        "csi_version": "1.65.0", "cloud": "aws",
    }));
    stage.route(
        PACKS,
        &pack_listing_answer(serde_json::json!([
            {"spec": {"version": "2.10.2", "annotations": {"architecture": "amd64,arm64"}}},
            {"spec": {"version": "3.6.7", "annotations": {"architecture": "amd64"}}}]))
        .to_string(),
    );
    stage.strata(
        "snapshot pack:Public Repo/loki@2.10.2 -o loki.json",
        0,
        "{}",
    );
    stage.strata("behind loki.json --no-impact --json", 1, json);
    stage.strata("behind loki.json --no-impact", 1, line);
    let (_, steps) = stage.run("packs.sh", &[]);
    steps
}

#[test]
fn packs_sh_stage_7_says_that_the_move_to_the_newer_version_drops_arm64() {
    let steps = packs_arch_stage(
        "1 pin from 1 record: 1 behind\n~ [addon] 'pack:Public Repo/loki@2.10.2'  behind: 3.6.7 (drops arm64)\n",
        r#"{"pins":[{"version":"2.10.2","newer":[{"version":"3.6.7","drops":["arm64"]}]}]}"#,
    );
    passed(
        &steps,
        &[
            "arch-listing",
            "arch-record",
            "arch-behind",
            "arch-behind-says",
            "arch-behind-json",
        ],
    );

    // a behind that says nothing of the architectures fails the two checks that read it
    let steps = packs_arch_stage(
        "1 pin from 1 record: 1 behind\n~ [addon] 'pack:Public Repo/loki@2.10.2'  behind: 3.6.7\n",
        r#"{"pins":[{"version":"2.10.2","newer":[{"version":"3.6.7"}]}]}"#,
    );
    passed(&steps, &["arch-listing", "arch-record", "arch-behind"]);
    failed(&steps, &["arch-behind-says"]);
    failed(&steps, &["arch-behind-json"]);
}

/// A run of `registry-kinds.sh` against the stand-ins: see [`registry_kinds_stage`].
fn registry_kinds(packs: &str) -> (Stage, String) {
    let stage = registry_kinds_stage(packs);
    let (_, steps) = stage.run("registry-kinds.sh", &[]);
    (stage, steps)
}

/// The stage of `registry-kinds.sh` against the stand-ins, before its run. The tools of the
/// registries read their standard input and do nothing else.
/// The fake strata prints the text `packs` for `strata packs strata-live-zarf`.
fn registry_kinds_stage(packs: &str) -> Stage {
    let mut stage = Stage::new(serde_json::json!({
        "aws_profile": "p", "project_uid": "p-1", "cluster_uid": "",
        "kinds_host": "kinds.example", "kinds_user": "barney",
        "kinds_registries": {"oci-zarf": {"uid": "reg-zarf", "name": "strata-live-oci"}},
    }));
    let tofu = FAKE_TOFU_STAGE.replace(
        "case \"$*\" in\n",
        "case \"$*\" in\n  *\"output -raw kinds_password\"*) echo pw ;;\n",
    );
    // The script pipes the password to each tool, under `pipefail`. A tool that ends before the
    // password arrives makes the writer fail with SIGPIPE, and so the pipeline fails. A real tool
    // reads its password. This one keeps what it reads in `TOOL.stdin`.
    let reads_password = "#!/usr/bin/env bash\ncat >> \"$0.stdin\"\n";
    fake_bin(
        stage.root.path(),
        &[
            ("tofu", &tofu),
            ("oras", reads_password),
            ("helm", reads_password),
            ("zarf", reads_password),
            ("spectro", reads_password),
        ],
    );
    stage.route(
        &registries_route(RegistryKind::Pack),
        r#"{"uid":"reg-packs"}"#,
    );
    stage.strata("packs strata-live-zarf *", 0, packs);
    stage
}

/// The create of a pack registry: the uid `reg-slash` for a name with a `/`, and `reg-packs` for
/// each other name.
fn slash_registry_create() -> String {
    let sent = Stage::sent_key(Method::Post.as_str(), &registries_route(RegistryKind::Pack));
    format!(
        r#"#!/usr/bin/env bash
if jq -e '.metadata.name | contains("/")' "$FAKE_ROUTES/{sent}" > /dev/null; then
  echo '{{"uid":"reg-slash"}}'
else
  echo '{{"uid":"reg-packs"}}'
fi
"#
    )
}

/// The registry listing after the create of `strata-live/packs` in stage 1: the two registries
/// over the Spectro pack registry.
const SLASH_LISTING: &str = r#"{"items":[{"name":"strata-live-packs","uid":"reg-packs"},
    {"name":"strata-live/packs","uid":"reg-slash"}]}"#;

/// The stage of `registry-kinds.sh` in which the second registry of stage 1, `strata-live/packs`,
/// gets the uid `reg-slash`. The listing names it. For the ref with the uid, strata gives a record
/// of the pack. The test gives the answer to the ref of the pack with no registry.
fn registry_kinds_slash_stage() -> Stage {
    let mut stage = registry_kinds_stage("");
    let create = Stage::route_key(&registries_route(RegistryKind::Pack));
    executable(
        &stage.path(&format!("routes/{create}.sh")),
        &slash_registry_create(),
    );
    stage.route(REGISTRY_LISTING, SLASH_LISTING);
    stage.route(&registry_route(RegistryKind::Pack, "reg-slash"), "{}");
    stage.strata(
        "snapshot pack:reg-slash/strata-live-pack@1.0.0 *",
        0,
        r#"{"packs":[{"registryName":"strata-live/packs","registryUid":"reg-slash"}]}"#,
    );
    stage
}

/// A run of [`registry_kinds_slash_stage`]. For the ref of the pack with no registry, strata gives
/// `several` on standard error.
fn registry_kinds_slash(several: &str) -> (Stage, String) {
    let mut stage = registry_kinds_slash_stage();
    stage.strata_err("snapshot pack:strata-live-pack@1.0.0 *", 2, several);
    let (_, steps) = stage.run("registry-kinds.sh", &[]);
    (stage, steps)
}

#[test]
fn registry_kinds_sh_names_a_registry_with_a_slash_in_its_name_by_its_uid_and_removes_it() {
    let (stage, steps) = registry_kinds_slash(
        r#"{"error":{"kind":"pack-in-several-registries",
            "registries":["reg-slash","strata-live-oci","strata-live-packs"]}}"#,
    );
    passed(
        &steps,
        &[
            "slash-registry",
            "slash-listing",
            "slash-listed",
            "slash-several",
            "slash-several-uid",
            "slash-record",
            "slash-named",
            "slash-delete",
        ],
    );
    let calls = lines_of(&stage.path("curl.log"));
    let deletes = |uid: &str| {
        let line = format!("DELETE {}", registry_route(RegistryKind::Pack, uid));
        calls.iter().filter(|l| **l == line).count()
    };
    assert_eq!(
        deletes("reg-slash"),
        1,
        "it goes at the end of stage 1 only: {calls:?}"
    );

    // an error that gives the name with the `/` fails the check
    let (_, steps) = registry_kinds_slash(
        r#"{"error":{"kind":"pack-in-several-registries",
            "registries":["strata-live-oci","strata-live-packs","strata-live/packs"]}}"#,
    );
    failed(&steps, &["slash-several-uid"]);
}

/// A `strata` that gives each call with the ref `pack:strata-live-pack@1.0.0`, which names no
/// registry, to the binary of the tests in `REAL_STRATA`. That binary asks the stand-in Palette at
/// `FAKE_PALETTE`. A call that it does not give goes to the answers of the stage.
const FAKE_STRATA_NO_REGISTRY: &str = r#"#!/usr/bin/env bash
case " $* " in
  *" pack:strata-live-pack@1.0.0 "*) PALETTE_API=$FAKE_PALETTE STRATA_RETRIES=0 exec "$REAL_STRATA" "$@" ;;
esac
exec "$(dirname "$0")/fake-strata-rules" "$@"
"#;

/// Issue #940: the step `slash-several` runs `snapshot <ref> --json -q`. The binary of the tests
/// runs that command line against a stand-in Palette with two registries that have the version.
#[test]
fn registry_kinds_sh_gets_the_error_of_several_registries_as_json_from_a_command_line_that_strata_takes()
 {
    let mut stage = registry_kinds_slash_stage();
    // the stand-in Palette lists the two registries, and the pack at 1.0.0 in each
    let listing: serde_json::Value = serde_json::from_str(SLASH_LISTING).unwrap();
    let packs = ["reg-packs", "reg-slash"].map(|uid| listed_pack("strata-live-pack", "1.0.0", uid));
    let palette = serve_routes(std::collections::BTreeMap::from([
        (REGISTRY_LISTING.to_string(), listing),
        (
            pack_listing_route("strata-live-pack"),
            pack_listing_answer(serde_json::json!(packs)),
        ),
    ]));
    stage.env("FAKE_PALETTE", &palette);
    stage.wrap_strata(FAKE_STRATA_NO_REGISTRY);
    let (_, steps) = stage.run("registry-kinds.sh", &[]);
    // a usage error of the command line also exits 2. That error is no JSON, so
    // slash-several-uid fails on it
    passed(&steps, &["slash-several", "slash-several-uid"]);
    let err = std::fs::read_to_string(stage.path("out/slash-several.err")).unwrap();
    let err: serde_json::Value = serde_json::from_str(&err).unwrap();
    assert_eq!(err["error"]["kind"], "pack-in-several-registries", "{err}");
    assert_eq!(
        err["error"]["registries"],
        serde_json::json!(["reg-slash", "strata-live-packs"]),
        "the registry with a / by its uid: {err}"
    );
}

#[test]
fn registry_kinds_sh_gives_the_password_to_each_login_on_the_standard_input_and_each_tool_reads_it()
{
    let (stage, steps) = registry_kinds("");
    assert!(steps.contains("== 0. the registry host"), "{steps}");
    for tool in ["oras", "helm", "zarf", "spectro"] {
        let read = std::fs::read_to_string(stage.path(&format!("bin/{tool}.stdin")));
        assert_eq!(read.unwrap_or_default(), "pw\n", "{tool} read the password");
    }
}

#[test]
fn registry_kinds_sh_checks_that_packs_says_no_digest_on_the_row_and_in_the_heading_of_the_zarf_pack()
 {
    let row = "  1.0.0  pk-z  oci  all  1.0.0  no digest\n";
    let (stage, steps) = registry_kinds(&format!(
        "registry strata-live-oci, pack strata-live-zarf: 1 version, no digests\n{row}"
    ));
    passed(&steps, &["packs-zarf", "packs-zarf-says"]);
    let calls = lines_of(&stage.path("strata/calls"));
    assert!(
        calls
            .iter()
            .any(|l| l == "packs strata-live-zarf --registry strata-live-oci"),
        "{calls:?}"
    );

    // a heading with no mark, or a row with no mark, fails the check
    let (_, steps) = registry_kinds(&format!(
        "registry strata-live-oci, pack strata-live-zarf: 1 version\n{row}"
    ));
    failed(&steps, &["packs-zarf-says"]);
    let (_, steps) = registry_kinds(
        "registry strata-live-oci, pack strata-live-zarf: 1 version, no digests\n  1.0.0  pk-z  oci  all  1.0.0\n",
    );
    failed(&steps, &["packs-zarf-says"]);
}

/// The hook of the fake name route `route`. It gives HTTP 500 and `VersionParseFailure` for the
/// version 2.2.2.develop, as Palette does, and an empty answer for each other version.
fn name_route_hook(route: &str) -> String {
    let (key, asked) = (
        Stage::route_key(route),
        Stage::sent_key(Method::Get.as_str(), route),
    );
    format!(
        r#"#!/usr/bin/env bash
route="$FAKE_ROUTES/{key}"
if grep -q 'version=2.2.2.develop' "$FAKE_ROUTES/{asked}.request"; then
  echo 500 > "$route.status"
  printf '%s' '{{"code":"VersionParseFailure","message":"Unable to parse the version '"'"'2.2.2.develop'"'"'"}}'
else
  rm -f "$route.status"
fi
"#
    )
}

#[test]
fn validate_packs_sh_stage_5_asks_the_two_routes_for_each_rule_that_they_answer() {
    let mut stage = Stage::new(serde_json::json!({}));
    // the file of a route has no query, so one hook answers each name and each version
    let name = validate_name_route("strata-validate-barney", "2.2.2.develop");
    executable(
        &stage
            .path("routes")
            .join(format!("{}.sh", Stage::route_key(&name))),
        &name_route_hook(&name),
    );
    for (file, code, message) in [
        (
            "validate-bad-version",
            "VersionParseFailure",
            "Unable to parse the version '2.2.2.develop'",
        ),
        (
            "validate-pack-twice",
            "DuplicatePacksForbidden",
            "Duplicate packs 'cert-manager' are forbidden",
        ),
        (
            "validate-same-pack-twice",
            "610",
            "packs in body shouldn't contain duplicates",
        ),
        (
            "validate-manifest-name",
            "InvalidName",
            "Invalid name 'Wilma_1'",
        ),
        (
            "validate-manifest-twice",
            "DuplicatePackManifestsForbidden",
            "Pack 'cert-manager' contains duplicate manifests 'wilma'",
        ),
    ] {
        stage.strata_err(
            &format!("snapshot --from-candidate {file}.yaml --validate *"),
            2,
            &format!("{}\n", palette_line(&format!("refuses: {code}: {message}"))),
        );
    }

    let (o, steps) = stage.run("validate-packs.sh", &["5"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    let mut ids = vec![
        "validate-name-free",
        "validate-name-short",
        "validate-name-version",
        "validate-name-version-says",
    ];
    let files = [
        "validate-bad-version",
        "validate-pack-twice",
        "validate-same-pack-twice",
        "validate-manifest-name",
        "validate-manifest-twice",
    ];
    let says: Vec<String> = files.iter().map(|f| format!("{f}-says")).collect();
    let none: Vec<String> = files.iter().map(|f| format!("{f}-no-record")).collect();
    ids.extend(files);
    ids.extend(says.iter().map(String::as_str));
    ids.extend(none.iter().map(String::as_str));
    passed(&steps, &ids);
    assert!(
        !steps.contains("== a candidate whose") && !steps.contains("== a pack with another"),
        "stage 5 runs alone: {steps}"
    );

    // each candidate has the fault that its check names
    let candidate = |f: &str| -> serde_json::Value {
        let text = std::fs::read_to_string(stage.path(&format!("out/{f}.yaml"))).unwrap();
        serde_yaml::from_str(&text).unwrap()
    };
    assert_eq!(
        candidate("validate-bad-version")["version"],
        "2.2.2.develop"
    );
    let twice = candidate("validate-pack-twice");
    assert_eq!(twice["layers"][0]["name"], twice["layers"][1]["name"]);
    assert_ne!(twice["layers"][0]["values"], twice["layers"][1]["values"]);
    let same = candidate("validate-same-pack-twice");
    assert_eq!(same["layers"][0], same["layers"][1]);
    assert_eq!(
        candidate("validate-manifest-name")["layers"][0]["manifests"][0]["name"],
        "Wilma_1"
    );
    let manifests = &candidate("validate-manifest-twice")["layers"][0]["manifests"];
    assert_eq!(manifests[0]["name"], manifests[1]["name"]);
}

/// The last line of `snapshot --validate` when Palette accepts the record of `reference`, as strata
/// writes it. `candidate` is true for a record of a candidate file.
fn accepted_line(reference: &str, candidate: bool) -> String {
    let dir = tempfile::tempdir().unwrap();
    make_fixtures(dir.path());
    let mut snap = strata::ops::snapshot_from_dir(&dir.path().join("a"), "a", "t0").unwrap();
    snap.source.reference = reference.to_string();
    if candidate {
        snap.source.template = strata::snapshot::Template::Candidate.into();
    }
    snap.source.palette_validation =
        Some(serde_json::from_value(serde_json::json!({"accepts": true})).unwrap());
    let line = strata::render::acceptance_line(&snap).unwrap();
    format!("{line}\n")
}

#[test]
fn validate_packs_sh_stage_1_says_that_palette_accepts_the_candidate_in_the_line_of_strata() {
    let mut stage = Stage::new(serde_json::json!({}));
    let line = accepted_line("strata-validate-barney.yaml", true);
    stage.strata_err(
        "snapshot --from-candidate strata-validate-barney.yaml --validate *",
        0,
        &format!("strata: wrote barney.json (root 088136c929bd)\n{line}"),
    );

    let (_, steps) = stage.run("validate-packs.sh", &["1"]);
    passed(&steps, &["validate-accepts", "validate-accepts-says"]);

    // the line of 0.33.0 is no answer now
    let mut stage = Stage::new(serde_json::json!({}));
    stage.strata_err(
        "snapshot --from-candidate strata-validate-barney.yaml --validate *",
        0,
        &format!("{}\n", palette_line("accepts")),
    );
    let (_, steps) = stage.run("validate-packs.sh", &["1"]);
    failed(&steps, &["validate-accepts-says"]);
}

#[test]
fn validate_packs_sh_stage_3_asks_for_a_candidate_with_the_name_and_the_version_of_profile() {
    let mut stage = Stage::new(serde_json::json!({}));
    stage.env("PROFILE", "strata-live-profile@1.0.0");
    stage.strata_err(
        "snapshot strata-live-profile@1.0.0 --validate *",
        0,
        &accepted_line("strata-live-profile@1.0.0", false),
    );
    stage.strata_err(
        "snapshot --from-candidate exists.yaml --validate *",
        2,
        &format!(
            "{}\n",
            palette_line(&format!(
                "refuses: {PROFILE_EXISTS_CODE}: Cluster Profile with name \
                 'strata-live-profile' and version '1.0.0' already exists"
            ))
        ),
    );

    let (o, steps) = stage.run("validate-packs.sh", &["3"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "validate-version",
            "validate-version-says",
            "validate-exists",
            "validate-exists-says",
        ],
    );
    let text = std::fs::read_to_string(stage.path("out/exists.yaml")).unwrap();
    let exists: serde_json::Value = serde_yaml::from_str(&text).unwrap();
    assert_eq!(exists["name"], "strata-live-profile");
    assert_eq!(exists["version"], "1.0.0");
}

/// The report of `strata behind --json` for a record that pins kubernetes 1.35.3. The newest
/// version is `newest`. The answer of Palette for the bump is `validation`. The bump holds
/// `updateChecks.skippedMinor` when the move skips a minor version, as strata gives it.
fn kubernetes_bump_report(newest: &str, validation: &serde_json::Value) -> String {
    let mut bump = serde_json::json!({"to": newest, "paletteValidation": validation});
    if let Some(skip) = MinorSkip::of("k8s", "kubernetes", "1.35.3", newest) {
        bump["updateChecks"] = serde_json::json!({"skippedMinor": skip});
    }
    serde_json::json!({"pins": [
        {"name": "cni", "version": "1.0.0", "behind": false},
        {"name": "kubernetes", "version": "1.35.3", "behind": true,
         "newer": [{"version": newest}], "bump": bump}]})
    .to_string()
}

/// The answer of Palette that refuses the move of kubernetes on the cluster `fred`.
fn upgrade_refused() -> serde_json::Value {
    serde_json::json!({"accepts": false, "errors": [{
        "pack": "kubernetes", "code": UPGRADE_NOT_SUPPORTED_CODE,
        "message": "on the clusters: fred", "clusters": ["fred"]}]})
}

/// The uid of the cluster `fred`.
const FRED_UID: &str = "c-fred";

/// The document of the cluster `fred`: the profile `p-infra` holds kubernetes and a CNI pack, and
/// the profile `p-addon` holds one pack.
fn fred_document() -> serde_json::Value {
    serde_json::json!({"spec": {"clusterProfileTemplates": [
        {"uid": "p-infra", "packs": [
            {"name": "kubernetes", "tag": "1.35.3", "type": "spectro", "values": "k: 1",
             "packUid": "pk-1"},
            {"name": "cni", "tag": "1.0.0", "type": "spectro", "values": "c: 1"}]},
        {"uid": "p-addon", "packs": [
            {"name": "csi", "tag": "2.0.0", "type": "spectro", "values": "s: 1"}]}]}})
}

/// The text of `strata behind` on the record of the profile: the pin of `kubernetes` and its lines.
/// The refusal of Palette is one of them, the words of [`upgrade_refused`]. With `refusal_last`,
/// the refusal is the last line of the pin, as strata prints it. Else it is under the bump.
fn bump_text(refusal_last: bool) -> String {
    let errors: Vec<PaletteRefusal> =
        serde_json::from_value(upgrade_refused()["errors"].clone()).unwrap();
    let refusal = format!("palette {}", answer_lines(&errors)[0]);
    let skip = MinorSkip::of("k8s", "kubernetes", "1.35.3", "1.37.0")
        .unwrap()
        .line();
    let mut under = vec![
        "bump to 1.37.0: repave IDENTITY".to_string(),
        skip,
        "pinned by bump-profile.json (strata-live-release@1.0.0)".to_string(),
    ];
    under.insert(if refusal_last { under.len() } else { 1 }, refusal);
    let pin = "~ [k8s  ] 'pack:Public Repo/kubernetes@1.35.3'  behind: 1.37.0\n";
    pin.to_string()
        + &under
            .iter()
            .map(|l| format!("      {l}\n"))
            .collect::<String>()
}

/// A stage 6 run of validate-packs.sh on the profile `strata-live-release@1.0.0` and the cluster
/// `fred`. `strata behind --json` gives `report` for the record of the profile, and
/// `cluster_report` for the record of the cluster. Gives steps.log.
fn bump_stage(report: &str, cluster_report: &str) -> (Stage, String) {
    bump_stage_with(report, cluster_report, |_| {})
}

/// [`bump_stage`], where `arrange` changes the stage before the run, such as the answer of the
/// route of the cluster. An answer of strata that `arrange` gives comes first, so it wins.
fn bump_stage_with(
    report: &str,
    cluster_report: &str,
    arrange: impl FnOnce(&mut Stage),
) -> (Stage, String) {
    let mut stage = Stage::new(serde_json::json!({}));
    stage.env("PROFILE", "strata-live-release@1.0.0");
    stage.env("CLUSTER", "fred");
    stage.route(&cluster_route(FRED_UID), &fred_document().to_string());
    stage.route(
        &cluster_validate_packs_route(FRED_UID),
        r#"{"profiles":[]}"#,
    );
    arrange(&mut stage);
    stage.strata(
        "snapshot strata-live-release@1.0.0 -o bump-profile.json",
        0,
        "{}",
    );
    stage.strata(
        "snapshot cluster:fred -o bump-cluster.json",
        0,
        &serde_json::json!({"source": {"cluster": {"uid": FRED_UID}}}).to_string(),
    );
    stage.strata("behind bump-profile.json --json", 1, report);
    stage.strata("behind bump-cluster.json --json", 1, cluster_report);
    stage.strata(
        "behind bump-profile.json --no-impact --json",
        1,
        r#"{"pins":[{"name":"kubernetes","version":"1.35.3","behind":true}]}"#,
    );
    stage.strata("behind bump-profile.json", 1, &bump_text(true));
    let (o, steps) = stage.run("validate-packs.sh", &["6"]);
    assert!(
        steps.contains("== behind asks Palette"),
        "{steps}{}",
        text(&o.stderr)
    );
    (stage, steps)
}

#[test]
fn validate_packs_sh_stage_6_asks_behind_about_the_bump_of_kubernetes_for_the_profile_and_the_cluster()
 {
    let report = kubernetes_bump_report("1.37.0", &upgrade_refused());
    let (_, steps) = bump_stage(&report, &report);
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "bump-profile-record",
            "bump-pair",
            "bump-asked",
            "bump-refused",
            "bump-clusters",
            "bump-text-says",
            "bump-text-skip",
            "bump-no-impact-says",
            "bump-cluster-record",
            "bump-cluster-same",
            "bump-cluster-asked",
            "bump-cluster-refused",
        ],
    );
    assert!(
        !steps.contains("== a candidate whose") && !steps.contains("== the name route"),
        "stage 6 runs alone: {steps}"
    );
}

#[test]
fn validate_packs_sh_stage_6_fails_when_the_refusal_of_palette_is_not_under_the_records_of_the_pin()
{
    let report = kubernetes_bump_report("1.37.0", &upgrade_refused());
    // the order of the lines before #634: the refusal under the bump, and the record last
    let (_, steps) = bump_stage_with(&report, &report, |stage| {
        stage.strata("behind bump-profile.json", 1, &bump_text(false));
    });
    passed(&steps, &["bump-text-skip"]);
    failed(&steps, &["bump-text-says"]);
}

#[test]
fn validate_packs_sh_stage_6_sends_the_route_of_the_cluster_a_tag_that_no_registry_has() {
    let report = kubernetes_bump_report("1.37.0", &upgrade_refused());
    let (stage, steps) = bump_stage(&report, &report);
    passed(
        &steps,
        &[
            "cluster-route-doc",
            "cluster-route-tag",
            "cluster-route-tag-says",
        ],
    );
    // the profile with kubernetes has its packs as the cluster runs them, with the tag 9.99.9.
    // The other profile of the cluster has its uid alone
    let sent = stage.sent(
        Method::Post.as_str(),
        &cluster_validate_packs_route(FRED_UID),
    );
    assert_eq!(
        sent,
        [serde_json::json!({"profiles": [
            {"uid": "p-infra", "packValues": [
                {"name": "kubernetes", "tag": "9.99.9", "type": "spectro", "values": "k: 1"},
                {"name": "cni", "tag": "1.0.0", "type": "spectro", "values": "c: 1"}]},
            {"uid": "p-addon"}]})]
    );
}

#[test]
fn validate_packs_sh_stage_6_sends_the_route_of_the_cluster_a_body_longer_than_one_argument() {
    // One argument of Linux holds 128 KiB at most. The values of the packs of a real cluster
    // are longer. A body passed as an argument fails the check with exit 126 (#466)
    const LIMIT: usize = 128 * 1024;
    let report = kubernetes_bump_report("1.37.0", &upgrade_refused());
    let values = "v: 1\n".repeat(LIMIT / 4);
    let mut document = fred_document();
    document["spec"]["clusterProfileTemplates"][0]["packs"][1]["values"] = values.clone().into();
    let (stage, steps) = bump_stage_with(&report, &report, |stage| {
        stage.route(&cluster_route(FRED_UID), &document.to_string());
    });
    passed(
        &steps,
        &[
            "cluster-route-doc",
            "cluster-route-tag",
            "cluster-route-tag-says",
        ],
    );
    let sent = stage.sent(
        Method::Post.as_str(),
        &cluster_validate_packs_route(FRED_UID),
    );
    assert_eq!(sent.len(), 1, "{steps}");
    assert!(sent[0].to_string().len() > LIMIT);
    assert_eq!(
        sent[0]["profiles"][0]["packValues"][1]["values"].as_str(),
        Some(values.as_str())
    );
}

#[test]
fn validate_packs_sh_stage_6_fails_when_the_route_of_the_cluster_checks_the_sent_tag() {
    let report = kubernetes_bump_report("1.37.0", &upgrade_refused());
    // Palette gives an error for the tag: the check of the tag fails, and the request passed
    let refusing = r#"{"profiles":[{"uid":"p-infra","packs":{"results":[{"name":"kubernetes",
        "errors":[{"code":"PackNotFound","message":"Pack 'kubernetes' 9.99.9 is not found"}]}]}}]}"#;
    let route = cluster_validate_packs_route(FRED_UID);
    let (_, steps) = bump_stage_with(&report, &report, |stage| stage.route(&route, refusing));
    passed(&steps, &["cluster-route-tag"]);
    failed(&steps, &["cluster-route-tag-says"]);

    // Palette refuses the whole request with a status: the status is not 200
    let (_, steps) = bump_stage_with(&report, &report, |stage| {
        stage.route(&route, r#"{"code":"InvalidParam"}"#);
        std::fs::write(
            stage
                .path("routes")
                .join(format!("{}.status", Stage::route_key(&route))),
            "400",
        )
        .unwrap();
    });
    passed(&steps, &["cluster-route-tag"]);
    failed(&steps, &["cluster-route-tag-says"]);
}

#[test]
fn validate_packs_sh_stage_6_fails_when_palette_accepts_a_move_of_two_minor_versions() {
    // Palette accepts, and the newest version is one minor version above the pin
    let report = kubernetes_bump_report("1.36.2", &serde_json::json!({"accepts": true}));
    let (_, steps) = bump_stage(&report, &report);
    passed(
        &steps,
        &["bump-asked", "bump-cluster-same", "bump-cluster-asked"],
    );
    failed(
        &steps,
        &[
            "bump-pair",
            "bump-refused",
            "bump-clusters",
            "bump-cluster-refused",
        ],
    );
}

#[test]
fn validate_packs_sh_stage_6_fails_when_the_report_of_the_cluster_holds_no_answer_of_palette() {
    // the record of the cluster has a bump, and Palette gave no answer for it
    let profile = kubernetes_bump_report("1.37.0", &upgrade_refused());
    let mut cluster: serde_json::Value = serde_json::from_str(&profile).unwrap();
    cluster["pins"][1]["bump"]
        .as_object_mut()
        .unwrap()
        .remove("paletteValidation");
    let (_, steps) = bump_stage(&profile, &cluster.to_string());
    passed(&steps, &["bump-cluster-same"]);
    failed(&steps, &["bump-cluster-asked", "bump-cluster-refused"]);
}

#[test]
fn validate_packs_sh_stage_6_fails_when_the_report_of_the_cluster_names_another_bump_or_none() {
    let profile = kubernetes_bump_report("1.37.0", &upgrade_refused());
    // the record of the cluster names another version to move to
    let other = kubernetes_bump_report("1.36.2", &upgrade_refused());
    let (_, steps) = bump_stage(&profile, &other);
    failed(&steps, &["bump-cluster-same"]);
    // the record of the cluster has no bump: the pin is behind, and the bump is absent
    let mut none: serde_json::Value = serde_json::from_str(&profile).unwrap();
    none["pins"][1].as_object_mut().unwrap().remove("bump");
    let (_, steps) = bump_stage(&profile, &none.to_string());
    failed(
        &steps,
        &[
            "bump-cluster-same",
            "bump-cluster-asked",
            "bump-cluster-refused",
        ],
    );
}

#[test]
fn validate_packs_sh_stage_6_needs_a_profile_and_runs_only_when_its_number_is_given() {
    let stage = Stage::new(serde_json::json!({}));
    let (o, steps) = stage.run("validate-packs.sh", &["6"]);
    assert!(
        steps.contains("stage 6 skipped: give PROFILE"),
        "{steps}{}",
        text(&o.stderr)
    );
    assert!(!steps.contains("bump-"), "{steps}");

    let mut stage = Stage::new(serde_json::json!({}));
    stage.env("PROFILE", "strata-live-release@1.0.0");
    let (_, steps) = stage.run("validate-packs.sh", &["5"]);
    assert!(!steps.contains("bump-"), "{steps}");
}

/// One move of stage 7 of validate-packs.sh. It has the variable of the version, the version, and
/// its uid. It also has the uid of the version of its profile that `fred` runs, and the id of the
/// checks.
struct Move<'a> {
    variable: &'a str,
    reference: &'a str,
    uid: &'a str,
    from: &'a str,
    id: &'a str,
}

/// The move to a version of the release profile with Kubernetes two minor versions above fred.
const SKIP_MOVE: Move = Move {
    variable: "SKIP",
    reference: "strata-live-release@1.1.0",
    uid: "p-skip",
    from: "p-infra",
    id: "skip",
};

/// The move to a version of the add-on profile with a required variable with no default value.
const VARIABLES_MOVE: Move = Move {
    variable: "VARIABLES",
    reference: "strata-live-addons@1.1.0",
    uid: "p-vars",
    from: "p-addon",
    id: "variables",
};

/// A stage 7 run of validate-packs.sh on the cluster `fred`, for the move `m`. `compare --validate
/// --json` gives `compared`, and Palette answers the update with the HTTP `status` and `answer`.
/// Gives the stage and steps.log.
fn move_stage(
    m: &Move,
    compared: &serde_json::Value,
    status: u16,
    answer: &str,
) -> (Stage, String) {
    let mut stage = Stage::new(serde_json::json!({}));
    stage.env("CLUSTER", "fred");
    stage.env(m.variable, m.reference);
    stage.strata(
        "snapshot cluster:fred -o move-cluster.json",
        0,
        &serde_json::json!({"source": {"cluster": {"uid": FRED_UID, "profiles": [
            {"name": "strata-live-release", "version": "1.0.0", "uid": "p-infra"},
            {"name": "strata-live-addons", "version": "1.0.0", "uid": "p-addon"}]}}})
        .to_string(),
    );
    stage.strata(
        &format!("snapshot {} -o {}.json", m.reference, m.id),
        0,
        &serde_json::json!({"source": {"uid": m.uid}}).to_string(),
    );
    stage.strata(
        &format!("compare cluster:fred {} --validate --json", m.reference),
        1,
        &compared.to_string(),
    );
    stage.route(&cluster_route(FRED_UID), &fred_document().to_string());
    stage.route(&cluster_manifests_route(FRED_UID), r#"{"profiles":[]}"#);
    for uid in ["p-infra", "p-addon", m.uid] {
        let published = serde_json::json!({"metadata": {"uid": uid}, "spec": {"published": {
            "packs": [{"name": format!("pack-{uid}"), "tag": "1.0.0", "type": "spectro",
                       "values": "a: 1"}]}}});
        stage.route(&profile_route(uid), &published.to_string());
        stage.route(&manifests_route(uid), r#"{"spec":{"packs":[]}}"#);
    }
    let update = cluster_profiles_route(FRED_UID);
    stage.route(&update, answer);
    std::fs::write(
        stage
            .path("routes")
            .join(format!("{}.status", Stage::route_key(&update))),
        status.to_string(),
    )
    .unwrap();
    let (o, steps) = stage.run("validate-packs.sh", &["7"]);
    assert!(steps.contains("== a move "), "{steps}{}", text(&o.stderr));
    (stage, steps)
}

/// The comparison of the move to [`SKIP_MOVE`], as a live run gave it. The route of the cluster
/// refuses the move above the upgrade window of kubernetes. Strata says that the move from
/// Kubernetes 1.35.8 to 1.37.0 skips a minor version.
fn skip_compared() -> serde_json::Value {
    let skip = MinorSkip::of("k8s", "kubernetes", "1.35.8", "1.37.0").unwrap();
    let mut validation = upgrade_refused();
    validation["clusterUid"] = FRED_UID.into();
    serde_json::json!({"paletteValidation": validation, "updateChecks": {"skippedMinor": skip}})
}

/// The refusal of the update of [`SKIP_MOVE`], as a live run gave it: HTTP 500 and
/// [`CLUSTER_UPDATE_FAILURE_CODE`]. The message holds the error that the route of the cluster gave.
fn skip_refused() -> String {
    let error = &upgrade_refused()["errors"][0];
    error_body(
        CLUSTER_UPDATE_FAILURE_CODE,
        &format!(
            "Cluster update failure Profile-strata-live-release: Pack-{}: {}",
            error["pack"].as_str().unwrap(),
            error["message"].as_str().unwrap()
        ),
    )
}

/// The refusal of the update of [`SKIP_MOVE`] by the rule of the `k8s` layer, with HTTP 400. The
/// code of Palette shows it. No live run gave it: the upgrade window of the pack refuses the move
/// first.
fn skip_refused_by_the_rule() -> String {
    error_body(
        K8S_UPGRADE_NOT_SUPPORTED_CODE,
        "Kubernetes upgrade from 1.35.8 to 1.37.0 is not supported",
    )
}

#[test]
fn validate_packs_sh_stage_7_asks_the_route_about_a_skip_of_a_minor_version_and_palette_refuses_the_update()
 {
    // a live run: the route of the cluster refuses the move, and the update gets HTTP 500 (#1002)
    let (stage, steps) = move_stage(&SKIP_MOVE, &skip_compared(), 500, &skip_refused());
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "move-cluster-record",
            "skip-record",
            "skip-asked",
            "skip-says",
            "skip-route",
            "skip-update",
            "skip-refused",
        ],
    );
    assert!(!steps.contains("variables-"), "{steps}");
    replaced_with(&stage, &SKIP_MOVE);
}

/// The update of stage 7 names the version of the move `m`, and the version of its profile that
/// fred runs. The Spectro Cloud provider sends a new version in this form. The entry gives no
/// variable.
fn replaced_with(stage: &Stage, m: &Move) {
    let sent = stage.sent("PATCH", &cluster_profiles_route(FRED_UID));
    assert_eq!(sent.len(), 1, "{sent:?}");
    let entries = sent[0]["profiles"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{sent:?}");
    assert_eq!(entries[0]["uid"], m.uid);
    assert_eq!(entries[0]["replaceWithProfile"], m.from);
    assert_eq!(entries[0]["variables"], serde_json::json!([]));
}

#[test]
fn validate_packs_sh_stage_7_fails_when_palette_takes_the_skip_or_strata_finds_no_skip() {
    // Palette takes the update, or the rule of the k8s layer refuses it: the book states another
    // result, and the check fails
    for (status, answer) in [(204, String::new()), (400, skip_refused_by_the_rule())] {
        let (_, steps) = move_stage(&SKIP_MOVE, &skip_compared(), status, &answer);
        passed(&steps, &["skip-says", "skip-route", "skip-update"]);
        failed(&steps, &["skip-refused"]);
    }

    // the route accepts the move, and strata says nothing about it
    let compared =
        serde_json::json!({"paletteValidation": {"clusterUid": FRED_UID, "accepts": true}});
    let (_, steps) = move_stage(&SKIP_MOVE, &compared, 500, &skip_refused());
    passed(&steps, &["skip-refused"]);
    failed(&steps, &["skip-says", "skip-route"]);
}

#[test]
fn validate_packs_sh_stage_7_sends_the_update_of_a_move_that_adds_a_required_variable() {
    let compared = serde_json::json!({
        "paletteValidation": {"clusterUid": FRED_UID, "accepts": true},
        "updateChecks": {"requiredVariables": {"code": INVALID_VARIABLE_CODE, "names": ["owner"]}}});
    let refused = error_body(INVALID_VARIABLE_CODE, &required_variable_message("owner"));
    let (stage, steps) = move_stage(&VARIABLES_MOVE, &compared, 500, &refused);
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "variables-record",
            "variables-asked",
            "variables-accepts",
            "variables-says",
            "variables-update",
            "variables-refused",
        ],
    );
    assert!(!steps.contains("skip-"), "{steps}");
    replaced_with(&stage, &VARIABLES_MOVE);

    // the refusal names another variable: the check fails
    let other = error_body(INVALID_VARIABLE_CODE, &required_variable_message("region"));
    let (_, steps) = move_stage(&VARIABLES_MOVE, &compared, 500, &other);
    failed(&steps, &["variables-refused"]);
}

#[test]
fn validate_packs_sh_stage_7_needs_a_cluster_and_a_version_and_runs_only_when_its_number_is_given()
{
    for env in [
        &[][..],
        &[("CLUSTER", "fred")][..],
        &[("SKIP", "a@1.0.0")][..],
    ] {
        let mut stage = Stage::new(serde_json::json!({}));
        for (k, v) in env {
            stage.env(k, v);
        }
        let (o, steps) = stage.run("validate-packs.sh", &["7"]);
        assert!(
            steps.contains("stage 7 skipped: give CLUSTER"),
            "{env:?}: {steps}{}",
            text(&o.stderr)
        );
        assert!(!steps.contains("move-"), "{steps}");
    }
    let mut stage = Stage::new(serde_json::json!({}));
    stage.env("CLUSTER", "fred");
    stage.env("SKIP", "a@1.0.0");
    let (_, steps) = stage.run("validate-packs.sh", &["5"]);
    assert!(
        !steps.contains("move-") && !steps.contains("skip-"),
        "{steps}"
    );
}

// ---- validate-route.sh -----------------------------------------------------------------------------

/// The report of `strata preflight --rule palette-validate --json`, with the one check.
fn route_report(verdict: &str, messages: &[&str]) -> String {
    serde_json::json!({"checks": [{"id": "palette-validate", "verdict": verdict, "messages": messages}]})
        .to_string()
}

/// A case of validate-route.sh whose body is an AWS body, because its fault is in a profile.
struct AwsCase {
    id: &'static str,
    /// The name of the profile that route-bodies.sh makes for the case.
    profile: &'static str,
    /// What the route says when it refuses the body, or `None` when it takes the body.
    refusal: Option<&'static str>,
}

/// The four cases of validate-route.sh whose body is an AWS body, and what the route says of each.
/// The profile of `profile-cloud-mismatch` is of the cloud type gcp: Palette answers HTTP 500, and
/// `palette-validate` reads it as a refusal. The route takes a pack version that does not list the
/// cloud type, so no route answers the check of `pack-cloud-support` (#415).
const AWS_CASES: [AwsCase; 4] = [
    AwsCase {
        id: "pack-state-disabled",
        profile: "strata-route-pack-disabled",
        refusal: Some("DisabledPacksForbidden: Disabled packs 'gloo' are forbidden"),
    },
    AwsCase {
        id: "pack-state-deleted",
        profile: "strata-route-pack-deleted",
        refusal: Some("ClusterProfileInvalidPackState: the pack is deleted"),
    },
    AwsCase {
        id: "profile-cloud-mismatch",
        profile: "strata-route-cloud-mismatch",
        refusal: Some(
            "ClusterProfilesNotSupported: Cluster profiles 'strata-route-cloud-mismatch' are not supported with 'aws' environment",
        ),
    },
    AwsCase {
        id: "pack-cloud-support",
        profile: "strata-route-cloud-support",
        refusal: None,
    },
];

/// The case of validate-route.sh whose body names a VPC of the lab (#816).
const CIDR_CASE: &str = "cidr-overlap";

/// The message of the refusal of the body of `CIDR_CASE`, as the message template of Palette
/// writes it.
const CIDR_OVERLAP_MESSAGE: &str = "Kubernetes podCIDR '172.31.0.0/16' is overlapping with vpc 'default' cidr block '172.31.0.0/16'";

/// The case of validate-route.sh whose pod CIDR comes from the variable `pod_cidr` of a profile
/// that route-bodies.sh makes (#829).
const CIDR_VARIABLE_CASE: &str = "cidr-variable";

/// The name of the profile of `CIDR_VARIABLE_CASE`.
const CIDR_VARIABLE_PROFILE: &str = "strata-route-cidr-variable";

/// What `palette-validate` says of the body of `CIDR_VARIABLE_CASE`: the code and the message of
/// Palette. The mark of `pod_cidr` is in place of its value `172.31.0.0/17`.
const CIDR_VARIABLE_SAID: &str = "K8SCidrOverlap: Kubernetes podCIDR '[value of pod_cidr]' is overlapping with vpc 'default' cidr block '172.31.0.0/16'";

/// The answer of the validate route to the body of `CIDR_CASE`, with HTTP 500. The code of Palette
/// shows it; no live run shows it yet. Strata reads it as a refusal.
fn cidr_overlap_answer() -> String {
    error_body("K8SCidrOverlap", CIDR_OVERLAP_MESSAGE)
}

/// The case of `AWS_CASES` that the route takes.
fn aws_case_taken() -> &'static AwsCase {
    AWS_CASES
        .iter()
        .find(|case| case.refusal.is_none())
        .expect("one case of AWS_CASES has no refusal")
}

/// Answer the validate route for the clean AWS body, for each case of `AWS_CASES`, for
/// `CIDR_CASE`, and for `CIDR_VARIABLE_CASE`. The route refuses a case with its refusal. It takes a
/// case with no refusal, and a case in `takes`. The three reports of `CIDR_VARIABLE_CASE` hold the
/// message with the mark. report.md holds it as markdown, as strata-preflight writes it: with a `\`
/// before each bracket of the mark (#872).
fn answer_aws_cases(stage: &mut Stage, takes: &[&str]) {
    stage.strata(
        "preflight */aws-clean.json --cloud aws *",
        0,
        &route_report("passed", &[]),
    );
    let reports = stage.path(&format!("strata/out/{CIDR_VARIABLE_CASE}"));
    std::fs::create_dir_all(&reports).unwrap();
    let markdown = strata::text::markdown_cell(CIDR_VARIABLE_SAID);
    for (file, text) in [
        ("report.md", markdown.as_str()),
        ("report.json", CIDR_VARIABLE_SAID),
        ("report.html", CIDR_VARIABLE_SAID),
    ] {
        std::fs::write(reports.join(file), text).unwrap();
    }
    let cidr = format!("K8SCidrOverlap: {CIDR_OVERLAP_MESSAGE}");
    let cases = AWS_CASES.iter().map(|case| (case.id, case.refusal)).chain([
        (CIDR_CASE, Some(cidr.as_str())),
        (CIDR_VARIABLE_CASE, Some(CIDR_VARIABLE_SAID)),
    ]);
    for (id, refusal) in cases {
        let (code, report) = match refusal {
            Some(message) if !takes.contains(&id) => (1, route_report("failed", &[message])),
            _ => (0, route_report("passed", &[])),
        };
        stage.strata(
            &format!("preflight */{id}.json --cloud aws *"),
            code,
            &report,
        );
    }
}

/// The cases of validate-route.sh that the route refuses on the clean body of their engine, and
/// what the route says of each. `OWN_BODY_CASE` has a body of its own.
const ROUTE_REFUSALS: [(&str, &str); 13] = [
    (
        "vsphere-instance-floor-cpu",
        "InvalidParam: numCPUs should be equal or greater than 1",
    ),
    (
        "vsphere-instance-floor-memory",
        "InvalidParam: memoryMiB should be equal or greater than 1024 MiB",
    ),
    (
        "vsphere-instance-floor-disk",
        "InvalidParam: diskGiB should be equal or greater than 20 GiB",
    ),
    (
        "vsphere-instance-floor-no-type",
        "InvalidParam: instanceType should not be empty",
    ),
    (
        "eks-ami-type-al2",
        "UnsupportedAmiType: AMI type 'AL2_x86_64' is not supported",
    ),
    (
        "eks-ami-type-unknown",
        "IsValidValue: Invalid amiType 'BOTTLEROCKET_x86_64' specified",
    ),
    (
        "ssh-key-format-vsphere",
        "SshKeyValidationFailure: ssh: no key found",
    ),
    (
        "vsphere-static-ip-pool-empty",
        "InvalidParam: ParentPoolUid should not be empty",
    ),
    (
        "vsphere-static-ip-pool-dhcp",
        "InvalidParam: staticIp is not allowed on a DHCP cluster",
    ),
    (
        "vsphere-controlplane-endpoint-no-host",
        "InvalidParam: Host endpoint should not be empty",
    ),
    (
        DOMAIN_CASE,
        "InvalidDNS: Invalid dns name 'lab example.com'",
    ),
    (
        "ntp-servers-vsphere",
        "InvalidParam: ntpServers entry is not an address",
    ),
    (
        OWN_BODY_CASE,
        "DisabledPacksForbidden: Disabled packs 'nginx' are forbidden",
    ),
];

/// The case of `ROUTE_REFUSALS` whose fault is in a profile, so its body is a file of its own.
const OWN_BODY_CASE: &str = "pack-state-disabled";

/// The case of `ROUTE_REFUSALS` whose fault is a search domain that is not a DNS name (#1117).
const DOMAIN_CASE: &str = "vsphere-controlplane-endpoint-bad-domain";

/// A body of a create on vSphere that holds what the faults of validate-route.sh edit.
const VSPHERE_BODY: &str = r#"{"spec": {
  "cloudConfig": {
    "staticIp": true,
    "placement": {"network": {"networkName": "net", "parentPoolUid": "pool-1", "staticIp": true}},
    "sshKeys": ["ssh-ed25519 AAAA barney"],
    "ntpServers": ["pool.ntp.org"],
    "controlPlaneEndpoint": {"type": "VIP", "host": "10.0.0.5"}
  },
  "machinepoolconfig": [{
    "poolConfig": {"name": "worker-pool"},
    "cloudConfig": {
      "instanceType": {"numCPUs": 4, "memoryMiB": 8192, "diskGiB": 60},
      "placements": [{"network": {"networkName": "net", "parentPoolUid": "pool-1", "staticIp": true}}]
    }
  }]
}}"#;

/// A stage for validate-route.sh. It has the clean bodies of vSphere and EKS in `bodies/`, and the
/// answers of the route to the faults that it makes. `answers` replaces the answer for a case with
/// a verdict and a message: a fault that the route takes, or a refusal for another reason.
fn validate_route_stage(answers: &[(&str, &str, &str)]) -> Stage {
    let mut stage = Stage::new(serde_json::json!({}));
    std::fs::create_dir_all(stage.path("bodies")).unwrap();
    std::fs::write(stage.path("bodies/vsphere-clean.json"), VSPHERE_BODY).unwrap();
    std::fs::write(
        stage.path("bodies/eks-clean.json"),
        r#"{"spec": {"machinepoolconfig": [{"poolConfig": {"name": "worker-pool"}, "cloudConfig": {"amiType": "AL2023_x86_64_STANDARD"}}]}}"#,
    )
    .unwrap();
    // a body of its own: the fault is in a profile
    std::fs::write(stage.path(&format!("bodies/{OWN_BODY_CASE}.json")), "{}").unwrap();
    for (case, message) in ROUTE_REFUSALS {
        let (verdict, message) = answers
            .iter()
            .find(|a| a.0 == case)
            .map_or(("failed", message), |a| (a.1, a.2));
        let messages: Vec<&str> = if message.is_empty() {
            vec![]
        } else {
            vec![message]
        };
        let glob = if case == OWN_BODY_CASE {
            format!("preflight */{case}.json *")
        } else {
            format!("preflight {case}.json *")
        };
        stage.strata(&glob, 1, &route_report(verdict, &messages));
    }
    for engine in ["vsphere", "eks"] {
        stage.strata(
            &format!("preflight */{engine}-clean.json *"),
            0,
            &route_report("passed", &[]),
        );
    }
    stage
}

#[test]
fn validate_route_sh_sends_each_fault_to_the_route_and_expects_a_refusal_that_names_it() {
    let stage = validate_route_stage(&[]);
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("validate-route.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");

    let cases = ROUTE_REFUSALS.map(|(case, _)| case);
    let says: Vec<String> = cases.iter().map(|c| format!("{c}-says")).collect();
    let mut ids = vec!["vsphere-clean", "eks-clean"];
    ids.extend(cases);
    ids.extend(says.iter().map(String::as_str));
    passed(&steps, &ids);
    // the clean body is asked for once, and a case with no body of its engine is named and skipped
    assert_eq!(steps.matches("vsphere-clean ").count(), 1, "{steps}");
    for skipped in [
        "edge-two-node-pxk",
        "azure-ssh-key-empty",
        "ntp-servers-edge",
        "palette-validate-edge-bad-domain",
        "pack-cloud-support",
        CIDR_CASE,
    ] {
        assert!(
            steps.contains(&format!("skipped {skipped}: no ")),
            "{steps}"
        );
    }
    assert!(
        !steps.contains(&format!("{OWN_BODY_CASE}: no")),
        "an own body is read: {steps}"
    );

    // each fault is one edit of the clean body of its engine, and nothing else changes
    let made =
        |case: &str| -> serde_json::Value { read_json(&stage.path(&format!("out/{case}.json"))) };
    let clean: serde_json::Value = serde_json::from_str(VSPHERE_BODY).unwrap();
    let pool = "/spec/machinepoolconfig/0/cloudConfig";
    assert_eq!(
        made("vsphere-instance-floor-cpu").pointer(&format!("{pool}/instanceType/numCPUs")),
        Some(&serde_json::json!(0))
    );
    assert_eq!(
        made("vsphere-instance-floor-memory").pointer(&format!("{pool}/instanceType/memoryMiB")),
        Some(&serde_json::json!(512))
    );
    assert_eq!(
        made("vsphere-instance-floor-disk").pointer(&format!("{pool}/instanceType/diskGiB")),
        Some(&serde_json::json!(10))
    );
    assert_eq!(
        made("vsphere-instance-floor-no-type").pointer(&format!("{pool}/instanceType")),
        None
    );
    assert_eq!(
        made("ssh-key-format-vsphere")["spec"]["cloudConfig"]["sshKeys"],
        serde_json::json!(["ssh-rsa"])
    );
    let empty = made("vsphere-static-ip-pool-empty");
    assert_eq!(
        empty.pointer("/spec/cloudConfig/placement/network/parentPoolUid"),
        Some(&serde_json::json!(""))
    );
    assert_eq!(
        empty.pointer(&format!("{pool}/placements/0/network/parentPoolUid")),
        Some(&serde_json::json!(""))
    );
    let dhcp = made("vsphere-static-ip-pool-dhcp");
    assert_eq!(
        dhcp.pointer("/spec/cloudConfig/staticIp"),
        Some(&serde_json::json!(false))
    );
    assert_eq!(
        dhcp.pointer(&format!("{pool}/placements/0/network/staticIp")),
        Some(&serde_json::json!(true))
    );
    assert_eq!(
        made("vsphere-controlplane-endpoint-no-host")
            .pointer("/spec/cloudConfig/controlPlaneEndpoint"),
        Some(&serde_json::json!({"type": "VIP", "host": ""}))
    );
    assert_eq!(
        made(DOMAIN_CASE).pointer("/spec/cloudConfig/controlPlaneEndpoint"),
        Some(&serde_json::json!({"type": "VIP", "host": "10.0.0.5",
            "ddnsSearchDomain": "lab example.com"}))
    );
    assert_eq!(
        made("ntp-servers-vsphere")["spec"]["cloudConfig"]["ntpServers"],
        serde_json::json!(["not a host name!"])
    );
    assert_eq!(
        made("eks-ami-type-al2").pointer("/spec/machinepoolconfig/0/cloudConfig/amiType"),
        Some(&serde_json::json!("AL2_x86_64"))
    );
    // an edit leaves the rest of the body as it was
    let mut same = made("ssh-key-format-vsphere");
    same["spec"]["cloudConfig"]["sshKeys"] = clean["spec"]["cloudConfig"]["sshKeys"].clone();
    assert_eq!(same, clean);
}

#[test]
fn validate_route_sh_fails_on_a_fault_that_the_route_takes_and_on_a_refusal_for_another_reason() {
    // the route takes an AL2 type: its case fails
    let stage = validate_route_stage(&[("eks-ami-type-al2", "passed", "")]);
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("validate-route.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    // the report of a body that passed names no fault
    failed(&steps, &["eks-ami-type-al2", "eks-ami-type-al2-says"]);
    passed(
        &steps,
        &["eks-ami-type-unknown", "vsphere-instance-floor-cpu"],
    );

    // the route refuses the cpu fault, but not for the fault: the refusal does not name the cpu
    let stage = validate_route_stage(&[(
        "vsphere-instance-floor-cpu",
        "failed",
        "ResourceNotFound: cloud account 'x' does not exist",
    )]);
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("validate-route.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    passed(&steps, &["vsphere-instance-floor-cpu"]);
    failed(&steps, &["vsphere-instance-floor-cpu-says"]);
}

#[test]
fn validate_route_sh_prints_its_usage_and_needs_a_directory_of_bodies() {
    let stage = Stage::new(serde_json::json!({}));
    let o = stage.run("validate-route.sh", &["--help"]).0;
    assert_eq!(o.status.code(), Some(0));
    assert!(
        text(&o.stdout).contains("The cluster validate route test (#243)"),
        "{}",
        text(&o.stdout)
    );
    let o = stage.run("validate-route.sh", &[]).0;
    assert_eq!(o.status.code(), Some(2), "no directory is usage, exit 2");
    let o = stage.run("validate-route.sh", &["/no/such/directory"]).0;
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("no directory /no/such/directory"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn validate_route_sh_checks_that_the_three_reports_of_cidr_variable_hold_the_mark_and_not_the_value()
 {
    let body = serde_json::json!({"spec": {"profiles": [{"uid": format!("uid-{CIDR_VARIABLE_PROFILE}"),
        "packValues": [], "variables": [{"name": "pod_cidr", "value": "172.31.0.0/17"}]}]}});
    let run = |reports: &[(&str, String)]| {
        let mut stage = Stage::new(serde_json::json!({}));
        std::fs::create_dir_all(stage.path("bodies")).unwrap();
        std::fs::write(stage.path("bodies/aws-clean.json"), "{}").unwrap();
        std::fs::write(
            stage.path(&format!("bodies/{CIDR_VARIABLE_CASE}.json")),
            body.to_string(),
        )
        .unwrap();
        stage.wrap_strata(&fake_strata_route());
        answer_aws_cases(&mut stage, &[]);
        let dir = stage.path(&format!("strata/out/{CIDR_VARIABLE_CASE}"));
        for (file, text) in reports {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let bodies = stage.path("bodies");
        let (_, steps) = stage.run("validate-route.sh", &[bodies.to_str().unwrap()]);
        let marks = format!("{CIDR_VARIABLE_CASE}-marks");
        let out = std::fs::read_to_string(stage.path(&format!("out/{marks}.out"))).unwrap();
        (steps, marks, out)
    };

    // the three reports hold the mark of pod_cidr, and report.md escapes its brackets (#872)
    assert!(
        strata::text::markdown_cell(CIDR_VARIABLE_SAID).contains(r"'\[value of pod_cidr\]'"),
        "the report of markdown escapes the mark"
    );
    let (steps, marks, _) = run(&[]);
    passed(&steps, &[CIDR_VARIABLE_CASE, "cidr-variable-says", &marks]);
    seen(&steps, &["cidr-variable-reports"]);

    // a report that holds the mark and the value, and a report with no mark
    let value = format!("{CIDR_VARIABLE_SAID}\npod CIDR 172.31.0.0/17");
    for (file, text, says) in [
        (
            "report.html",
            value.as_str(),
            "report.html holds the value of pod_cidr",
        ),
        (
            "report.json",
            "no message",
            "report.json holds no mark of pod_cidr",
        ),
    ] {
        let (steps, marks, out) = run(&[(file, text.to_string())]);
        failed(&steps, &[&marks]);
        assert_eq!(out.trim(), says, "{steps}");
    }
}

#[test]
fn validate_route_sh_runs_each_case_whose_body_is_an_aws_body() {
    let mut stage = Stage::new(serde_json::json!({}));
    std::fs::create_dir_all(stage.path("bodies")).unwrap();
    let cases: Vec<&str> = AWS_CASES
        .iter()
        .map(|case| case.id)
        .chain([CIDR_CASE])
        .collect();
    for body in std::iter::once("aws-clean").chain(cases.iter().copied()) {
        std::fs::write(stage.path(&format!("bodies/{body}.json")), "{}").unwrap();
    }
    // each case goes to the route of AWS. The glob names the cloud, so a case on another engine
    // finds no answer. Such a case passes as a body that the route takes
    answer_aws_cases(&mut stage, &[]);
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("validate-route.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let mut ids = vec!["aws-clean".to_string()];
    for case in &cases {
        ids.push(case.to_string());
        ids.push(format!("{case}-says"));
    }
    passed(&steps, &ids.iter().map(String::as_str).collect::<Vec<_>>());
    for case in &cases {
        assert!(!steps.contains(&format!("skipped {case}")), "{steps}");
    }
    assert_eq!(steps.matches("aws-clean ").count(), 1, "{steps}");

    // a route that takes the body of cidr-overlap, or a check that reads its refusal as an error,
    // fails both checks of the case
    for (code, verdict) in [(0, "passed"), (2, "error")] {
        let mut stage = Stage::new(serde_json::json!({}));
        std::fs::create_dir_all(stage.path("bodies")).unwrap();
        for body in ["aws-clean", CIDR_CASE] {
            std::fs::write(stage.path(&format!("bodies/{body}.json")), "{}").unwrap();
        }
        stage.strata(
            "preflight */aws-clean.json --cloud aws *",
            0,
            &route_report("passed", &[]),
        );
        let error = format!(
            "{} failed with HTTP 500: {}",
            post(&aws_validate_route()),
            cidr_overlap_answer()
        );
        let messages: &[&str] = if verdict == "error" { &[&error] } else { &[] };
        stage.strata(
            &format!("preflight */{}.json --cloud aws *", CIDR_CASE),
            code,
            &route_report(verdict, messages),
        );
        let bodies = stage.path("bodies");
        let (o, steps) = stage.run("validate-route.sh", &[bodies.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(1), "{verdict}: {steps}");
        failed(&steps, &[CIDR_CASE]);
        if verdict == "passed" {
            failed(&steps, &["cidr-overlap-says"]);
        }
    }
}

#[test]
fn validate_route_sh_expects_the_route_to_take_a_pack_version_that_does_not_list_the_cloud_type() {
    // the route takes the body, so no route answers the check, and the rule stays (#415)
    let taken = aws_case_taken().id;
    let says = format!("{taken}-says");
    let mut stage = Stage::new(serde_json::json!({}));
    std::fs::create_dir_all(stage.path("bodies")).unwrap();
    for body in ["aws-clean", taken] {
        std::fs::write(stage.path(&format!("bodies/{body}.json")), "{}").unwrap();
    }
    stage.strata(
        "preflight */aws-clean.json --cloud aws *",
        0,
        &route_report("passed", &[]),
    );
    let taken_glob = format!("preflight */{taken}.json --cloud aws *");
    stage.strata(&taken_glob, 0, &route_report("passed", &[]));
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("validate-route.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(&steps, &[taken, &says]);

    // a route that refuses the body answers the check: both checks fail, so the lead removes the
    // rule from the catalog
    let mut stage = Stage::new(serde_json::json!({}));
    std::fs::create_dir_all(stage.path("bodies")).unwrap();
    for body in ["aws-clean", taken] {
        std::fs::write(stage.path(&format!("bodies/{body}.json")), "{}").unwrap();
    }
    stage.strata(
        "preflight */aws-clean.json --cloud aws *",
        0,
        &route_report("passed", &[]),
    );
    stage.strata(
        &taken_glob,
        1,
        &route_report(
            "failed",
            &["PackNotSupported: the pack does not support aws"],
        ),
    );
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("validate-route.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &[taken, &says]);
}

// ---- route-bodies.sh -------------------------------------------------------------------------------

/// The pack listing of the lab. It holds the packs that route-bodies.sh pins. It also holds the
/// packs that its search for `pack-cloud-support` skips. These are one of another registry,
/// one that lists aws, one that lists `all`, one with no cloud type, and one of another layer.
/// `gcp-dns`, which lists gcp alone, is in the listing when `without_aws` is true.
fn route_packs(without_aws: bool) -> String {
    let pack = |name: &str, version: &str, registry: &str, layer: &str, clouds: &[&str]| {
        let uid = format!("pk-{name}");
        PackFixture::new(name, layer, version, &uid, registry, "", "").summary(clouds)
    };
    let mut items = vec![
        pack("gcp-elsewhere", "1.0.0", "reg-other", "addon", &["gcp"]),
        pack("aws-and-gcp", "3.0.0", "reg-pub", "addon", &["aws", "gcp"]),
        pack("all-clouds", "4.0.0", "reg-pub", "addon", &["all"]),
        pack("no-clouds", "5.0.0", "reg-pub", "addon", &[]),
        pack("gcp-csi", "6.0.0", "reg-pub", "csi", &["gcp"]),
        pack("gloo", "1.2.18", "reg-pub", "addon", &["all"]),
        pack("generic-vm-libvirt", "1.0.0", "reg-pub", "infra", &["all"]),
        pack("cert-manager", "1.21.1", "reg-pub", "addon", &["all"]),
    ];
    if without_aws {
        items.push(pack("gcp-dns", "2.0.0", "reg-pub", "addon", &["gcp"]));
    }
    pack_listing_answer(serde_json::json!(items)).to_string()
}

/// A `strata` for route-bodies.sh. `preflight BODY` keeps a copy of BODY in strata/seen/, and logs
/// `VALIDATE <file>` to the log of the stand-in curl. Palette answers 404 for a profile of BODY
/// that the log shows a DELETE for. Strata then exits 2 with no report. With `--out DIR`, it copies
/// the files of strata/out/CASE into DIR, for the body CASE.json. A call it does not answer goes to
/// the answers of the stage.
fn fake_strata_route() -> String {
    // bash gives `$uid` the uid of each profile of the body
    let (get, profile) = (Method::Get, profile_route("$uid"));
    format!(
        r#"#!/usr/bin/env bash
if [ "$1" = preflight ]; then
  mkdir -p "$FAKE_STRATA/seen"
  cp "$2" "$FAKE_STRATA/seen/$(basename "$2")"
  echo "VALIDATE $(basename "$2")" >> "$FAKE_LOG"
  for uid in $(jq -r '.spec.profiles[].uid' "$2"); do
    if grep -qx "DELETE {profile}" "$FAKE_LOG"; then
      echo "{get} {profile} failed with HTTP 404: ResourceNotFound" >&2
      exit 2
    fi
  done
  # --out DIR writes the reports of the case from $FAKE_STRATA/out/<case>, when that is there
  out=""; prev=""
  for a in "$@"; do [ "$prev" = --out ] && out=$a; prev=$a; done
  reports="$FAKE_STRATA/out/$(basename "$2" .json)"
  if [ -n "$out" ] && [ -d "$reports" ]; then mkdir -p "$out" && cp "$reports"/* "$out"/; fi
fi
exec "$(dirname "$0")/fake-strata-rules" "$@"
"#
    )
}

/// The release profile `r-1` of the lab, on AWS. Its Kubernetes pack sets `podCIDR`, so
/// route-bodies.sh can write the body of `cidr-overlap`. The OS pack comes first, and its values
/// hold the key too (#816).
const RELEASE_ON_AWS: &str = r#"{"spec":{"published":{"cloudType":"aws","packs":[
    {"name":"ubuntu-aws","tag":"24.04","layer":"os","values":"pack:\n  podCIDR: \"not of the Kubernetes pack\"\n"},
    {"name":"kubernetes","tag":"1.33.2","layer":"k8s","values":"pack:\n  podCIDR: \"192.168.0.0/16\"\n  serviceClusterIpRange: \"10.96.0.0/12\"\n"}]}}}"#;

/// The values of the Kubernetes pack of `RELEASE_ON_AWS` in the body of `cidr-overlap`: the CIDR
/// of the VPC `vpc-1` is the pod CIDR.
const CIDR_OVERLAP_VALUES: &str =
    "pack:\n  podCIDR: \"172.31.0.0/16\"\n  serviceClusterIpRange: \"10.96.0.0/12\"\n";

/// The VPCs of the region of the lab.
///
/// The first has no CIDR, and the second has no subnet in the zone `us-east-2a` of the pools. So
/// the body of `cidr-overlap` names the third, and its subnet `subnet-1a` for each pool (#824).
const LAB_VPCS: &str = r#"{"vpcs":[
    {"vpcId":"vpc-0","name":"no-cidr","subnets":[{"subnetId":"subnet-0a","az":"us-east-2a"}]},
    {"vpcId":"vpc-2","name":"other-zone","cidrBlock":"10.0.0.0/16",
        "subnets":[{"subnetId":"subnet-2b","az":"us-east-2b"}]},
    {"vpcId":"vpc-1","name":"default","cidrBlock":"172.31.0.0/16",
        "subnets":[{"subnetId":"subnet-1b","az":"us-east-2b"},{"subnetId":"subnet-1a","az":"us-east-2a","isPrivate":true}]}]}"#;

/// The VPC route of the region of the lab.
const LAB_VPCS_ROUTE: &str = "/v1/clouds/aws/regions/us-east-2/vpcs";

/// Palette answers the POST of the validate route of AWS with `status` and `body`.
fn answer_aws_validate(stage: &Stage, status: &str, body: &str) {
    let route = aws_validate_route();
    stage.route(&route, body);
    std::fs::write(
        stage
            .path("routes")
            .join(format!("{}.status", Stage::route_key(&route))),
        status,
    )
    .unwrap();
}

/// The start of the line of `steps.log` for the case `case`, which route-bodies.sh skips. Palette
/// refuses the create of its profile with `pack`, with HTTP 500 and the code `code`.
fn refused_create(case: &str, pack: &str, code: &str) -> String {
    format!(
        "skipped {case}: Palette refuses the profile with {pack}: api.sh: {} {PROFILES} answered HTTP 500: {{\"code\":\"{code}\"",
        Method::Post
    )
}

/// A stage of route-bodies.sh in a lab on AWS. The lab has the account `lab-aws`, the release
/// profile `r-1` on AWS, the registry `Public Repo`, the packs `packs`, and the VPCs `LAB_VPCS`.
/// Palette makes a profile for each `POST /v1/clusterprofiles` with the uid `uid-<name>`, and
/// publishes and deletes it. The validate route refuses the fault of each case, except
/// `pack-cloud-support` and the cases in `takes`, which it takes. It refuses the body of
/// `cidr-overlap` with HTTP 500 and `K8SCidrOverlap`.
fn route_bodies_stage(packs: &str, takes: &[&str]) -> Stage {
    let mut stage = Stage::new(serde_json::json!({
        "project_uid": "p-1", "release_profile_uid": "r-1",
    }));
    let tfvars = stage.path("terraform.tfvars");
    std::fs::write(
        &tfvars,
        "cloud = \"aws\"\ncloud_account_name = \"lab-aws\"\nregion = \"us-east-2\"\nssh_key_name = \"lab\"\n",
    )
    .unwrap();
    stage.env("TFVARS", tfvars.to_str().unwrap());
    stage.route(
        CLOUD_ACCOUNT_SUMMARY,
        r#"{"items":[{"kind":"aws","metadata":{"name":"lab-aws","uid":"acc-1"}}]}"#,
    );
    stage.route(&profile_route("r-1"), RELEASE_ON_AWS);
    stage.route(LAB_VPCS_ROUTE, LAB_VPCS);
    answer_aws_validate(&stage, "500", &cidr_overlap_answer());
    stage.route(
        REGISTRY_LISTING,
        r#"{"items":[{"name":"Public Repo","uid":"reg-pub"},{"name":"Other","uid":"reg-other"}]}"#,
    );
    stage.route(PROFILE_LISTING, r#"{"items":[]}"#);
    stage.route(PACKS, packs);
    executable(
        &stage.answer_file(PROFILES, ".sh"),
        &format!(
            "#!/usr/bin/env bash\njq -c '{{uid: (\"uid-\" + .metadata.name)}}' \"$FAKE_ROUTES/{}\"\n",
            Stage::sent_key(Method::Post.as_str(), PROFILES)
        ),
    );
    // the copy of the release profile for the case of the variable reads its manifests
    stage.route(&manifests_route("r-1"), r#"{"spec":{"packs":[]}}"#);
    let profiles = AWS_CASES.iter().map(|case| case.profile);
    for name in profiles.chain([CIDR_VARIABLE_PROFILE]) {
        stage.route(&publish_route(&format!("uid-{name}")), "{}");
        stage.route(&profile_route(&format!("uid-{name}")), "{}");
    }
    stage.wrap_strata(&fake_strata_route());
    answer_aws_cases(&mut stage, takes);
    stage
}

/// The uids of the profiles that route-bodies.sh makes, in order. The profile of each case of
/// `AWS_CASES` comes first, and then the copy of the release profile for `CIDR_VARIABLE_CASE`.
fn made_profiles() -> Vec<String> {
    let names = AWS_CASES.iter().map(|case| case.profile);
    names
        .chain([CIDR_VARIABLE_PROFILE])
        .map(|name| format!("uid-{name}"))
        .collect()
}

/// The profiles that the script deleted, in order, as the uids.
fn deleted_profiles(stage: &Stage) -> Vec<String> {
    // the route of a profile ends with its uid
    let delete = format!("DELETE {}", profile_route(""));
    lines_of(&stage.path("curl.log"))
        .iter()
        .filter_map(|l| l.strip_prefix(delete.as_str()))
        .map(str::to_string)
        .collect()
}

#[test]
fn route_bodies_sh_runs_validate_route_on_the_bodies_while_the_profiles_live_and_deletes_each_after()
 {
    let stage = route_bodies_stage(&route_packs(true), &[]);
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(
        !steps.contains("FAIL") && !steps.contains("skipped"),
        "{steps}"
    );

    let mut ids = vec!["aws-clean-body".to_string(), "validate-route".to_string()];
    for AwsCase { id: case, .. } in &AWS_CASES {
        ids.push(format!("{case}-body"));
        ids.push(format!("{case}-deleted"));
    }
    for check in ["body", "status", "code"] {
        ids.push(format!("{CIDR_CASE}-{check}"));
    }
    for check in ["body", "deleted"] {
        ids.push(format!("{CIDR_VARIABLE_CASE}-{check}"));
    }
    passed(&steps, &ids.iter().map(String::as_str).collect::<Vec<_>>());

    // the clean body is the body of create_body: the account, the release profile, the region
    let clean = read_json(&bodies.join("aws-clean.json"));
    assert_eq!(clean["metadata"]["name"], "strata-route-aws");
    assert_eq!(clean["spec"]["cloudAccountUid"], "acc-1");
    assert_eq!(clean["spec"]["cloudConfig"]["region"], "us-east-2");
    assert_eq!(
        clean["spec"]["profiles"],
        serde_json::json!([{"uid": "r-1", "packValues": [], "variables": []}])
    );

    // the body of cidr-overlap is the clean body with the VPC that has a CIDR and a subnet in the
    // zone of the pools. Each pool names that subnet. Its Kubernetes pack has the CIDR of the VPC
    // as the pod CIDR. The script sent it to the route, and asked for the VPCs of the account of
    // the lab (#816, #824)
    let cidr_file = bodies.join(format!("{CIDR_CASE}.json"));
    let mut cidr = read_json(&cidr_file);
    assert_eq!(
        stage.sent(Method::Post.as_str(), &aws_validate_route()),
        [cidr.clone()]
    );
    assert_eq!(cidr["spec"]["cloudConfig"]["vpcId"], "vpc-1");
    assert_eq!(
        cidr["spec"]["profiles"],
        serde_json::json!([{"uid": "r-1", "variables": [], "packValues": [
            {"name": "kubernetes", "tag": "1.33.2", "values": CIDR_OVERLAP_VALUES}]}])
    );
    let pools = cidr["spec"]["machinepoolconfig"].as_array_mut().unwrap();
    assert_eq!(pools.len(), 2);
    for pool in pools {
        let config = pool["cloudConfig"].as_object_mut().unwrap();
        assert_eq!(
            config.remove("subnets"),
            Some(serde_json::json!([{"id": "subnet-1a", "az": "us-east-2a"}])),
            "{config:?}"
        );
    }
    let asked = std::fs::read_to_string(stage.path(&format!(
        "routes/sent/GET_{}.request",
        Stage::route_key(LAB_VPCS_ROUTE)
    )))
    .unwrap();
    assert!(
        asked.starts_with("query=cloudAccountUid=acc-1\n"),
        "{asked}"
    );
    let status = std::fs::read_to_string(stage.path("out/cidr-overlap-status.out")).unwrap();
    assert_eq!(status, format!("HTTP 500\n{}", cidr_overlap_answer()));
    cidr["spec"]["cloudConfig"]["vpcId"] = clean["spec"]["cloudConfig"]["vpcId"].clone();
    cidr["spec"]["profiles"] = clean["spec"]["profiles"].clone();
    assert_eq!(cidr, clean, "nothing else changes");

    // a case body is the clean body and one more profile, the one that the script made. The
    // directory holds no case body at the end, so the test reads what validate-route.sh got.
    for AwsCase {
        id: case,
        profile: name,
        ..
    } in &AWS_CASES
    {
        let mut body = read_json(&stage.path(&format!("strata/seen/{case}.json")));
        assert_eq!(
            body["spec"]["profiles"],
            serde_json::json!([
                {"uid": "r-1", "packValues": [], "variables": []},
                {"uid": format!("uid-{name}"), "packValues": [], "variables": []},
            ]),
            "{case}"
        );
        body["spec"]["profiles"] = clean["spec"]["profiles"].clone();
        assert_eq!(body, clean, "{case}: nothing else changes");
    }

    // the body of cidr-variable is the body of cidr-overlap with the copy of the release profile.
    // The copy reads the pod CIDR from pod_cidr, and the body gives it the first half of the CIDR
    // of the VPC (#829)
    let mut variable = read_json(&stage.path(&format!("strata/seen/{CIDR_VARIABLE_CASE}.json")));
    assert_eq!(
        variable["spec"]["profiles"],
        serde_json::json!([{"uid": format!("uid-{CIDR_VARIABLE_PROFILE}"), "packValues": [],
            "variables": [{"name": "pod_cidr", "value": "172.31.0.0/17"}]}])
    );
    variable["spec"]["profiles"] = cidr["spec"]["profiles"].clone();
    let mut overlap = read_json(&cidr_file);
    overlap["spec"]["profiles"] = cidr["spec"]["profiles"].clone();
    assert_eq!(variable, overlap, "nothing else changes");
    let mut posted = stage.sent(Method::Post.as_str(), PROFILES);
    let copy = posted
        .pop()
        .expect("the copy is the last profile that the script makes");
    assert_eq!(copy["metadata"]["name"], CIDR_VARIABLE_PROFILE);
    assert_eq!(
        copy["spec"]["variables"],
        serde_json::json!([{"name": "pod_cidr", "displayName": "pod_cidr", "format": "string",
            "required": false, "defaultValue": ""}])
    );
    let values: Vec<&str> = copy["spec"]["template"]["packs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["values"].as_str().unwrap())
        .collect();
    assert_eq!(
        values,
        [
            "pack:\n  podCIDR: \"not of the Kubernetes pack\"\n",
            "pack:\n  podCIDR: \"{{.spectro.var.pod_cidr}}\"\n  serviceClusterIpRange: \"10.96.0.0/12\"\n",
        ],
        "only the Kubernetes pack reads the variable"
    );

    // each other profile is an add-on profile with the pack of its case, of the cloud type of its
    // case
    let made: Vec<(String, String, String, String, String, String)> = posted
        .iter()
        .map(|p| {
            let template = &p["spec"]["template"];
            let pack = &template["packs"][0];
            let field = |v: &serde_json::Value| v.as_str().unwrap().to_string();
            (
                field(&p["metadata"]["name"]),
                field(&template["type"]),
                field(&template["cloudType"]),
                field(&pack["name"]),
                field(&pack["tag"]),
                field(&pack["uid"]),
            )
        })
        .collect();
    let want = [
        (
            "strata-route-pack-disabled",
            "all",
            "gloo",
            "1.2.18",
            "pk-gloo",
        ),
        (
            "strata-route-pack-deleted",
            "all",
            "generic-vm-libvirt",
            "1.0.0",
            "pk-generic-vm-libvirt",
        ),
        (
            "strata-route-cloud-mismatch",
            "gcp",
            "cert-manager",
            "1.21.1",
            "pk-cert-manager",
        ),
        (
            "strata-route-cloud-support",
            "all",
            "gcp-dns",
            "2.0.0",
            "pk-gcp-dns",
        ),
    ]
    .map(|(name, cloud, pack, tag, uid)| {
        let s = str::to_string;
        (s(name), s("add-on"), s(cloud), s(pack), s(tag), s(uid))
    });
    assert_eq!(made, want);

    // validate-route.sh sends each body after the last create and before the first delete, so
    // Palette still holds each profile. A case passes only when its profile is there.
    let log = lines_of(&stage.path("curl.log"));
    let create = format!("{} {PROFILES}", Method::Post);
    let last_create = log.iter().rposition(|l| *l == create).unwrap();
    let first_delete = log.iter().position(|l| l.starts_with("DELETE ")).unwrap();
    let sent: Vec<usize> = (0..log.len())
        .filter(|&i| log[i].starts_with("VALIDATE "))
        .collect();
    assert_eq!(
        sent.len(),
        8,
        "aws-clean, the four cases, cidr-overlap, and cidr-variable with its reports: {log:?}"
    );
    assert!(
        sent.iter().all(|&i| last_create < i && i < first_delete),
        "{log:?}"
    );
    let route_steps = std::fs::read_to_string(stage.path("out/validate-route/steps.log")).unwrap();
    let mut answered = vec!["aws-clean".to_string()];
    let cases = AWS_CASES.iter().map(|case| case.id);
    for case in cases.chain([CIDR_CASE, CIDR_VARIABLE_CASE]) {
        answered.push(case.to_string());
        answered.push(format!("{case}-says"));
    }
    answered.push(format!("{CIDR_VARIABLE_CASE}-marks"));
    passed(
        &route_steps,
        &answered.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    assert!(
        has_verdict(
            &route_steps,
            "SEEN",
            &format!("{CIDR_VARIABLE_CASE}-reports")
        ),
        "{route_steps}"
    );

    // the script deletes each profile that it made, and the body of each case, and nothing else
    assert_eq!(deleted_profiles(&stage), made_profiles());
    let cases = AWS_CASES.iter().map(|case| case.id);
    for case in cases.chain([CIDR_VARIABLE_CASE]) {
        assert!(!bodies.join(format!("{case}.json")).exists(), "{case}");
    }
    for body in ["aws-clean.json", "cidr-overlap.json"] {
        assert!(
            bodies.join(body).exists(),
            "{body} names the release profile alone, which stays"
        );
    }
}

/// The check `cidr-overlap-code` expects HTTP 500 and `K8SCidrOverlap`. The code of Palette shows
/// that answer; no live run shows it yet. Another status, another code, or a body that the route
/// takes fails the check, and `cidr-overlap-status.out` holds that answer (#816).
#[test]
fn route_bodies_sh_fails_cidr_overlap_code_when_the_route_gives_another_answer() {
    let other_code = r#"{"code":"InternalError","message":"boom"}"#;
    for (status, body) in [
        ("400", cidr_overlap_answer()),
        ("500", other_code.to_string()),
        ("200", no_create_results().to_string()),
    ] {
        let stage = route_bodies_stage(&route_packs(true), &[]);
        answer_aws_validate(&stage, status, &body);
        let bodies = stage.path("bodies");
        let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(1), "{status}: {steps}");
        passed(&steps, &["cidr-overlap-body", "cidr-overlap-status"]);
        failed(&steps, &["cidr-overlap-code"]);
        let out = std::fs::read_to_string(stage.path("out/cidr-overlap-status.out")).unwrap();
        assert_eq!(out, format!("HTTP {status}\n{body}"));
    }
}

/// The script skips `cidr-overlap` when Palette lists no VPC with a CIDR, or when the Kubernetes
/// pack of the release profile has no `podCIDR`. It also skips the case when no VPC with a CIDR has
/// a subnet in each zone of the pools. It removes the body of an earlier run, sends nothing to the
/// route, and the other cases run (#816, #824).
#[test]
fn route_bodies_sh_skips_cidr_overlap_with_no_vpc_that_has_a_cidr_and_a_subnet_in_each_zone_or_no_pod_cidr()
 {
    let no_pod_cidr = RELEASE_ON_AWS.replace("podCIDR: \\\"192.168.0.0/16\\\"\\n  ", "");
    assert_ne!(no_pod_cidr, RELEASE_ON_AWS);
    let cases: [(&str, &str, &str); 4] = [
        (
            LAB_VPCS_ROUTE,
            r#"{"vpcs":[{"vpcId":"vpc-0"}]}"#,
            "skipped cidr-overlap: the region us-east-2 lists no VPC with a CIDR",
        ),
        (
            LAB_VPCS_ROUTE,
            r#"{"vpcs":[{"vpcId":"vpc-0","subnets":[{"subnetId":"subnet-0a","az":"us-east-2a"}]},
                {"vpcId":"vpc-1","cidrBlock":"172.31.0.0/16","subnets":[{"subnetId":"subnet-1b","az":"us-east-2b"}]},
                {"vpcId":"vpc-2","cidrBlock":"10.0.0.0/16"}]}"#,
            "skipped cidr-overlap: no VPC of us-east-2 with a CIDR has a subnet in each zone of the pools: us-east-2a",
        ),
        (
            LAB_VPCS_ROUTE,
            "",
            "skipped cidr-overlap: Palette lists no VPC of us-east-2: api.sh: GET /v1/clouds/aws/regions/us-east-2/vpcs?cloudAccountUid=acc-1 answered HTTP 404",
        ),
        (
            &profile_route("r-1"),
            &no_pod_cidr,
            "the Kubernetes pack of the release profile has no podCIDR",
        ),
    ];
    for (route, answer, says) in cases {
        let stage = route_bodies_stage(&route_packs(true), &[]);
        if answer.is_empty() {
            std::fs::remove_file(stage.path(&format!("routes/{}", Stage::route_key(route))))
                .unwrap();
        } else {
            stage.route(route, answer);
        }
        let bodies = stage.path("bodies");
        std::fs::create_dir_all(&bodies).unwrap();
        std::fs::write(bodies.join("cidr-overlap.json"), "{}").unwrap();
        let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{says}: {steps}{}",
            text(&o.stderr)
        );
        let skipped = steps
            .lines()
            .find(|l| l.starts_with("skipped cidr-overlap: "))
            .unwrap_or_else(|| panic!("{steps}"));
        assert!(skipped.contains(says), "{skipped}");
        assert!(!steps.contains("cidr-overlap-body"), "{steps}");
        assert!(!bodies.join("cidr-overlap.json").exists(), "{says}");
        assert!(
            stage
                .sent(Method::Post.as_str(), &aws_validate_route())
                .is_empty(),
            "{says}"
        );
        passed(&steps, &["aws-clean-body", "validate-route"]);
    }
}

/// The script skips `cidr-overlap` when a pool of the clean body has no zone. Each pool names the
/// subnet of each of its zones, so such a pool names no subnet. The route refuses a pool with no
/// subnet for a body with a VPC (#824). The template of the body gives a zone to each pool today,
/// so the test removes one (#822).
#[test]
fn route_bodies_sh_skips_cidr_overlap_when_a_pool_of_the_clean_body_has_no_zone() {
    let mut stage = route_bodies_stage(&route_packs(true), &[]);
    let template = stage.copy_live().join("preflight/aws.json");
    let mut body = read_json(&template);
    let pool = body["spec"]["machinepoolconfig"][1]["cloudConfig"]
        .as_object_mut()
        .unwrap();
    assert!(pool.remove("azs").is_some(), "{pool:?}");
    std::fs::write(&template, body.to_string()).unwrap();
    let bodies = stage.path("bodies");
    std::fs::create_dir_all(&bodies).unwrap();
    std::fs::write(bodies.join("cidr-overlap.json"), "{}").unwrap();

    let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(
        steps.lines().any(|l| l
            == "skipped cidr-overlap: a pool of aws-clean.json has no zone, so it names no subnet, and the route refuses such a pool (#824)"),
        "{steps}"
    );
    assert!(!steps.contains("cidr-overlap-body"), "{steps}");
    assert!(!bodies.join("cidr-overlap.json").exists());
    assert!(
        stage
            .sent(Method::Post.as_str(), &aws_validate_route())
            .is_empty()
    );
    // the script asks for no VPC
    assert!(
        !stage
            .path(&format!(
                "routes/sent/GET_{}.request",
                Stage::route_key(LAB_VPCS_ROUTE)
            ))
            .exists()
    );
    passed(&steps, &["aws-clean-body", "validate-route"]);
}

#[test]
fn route_bodies_sh_fails_and_deletes_each_profile_when_the_route_takes_a_fault() {
    let stage = route_bodies_stage(&route_packs(true), &["profile-cloud-mismatch"]);
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    // a route that takes a fault fails the run
    failed(&steps, &["validate-route"]);
    let route_steps = std::fs::read_to_string(stage.path("out/validate-route/steps.log")).unwrap();
    failed(&route_steps, &["profile-cloud-mismatch"]);
    // the failure does not leave a profile or a body
    assert_eq!(deleted_profiles(&stage), made_profiles());
    let cases = AWS_CASES.iter().map(|case| case.id);
    let cases: Vec<&str> = cases.chain([CIDR_VARIABLE_CASE]).collect();
    let deleted: Vec<String> = cases.iter().map(|case| format!("{case}-deleted")).collect();
    passed(
        &steps,
        &deleted.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    for case in cases {
        assert!(!bodies.join(format!("{case}.json")).exists(), "{case}");
    }
}

#[test]
fn route_bodies_sh_deletes_each_profile_that_it_made_when_a_step_fails() {
    let stage = route_bodies_stage(&route_packs(true), &[]);
    // the write of the third body fails, after Palette made its profile
    stage.command(
        "jq",
        r#"#!/usr/bin/env bash
PATH=${PATH#"$(dirname "$0")":}
case "$*" in *uid-strata-route-cloud-mismatch*) exit 5 ;; esac
exec jq "$@"
"#,
    );
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "{steps}{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("cannot write"),
        "{}",
        text(&o.stderr)
    );
    assert_eq!(stage.sent(Method::Post.as_str(), PROFILES).len(), 3);
    assert_eq!(
        deleted_profiles(&stage),
        [
            "uid-strata-route-pack-disabled",
            "uid-strata-route-pack-deleted",
            "uid-strata-route-cloud-mismatch"
        ]
    );
    passed(
        &steps,
        &[
            "pack-state-disabled-deleted",
            "pack-state-deleted-deleted",
            "profile-cloud-mismatch-deleted",
        ],
    );
    assert!(
        !bodies.join("profile-cloud-mismatch.json").exists(),
        "a body that failed stays out of the directory"
    );
    assert!(!bodies.join("pack-cloud-support.json").exists());
    let validations = lines_of(&stage.path("curl.log"))
        .iter()
        .filter(|l| l.starts_with("VALIDATE "))
        .count();
    assert_eq!(validations, 0, "the script stopped before the route");
    for AwsCase { id: case, .. } in &AWS_CASES {
        assert!(!bodies.join(format!("{case}.json")).exists(), "{case}");
    }
}

#[test]
fn route_bodies_sh_skips_a_case_whose_profile_palette_refuses_and_leaves_no_body_for_it() {
    let stage = route_bodies_stage(&route_packs(true), &[]);
    stage.route(
        PROFILES,
        r#"{"code":"DisabledPacksForbidden","message":"Disabled packs 'gloo' are forbidden"}"#,
    );
    std::fs::remove_file(stage.answer_file(PROFILES, ".sh")).unwrap();
    std::fs::write(stage.answer_file(PROFILES, ".status"), "500").unwrap();
    // a body of an earlier run names a profile that is gone
    let bodies = stage.path("bodies");
    std::fs::create_dir_all(&bodies).unwrap();
    std::fs::write(bodies.join("pack-state-disabled.json"), "{}").unwrap();

    let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    for AwsCase { id: case, .. } in &AWS_CASES {
        assert!(
            steps.contains(&format!(
                "skipped {case}: Palette refuses the profile with "
            )),
            "{steps}"
        );
        assert!(!bodies.join(format!("{case}.json")).exists(), "{case}");
    }
    assert!(
        steps.contains(&refused_create(
            OWN_BODY_CASE,
            "gloo@1.2.18",
            "DisabledPacksForbidden"
        )),
        "{steps}"
    );
    passed(&steps, &["aws-clean-body", "validate-route"]);
    assert!(bodies.join("aws-clean.json").exists());
    assert!(
        deleted_profiles(&stage).is_empty(),
        "Palette made no profile"
    );
}

#[test]
fn route_bodies_sh_skips_the_two_pack_state_cases_as_the_create_of_palette_refuses_their_packs() {
    let stage = route_bodies_stage(&route_packs(true), &[]);
    // as live Palette: the create refuses the pack with the mark disabled, and a deleted pack
    executable(
        &stage.answer_file(PROFILES, ".sh"),
        &format!(
            r#"#!/usr/bin/env bash
sent="$FAKE_ROUTES/{sent}"
status="$FAKE_ROUTES/{key}.status"
refuse() {{ echo 500 > "$status"; jq -n -c --arg c "$1" --arg m "$2" '{{code: $c, message: $m}}'; }}
case "$(jq -r '.spec.template.packs[0].name' "$sent")" in
  gloo) refuse DisabledPacksForbidden "Disabled packs 'gloo' are forbidden" ;;
  generic-vm-libvirt) refuse ClusterProfileInvalidPackState "Cluster Profile operation not supported as pack generic-vm-libvirt:1.0.0 is deleted" ;;
  *) rm -f "$status"; jq -c '{{uid: ("uid-" + .metadata.name)}}' "$sent" ;;
esac
"#,
            sent = Stage::sent_key(Method::Post.as_str(), PROFILES),
            key = Stage::route_key(PROFILES),
        ),
    );
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(
        steps.contains(&refused_create(
            OWN_BODY_CASE,
            "gloo@1.2.18",
            "DisabledPacksForbidden"
        )),
        "{steps}"
    );
    assert!(
        steps.contains(&refused_create(
            "pack-state-deleted",
            "generic-vm-libvirt@1.0.0",
            "ClusterProfileInvalidPackState"
        )),
        "{steps}"
    );

    // the other two cases run on their profiles, and the script deletes those profiles
    let seen = |case: &str| stage.path(&format!("strata/seen/{case}.json"));
    for case in ["profile-cloud-mismatch", "pack-cloud-support"] {
        assert!(seen(case).exists(), "the route got the body of {case}");
    }
    for case in ["pack-state-disabled", "pack-state-deleted"] {
        assert!(!seen(case).exists(), "the route got no body of {case}");
    }
    assert_eq!(
        deleted_profiles(&stage),
        [
            "uid-strata-route-cloud-mismatch",
            "uid-strata-route-cloud-support",
            "uid-strata-route-cidr-variable"
        ]
    );
}

#[test]
fn route_bodies_sh_skips_pack_cloud_support_when_the_registry_has_no_pack_without_aws() {
    let stage = route_bodies_stage(&route_packs(false), &[]);
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(
        steps.contains("skipped pack-cloud-support: Public Repo lists no pack in the layer addon without aws; give PACK_CLOUD_SUPPORT=<pack>@<version>."),
        "{steps}"
    );
    assert!(!bodies.join("pack-cloud-support.json").exists());
    for AwsCase {
        id: case,
        profile: name,
        ..
    } in &AWS_CASES[..3]
    {
        passed(
            &steps,
            &[&format!("{case}-body"), &format!("{case}-deleted")],
        );
        assert!(
            stage.path(&format!("strata/seen/{case}.json")).exists(),
            "the route got the body of {name}"
        );
        assert!(!bodies.join(format!("{case}.json")).exists(), "{name}");
    }
    assert!(!stage.path("strata/seen/pack-cloud-support.json").exists());
    // three cases, and the copy of the release profile for the case of the variable
    assert_eq!(stage.sent(Method::Post.as_str(), PROFILES).len(), 4);

    // a pack that the lab names takes the place of the search
    let mut stage = route_bodies_stage(&route_packs(false), &[]);
    stage.env("PACK_CLOUD_SUPPORT", "all-clouds@4.0.0");
    let (o, steps) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(
        &steps,
        &["pack-cloud-support-body", "pack-cloud-support-deleted"],
    );
    // the copy for the case of the variable comes last, after the profile of pack-cloud-support
    let mut posted = stage.sent(Method::Post.as_str(), PROFILES);
    assert_eq!(
        posted.pop().unwrap()["metadata"]["name"],
        CIDR_VARIABLE_PROFILE
    );
    let last = posted.pop().unwrap();
    assert_eq!(last["metadata"]["name"], "strata-route-cloud-support");
    assert_eq!(last["spec"]["template"]["packs"][0]["name"], "all-clouds");
    assert_eq!(last["spec"]["template"]["packs"][0]["tag"], "4.0.0");
    let listing = format!("{} {PACKS}", Method::Get);
    let searches = lines_of(&stage.path("curl.log"))
        .iter()
        .filter(|l| **l == listing)
        .count();
    assert_eq!(searches, 4, "the four pins, and no search of the listing");
}

#[test]
fn route_bodies_sh_stops_when_the_release_profile_is_not_on_aws() {
    let stage = route_bodies_stage(&route_packs(true), &[]);
    stage.route(
        &profile_route("r-1"),
        r#"{"spec":{"published":{"cloudType":"gcp"}}}"#,
    );
    let bodies = stage.path("bodies");
    let (o, _) = stage.run("route-bodies.sh", &[bodies.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("is of cloud type gcp, not aws"),
        "{}",
        text(&o.stderr)
    );
    assert!(stage.sent(Method::Post.as_str(), PROFILES).is_empty());
}

#[test]
fn route_bodies_sh_prints_its_usage_and_needs_a_directory() {
    let stage = Stage::new(serde_json::json!({}));
    let o = stage.run("route-bodies.sh", &["--help"]).0;
    assert_eq!(o.status.code(), Some(0));
    assert!(
        text(&o.stdout).contains("The case bodies of validate-route.sh on AWS (#408)"),
        "{}",
        text(&o.stdout)
    );
    let o = stage.run("route-bodies.sh", &[]).0;
    assert_eq!(o.status.code(), Some(2), "no directory is usage, exit 2");
}

// ---- api-server-reach.sh ---------------------------------------------------------------------------

/// The cases of api-server-reach.sh: the id, the engine, and the uid of the cluster that the
/// stand-in of Palette gives the create of the case.
const REACH_CASES: [(&str, Cloud, &str); 3] = [
    ("aws-internal-lb", Cloud::Aws, "c-aws"),
    ("eks-internal-lb", Cloud::Eks, "c-eks"),
    ("aks-internal-lb", Cloud::Aks, "c-aks"),
];

/// A stage for api-server-reach.sh with the clean body of each engine in `bodies/`. Palette takes
/// each create, and gives the cluster the state `state`. After the delete of the cluster, it gives
/// `Deleted` when `deletes` is true, and `state` when it is false.
fn reach_stage(state: ClusterState, deletes: bool) -> Stage {
    let mut stage = Stage::new(serde_json::json!({}));
    std::fs::create_dir_all(stage.path("bodies")).unwrap();
    stage.command("aws", FAKE_AWS);
    let after = if deletes {
        ClusterState::Deleted
    } else {
        state
    };
    let (state, after) = (state.as_str(), after.as_str());
    for (id, engine, uid) in REACH_CASES {
        let clean = serde_json::json!({"metadata": {"name": "clean"},
            "spec": {"cloudConfig": {"region": "us-east-2"}}});
        std::fs::write(stage.path(&reach_body(engine)), clean.to_string()).unwrap();
        stage.route(
            &create_route(engine.as_str()),
            &serde_json::json!({ "uid": uid }).to_string(),
        );
        let route = Stage::route_key(&cluster_route(uid));
        executable(
            &stage.path("routes").join(format!("{route}.sh")),
            &format!(
                r#"#!/usr/bin/env bash
state={state}
grep -qx 'DELETE {}' "$FAKE_LOG" && state={after}
printf '{{"metadata": {{"uid": "{uid}"}}, "status": {{"state": "%s"}}}}' "$state"
"#,
                cluster_route(uid)
            ),
        );
        stage.strata(&format!("preflight {id}.json *"), 1, r#"{"checks": []}"#);
        stage.strata(&format!("preflight {CLUSTER_PREFIX}{uid} *"), 0, "");
    }
    stage
}

/// The path of the clean body of `engine` in a stage of [`reach_stage`].
fn reach_body(engine: Cloud) -> String {
    format!("bodies/{}-clean.json", engine.as_str())
}

/// Run api-server-reach.sh for `engine` on a stage of [`reach_stage`]. Gives the output, steps.log,
/// and the stage.
fn reach_run(engine: Cloud, state: ClusterState, deletes: bool) -> (Output, String, Stage) {
    let stage = reach_stage(state, deletes);
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run(
        "api-server-reach.sh",
        &[engine.as_str(), bodies.to_str().unwrap()],
    );
    (o, steps, stage)
}

/// The verdict and the exit code of each check of the case `id` in `steps`, in the order that the
/// checks ran.
fn reach_verdicts<'a>(steps: &'a str, id: &str) -> Vec<(&'a str, i32)> {
    steps
        .lines()
        .filter_map(|line| {
            let (verdict, check) = verdict_and_id(line)?;
            let exit = line.split_whitespace().last()?.parse().ok()?;
            check.starts_with(id).then_some((verdict, exit))
        })
        .collect()
}

/// A run of the AWS engine and a run of the EKS engine, each on a stage with the body of each
/// engine. The checks of the case of the run, in order: what the rule answers, the create, the
/// build, the delete, and the inventory. The first three judge nothing, because the rules follow
/// their result after the run. A build that reaches `Running` gives 0. The run sends no request
/// for the case of another engine.
#[test]
fn api_server_reach_sh_makes_the_case_of_its_engine_alone_records_what_it_sees_and_deletes_it() {
    let [pass, _, seen] = VERDICTS;
    for (id, engine, uid) in &REACH_CASES[..2] {
        let (o, steps, stage) = reach_run(*engine, ClusterState::Running, true);
        assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
        assert_eq!(
            reach_verdicts(&steps, id),
            [(seen, 1), (seen, 0), (seen, 0), (pass, 0), (pass, 0)],
            "{steps}"
        );
        // the body is the clean body of the engine with the fault, and a name of its own
        let sent = stage.sent(Method::Post.as_str(), &create_route(engine.as_str()));
        assert_eq!(sent.len(), 1, "one create for {id}");
        assert_eq!(
            sent[0],
            serde_json::json!({"metadata": {"name": format!("strata-reach-{}", engine.as_str())},
                "spec": {"cloudConfig": {"region": "us-east-2",
                    "controlPlaneLoadBalancer": "internal"}}})
        );
        let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
        let delete = format!("DELETE {}\n", cluster_route(uid));
        assert!(calls.contains(&delete), "{calls}");
        for (other, other_engine, other_uid) in REACH_CASES {
            if other_engine == *engine {
                continue;
            }
            assert!(reach_verdicts(&steps, other).is_empty(), "{steps}");
            let create = create_route(other_engine.as_str());
            assert!(!calls.contains(&format!("{create}\n")), "{calls}");
            assert!(!calls.contains(&cluster_route(other_uid)), "{calls}");
        }
    }
}

/// A run of the AKS case. A build that stays in another state gives 1, a delete that does not end
/// fails the run, and the case has no inventory.
#[test]
fn api_server_reach_sh_records_a_build_that_is_not_running_and_fails_on_a_delete_that_does_not_end()
{
    let [_, fail, seen] = VERDICTS;
    let (aks, engine, _) = REACH_CASES[2];
    let (o, steps, _) = reach_run(engine, ClusterState::Provisioning, false);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    assert_eq!(
        reach_verdicts(&steps, aks),
        [(seen, 1), (seen, 0), (seen, 1), (fail, 1)],
        "{steps}"
    );
    let engine = engine.as_str();
    assert!(
        steps.contains(&format!(
            "no inventory of {aks}: the lab has no inventory of {engine}"
        )),
        "{steps}"
    );
}

/// A run of the AKS case on a clean body of AKS with `apiServerAccessProfile.enablePrivateCluster`
/// `false` and a range of addresses. The create gets the clean body with the field `true`, the
/// same range, and a name of its own. It gets no other field, and no `infraLBConfig`.
#[test]
fn api_server_reach_sh_makes_the_aks_case_private_with_the_access_profile_of_the_api_server() {
    let (aks, engine, _) = REACH_CASES[2];
    let stage = reach_stage(ClusterState::Running, true);
    let range = ["10.0.0.0/8"];
    let clean = serde_json::json!({"metadata": {"name": "clean"},
        "spec": {"cloudConfig": {"location": "eastus",
            "apiServerAccessProfile": {"enablePrivateCluster": false,
                "authorizedIPRanges": range}}}});
    std::fs::write(stage.path(&reach_body(engine)), clean.to_string()).unwrap();
    let bodies = stage.path("bodies");
    let (o, steps) = stage.run(
        "api-server-reach.sh",
        &[engine.as_str(), bodies.to_str().unwrap()],
    );
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let engine = engine.as_str();
    let sent = stage.sent(Method::Post.as_str(), &create_route(engine));
    assert_eq!(sent.len(), 1, "one create for {aks}");
    assert_eq!(
        sent[0],
        serde_json::json!({"metadata": {"name": format!("strata-reach-{engine}")},
            "spec": {"cloudConfig": {"location": "eastus",
                "apiServerAccessProfile": {"enablePrivateCluster": true,
                    "authorizedIPRanges": range}}}})
    );
}

/// A run takes one engine of the cases and the directory of the bodies. Each other set of arguments
/// stops the run with exit 2, and sends no request. Such a set has no engine, the directory alone,
/// an engine with no case, two engines, or no body of the engine.
#[test]
fn api_server_reach_sh_stops_before_a_request_without_one_engine_of_the_cases_and_its_body() {
    let stage = reach_stage(ClusterState::Running, true);
    let bodies = stage.path("bodies");
    let bodies = bodies.to_str().unwrap();
    let (aws, eks) = (Cloud::Aws.as_str(), Cloud::Eks.as_str());
    std::fs::remove_file(stage.path(&reach_body(Cloud::Eks))).unwrap();
    for args in [
        vec![],
        vec![bodies],
        vec![aws],
        vec![Cloud::Gcp.as_str(), bodies],
        vec![aws, eks, bodies],
        vec![eks, bodies],
    ] {
        let (o, steps) = stage.run("api-server-reach.sh", &args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {steps}");
        assert!(check_ids(&steps).is_empty(), "{args:?}: {steps}");
    }
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap_or_default();
    assert_eq!(calls, "");
}

/// The test reads each live script. Each script that asks Palette to delete a cluster calls
/// `wait_cluster_gone` of lib.sh, and only lib.sh defines it. No other script holds a loop of the
/// forty minutes of the wait, 80 rounds of 30 seconds.
#[test]
fn each_live_script_that_deletes_a_cluster_waits_with_the_one_wait_of_lib_sh() {
    let lib = "lib.sh";
    let mut deleters = Vec::new();
    for entry in std::fs::read_dir(live_script("")).unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|e| e == "sh") {
            continue;
        }
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let code = without_comments(&std::fs::read_to_string(&path).unwrap());
        if code.contains("api.sh\" delete-cluster") {
            assert!(code.contains("wait_cluster_gone \""), "{file}");
            deleters.push(file.clone());
        }
        if file != lib {
            assert!(!code.contains("wait_cluster_gone()"), "{file}");
            assert!(!code.contains("seq 1 80"), "{file}");
        }
    }
    deleters.sort();
    assert_eq!(deleters, ["api-server-reach.sh", "cluster.sh"]);
    assert!(code_of(&format!("examples/live/{lib}")).contains("wait_cluster_gone()"));
}

/// The section of api-server-reach.sh in `live-runs.md` names each check that the runs of the
/// three engines make, and no other check.
#[test]
fn the_section_of_api_server_reach_sh_names_each_check_of_each_case() {
    let mut ran = Vec::new();
    for (_, engine, _) in REACH_CASES {
        let (o, steps, _) = reach_run(engine, ClusterState::Running, true);
        assert_eq!(o.status.code(), Some(0), "{steps}");
        ran.extend(check_ids(&steps).into_iter().map(str::to_string));
    }
    ran.sort_unstable();
    let mut on_page = page_check_ids("api-server-reach.sh");
    on_page.sort();
    assert_eq!(on_page, ran);
}

// ---- loop.sh ---------------------------------------------------------------------------------------

/// A stage in a lab on AWS with the cloud account `lab-aws`, and a run that holds a repository of
/// the team. The repository is an empty one on `main`, where `loop.sh` resumes.
fn lab_stage() -> Stage {
    let mut stage = Stage::new(serde_json::json!({
        "project_uid": "p-1", "cluster_uid": "c-a", "release_profile_uid": "r-1",
        "next_profile_uid": "n-1", "addon_profile_uid": "ad-1",
        "profile_name": "strata-live-profile",
    }));
    let tfvars = stage.path("terraform.tfvars");
    std::fs::write(
        &tfvars,
        "cloud = \"aws\"\ncloud_account_name = \"lab-aws\"\nregion = \"us-east-2\"\nssh_key_name = \"lab\"\n",
    )
    .unwrap();
    stage.env("TFVARS", tfvars.to_str().unwrap());
    stage.route(
        CLOUD_ACCOUNT_SUMMARY,
        r#"{"items":[{"kind":"aws","metadata":{"name":"lab-aws","uid":"acc-1"}}]}"#,
    );
    let repo = stage.path("out/repo");
    std::fs::create_dir_all(&repo).unwrap();
    init_repo(&repo);
    stage
}

/// #1155: `loop.sh 4` resumes the run in `OUT`. The test runs it with `OUT` not set, and with an
/// `OUT` that holds no `repo/` of stages 1 to 3. The script stops with exit 2, and the message names
/// `OUT`. It makes no folder of a run, reads no output of OpenTofu, and calls no strata.
#[test]
fn loop_sh_refuses_a_stage_above_1_when_out_holds_no_repo_of_the_stages_before_it() {
    for (out, says) in [
        (
            None,
            "loop: FROM_STAGE 4 resumes the run in OUT, and OUT is not set; ",
        ),
        (
            Some("out"),
            "loop: FROM_STAGE 4 resumes the run in OUT, and OUT holds no repo/ of stages 1 to 3: ",
        ),
    ] {
        let mut stage = lab_stage();
        std::fs::remove_dir_all(stage.path("out/repo")).unwrap();
        let live = stage.copy_live();
        // the script reads an empty OUT as OUT not set
        let out = out.map_or(String::new(), |rel| stage.path(rel).display().to_string());
        stage.env("OUT", &out);
        let (o, steps) = stage.run("loop.sh", &["4"]);
        let err = text(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{out:?}: {err}");
        assert!(err.contains(says), "{out:?}: {err}");
        assert!(check_ids(&steps).is_empty(), "{out:?}: {steps}");
        assert!(!live.join("runs").exists(), "{out:?}: a folder of a run");
        for log in ["tofu.log", "strata/calls"] {
            assert!(!stage.path(log).exists(), "{out:?}: {log}");
        }
    }
}

#[test]
fn loop_sh_stage_2_asks_palette_under_a_name_the_project_lacks_and_writes_the_comment_of_the_pull_request()
 {
    let mut stage = lab_stage();
    stage.strata(
        "candidate n-1 -o change.yaml",
        0,
        "name: strata-live-profile\nversion: 1.0.1\nlayers:\n  - name: ubuntu-aws\n",
    );
    stage.strata(
        "snapshot --from-candidate ask.yaml --validate -o ask.json",
        0,
        r#"{"source":{"paletteValidation":{"accepts":true}}}"#,
    );
    // the comment compares the record of the release with the candidate, and both differ
    stage.strata(
        "snapshot --from-candidate change.yaml -o candidate.json",
        0,
        "{}",
    );
    stage.strata(
        "compare releases/1.0.0.json candidate.json --format json",
        1,
        r#"{"summary":{"maxImpact":"repave"}}"#,
    );
    stage.strata(
        "compare releases/1.0.0.json candidate.json --format markdown",
        1,
        "**Result:** CHANGED · max impact: `repave`\n",
    );
    let release = stage.path("out/repo/releases/1.0.0.json");
    std::fs::create_dir_all(release.parent().unwrap()).unwrap();
    std::fs::write(&release, "{}").unwrap();

    // the merge at the end of the stage needs a commit on main, which this repository lacks, so
    // the script stops there with exit 2
    let (_, steps) = stage.run("loop.sh", &["2"]);
    passed(
        &steps,
        &[
            "candidate",
            "candidate-record",
            "ask-candidate",
            "comment",
            "comment-says",
            "commit-branch",
        ],
    );
    let ask = std::fs::read_to_string(stage.path("out/repo/ask.yaml")).unwrap();
    assert!(ask.starts_with("name: strata-live-profile-ask\n"), "{ask}");
    assert!(ask.contains("version: 1.0.1"), "{ask}");
}

#[test]
fn loop_sh_stage_5_asks_palette_about_the_bump_of_each_pin_that_the_nightly_job_finds_behind() {
    let mut stage = lab_stage();
    // the report of `behind`, with the answer of Palette in the bump when there is one
    let report = |validation: Option<serde_json::Value>| {
        let mut bump =
            serde_json::json!({"to": "1.37.0", "impact": "repave", "flags": ["IDENTITY"]});
        if let Some(validation) = validation {
            bump["paletteValidation"] = validation;
        }
        serde_json::json!({"schema": strata::ops::BEHIND_SCHEMA, "generatedAt": "2026-09-26T06:00:00Z",
            "pins": [{"name": "kubernetes", "layer": "k8s", "registry": "Public Repo",
                "registryUid": "reg-public", "version": "1.35.3", "tag": "1.35.3",
                "behind": true, "newer": [{"version": "1.37.0"}],
                "pinnedBy": [{"path": "releases/1.0.0.json",
                    "subject": "strata-live-profile@1.0.0"}],
                "bump": bump}]})
        .to_string()
    };
    stage.strata(
        "behind --quiet --format json --no-impact *",
        1,
        &report(None),
    );
    stage.strata(
        "behind --quiet --format json releases/*.json",
        1,
        &report(Some(upgrade_refused())),
    );
    let (_, steps) = stage.run("loop.sh", &["5"]);
    passed(&steps, &["upstream", "upstream-asks", "upstream-asks-says"]);
    let issue = std::fs::read_to_string(stage.path("out/upstream-asks.out")).unwrap();
    assert!(
        issue.contains(&format!(
            "| 1.37.0 | 1.37.0: repave IDENTITY<br>palette refuses: {UPGRADE_NOT_SUPPORTED_CODE} on cluster fred | - |"
        )),
        "{issue}"
    );
    // the check with --no-impact sends no question: its issue holds no answer
    let quick = std::fs::read_to_string(stage.path("out/upstream.out")).unwrap();
    assert!(!quick.contains("palette"), "{quick}");
}

/// The step of the labels of the nightly job (#968): `nightly-labels` records the exit of
/// `same-release --labels --json` and judges none. `nightly-labels-says` reads its document. It
/// passes when the document holds `labels[]` and a project, and fails with no project.
#[test]
fn loop_sh_stage_5_records_the_step_of_the_labels_and_reads_its_document() {
    let document = |projects: serde_json::Value| {
        serde_json::json!({"schema": strata::ops::CHAIN_SCHEMA, "same": false,
            "labels": [{"label": "strata-live-profile@1.0.0", "same": false, "versions": [
                {"uid": "r-1", "scope": "project"},
                {"uid": "r-9", "scope": "project", "status": "different"}]}],
            "projects": projects})
        .to_string()
    };
    let mut stage = lab_stage();
    let lab = serde_json::json!([{"name": "lab", "uid": "p-1"}]);
    stage.strata("same-release --labels --json", 1, &document(lab));
    let (_, steps) = stage.run("loop.sh", &["5"]);
    seen_with(&steps, "nightly-labels", 1);
    passed(&steps, &["nightly-labels-says"]);
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    assert!(
        calls.lines().any(|c| c == "same-release --labels --json"),
        "{calls}"
    );

    let mut stage = lab_stage();
    stage.strata(
        "same-release --labels --json",
        0,
        &document(serde_json::json!([])),
    );
    let (_, steps) = stage.run("loop.sh", &["5"]);
    seen_with(&steps, "nightly-labels", 0);
    failed(&steps, &["nightly-labels-says"]);
}

/// The checks of the nightly job run the script of CI, so `nightly-names` reads the words of its
/// note. When the note changes and the check does not, this test fails.
#[test]
fn loop_sh_stage_7_names_the_issue_of_the_edited_record_and_puts_the_writer_of_the_edit_in_it() {
    let mut stage = lab_stage();
    stage.strata(
        "verify --summary --quiet --format json *",
        1,
        &format!(
            r#"{{"schema":"{}","records":[{{"path":"releases/addon.json",
            "status":"drifted","name":"strata-live-addon","version":"1.0.0","uid":"ad-1",
            "recordedAt":"2026-09-26T06:00:00Z"}}]}}"#,
            strata::ops::VERIFY_SUMMARY_SCHEMA
        ),
    );
    // the check of the record, with and without --who: the report is the same for this test
    stage.strata(
        "verify releases/addon.json --quiet --format markdown*",
        1,
        "**DRIFT**: published version strata-live-addon@1.0.0 differs\n\nwho: 1 write in the audit log since the record\n\n- 2026-09-26T06:30:00.123Z  John Doe (user)  update\n",
    );
    // the stage edits the add-on through the API, and this test does not serve that route, so the
    // first step fails. The checks of the nightly job do not need that step
    let (_, steps) = stage.run("loop.sh", &["7"]);
    passed(
        &steps,
        &[
            "nightly-drift",
            "nightly-names",
            "nightly-who",
            "nightly-who-says",
        ],
    );
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    assert!(
        calls
            .lines()
            .any(|l| l == "verify releases/addon.json --quiet --format markdown --who"),
        "{calls}"
    );
}

#[test]
fn loop_sh_stage_9_reads_the_log_of_the_unknown_values_from_a_state_folder_in_the_run() {
    let mut stage = lab_stage();
    stage.strata(
        "report",
        0,
        "Palette gave no values that this release of strata does not know\n",
    );
    // the last check of the stage runs the baseline script, which this test does not serve
    let (_, steps) = stage.run("loop.sh", &["9"]);
    passed(&steps, &["retire", "report-log"]);
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    assert!(calls.lines().any(|l| l == "report"), "{calls}");
    // every call of strata in the run sees the one folder, an absolute path in the run directory
    let state = std::fs::read_to_string(stage.path("strata/state")).unwrap();
    let want = stage.path("out").join("state");
    assert!(
        state.lines().all(|l| Path::new(l) == want),
        "want {} in every call: {state}",
        want.display()
    );
}

/// Cluster A runs the release and the add-on. A strata that holds each profile on the cluster side
/// fails the checks of #615. A strata that holds the release alone passes them.
#[test]
fn loop_sh_stage_3_checks_that_a_cluster_ref_with_no_profile_holds_the_release_alone() {
    for whole in [false, true] {
        let mut stage = lab_stage();
        let addon = stage.path("out/repo/releases/addon.json");
        std::fs::create_dir_all(addon.parent().unwrap()).unwrap();
        std::fs::write(&addon, r#"{"packs":[{"name":"strata-addon"}]}"#).unwrap();
        let (exit, report) = if whole {
            (
                1,
                r#"{"a":{"ref":"cluster:c-a"},"packs":[{"name":"kubernetes"},{"name":"strata-addon"}]}"#,
            )
        } else {
            (
                0,
                r#"{"a":{"ref":"cluster:c-a/strata-live-profile"},"packs":[{"name":"kubernetes"}]}"#,
            )
        };
        stage.strata("compare repo/releases/1.0.0.json cluster:c-a", exit, "");
        stage.strata("compare cluster:c-a n-1 --repave --json", 1, report);
        let (_, steps) = stage.run("loop.sh", &["3"]);
        passed(&steps, &["ask-repave-plain"]);
        let checks = ["cluster-plain", "ask-repave-plain-says"];
        if whole {
            failed(&steps, &checks);
        } else {
            passed(&steps, &checks);
        }
    }
}

/// No pack of the publish moves its version. So `same-release --allow renumber` of the candidate
/// and the published version passes, and its pair names no renumber. A pair with a renumber, a
/// pair that fails, and a run without the option fail the check.
#[test]
fn loop_sh_stage_3_passes_the_publish_with_allow_renumber_only_when_the_pair_names_no_renumber() {
    let renumber =
        r#"{"key":"k8s/kubernetes","name":"kubernetes","old":"1.35.3-rc.1","new":"1.35.3"}"#;
    for (exit, report, passes) in [
        (
            0,
            r#"{"same":true,"allowRenumber":true,"pairs":[{"status":"identical"}]}"#.to_string(),
            true,
        ),
        (
            0,
            format!(
                r#"{{"same":true,"allowRenumber":true,"pairs":[{{"status":"renumber","renumbers":[{renumber}]}}]}}"#
            ),
            false,
        ),
        (
            1,
            r#"{"same":false,"allowRenumber":true,"pairs":[{"status":"different"}]}"#.to_string(),
            false,
        ),
        (
            0,
            r#"{"same":true,"pairs":[{"status":"identical"}]}"#.to_string(),
            false,
        ),
    ] {
        let mut stage = lab_stage();
        stage.strata(
            "same-release --allow renumber candidate.json releases/1.0.1.json --json",
            exit,
            &report,
        );
        let (_, steps) = stage.run("loop.sh", &["3"]);
        if passes {
            passed(&steps, &["same-release-renumber"]);
        } else {
            failed(&steps, &["same-release-renumber"]);
        }
        let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
        assert!(
            calls
                .lines()
                .any(|l| l
                    == "same-release --allow renumber candidate.json releases/1.0.1.json --json"),
            "{calls}"
        );
    }
}

/// Issue #707. After the publish of the next version, `behind` names it as a newer version of the
/// release, in one entry that both records hold. A report that names no newer version fails.
#[test]
fn loop_sh_stage_3_checks_that_behind_names_the_next_version_as_a_newer_version_of_the_release() {
    for newer in ["1.0.1", ""] {
        let mut stage = lab_stage();
        let versions = if newer.is_empty() {
            String::new()
        } else {
            format!(r#"{{"version":"{newer}"}}"#)
        };
        let report = format!(
            r#"{{"schema":"{schema}","pins":[],"profiles":[
                {{"name":"strata-live-profile","version":"1.0.0","pinnedBy":[{{}},{{}}],"newer":[{versions}]}},
                {{"name":"strata-live-addon","version":"1.0.0","pinnedBy":[{{}}],"newer":[]}}]}}"#,
            schema = strata::ops::BEHIND_SCHEMA
        );
        let exit = if newer.is_empty() { 0 } else { 1 };
        stage.strata(
            "behind repo/releases/1.0.0.json repo/runs/a.json --no-impact --json",
            exit,
            &report,
        );
        let (_, steps) = stage.run("loop.sh", &["3"]);
        let checks = ["behind-profile", "behind-profile-names"];
        if newer.is_empty() {
            failed(&steps, &checks);
        } else {
            passed(&steps, &checks);
        }
    }
}

/// Issue #709. The next version keeps the version of each pack. So `behind` says that no newer
/// version of the release carries a newer version of a pin that is behind. A pin with a carrier,
/// with no entry for the release, or with a failed read fails the check. A pin of another record
/// does not count.
#[test]
fn loop_sh_stage_3_checks_that_no_newer_version_of_the_release_carries_a_newer_pack() {
    let none = r#"[{"profile":"strata-live-profile","version":"1.0.0","uid":"r-1"}]"#;
    for (carriers, subject, passes) in [
        (none, "strata-live-profile@1.0.0", true),
        (
            r#"[{"profile":"strata-live-profile","version":"1.0.0","uid":"r-1",
                "carrier":{"version":"1.0.1","uid":"n-1","packVersion":"1.33.0"}}]"#,
            "strata-live-profile@1.0.0",
            false,
        ),
        ("[]", "strata-live-profile@1.0.0", false),
        (
            r#"[{"profile":"strata-live-profile","version":"1.0.0","uid":"r-1","error":{"kind":"api"}}]"#,
            "strata-live-profile@1.0.0",
            false,
        ),
        ("[]", "strata-live-addon@1.0.0", true),
    ] {
        let mut stage = lab_stage();
        let report = format!(
            r#"{{"schema":"{schema}","pins":[{{"name":"kubernetes","version":"1.32.0","behind":true,
                "pinnedBy":[{{"subject":"{subject}"}}],"carriers":{carriers}}}],"profiles":[]}}"#,
            schema = strata::ops::BEHIND_SCHEMA
        );
        stage.strata(
            "behind repo/releases/1.0.0.json repo/runs/a.json --no-impact --json",
            1,
            &report,
        );
        let (_, steps) = stage.run("loop.sh", &["3"]);
        passed(&steps, &["behind-profile"]);
        if passes {
            passed(&steps, &["behind-carrier"]);
        } else {
            failed(&steps, &["behind-carrier"]);
        }
    }
}

/// Issue #708. With the impact, `behind` gives the bump of the release to the next version. Its level,
/// its flags, and its packs are those of `compare` of the two versions. A bump whose level, flags,
/// or packs differ from the compare fails.
#[test]
fn loop_sh_stage_3_checks_that_the_bump_of_the_release_is_the_compare_of_the_two_versions() {
    let good = (r#""in-place""#, r#"["UPSTREAM","AUTHORED"]"#, "addon/a");
    for (impact, flags, pack) in [
        good,
        (r#""repave""#, good.1, good.2),
        (good.0, r#"["AUTHORED"]"#, good.2),
        (good.0, good.1, "addon/b"),
    ] {
        let mut stage = lab_stage();
        let report = format!(
            r#"{{"schema":"{schema}","pins":[],"profiles":[{{"name":"strata-live-profile","version":"1.0.0",
                "pinnedBy":[{{}}],"newer":[{{"version":"1.0.1"}}],
                "bump":{{"to":"1.0.1","impact":{impact},"flags":{flags},"packs":[{{"key":"{pack}","status":"changed"}}]}}}}]}}"#,
            schema = strata::ops::BEHIND_SCHEMA
        );
        stage.strata("behind repo/releases/1.0.0.json --json", 1, &report);
        stage.strata(
            "compare r-1 n-1 --json",
            1,
            r#"{"summary":{"maxImpact":"in-place"},"packs":[
                {"key":"addon/a","status":"changed","identity":false,"upstream":true,"authored":true,"images":false,"charts":false},
                {"key":"addon/b","status":"unchanged","identity":false,"upstream":false,"authored":false,"images":false,"charts":false}]}"#,
        );
        let (_, steps) = stage.run("loop.sh", &["3"]);
        passed(&steps, &["behind-profile-move", "compare-profile-move"]);
        if (impact, flags, pack) == good {
            passed(&steps, &["behind-profile-move-says"]);
        } else {
            failed(&steps, &["behind-profile-move-says"]);
        }
    }
}

#[test]
fn loop_sh_stages_3_and_4_ask_palette_about_the_move_and_run_preflight_on_the_body_of_a_create() {
    let mut stage = lab_stage();
    stage.strata(
        "compare cluster:c-a/r-1 n-1 --repave --json",
        1,
        r#"{"paletteRepave":{"required":true,"reasons":[],"agrees":true}}"#,
    );
    stage.strata(
        "compare cluster:c-a/r-1 n-1 --validate --json",
        1,
        r#"{"paletteValidation":{"accepts":true,"errors":[]}}"#,
    );
    // the comment of the pull request snapshots each ref once, and compares the files with the
    // question for Palette. Strata first names the ref that a comparison reads for the cluster
    stage.strata(
        "compare */ref1.json cluster:c-a/r-1 --format json",
        1,
        r#"{"b":{"ref":"cluster:c-a/r-1"}}"#,
    );
    stage.strata(
        "snapshot cluster:c-a/r-1 -o *",
        0,
        r#"{"source":{"uid":"r-1","cluster":{"uid":"c-a"}}}"#,
    );
    stage.strata("snapshot n-1 -o *", 0, r#"{"source":{"uid":"n-1"}}"#);
    stage.strata(
        "compare */ref0.json */ref1.json --format json --repave",
        1,
        r#"{"summary":{"maxImpact":"repave"},"paletteRepave":{"required":false,"agrees":false}}"#,
    );
    stage.strata(
        "compare */ref0.json */ref1.json --format markdown --repave",
        1,
        "**Result:** CHANGED\n\n**Palette:** no repave\n",
    );
    stage.strata(
        "preflight build.json --cloud aws --tier static --offline --quiet",
        0,
        "NOT COUNTED: no check counted on aws\n",
    );
    stage.strata(
        "preflight build.json --cloud aws --tier static --offline --quiet --format markdown",
        0,
        "## strata-preflight: aws cluster `strata-loop-build`\n\n**NOT COUNTED: no check counted on aws** — source `build.json`\n",
    );
    // the job of a pull request runs preflight.sh: offline, and then with the key of the lab
    stage.strata(
        "preflight build.json --cloud aws --tier static --quiet --offline --out preflight-job --format markdown",
        0,
        "## strata-preflight: aws cluster `strata-loop-build`\n\n**NOT COUNTED: no check counted on aws** — source `build.json`, Palette release not given, tiers static, offline. 4 ran\n",
    );
    stage.strata(
        "preflight build.json --cloud aws --tier static,palette --quiet --out preflight-job-key --format markdown",
        0,
        "## strata-preflight: aws cluster `strata-loop-build`\n\n**NOT COUNTED: no check counted on aws** — source `build.json`, Palette release not given, tiers static, palette. 6 ran\n",
    );
    stage.strata(
        "preflight build.json --cloud aws --tier static,palette --no-exec --strict --quiet",
        0,
        "OK: each counted check passed\n",
    );
    stage.strata(
        "preflight build.json --cloud aws --tier palette --rule template-outside --json --quiet",
        0,
        &serde_json::json!({"checks": [{"id": "template-outside", "verdict": "passed", "requests": [
            {"method": Method::Get.as_str(), "path": profile_route("r-1"), "answer": "HTTP 200"}]}]})
        .to_string(),
    );
    stage.strata(
        "preflight build.json --cloud aws --tier palette --rule instance-offering --json --quiet",
        0,
        r#"{"checks":[{"id":"instance-offering","verdict":"passed","ran":"GET /v1/clouds/aws/regions/us-east-2/instancetypes?cloudAccountUid=acc-1","answer":"HTTP 200"}]}"#,
    );
    stage.strata(
        "preflight build.json --cloud aws --tier palette --rule iaas-pod-identity --json --quiet",
        0,
        r#"{"checks":[{"id":"iaas-pod-identity","verdict":"passed"}]}"#,
    );
    stage.strata(
        "preflight build-fault.json --cloud aws --tier static,palette --no-exec --strict --quiet",
        1,
        "FAIL: 1 check failed: account-missing\n",
    );

    let (_, steps) = stage.run("loop.sh", &["3"]);
    passed(
        &steps,
        &[
            "ask-repave",
            "ask-repave-answer",
            "ask-validate",
            "ask-validate-answer",
            "ask-repave-comment",
            "ask-repave-comment-says",
            "build-body",
            "preflight-static",
            "preflight-comment",
            "preflight-comment-says",
            "preflight-job",
            "preflight-job-says",
            "preflight-job-key",
            "preflight-job-key-says",
            "preflight-live",
            "preflight-each",
            "preflight-offering",
            "preflight-key-pair",
            "preflight-fault",
        ],
    );
    // the comment holds the answer of Palette, and the note says that Palette decided the label
    let comment = std::fs::read_to_string(stage.path("out/repo/repave-comment.md")).unwrap();
    assert!(comment.contains("**Palette:** no repave"), "{comment}");
    let note = std::fs::read_to_string(stage.path("out/ask-repave-comment.err")).unwrap();
    assert!(
        note.contains("max impact: repave; label repave: Palette says no repave; a run with no --dry-run removes label repave, if the pull request has it"),
        "{note}"
    );
    // the comment records the cluster side by the ref that strata names for it
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    let at = |start: &str, end: &str| {
        calls
            .lines()
            .position(|l| l.starts_with(start) && l.ends_with(end))
    };
    let side = at("compare ", " cluster:c-a/r-1 --format json");
    let record = at("snapshot cluster:c-a/r-1 -o ", "ref0.json");
    assert!(side.zip(record).is_some_and(|(s, r)| s < r), "{calls}");
    // the pull request gets the report under the marker of its own
    let report = std::fs::read_to_string(stage.path("out/preflight-comment.md")).unwrap();
    assert!(
        report.starts_with("<!-- strata-preflight -->\n## strata-preflight: aws cluster"),
        "{report}"
    );
    // the body is the create of a cluster on the release in the account of the lab
    let body = read_json(&stage.path("out/build.json"));
    assert_eq!(body["metadata"]["name"], "strata-loop-build");
    assert_eq!(body["spec"]["cloudAccountUid"], "acc-1");
    assert_eq!(body["spec"]["profiles"][0]["uid"], "r-1");
    assert_eq!(body["spec"]["cloudConfig"]["region"], "us-east-2");
    let fault = read_json(&stage.path("out/build-fault.json"));
    assert_eq!(fault["spec"]["cloudAccountUid"], "000000000000000000000000");
    // the questions and the preflight write nothing to Palette: the script sent only reads
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        curl.lines().all(|l| l.starts_with("GET ")),
        "a request that is not a read:\n{curl}"
    );
}

// ---- report-send.sh ----------------------------------------------------------------------------

/// An `xtask` that makes the chapter `unknown-value` and "serves" it. It writes a port and waits
/// for the end of its standard input, as the real server does.
const FAKE_XTASK_SERVE: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_SEND/xtask.log"
case "$1" in
  harvest) mkdir -p "$2/unknown-value" ;;
  serve) echo 4321 > "$3"; cat > /dev/null ;;
esac
"#;

/// A stand-in `strata` for the send. A run appends a line to the log. It "posts" to the endpoint
/// when it changes the issue file, which a `gh` lists. It records the settings that it got.
/// The schema id of its log line is `FAKE_SCHEMA`, which the test sets from the `const` of the crate.
const FAKE_STRATA_SEND: &str = r#"#!/usr/bin/env bash
[ "$1" != "--version" ] || { echo "strata 0.26.0"; exit 0; }
echo "$STRATA_REPORT $STRATA_REPORT_URL $PALETTE_API $PALETTE_PROJECT $XDG_STATE_HOME $HOME $*" >> "$FAKE_SEND/strata.log"
log="$XDG_STATE_HOME/strata/strata-unknown.jsonl"
mkdir -p "$(dirname "$log")"
echo "{\"schema\":\"$FAKE_SCHEMA\"}" >> "$log"
if [ -z "$FAKE_NO_POST" ]; then
  lines=$(sed -n 's/^| Lines | \([0-9]*\) |.*/\1/p' "$FAKE_SEND/body" 2>/dev/null)
  lines=$(( ${lines:-0} + 1 ))
  printf '%s\n| Lines | %s |\n' '<!-- strata-report: values ProfileType later-type -->' "$lines" > "$FAKE_SEND/body"
  jq -n --rawfile body "$FAKE_SEND/body" '[{number: 7, state: "OPEN", body: $body}]' > "$FAKE_SEND/issues.json"
  wc -l < "$log" | tr -d ' ' > "$XDG_STATE_HOME/strata/strata-unknown.sent"
  echo "strata: sent the report of the unknown values" >&2
fi
echo '{"profiles":[{"name":"aws-stack"}]}'
"#;

/// A stand-in `curl` for the endpoint. The first post changes the issue file and gets 202.
/// A second post gets 200 and `duplicate`. It records the arguments it got.
const FAKE_CURL_SEND: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_SEND/curl.log"
out=""
while [ $# -gt 0 ]; do case "$1" in -o) out=$2; shift 2 ;; *) shift ;; esac; done
if [ -n "$FAKE_NO_POST" ]; then echo '{}' > "$out"; printf 500; exit 0; fi
if [ "$(wc -l < "$FAKE_SEND/curl.log" | tr -d ' ')" = 1 ]; then
  lines=$(sed -n 's/^| Lines | \([0-9]*\) |.*/\1/p' "$FAKE_SEND/body" 2>/dev/null)
  lines=$(( ${lines:-0} + 1 ))
  printf '%s\n| Lines | %s |\n' '<!-- strata-report: values ProfileType later-type -->' "$lines" > "$FAKE_SEND/body"
  jq -n --rawfile body "$FAKE_SEND/body" '[{number: 7, state: "OPEN", body: $body}]' > "$FAKE_SEND/issues.json"
  echo '{"ok":true,"opens":0,"updates":1}' > "$out"
  printf 202
else
  echo '{"ok":true,"duplicate":true}' > "$out"
  printf 200
fi
"#;

/// A `gh` that lists the issues of `$FAKE_SEND/issues.json`. It finds its login as the real `gh`
/// does. The login is the variable `GH_TOKEN`, or the file `hosts.yml` in the folder
/// `GH_CONFIG_DIR`, or else `gh` in `XDG_CONFIG_HOME`, or else `.config/gh` in the home. With no
/// login it fails with exit 4, as the real `gh` does. It records the folder that it looked in.
const FAKE_GH_SEND: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_SEND/gh.log"
folder=${GH_CONFIG_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/gh}
echo "$folder" >> "$FAKE_SEND/gh.folder"
if [ -z "$GH_TOKEN" ] && [ ! -f "$folder/hosts.yml" ]; then
  echo "To get started with GitHub CLI, please run:  gh auth login" >&2
  exit 4
fi
case "$*" in
  "issue list"*) cat "$FAKE_SEND/issues.json" 2>/dev/null || echo '[]' ;;
esac
"#;

/// How the machine of a test of `report-send.sh` keeps the login of `gh`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum GhLogin {
    /// The file `hosts.yml` in `.config/gh` of the home of the machine, where `gh` looks first.
    HomeFolder,
    /// The file `hosts.yml` in the folder that `GH_CONFIG_DIR` names.
    ConfigDir,
    /// The file `hosts.yml` in `gh` under the folder that `XDG_CONFIG_HOME` names.
    XdgConfigHome,
    /// The variable `GH_TOKEN`, and no file.
    Token,
    /// No login.
    Nothing,
}

/// Run `report-send.sh` with `args` in a root of its own, on a machine with the login `login` of
/// `gh`. Gives the output and the result directory.
fn report_send(args: &[&str], no_post: bool, root: &Path, login: GhLogin) -> (Output, PathBuf) {
    let bin = fake_bin(
        root,
        &[
            ("gh", FAKE_GH_SEND),
            ("xtask", FAKE_XTASK_SERVE),
            ("curl", FAKE_CURL_SEND),
        ],
    );
    executable(&root.join("bin/strata"), FAKE_STRATA_SEND);
    let out = root.join("out");
    let mut c = Command::new("bash");
    c.arg(live_script("report-send.sh"))
        .args(args)
        .env("PATH", path_with(&bin))
        .env("FAKE_SEND", root)
        .env("FAKE_SCHEMA", strata::closed_set::unknown::log::SCHEMA)
        .env("XTASK_BIN", root.join("bin/xtask"))
        .env("STRATA_BIN", root.join("bin/strata"))
        .env("OUT", &out)
        .env("TMPDIR", root)
        .env("WAIT_TRIES", "1")
        .env("WAIT_SECONDS", "0");
    if no_post {
        c.env("FAKE_NO_POST", "1");
    }
    // the machine of the person: its home holds the login of gh, and the script changes HOME
    let home = root.join("machine");
    let hosts = |folder: PathBuf| {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("hosts.yml"), "github.com:\n  user: lead\n").unwrap();
        folder
    };
    c.env("HOME", &home)
        .env_remove("GH_CONFIG_DIR")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("GH_TOKEN");
    match login {
        GhLogin::HomeFolder => {
            hosts(home.join(".config/gh"));
        }
        GhLogin::ConfigDir => {
            c.env("GH_CONFIG_DIR", hosts(root.join("elsewhere")));
        }
        GhLogin::XdgConfigHome => {
            hosts(root.join("xdg/gh"));
            c.env("XDG_CONFIG_HOME", root.join("xdg"));
        }
        GhLogin::Token => {
            c.env("GH_TOKEN", "token-of-the-environment");
        }
        GhLogin::Nothing => std::fs::create_dir_all(&home).unwrap(),
    }
    (c.output_locked().unwrap(), out)
}

#[test]
fn report_send_sh_sends_twice_to_the_endpoint_and_checks_that_one_issue_holds_both() {
    let dir = tempfile::tempdir().unwrap();
    let (o, out) = report_send(
        &["https://report.example/", "--repo", "o/r"],
        false,
        dir.path(),
        GhLogin::HomeFolder,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}\n{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    let steps = std::fs::read_to_string(out.join("steps.log")).unwrap();
    for id in [
        "send-1",
        "send-1-says",
        "send-1-marked",
        "issue",
        "issue-new",
        "send-2",
        "issue-2",
        "repeat-1",
        "repeat-2",
        "repeat-count",
    ] {
        assert!(has_verdict(&steps, "PASS", id), "{id}:\n{steps}");
    }
    assert!(steps.contains("the issue is o/r#7"), "{steps}");
    // the repeat posts one report twice with one key of 64 hex characters
    let curl = std::fs::read_to_string(dir.path().join("curl.log")).unwrap();
    let posts: Vec<&str> = curl.lines().collect();
    assert_eq!(posts.len(), 2, "{curl}");
    let key = |post: &str| {
        let after = post.split("Idempotency-Key: ").nth(1).unwrap();
        after.split(' ').next().unwrap().to_string()
    };
    assert_eq!(key(posts[0]), key(posts[1]), "{curl}");
    assert_eq!(key(posts[0]).len(), 64, "{curl}");
    assert!(
        posts[0].ends_with("https://report.example/"),
        "the post goes to the endpoint: {curl}"
    );
    assert!(
        steps.contains("waited 1 tries for lines_of_issue = 1"),
        "{steps}"
    );
    // the run served the chapter, and strata got the settings of the send and no other setting
    let xtask = std::fs::read_to_string(dir.path().join("xtask.log")).unwrap();
    assert!(xtask.contains("harvest tenants"), "{xtask}");
    assert!(
        xtask.contains("serve tenants/unknown-value port"),
        "{xtask}"
    );
    let strata = std::fs::read_to_string(dir.path().join("strata.log")).unwrap();
    let runs: Vec<&str> = strata.lines().collect();
    assert_eq!(runs.len(), 2, "{strata}");
    for run in runs {
        let words: Vec<&str> = run.split(' ').collect();
        assert_eq!(
            &words[..4],
            [
                "1",
                "https://report.example/",
                "http://127.0.0.1:4321",
                "dev"
            ],
            "{run}"
        );
        assert!(words[4].ends_with("/out/state"), "{run}");
        assert!(run.ends_with("list profiles --detail --json"), "{run}");
    }
    let gh = std::fs::read_to_string(dir.path().join("gh.log")).unwrap();
    assert!(
        gh.contains("issue list --repo o/r --label unknown-value --state all"),
        "{gh}"
    );
    // the script changed HOME, and gh still looked in the folder of the login
    assert_gh_looked_in(dir.path(), &dir.path().join("machine/.config/gh"));
    assert!(
        std::fs::read_to_string(out.join("summary.md"))
            .unwrap()
            .contains("report send test"),
    );
}

/// Make sure that each call of `gh` in the test root `root` looked in the folder `folder`.
fn assert_gh_looked_in(root: &Path, folder: &Path) {
    let looked = std::fs::read_to_string(root.join("gh.folder")).unwrap();
    assert!(!looked.is_empty());
    for line in looked.lines() {
        assert_eq!(Path::new(line), folder, "{looked}");
    }
}

#[test]
fn report_send_sh_keeps_the_login_of_gh_when_it_changes_the_home() {
    // each place where gh finds a login: the script sets GH_CONFIG_DIR to it before the change
    let cases = [
        (GhLogin::HomeFolder, "machine/.config/gh"),
        (GhLogin::ConfigDir, "elsewhere"),
        (GhLogin::XdgConfigHome, "xdg/gh"),
    ];
    for (login, folder) in cases {
        let dir = tempfile::tempdir().unwrap();
        let (o, _) = report_send(&["https://report.example/"], false, dir.path(), login);
        assert_eq!(o.status.code(), Some(0), "{folder}: {}", text(&o.stderr));
        assert_gh_looked_in(dir.path(), &dir.path().join(folder));
    }
    // a GH_TOKEN of the environment works with no file of a login
    let dir = tempfile::tempdir().unwrap();
    let (o, _) = report_send(
        &["https://report.example/"],
        false,
        dir.path(),
        GhLogin::Token,
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
}

#[test]
fn report_send_sh_stops_before_the_first_send_when_gh_has_no_login() {
    let dir = tempfile::tempdir().unwrap();
    let (o, out) = report_send(
        &["https://report.example/", "--repo", "o/r"],
        false,
        dir.path(),
        GhLogin::Nothing,
    );
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("gh cannot read the issues of o/r"),
        "{}",
        text(&o.stderr)
    );
    // gh said why, and the script kept it
    let said = std::fs::read_to_string(out.join("gh.err")).unwrap();
    assert!(said.contains("gh auth login"), "{said}");
    // no run of strata and no post: a send with no login can only fail the checks
    assert!(!dir.path().join("strata.log").exists());
    assert!(!dir.path().join("curl.log").exists());
}

#[test]
fn report_send_sh_fails_the_checks_when_the_endpoint_took_no_report() {
    let dir = tempfile::tempdir().unwrap();
    let (o, out) = report_send(
        &["https://report.example/"],
        true,
        dir.path(),
        GhLogin::HomeFolder,
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let steps = std::fs::read_to_string(out.join("steps.log")).unwrap();
    failed(&steps, &["send-1-says", "issue"]);
}

#[test]
fn report_send_sh_needs_the_address_and_the_tools_and_stops_before_it_runs_anything() {
    let dir = tempfile::tempdir().unwrap();
    let (o, _) = report_send(&[], false, dir.path(), GhLogin::HomeFolder);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("give the address of the endpoint"),
        "{}",
        text(&o.stderr)
    );
    assert!(
        text(&o.stderr).contains("Usage") || text(&o.stderr).contains("just live-report-send URL")
    );
    let (o, _) = report_send(&["a", "b"], false, dir.path(), GhLogin::HomeFolder);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("one address only"),
        "{}",
        text(&o.stderr)
    );
    let (o, _) = report_send(&["--bogus"], false, dir.path(), GhLogin::HomeFolder);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        !dir.path().join("strata.log").exists(),
        "no run before the arguments are right"
    );
}

// ---- the image digest test (#630) ------------------------------------------------------------------

/// The packs of the add-on version `ad-1` at the baseline: one manifest pack with no values.
const ADDON_PACK: &str = r#"[{"name":"strata-live-config","tag":"1.0.0","type":"manifest",
    "layer":"addon","packUid":"pk-1","values":""}]"#;

/// The digest that the fake `crane` serves.
const IMAGE_DIGEST: &str =
    "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// A stage of `image-digest.sh`. Cluster A takes the updates of the add-on version `ad-1`, and runs
/// the Deployment of the last PUT of the version. The answers of strata are the records and the
/// comparisons that the script reads. The record of stage 2 holds `list_images`, a JSON list.
fn image_digest_stage(list_images: &str) -> Stage {
    let mut stage = Stage::new(baseline_outputs());
    stage.route(
        &cluster_route("c-a"),
        r#"{"metadata":{"name":"fred"},"status":{"state":"Running"},
            "spec":{"clusterProfileTemplates":[{"uid":"ad-1"}]}}"#,
    );
    stage.route(
        &cluster_kubeconfig_route("c-a"),
        "apiVersion: v1 # fake-kubeconfig\n",
    );
    stage.route(&cluster_manifests_route("c-a"), r#"{"profiles":[]}"#);
    stage.route(&cluster_profiles_route("c-a"), "{}");
    let manifests = r#"{"spec":{"packs":[{"spec":{"name":"strata-live-config","manifests":[
        {"name":"strata-live-config","uid":"m-1","content":"edited: \"no\"\n"}]}}]}}"#;
    stage.published("ad-1", ADDON_PACK, manifests);
    // after a PUT, Palette gives the manifests of that PUT
    let key = Stage::route_key(&manifests_route("ad-1"));
    let put = Stage::sent_key("PUT", &profile_route("ad-1"));
    let routes = stage.path("routes");
    std::fs::write(routes.join(format!("{key}.first")), manifests).unwrap();
    executable(
        &routes.join(format!("{key}.sh")),
        &format!(
            r#"#!/usr/bin/env bash
sent="$FAKE_ROUTES/{put}"
if [ -f "$sent" ]; then
  jq '{{spec: {{packs: [.spec.template.packs[] | {{spec: {{name, manifests}}}}]}}}}' "$sent"
else
  cat "$FAKE_ROUTES/{key}.first"
fi
"#
        ),
    );
    stage.command(
        "crane",
        &format!("#!/usr/bin/env bash\necho {IMAGE_DIGEST}\n"),
    );
    let put = stage.path("routes").join(put);
    stage.env("FAKE_KUBE_PUT", put.to_str().unwrap());
    let image = format!("registry.k8s.io/pause:3.10.2@{IMAGE_DIGEST}");
    let record = |images: &str| {
        format!(r#"{{"root":"r","packs":[{{"name":"strata-live-config","images":{images}}}]}}"#)
    };
    stage.strata("snapshot ad-1 -o addon-0.json", 0, &record("[]"));
    stage.strata("snapshot ad-1 -o addon-list.json", 0, &record(list_images));
    stage.strata(
        "snapshot ad-1 -o addon-digest.json",
        0,
        &record(&format!(r#"["{image}"]"#)),
    );
    stage.strata(
        "compare addon-0.json ad-1",
        1,
        "~ [addon] strata-live-config AUTHORED IMAGES\n",
    );
    stage.strata(
        "compare addon-list.json ad-1",
        1,
        "~ [addon] strata-live-config AUTHORED\n",
    );
    stage
}

#[test]
fn image_digest_sh_puts_the_digest_in_the_list_and_then_in_the_manifest_and_reads_the_cluster() {
    let image = format!("registry.k8s.io/pause:3.10.2@{IMAGE_DIGEST}");
    let stage = image_digest_stage(&format!(r#"["{image}"]"#));
    let (o, steps) = stage.run("image-digest.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "base-record",
            "base-no-deployment",
            "list-values",
            "list-manifest",
            "list-record-digest",
            "list-compare",
            "list-compare-flag",
            "list-accept",
            "list-deployed",
            "digest-manifest",
            "digest-compare",
            "digest-compare-flag",
            "digest-accept",
            "digest-deployed",
            "undo-manifest",
            "undo-values",
            "undo-accept",
            "undo-delete",
            "undo-clean",
            "undo-baseline",
        ],
    );
    seen(
        &steps,
        &[
            "list-spec",
            "list-spec-digest",
            "list-pod",
            "digest-spec",
            "digest-pod",
            "undo-gone",
        ],
    );
    let said = |id: &str| std::fs::read_to_string(stage.path(&format!("out/{id}.out"))).unwrap();
    assert_eq!(said("list-spec").trim(), "registry.k8s.io/pause:3.10.2");
    assert_eq!(
        said("digest-spec").trim(),
        format!("registry.k8s.io/pause:3.10.2@{IMAGE_DIGEST}")
    );

    // the first PUT gives the pack the list, and no PUT changes the tag, the uid, or the manifest uid
    let puts = stage.sent("PUT", &profile_route("ad-1"));
    assert_eq!(
        puts.len(),
        5,
        "values, manifest, digest, manifest back, values back"
    );
    let pack = |n: usize| &puts[n]["spec"]["template"]["packs"][0];
    assert_eq!(
        pack(0)["values"],
        format!(
            "pack:\n  content:\n    images:\n      - image: registry.k8s.io/pause:3.10.2@{IMAGE_DIGEST}"
        )
    );
    let manifest = |n: usize| {
        pack(n)["manifests"][0]["content"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(
        manifest(0).starts_with("edited: \"no\"\n"),
        "{}",
        manifest(0)
    );
    assert!(manifest(1).contains("image: registry.k8s.io/pause:3.10.2\n"));
    assert!(
        !manifest(1).contains("@sha256"),
        "the tag alone: {}",
        manifest(1)
    );
    assert!(manifest(2).contains(&format!(
        "image: registry.k8s.io/pause:3.10.2@{IMAGE_DIGEST}\n"
    )));
    assert_eq!(manifest(3), "edited: \"no\"\n", "the manifest is back");
    assert_eq!(pack(4)["values"], "", "the values are back");
    for n in 0..5 {
        assert_eq!(
            pack(n)["manifests"][0]["uid"],
            "m-1",
            "PUT {n} keeps the manifest uid"
        );
        assert_eq!(pack(n)["tag"], "1.0.0");
    }
    // the kubeconfig is a credential: kubectl reads a file, and no file is left
    let left = files_under(&stage.path("tmp"));
    assert!(
        left.iter()
            .all(|(_, body)| !body.contains("fake-kubeconfig")),
        "a kubeconfig is left: {left:?}"
    );
    let kubectl = std::fs::read_to_string(stage.path("kubectl.log")).unwrap();
    assert!(
        kubectl.contains("get deployment strata-live-image -n default"),
        "{kubectl}"
    );
}

/// Palette applies each object that the content names. It removes none that a later edit drops. The
/// Deployment stays after the undo, so `undo-gone` records its result and judges nothing. The undo
/// then deletes the Deployment with kubectl, and the run leaves the cluster clean.
#[test]
fn image_digest_sh_deletes_the_deployment_that_stays_after_the_content_drops_it() {
    let image = format!("registry.k8s.io/pause:3.10.2@{IMAGE_DIGEST}");
    let mut stage = image_digest_stage(&format!(r#"["{image}"]"#));
    let marker = stage.path("orphan");
    stage.env("FAKE_KUBE_ORPHAN", marker.to_str().unwrap());
    let (o, steps) = stage.run("image-digest.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    seen(&steps, &["undo-gone"]);
    assert!(
        step_line(&steps, "undo-gone").ends_with("got 1"),
        "the Deployment stayed, so the wait ended with 1:\n{steps}"
    );
    passed(&steps, &["undo-delete", "undo-clean", "undo-baseline"]);
    let kubectl = std::fs::read_to_string(stage.path("kubectl.log")).unwrap();
    let delete = kubectl
        .lines()
        .position(|l| l.contains("delete deployment strata-live-image -n default"))
        .unwrap_or_else(|| panic!("no delete in:\n{kubectl}"));
    let lines: Vec<&str> = kubectl.lines().collect();
    let last_get = lines
        .iter()
        .rposition(|l| l.contains("get deployment strata-live-image -n default"))
        .unwrap();
    assert!(
        delete < last_get,
        "undo-clean reads after the delete:\n{kubectl}"
    );
}

#[test]
fn image_digest_sh_fails_the_check_of_the_record_when_the_list_has_no_digest() {
    let stage = image_digest_stage(r#"["registry.k8s.io/pause:3.10.2"]"#);
    let (o, steps) = stage.run("image-digest.sh", &[]);
    failed(&steps, &["list-record-digest"]);
    assert_ne!(o.status.code(), Some(0));
}

#[test]
fn image_digest_sh_stops_before_it_changes_anything_when_crane_cannot_read_the_digest() {
    let stage = image_digest_stage("[]");
    stage.command(
        "crane",
        "#!/usr/bin/env bash\necho 'UNAUTHORIZED' >&2\nexit 1\n",
    );
    let (o, steps) = stage.run("image-digest.sh", &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("crane cannot read the digest"),
        "{}",
        text(&o.stderr)
    );
    assert!(steps.is_empty(), "no stage ran: {steps}");
    assert!(!stage.path("routes/sent").exists(), "no request to Palette");
}

// ---- the hand edit test (#691) ---------------------------------------------------------------------

/// The uid of the profile that the `api.sh` of the tree of hand-edit.sh makes.
const HAND_PROFILE: &str = "hp-1";

/// The name of that profile.
const HAND_PROFILE_NAME: &str = "barney-config";

/// The Deployment of the manifest layer of that profile.
const HAND_DEPLOYMENT: &str = "barney-app";

/// The script of the hand edit test.
const HAND_EDIT: &str = "hand-edit.sh";

/// Each check of hand-edit.sh ran, in the order of the script. Each check with `?` records its
/// result and judges none, and each other check passed.
fn assert_hand_edit_ran_each_check(steps: &str) {
    let checks = script_checks(HAND_EDIT);
    let ids: Vec<&str> = checks.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(check_ids(steps), ids, "{steps}");
    for (id, want) in &checks {
        if want == "?" {
            seen(steps, &[id]);
        } else {
            passed(steps, &[id]);
        }
    }
}

/// The `api.sh` of the tree of hand-edit.sh. It logs each call to `$FAKE_OBS/api.log`, and keeps the
/// state of Palette in files of `$FAKE_OBS`.
///
/// `manifest-profile` keeps the manifest and makes the profile `hp-1`. `attach` puts the profile on
/// cluster A, and the cluster runs the Deployment of the manifest with the uid `uid-1`. `detach`
/// removes the profile from the cluster, and Palette deletes the Deployment. The document of the
/// cluster gives the pack of each profile as ready. Cluster A has an event from before the run and
/// an event after it.
fn fake_api_barney() -> String {
    let cluster = cluster_route("c-a");
    format!(
        r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/api.log"
case "$1" in
  get-kubeconfig) echo "apiVersion: v1 # fake-kubeconfig" ;;
  delete-named) echo "$2: no versions" ;;
  manifest-profile) cp "$4" "$obs/manifest.yaml"; touch "$obs/profile.exists"; echo {HAND_PROFILE} ;;
  attach)
    touch "$obs/attached"
    sed -n 's/^  replicas: //p' "$obs/manifest.yaml" > "$obs/replicas"
    echo uid-1 > "$obs/uid" ;;
  detach) rm -f "$obs/attached" "$obs/replicas" "$obs/uid" ;;
  delete) rm -f "$obs/profile.exists"; echo "deleted profile $2" ;;
  events)
    [ "$2" = c-a ] || {{ echo "api.sh: no cluster $2" >&2; exit 2; }}
    echo '{{"items":[
      {{"metadata":{{"creationTimestamp":"2099-01-01T00:00:00.000Z"}},"reason":"after","message":"an event after the edit"}},
      {{"metadata":{{"creationTimestamp":"2001-01-01T00:00:00.000Z"}},"reason":"before","message":"an event before the run"}}]}}' ;;
  get)
    case "$2" in
      {cluster})
        echo '{{"status":{{"packs":[
          {{"name":"{HAND_PROFILE_NAME}","profileUid":"{HAND_PROFILE}","condition":{{"type":"Ready","status":"True"}}}},
          {{"name":"strata-live-config","profileUid":"ad-1","condition":{{"type":"Ready","status":"True"}}}}]}}}}' ;;
      *) echo "api.sh: no route $2" >&2; exit 2 ;;
    esac ;;
  *) echo "api.sh: no stand-in for $1" >&2; exit 2 ;;
esac
"##
    )
}

/// The `kubectl` of hand-edit.sh. It logs each call to `$FAKE_OBS/kubectl.log`, and answers only
/// with the kubeconfig that the stand-in of Palette serves. The Deployment `barney-app` is in the
/// files `replicas` and `uid` of `$FAKE_OBS`.
///
/// `FAKE_RECONCILE` set to N gives a reconcile of Palette at the Nth read after a scale or a delete,
/// while cluster A runs the profile. The Deployment gets the replicas of the manifest again, and a
/// deleted Deployment is there again with the uid `uid-2`.
const FAKE_KUBECTL_BARNEY: &str = r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/kubectl.log"
grep -q 'fake-kubeconfig' "${KUBECONFIG:-/dev/null}" 2>/dev/null || { echo "no kubeconfig" >&2; exit 1; }
gone() { echo 'Error from server (NotFound): deployments.apps "barney-app" not found' >&2; exit 1; }
case "$*" in
  "scale deployment barney-app -n default --replicas="*)
    [ -f "$obs/uid" ] || gone
    echo "${@: -1}" | cut -d= -f2 > "$obs/replicas"; echo 0 > "$obs/reads"
    echo "deployment.apps/barney-app scaled" ;;
  "delete deployment barney-app -n default --ignore-not-found")
    [ ! -f "$obs/uid" ] || echo 'deployment.apps "barney-app" deleted'
    rm -f "$obs/replicas" "$obs/uid"; echo 0 > "$obs/reads" ;;
  "get deployment barney-app -n default"*)
    reads=$(( $(cat "$obs/reads" 2>/dev/null || echo 0) + 1 ))
    echo "$reads" > "$obs/reads"
    if [ "$reads" = "${FAKE_RECONCILE:-0}" ] && [ -f "$obs/attached" ]; then
      sed -n 's/^  replicas: //p' "$obs/manifest.yaml" > "$obs/replicas"
      [ -f "$obs/uid" ] || echo uid-2 > "$obs/uid"
    fi
    [ -f "$obs/uid" ] || gone
    case "$*" in
      *"{.spec.replicas}"*) printf %s "$(cat "$obs/replicas")" ;;
      *"{.metadata.uid}"*) printf %s "$(cat "$obs/uid")" ;;
      *) echo "barney-app $(cat "$obs/replicas")/$(cat "$obs/replicas")" ;;
    esac ;;
  *) echo "kubectl: no stand-in for: $*" >&2; exit 1 ;;
esac
"##;

/// A stage for hand-edit.sh. The script runs in a tree of its own, with the stand-ins of `api.sh`,
/// `tenant.sh`, `kubectl`, and the scripts of [`lab_stand_ins`]. Cluster A is `c-a`. The files of
/// `stage.path("obs")` hold the state of Palette and of the cluster.
fn hand_edit_stage() -> Stage {
    let mut stage = Stage::new(baseline_outputs());
    let tree = stage.path("tree");
    let script = format!("examples/live/{HAND_EDIT}");
    copy_scripts(
        &tree,
        &[&script, "examples/live/lib.sh", "examples/live/common.sh"],
    );
    let live = tree.join("examples/live");
    executable(&live.join("api.sh"), &fake_api_barney());
    executable(&live.join("tenant.sh"), FAKE_TENANT_FRED);
    lab_stand_ins(&live);
    let obs = stage.path("obs");
    let bin = stage.path("obs-bin");
    for dir in [&obs, &bin] {
        std::fs::create_dir_all(dir).unwrap();
    }
    executable(&bin.join("kubectl"), FAKE_KUBECTL_BARNEY);
    stage.strata(
        &format!("snapshot {HAND_PROFILE} -o profile.json"),
        0,
        &observer_profile_record(HAND_PROFILE, HAND_PROFILE_NAME, ProfileType::AddOn.as_str()),
    );
    stage.strata(&hand_edit_compare(), 0, "");
    stage.strata(
        "list profiles --json",
        0,
        r#"{"profiles":[{"name":"strata-live-addon","uid":"ad-1"}]}"#,
    );
    stage.bin_first(&bin);
    stage.env("FAKE_OBS", obs.to_str().unwrap());
    stage
}

/// The arguments of the compare of hand-edit.sh: the record of the profile, and the copy of
/// cluster A.
fn hand_edit_compare() -> String {
    format!("compare profile.json {CLUSTER_PREFIX}c-a/{HAND_PROFILE_NAME}")
}

/// The calls of the run to `api.sh` that make, attach, detach, and delete the profile, in order.
fn hand_edit_profile_calls(stage: &Stage) -> Vec<String> {
    observer_log(stage, "api.log")
        .lines()
        .filter(|l| {
            ["manifest-profile ", "attach ", "detach ", "delete "]
                .iter()
                .any(|call| l.starts_with(call))
        })
        .map(str::to_string)
        .collect()
}

/// The run leaves no profile and no Deployment in the stand-ins, and no kubeconfig in a file.
fn assert_hand_edit_left_nothing(stage: &Stage) {
    for file in ["profile.exists", "attached", "uid"] {
        assert!(
            !stage.path("obs").join(file).exists(),
            "the run leaves {file}"
        );
    }
    let left = files_under(&stage.path("tmp"));
    assert!(
        left.iter()
            .all(|(_, body)| !body.contains("fake-kubeconfig")),
        "a kubeconfig is left: {left:?}"
    );
    assert!(
        stage.path("out/summary.md").is_file(),
        "the summary is written"
    );
}

/// #691: Palette restores the field and makes the Deployment again at the third read after each
/// change. Each read stops at its result, and the run removes the profile and the Deployment.
#[test]
fn hand_edit_sh_reads_until_palette_restores_the_field_and_the_deployment_and_removes_what_it_made()
{
    let mut stage = hand_edit_stage();
    stage.env("FAKE_RECONCILE", "3");
    let (o, steps) = stage.run_in_tree(HAND_EDIT, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    assert_hand_edit_ran_each_check(&steps);
    for id in ["edit-reads", "delete-reads"] {
        assert!(step_line(&steps, id).ends_with("got 0"), "{steps}");
    }
    assert_eq!(
        check_out(&stage, "edit-reads"),
        "minute 0: spec.replicas 2\nminute 5: spec.replicas 2\nminute 10: spec.replicas 1\n"
    );
    assert_eq!(
        check_out(&stage, "delete-reads"),
        "minute 0: uid none\nminute 5: uid none\nminute 10: uid uid-2\n"
    );
    assert_eq!(check_out(&stage, "delete-uid"), "uid-1");

    // the manifest layer holds the Deployment of one replica, which kubectl scales to 2
    let manifest = std::fs::read_to_string(stage.path("obs/manifest.yaml")).unwrap();
    for line in [
        format!("  name: {HAND_DEPLOYMENT}"),
        "  replicas: 1".to_string(),
    ] {
        assert!(manifest.lines().any(|l| l == line), "{manifest}");
    }
    let kubectl = observer_log(&stage, "kubectl.log");
    assert!(
        kubectl.contains(&format!(
            "scale deployment {HAND_DEPLOYMENT} -n default --replicas=2"
        )),
        "{kubectl}"
    );
    // strata compares the record with the copy of cluster A, which Palette holds
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    assert!(calls.contains(&hand_edit_compare()), "{calls}");
    // the pack of the profile, and the event after the edit alone
    let status: serde_json::Value =
        serde_json::from_str(&check_out(&stage, "edit-pack-status")).unwrap();
    assert_eq!(
        status,
        serde_json::json!({"name": HAND_PROFILE_NAME, "condition": {"type": "Ready", "status": "True"}})
    );
    let events = check_out(&stage, "events");
    assert!(events.contains(r#""reason":"after""#), "{events}");
    assert!(!events.contains(r#""reason":"before""#), "{events}");

    // the old profile of the name goes first, and the profile goes after it leaves cluster A
    let api = observer_log(&stage, "api.log");
    let named = api
        .lines()
        .position(|l| l == format!("delete-named {HAND_PROFILE_NAME}"))
        .unwrap_or_else(|| panic!("no delete-named in:\n{api}"));
    let made = api
        .lines()
        .position(|l| l.starts_with("manifest-profile "))
        .unwrap();
    assert!(named < made, "{api}");
    assert_eq!(
        hand_edit_profile_calls(&stage),
        [
            format!("manifest-profile {HAND_PROFILE_NAME} {HAND_PROFILE_NAME} deployment.yaml"),
            format!("attach c-a {HAND_PROFILE}"),
            format!("detach c-a {HAND_PROFILE}"),
            format!("delete {HAND_PROFILE}"),
        ]
    );
    assert_hand_edit_left_nothing(&stage);
}

/// #691: when Palette restores nothing, the reads of each change continue for 70 minutes, and the
/// checks with `?` record 1. The detach and the cleanup still pass.
#[test]
fn hand_edit_sh_reads_for_70_minutes_when_the_edit_and_the_delete_stay_and_still_cleans_up() {
    let stage = hand_edit_stage();
    let (o, steps) = stage.run_in_tree(HAND_EDIT, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    assert_hand_edit_ran_each_check(&steps);
    let want: Vec<String> = (0..=70).step_by(5).map(|m| format!("minute {m}")).collect();
    for (id, last) in [
        ("edit-reads", "minute 70: spec.replicas 2"),
        ("delete-reads", "minute 70: uid none"),
    ] {
        assert!(step_line(&steps, id).ends_with("got 1"), "{steps}");
        let reads = check_out(&stage, id);
        let minutes: Vec<&str> = reads
            .lines()
            .map(|l| l.split(':').next().unwrap())
            .collect();
        assert_eq!(minutes, want, "{id}:\n{reads}");
        assert_eq!(reads.lines().last(), Some(last), "{id}:\n{reads}");
    }
    assert_hand_edit_left_nothing(&stage);
}

/// #691: `READ_EVERY` and `READ_MINUTES` give the reads other times.
#[test]
fn hand_edit_sh_takes_the_times_of_the_reads_from_read_every_and_read_minutes() {
    let mut stage = hand_edit_stage();
    stage.env("READ_EVERY", "10");
    stage.env("READ_MINUTES", "20");
    let (o, steps) = stage.run_in_tree(HAND_EDIT, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    assert_eq!(
        check_out(&stage, "edit-reads"),
        "minute 0: spec.replicas 2\nminute 10: spec.replicas 2\nminute 20: spec.replicas 2\n"
    );
}

/// #691: the cleanup runs when the run stops. Cluster A stays busy after the attach, so the wait
/// stops the run. The cleanup removes the profile from cluster A, and deletes the Deployment and
/// the profile.
#[test]
fn hand_edit_sh_removes_the_profile_from_cluster_a_and_deletes_it_when_the_cluster_stays_busy() {
    let mut stage = hand_edit_stage();
    stage.env("FAKE_NOT_RUNNING", "1");
    let (o, steps) = stage.run_in_tree(HAND_EDIT, &[]);
    assert_eq!(o.status.code(), Some(2), "{steps}{}", text(&o.stderr));
    // the message of the stop is in the errors of the check that stopped the run
    let said = std::fs::read_to_string(stage.path("out/attach.err")).unwrap();
    assert!(said.contains("after an hour"), "{said}");
    not_run(&steps, &["deployed", "edit"]);
    assert_eq!(
        hand_edit_profile_calls(&stage)[1..],
        [
            format!("attach c-a {HAND_PROFILE}"),
            format!("detach c-a {HAND_PROFILE}"),
            format!("delete {HAND_PROFILE}"),
        ]
    );
    let kubectl = observer_log(&stage, "kubectl.log");
    assert!(
        kubectl.contains(&format!(
            "delete deployment {HAND_DEPLOYMENT} -n default --ignore-not-found"
        )),
        "{kubectl}"
    );
    assert_hand_edit_left_nothing(&stage);
}

/// #691: the script takes no argument, and stops before it reads or changes anything.
#[test]
fn hand_edit_sh_refuses_an_argument_and_changes_nothing() {
    let stage = hand_edit_stage();
    let (o, steps) = stage.run_in_tree(HAND_EDIT, &["2"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stdout).contains(&format!("examples/live/{HAND_EDIT}")),
        "{}",
        text(&o.stdout)
    );
    assert!(steps.is_empty(), "no stage ran: {steps}");
    assert!(observer_log(&stage, "api.log").is_empty());
}

/// #691: the section of hand-edit.sh in `live-runs.md` names each check of the script, and no other
/// check.
#[test]
fn the_page_of_live_runs_names_each_check_of_hand_edit_sh() {
    assert_page_names_each_check(HAND_EDIT);
}

#[test]
fn api_sh_set_values_replaces_the_values_of_one_pack_and_keeps_the_rest() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    addon_profile_routes(&routes);
    let api = |args: &[&str]| run_live("api.sh", args, root.path(), &[]);
    let o = api(&[
        "set-values",
        "prof-1",
        "config",
        "pack:\n  content:\n    images: []\n",
    ]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let put = read_json(&routes.join(Stage::sent_key("PUT", &profile_route("prof-1"))));
    let pack = &put["spec"]["template"]["packs"][0];
    assert_eq!(pack["values"], "pack:\n  content:\n    images: []\n");
    assert_eq!(
        (pack["tag"].as_str(), pack["uid"].as_str()),
        (Some("1.0.0"), Some("pk-1"))
    );
    assert_eq!(
        pack["manifests"],
        serde_json::json!([{"name": "config", "uid": "m-1", "content": "edited: \"no\"\n"}]),
        "the manifest keeps its uid"
    );
    let calls = std::fs::read_to_string(root.path().join("curl.log")).unwrap();
    assert!(
        calls.contains(&format!("PATCH {}", publish_route("prof-1"))),
        "{calls}"
    );

    // an empty text gives the pack no values
    let o = api(&["set-values", "prof-1", "config", ""]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let put = read_json(&routes.join(Stage::sent_key("PUT", &profile_route("prof-1"))));
    assert_eq!(put["spec"]["template"]["packs"][0]["values"], "");

    let o = api(&["set-values", "prof-1", "other", "x"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("no pack other in prof-1"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn api_sh_manifest_profile_sends_the_uid_that_palette_asks_of_a_manifest_pack() {
    let root = tempfile::tempdir().unwrap();
    let routes = root.path().join("routes");
    std::fs::create_dir_all(routes.join("sent")).unwrap();
    std::fs::write(
        routes.join(Stage::route_key(PROFILES)),
        r#"{"uid":"prof-9"}"#,
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&publish_route("prof-9"))),
        "{}",
    )
    .unwrap();
    std::fs::write(
        routes.join(Stage::route_key(&profile_route("prof-9"))),
        "{}",
    )
    .unwrap();
    let file = root.path().join("observer.yaml");
    std::fs::write(&file, "kind: Namespace\n").unwrap();
    let o = run_live(
        "api.sh",
        &["manifest-profile", "barney", "fred", file.to_str().unwrap()],
        root.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let sent = read_json(&routes.join(Stage::sent_key(Method::Post.as_str(), PROFILES)));
    let pack = &sent["spec"]["template"]["packs"][0];
    assert_eq!(pack["uid"], "spectro-manifest-pack", "{pack}");
    assert_eq!(pack["type"], "manifest", "{pack}");
    assert_eq!(
        pack["manifests"][0]["content"], "kind: Namespace\n",
        "{pack}"
    );
}

// ---- the undeclared variable test (#970) -----------------------------------------------------------

/// The script of the undeclared variable test.
const UNDECLARED: &str = "undeclared-variable.sh";

/// The `api.sh` of the tree of undeclared-variable.sh. It logs each call to `$FAKE_OBS/api.log`, and
/// keeps the state of Palette in files of `$FAKE_OBS`.
///
/// `manifest-profile` makes the profile `u-<name>`, and keeps its manifest, unless `$FAKE_REFUSED`
/// names the profile. For such a profile, it gives a refusal with the code `AnyCode`. `attach` puts a
/// profile on cluster A, and `detach` takes it off. The document of the cluster gives the layer of
/// the profile that it runs.
fn fake_api_undeclared() -> String {
    let cluster = cluster_route("c-a");
    format!(
        r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/api.log"
case "$1" in
  get-kubeconfig) echo "apiVersion: v1 # fake-kubeconfig" ;;
  delete-named) shift; for name in "$@"; do rm -f "$obs/$name.yaml"; echo "$name: no versions"; done ;;
  manifest-profile)
    case " ${{FAKE_REFUSED-}} " in
      *" $2 "*) echo "api.sh: POST {PROFILES} answered HTTP 400: {{\"code\":\"AnyCode\"}}" >&2; exit 2 ;;
    esac
    cp "$4" "$obs/$2.yaml"; echo "u-$2" ;;
  attach) echo "$3" > "$obs/attached" ;;
  detach) rm -f "$obs/attached" ;;
  get)
    case "$2" in
      {cluster})
        echo "{{\"status\":{{\"packs\":[{{\"name\":\"layer\",\"profileUid\":\"$(cat "$obs/attached" 2> /dev/null)\",
          \"condition\":{{\"type\":\"Ready\",\"status\":\"True\"}}}}]}}}}" ;;
      *) echo "api.sh: no route $2" >&2; exit 2 ;;
    esac ;;
  *) echo "api.sh: no stand-in for $1" >&2; exit 2 ;;
esac
"##
    )
}

/// The `kubectl` of undeclared-variable.sh. It logs each call to `$FAKE_OBS/kubectl.log`, and answers
/// only with the kubeconfig that the stand-in of Palette serves. Cluster A holds each `ConfigMap` of
/// the manifest of the profile that it runs, with the value `$FAKE_OBS/config-value`.
const FAKE_KUBECTL_UNDECLARED: &str = r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/kubectl.log"
grep -q 'fake-kubeconfig' "${KUBECONFIG:-/dev/null}" 2>/dev/null || { echo "no kubeconfig" >&2; exit 1; }
runs() {
  local uid
  uid=$(cat "$obs/attached" 2> /dev/null) || return 1
  grep -qx "  name: $1" "$obs/${uid#u-}.yaml" 2> /dev/null
}
case "$*" in
  "get configmap "*)
    runs "$3" || { echo "Error from server (NotFound): configmaps \"$3\" not found" >&2; exit 1; }
    case "$*" in *"{.data.value}"*) printf %s "$(cat "$obs/config-value")" ;; *) echo "$3" ;; esac ;;
  "delete configmap "*) ;;
  *) echo "kubectl: no stand-in for: $*" >&2; exit 1 ;;
esac
"##;

/// A stage for undeclared-variable.sh. The script runs in a tree of its own, with the stand-ins of
/// `api.sh`, `tenant.sh`, `kubectl`, and the scripts of [`lab_stand_ins`]. Cluster A is `c-a`.
fn undeclared_stage() -> Stage {
    let mut stage = Stage::new(baseline_outputs());
    let tree = stage.path("tree");
    let script = format!("examples/live/{UNDECLARED}");
    copy_scripts(
        &tree,
        &[&script, "examples/live/lib.sh", "examples/live/common.sh"],
    );
    let live = tree.join("examples/live");
    executable(&live.join("api.sh"), &fake_api_undeclared());
    executable(&live.join("tenant.sh"), FAKE_TENANT_FRED);
    lab_stand_ins(&live);
    let obs = stage.path("obs");
    let bin = stage.path("obs-bin");
    for dir in [&obs, &bin] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(obs.join("config-value"), "a value of the stand-in").unwrap();
    executable(&bin.join("kubectl"), FAKE_KUBECTL_UNDECLARED);
    stage.strata(
        "list profiles --json",
        0,
        r#"{"profiles":[{"name":"strata-live-addon","uid":"ad-1"}]}"#,
    );
    stage.bin_first(&bin);
    stage.env("FAKE_OBS", obs.to_str().unwrap());
    stage
}

/// The documents of the manifest that the run wrote for the profile `place`, first or second.
fn undeclared_documents(stage: &Stage, place: &str) -> Vec<String> {
    std::fs::read_to_string(stage.path(&format!("out/{place}.yaml")))
        .unwrap()
        .split("---\n")
        .map(str::to_string)
        .collect()
}

/// #970: the run asks Palette to create the profile `second` and the profile `first`. Each manifest
/// has two `ConfigMap` objects, and only the document of its name reads the variable, which no
/// profile declares. Cluster A runs each profile in turn, and the run reads each `ConfigMap`. At its
/// end, the run detaches each profile and deletes it.
#[test]
fn undeclared_variable_sh_reads_cluster_a_for_each_profile_that_palette_makes() {
    let stage = undeclared_stage();
    let (o, steps) = stage.run_in_tree(UNDECLARED, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    let checks = script_checks(UNDECLARED);
    let ids: Vec<&str> = checks.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(check_ids(&steps), ids, "{steps}");
    for (id, want) in &checks {
        if want == "?" {
            seen(&steps, &[id]);
        } else {
            passed(&steps, &[id]);
        }
    }
    let variable = "{{.spectro.var.strata_undeclared}}";
    for (name, reads) in [("second", [false, true]), ("first", [true, false])] {
        let documents = undeclared_documents(&stage, name);
        let found: Vec<bool> = documents.iter().map(|d| d.contains(variable)).collect();
        assert_eq!(found, reads, "{name}: {documents:?}");
    }
    let gets = std::fs::read_to_string(stage.path("out/gets-second.out")).unwrap();
    assert!(
        gets.starts_with(
            "the ConfigMap of the first document: \"a value of the stand-in\"\n\
             the ConfigMap of the second document: \"a value of the stand-in\"\n\
             the layer: "
        ),
        "{gets}"
    );
    let api = observer_log(&stage, "api.log");
    let order: Vec<&str> = api
        .lines()
        .filter(|l| ["attach ", "detach "].iter().any(|c| l.starts_with(c)))
        .collect();
    assert_eq!(
        order,
        [
            "attach c-a u-strata-live-undeclared-second",
            "detach c-a u-strata-live-undeclared-second",
            "attach c-a u-strata-live-undeclared-first",
            "detach c-a u-strata-live-undeclared-first",
        ]
    );
    assert!(!stage.path("obs/attached").exists());
}

/// #970: when Palette makes no profile `first`, the run records the refusal, and reads cluster A for
/// the profile `second` alone. The cleanup still passes.
#[test]
fn undeclared_variable_sh_reads_cluster_a_only_for_a_profile_that_palette_makes() {
    let mut stage = undeclared_stage();
    stage.env("FAKE_REFUSED", "strata-live-undeclared-first");
    let (o, steps) = stage.run_in_tree(UNDECLARED, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    seen(&steps, &["create-second", "create-first", "gets-second"]);
    assert!(
        step_line(&steps, "create-first").ends_with("got 1"),
        "{steps}"
    );
    assert_eq!(
        std::fs::read_to_string(stage.path("out/create-first.out")).unwrap(),
        format!(
            "{} {PROFILES} answered HTTP 400: {{\"code\":\"AnyCode\"}}\n",
            Method::Post
        )
    );
    not_run(&steps, &["attach-first", "gets-first", "detach-first"]);
    passed(
        &steps,
        &["detach-second", "configs-gone", "profile-delete", "clean"],
    );
}

/// #970: the section of undeclared-variable.sh in `live-runs.md` names each check of the script, and
/// no other check.
#[test]
fn the_page_of_live_runs_names_each_check_of_undeclared_variable_sh() {
    assert_page_names_each_check(UNDECLARED);
}

// ---- the masked default test (#997) ----------------------------------------------------------------

/// The variable that masked-default.sh gives the new version of the add-on profile.
const MASKED_VARIABLE: &str = "strata_sensitive";

/// The default value of [`MASKED_VARIABLE`]: a made-up text.
const MASKED_DEFAULT: &str = "the default that the profile holds";

/// The uid that Palette gives the new version of the add-on profile.
const MASKED_UID: &str = "md-1";

/// The variable [`MASKED_VARIABLE`] as Palette holds it: required and sensitive, with
/// [`MASKED_DEFAULT`].
fn masked_variable() -> serde_json::Value {
    variable(MASKED_VARIABLE, "strata sensitive", MASKED_DEFAULT, true)
}

/// The route of the stand-in that moves cluster A. When `$FAKE_ROUTES/<key>.status` is 204,
/// Palette takes the update with no body. For another status, it sends the body of
/// `<key>.refusal`, and the cluster stays. The file `$FAKE_MASKED/runs` holds the uid of the add-on
/// version that cluster A runs.
fn fake_masked_move() -> String {
    let route = cluster_profiles_route("c-a");
    let (key, moved) = (Stage::route_key(&route), Stage::sent_key("PATCH", &route));
    format!(
        r#"#!/usr/bin/env bash
key={key}
if [ "$(cat "$FAKE_ROUTES/$key.status")" = 204 ]; then
  jq -r '.profiles[0].uid' "$FAKE_ROUTES/{moved}" > "$FAKE_MASKED/runs"
else
  cat "$FAKE_ROUTES/$key.refusal"
fi
"#
    )
}

/// The document of cluster A in the stand-in: it runs the add-on version of `$FAKE_MASKED/runs`.
const FAKE_MASKED_CLUSTER: &str = r#"#!/usr/bin/env bash
jq -n --arg u "$(cat "$FAKE_MASKED/runs")" '{metadata: {name: "fred", uid: "c-a"},
  status: {state: "Running"}, spec: {clusterProfileTemplates: [{uid: $u}]}}'
"#;

/// The cluster variables route of cluster A in the stand-in: `$FAKE_MASKED/<uid>.variables` of the
/// add-on version that cluster A runs.
const FAKE_MASKED_CLUSTER_VARIABLES: &str = r#"#!/usr/bin/env bash
cat "$FAKE_MASKED/$(cat "$FAKE_MASKED/runs").variables"
"#;

/// A `kubectl` for masked-default.sh. It logs its arguments, and answers only with the kubeconfig
/// of the stand-in. For the `ConfigMap` of the add-on manifest, it gives `edited` as cluster A holds
/// it. On the new version, Palette resolves each variable of the manifest that the create sent with
/// the default of the variable. With `$FAKE_RESOLVES_MASK`, it resolves each one with the mask.
/// It reads the body of the create at `$FAKE_ROUTES/CREATE_SENT`: [`fake_kubectl_masked`] names
/// the file.
const FAKE_KUBECTL_MASKED: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_KUBECTL_LOG"
grep -q 'fake-kubeconfig' "${KUBECONFIG:-/dev/null}" 2>/dev/null || { echo "no kubeconfig" >&2; exit 1; }
case "$*" in *"get configmap strata-live -n default"*) ;; *) exit 0 ;; esac
[ "$(cat "$FAKE_MASKED/runs")" = md-1 ] || { echo no; exit 0; }
jq -j --arg mask "${FAKE_RESOLVES_MASK:-}" '
  [.spec.variables[] | {key: "{{.spectro.var.\(.name)}}", value: (if $mask == "" then .defaultValue else $mask end)}] as $vars
  | [.spec.template.packs[].manifests[].content] | join("\n")
  | reduce $vars[] as $v (.; split($v.key) | join($v.value))
  | capture("edited: \"(?<e>[^\"]*)\"").e' "$FAKE_ROUTES/CREATE_SENT"
"#;

/// [`FAKE_KUBECTL_MASKED`] with the file of the body of the create of a profile.
fn fake_kubectl_masked() -> String {
    FAKE_KUBECTL_MASKED.replace(
        "CREATE_SENT",
        &Stage::sent_key(Method::Post.as_str(), PROFILES),
    )
}

/// A stage of masked-default.sh. Cluster A `c-a` runs the add-on version `ad-1` at the start, or
/// the version `runs`. Palette makes the new version [`MASKED_UID`], and its variables route gives
/// `variables`. strata lists the new version, and `compare --validate` gives `compared`.
fn masked_stage(runs: &str, variables: &serde_json::Value, compared: &serde_json::Value) -> Stage {
    let mut stage = Stage::new(baseline_outputs());
    let live = stage.copy_live();
    executable(&live.join("baseline.sh"), "#!/usr/bin/env bash\nexit 0\n");
    let masked = stage.path("masked");
    std::fs::create_dir_all(&masked).unwrap();
    std::fs::write(masked.join("runs"), runs).unwrap();
    // the cluster variables route of each version: the add-on version gives the variable purpose,
    // and the new version gives the masked value of its variable
    let purpose = serde_json::json!([{"profileUid": "ad-1", "variables": [merged(
        variable("purpose", "Purpose", "strata live example", false),
        serde_json::json!({"value": "strata live example"}),
    )]}]);
    let served = cluster_route_variable(&masked_variable());
    let new = serde_json::json!([{"profileUid": MASKED_UID, "variables": [
        merged(served, serde_json::json!({"value": MASKED}))]}]);
    std::fs::write(masked.join("ad-1.variables"), purpose.to_string()).unwrap();
    std::fs::write(
        masked.join(format!("{MASKED_UID}.variables")),
        new.to_string(),
    )
    .unwrap();
    let routes = stage.path("routes");
    let cluster = cluster_route("c-a");
    executable(
        &routes.join(format!("{}.sh", Stage::route_key(&cluster))),
        FAKE_MASKED_CLUSTER,
    );
    // a live run shows that Palette takes an update with HTTP 204 and no body (#919)
    let move_key = Stage::route_key(&cluster_profiles_route("c-a"));
    executable(&routes.join(format!("{move_key}.sh")), &fake_masked_move());
    std::fs::write(routes.join(format!("{move_key}.status")), "204").unwrap();
    executable(
        &routes.join(format!(
            "{}.sh",
            Stage::route_key(&cluster_variables_route("c-a"))
        )),
        FAKE_MASKED_CLUSTER_VARIABLES,
    );
    stage.route(&cluster_manifests_route("c-a"), r#"{"profiles":[]}"#);
    stage.route(
        &cluster_kubeconfig_route("c-a"),
        "apiVersion: v1 # fake-kubeconfig\n",
    );
    let manifests = |content: &str| {
        serde_json::json!({"spec": {"packs": [{"spec": {"name": "strata-live-config",
            "manifests": [{"name": "strata-live-config", "uid": "m-1", "content": content}]}}]}})
        .to_string()
    };
    stage.published("ad-1", ADDON_PACK, &manifests("edited: \"no\"\n"));
    stage.published(
        MASKED_UID,
        ADDON_PACK,
        &manifests(&format!(
            "edited: \"{{{{.spectro.var.{MASKED_VARIABLE}}}}}\"\n"
        )),
    );
    stage.route(PROFILES, &format!(r#"{{"uid":"{MASKED_UID}"}}"#));
    stage.route(&variables_route(MASKED_UID), &variables.to_string());
    stage.strata(
        "list profiles --json",
        0,
        &serde_json::json!({"profiles": [
            {"name": "strata-live-addon", "version": "1.0.0", "uid": "ad-1"},
            {"name": "strata-live-addon", "version": "1.0.97", "uid": MASKED_UID}]})
        .to_string(),
    );
    stage.strata(
        &format!("compare {CLUSTER_PREFIX}c-a strata-live-addon@1.0.97 --validate --json"),
        1,
        &compared.to_string(),
    );
    let bin = stage.path("masked-bin");
    std::fs::create_dir_all(&bin).unwrap();
    executable(&bin.join("kubectl"), &fake_kubectl_masked());
    stage.bin_first(&bin);
    stage.env("FAKE_MASKED", masked.to_str().unwrap());
    stage.env("PROPAGATION_MINUTES", "1");
    stage
}

/// The variables route of the new version as Palette serves it: the mask in place of the default.
fn masked_route() -> serde_json::Value {
    serde_json::json!({"variables": [profile_route_variable(&masked_variable())]})
}

/// The comparison of the move to the new version: the route accepts, and strata names no required
/// variable.
fn masked_compared() -> serde_json::Value {
    serde_json::json!({"paletteValidation": {"clusterUid": "c-a", "accepts": true}})
}

/// Run each stage of masked-default.sh from `from`, in the copy of the scripts of `stage`.
fn run_masked(stage: &Stage, from: &str) -> (Output, String) {
    stage.run("masked-default.sh", &[from])
}

/// The index of the first check of stage 4 in the checks of masked-default.sh, in the order of
/// [`script_check_ids`].
const MASKED_UNDO: usize = 12;

#[test]
fn masked_default_sh_moves_cluster_a_to_the_version_and_back_and_deletes_the_version() {
    let stage = masked_stage("ad-1", &masked_route(), &masked_compared());
    let (o, steps) = run_masked(&stage, "1");
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    // when each check passes, the checks run in the order of the script
    let checks = script_check_ids("masked-default.sh");
    assert_eq!(check_ids(&steps), checks, "{steps}");
    // compare --validate records its exit code, and the checks after it judge the answer
    let (validate, judged): (Vec<&str>, Vec<&str>) = checks
        .iter()
        .map(String::as_str)
        .partition(|id| *id == "masked-validate");
    seen(&steps, &validate);
    passed(&steps, &judged);

    // the create: a new version of the add-on profile, whose manifest reads the variable
    let created = stage.sent(Method::Post.as_str(), PROFILES);
    assert_eq!(created.len(), 1, "{created:?}");
    assert_eq!(created[0]["metadata"]["name"], "strata-live-addon");
    assert_eq!(created[0]["spec"]["version"], "1.0.97");
    let stored = masked_variable();
    let fields = [
        "name",
        "displayName",
        "defaultValue",
        "required",
        "isSensitive",
    ];
    let sent = &created[0]["spec"]["variables"];
    assert_eq!(sent.as_array().map(Vec::len), Some(1), "{sent}");
    for field in fields {
        assert_eq!(sent[0][field], stored[field], "{field}: {sent}");
    }
    assert_eq!(
        created[0]["spec"]["template"]["packs"][0]["manifests"],
        serde_json::json!([{"name": "strata-live-config",
            "content": format!("edited: \"{{{{.spectro.var.{MASKED_VARIABLE}}}}}\"\n")}]),
        "the manifest reads the variable, and the version gets a manifest of its own"
    );

    // the move gives the variable no value, and the undo moves cluster A back
    let moves = stage.sent("PATCH", &cluster_profiles_route("c-a"));
    let entry = |n: usize| {
        let profiles = moves[n]["profiles"].as_array().unwrap();
        assert_eq!(profiles.len(), 1, "{moves:?}");
        let e = &profiles[0];
        (
            e["uid"].as_str().unwrap(),
            e["replaceWithProfile"].as_str().unwrap(),
            e["variables"].clone(),
        )
    };
    assert_eq!(moves.len(), 2, "{moves:?}");
    assert_eq!(entry(0), (MASKED_UID, "ad-1", serde_json::json!([])));
    assert_eq!(entry(1), ("ad-1", MASKED_UID, serde_json::json!([])));

    // the delete of the version follows the move back
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    let lines: Vec<&str> = calls.lines().collect();
    let last_move = lines
        .iter()
        .rposition(|l| *l == format!("PATCH {}", cluster_profiles_route("c-a")))
        .unwrap();
    let delete = lines
        .iter()
        .position(|l| *l == format!("DELETE {}", profile_route(MASKED_UID)))
        .unwrap_or_else(|| panic!("no delete in:\n{calls}"));
    assert!(last_move < delete, "{calls}");
}

/// The value of the sensitive variable is in no output of the run, no log, and no summary. The
/// kubeconfig is in no file that the run leaves.
#[test]
fn masked_default_sh_writes_the_value_of_the_variable_in_no_file_of_the_run() {
    let stage = masked_stage("ad-1", &masked_route(), &masked_compared());
    let (o, steps) = run_masked(&stage, "1");
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let out = files_under(&stage.path("out"));
    assert!(out.iter().any(|(name, _)| name == "summary.md"), "{out:?}");
    for (name, body) in out.iter().chain(&files_under(&stage.path("tmp"))) {
        assert!(!body.contains(MASKED_DEFAULT), "{name} holds the value");
        assert!(
            !body.contains("fake-kubeconfig"),
            "{name} holds the kubeconfig"
        );
    }
    for stream in [&o.stdout, &o.stderr] {
        assert!(!text(stream).contains(MASKED_DEFAULT));
    }
    let log = std::fs::read_to_string(stage.path("out/propagation.log")).unwrap();
    assert!(
        log.contains("the ConfigMap holds the value that the check wants"),
        "{log}"
    );
}

#[test]
fn masked_default_sh_fails_a_check_when_palette_answers_in_another_way() {
    // the variables route gives the default value as it is
    let plain = serde_json::json!({"variables": [masked_variable()]});
    let stage = masked_stage("ad-1", &plain, &masked_compared());
    let (o, steps) = run_masked(&stage, "1");
    failed(&steps, &["masked-route-mask"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");

    // strata names the variable as a required variable with no default value
    let named = serde_json::json!({
        "paletteValidation": {"clusterUid": "c-a", "accepts": true},
        "updateChecks": {"requiredVariables": {"code": INVALID_VARIABLE_CODE,
            "names": [MASKED_VARIABLE]}}});
    let stage = masked_stage("ad-1", &masked_route(), &named);
    let (_, steps) = run_masked(&stage, "1");
    failed(&steps, &["masked-says"]);
    passed(
        &steps,
        &["masked-route-mask", "masked-taken", "masked-inside"],
    );

    // Palette resolves the variable in the manifest with the mask
    let mut stage = masked_stage("ad-1", &masked_route(), &masked_compared());
    stage.env("FAKE_RESOLVES_MASK", MASKED);
    let (_, steps) = run_masked(&stage, "1");
    failed(&steps, &["masked-inside"]);
    passed(
        &steps,
        &["masked-taken", "masked-cluster-value", "masked-back-inside"],
    );
    let log = std::fs::read_to_string(stage.path("out/propagation.log")).unwrap();
    assert!(log.contains("the ConfigMap holds the mask"), "{log}");

    // the cluster variables route gives no value: the cluster holds none
    let stage = masked_stage("ad-1", &masked_route(), &masked_compared());
    let empty = serde_json::json!([{"profileUid": MASKED_UID, "variables": [
        merged(cluster_route_variable(&masked_variable()), serde_json::json!({"value": ""}))]}]);
    std::fs::write(
        stage.path(&format!("masked/{MASKED_UID}.variables")),
        empty.to_string(),
    )
    .unwrap();
    let (_, steps) = run_masked(&stage, "1");
    failed(&steps, &["masked-cluster-value"]);
    passed(&steps, &["masked-taken", "masked-inside"]);
}

/// Palette refuses the update. Cluster A stays on the add-on version, so the undo sends no update.
/// It deletes the new version.
#[test]
fn masked_default_sh_fails_the_move_that_palette_refuses_and_deletes_the_version() {
    let stage = masked_stage("ad-1", &masked_route(), &masked_compared());
    let key = Stage::route_key(&cluster_profiles_route("c-a"));
    std::fs::write(stage.path(&format!("routes/{key}.status")), "500").unwrap();
    std::fs::write(
        stage.path(&format!("routes/{key}.refusal")),
        error_body(
            INVALID_VARIABLE_CODE,
            &required_variable_message(MASKED_VARIABLE),
        ),
    )
    .unwrap();
    let (o, steps) = run_masked(&stage, "1");
    assert_eq!(o.status.code(), Some(1), "{steps}");
    passed(
        &steps,
        &["masked-update", "masked-delete", "masked-baseline"],
    );
    failed(
        &steps,
        &[
            "masked-taken",
            "masked-runs",
            "masked-cluster-value",
            "masked-inside",
        ],
    );
    not_run(
        &steps,
        &[
            "masked-back",
            "masked-back-taken",
            "masked-back-runs",
            "masked-back-inside",
        ],
    );
    let moves = stage.sent("PATCH", &cluster_profiles_route("c-a"));
    assert_eq!(moves.len(), 1, "no update moves cluster A back: {moves:?}");
}

/// `masked-default.sh 4` removes what an earlier run left: cluster A on the new version, and the
/// version.
#[test]
fn masked_default_sh_4_moves_cluster_a_back_and_deletes_the_version_of_an_earlier_run() {
    let stage = masked_stage(MASKED_UID, &masked_route(), &masked_compared());
    let (o, steps) = run_masked(&stage, "4");
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let checks = script_check_ids("masked-default.sh");
    let undo: Vec<&str> = checks[MASKED_UNDO..].iter().map(String::as_str).collect();
    assert_eq!(check_ids(&steps), undo, "{steps}");
    passed(&steps, &undo);
    assert!(stage.sent(Method::Post.as_str(), PROFILES).is_empty());
    assert_eq!(
        std::fs::read_to_string(stage.path("masked/runs")).unwrap(),
        "ad-1\n"
    );
}

/// Palette makes no version. The stage stops before the move, and changes nothing on cluster A.
#[test]
fn masked_default_sh_stops_before_the_move_when_palette_makes_no_version() {
    let stage = masked_stage("ad-1", &masked_route(), &masked_compared());
    std::fs::write(stage.answer_file(PROFILES, ".status"), "400").unwrap();
    let (o, steps) = run_masked(&stage, "1");
    assert_eq!(o.status.code(), Some(2), "{steps}");
    assert!(
        text(&o.stderr).contains("Palette made no version strata-live-addon@1.0.97"),
        "{}",
        text(&o.stderr)
    );
    failed(&steps, &["masked-version"]);
    assert!(
        stage
            .sent("PATCH", &cluster_profiles_route("c-a"))
            .is_empty()
    );
}

// ---- observer-kind.sh --------------------------------------------------------------------------------

/// A `kubectl` for observer-kind.sh. It logs each call to `$FAKE_OBS/kubectl.log`.
///
/// It keeps the state of the cluster in files of `$FAKE_OBS`. `applied.yaml` holds what each apply
/// got. `meta.b64` and `count` come from the last apply of records. `key.seen` holds the key that
/// came through standard input. `get pod -o json` prints `pod.json`.
///
/// The reader can open a port-forward and nothing else. `FAKE_READER_SECRETS` lets the reader read
/// a Secret. `FAKE_REACHED` lets a pod of another namespace reach the page. A pod of the mirror prints
/// `mirror-id.json` or `mirror-string.json`, and `FAKE_NO_MIRROR_POD` takes it away. A port-forward
/// runs [`FAKE_PORT_FORWARD`].
const FAKE_KUBECTL_OBSERVER: &str = r#"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/kubectl.log"
case "$*" in
  "kustomize ."*)
    cat "$FAKE_REPO/deploy/observer/deployment.yaml"
    [ -n "${FAKE_NO_ALERTS_FLAG-}" ] || echo "        - --alerts=/alerts/alerts.json" ;;
  "kustomize "*) cat "$FAKE_REPO/deploy/observer/deployment.yaml" ;;
  *"exec alert-receiver"*"/data/bodies.log"*)
    [ -f "$obs/edited" ] || [ -f "$obs/cleared" ] || exit 1
    profile=strata-live-addon@1.0.0
    open=$(printf 'strata · payments · Drift\n%s: The published version differs from its record.\nPacks: addon/strata-live-config\nFirst seen: 2026-11-04T10:00:00Z' "$profile")
    [ -z "${FAKE_VALUE_LEAKS-}" ] || open="$open"$'\n''edited: "yes"'
    clear=$(printf 'strata · payments · Drift cleared\n%s\nA check proved that this is gone, at 2026-11-04T10:30:00Z.' "$profile")
    [ -n "${FAKE_NO_OPEN-}" ] || jq -cn --arg t "$open" '{text: $t}'
    [ -z "${FAKE_TWO_OPENS-}" ] || jq -cn --arg t "$open" '{text: $t}'
    [ ! -f "$obs/cleared" ] || [ -n "${FAKE_NO_CLEAR-}" ] || jq -cn --arg t "$clear" '{text: $t}' ;;
  *"apply --server-side -f -"*)
    body=$(cat)
    printf '%s\n' "$body" >> "$obs/applied.yaml"
    if grep -q 'meta.json:' <<<"$body"; then
      grep -m1 'meta.json:' <<<"$body" | awk '{print $2}' > "$obs/meta.b64"
      grep -c 'json.gz:' <<<"$body" > "$obs/count"
    fi ;;
  *"create secret generic strata-observer-key"*) cat > "$obs/key.seen" ;;
  *"get secret -l"*) printf 'secret/strata-observer-records-%s\n' 0 1 2 3 ;;
  *"get secret strata-observer-records-0"*) cat "$obs/meta.b64" ;;
  *"get pod"*"jsonpath"*) echo 10.0.0.7 ;;
  *"get pod mirror-"*)
    pod=$(grep -o 'mirror-[a-z]*' <<<"$*" | head -n 1)
    [ -z "${FAKE_NO_MIRROR_POD-}" ] || exit 1
    cat "$obs/$pod.json" ;;
  *"get pod"*) cat "$obs/pod.json" ;;
  *"auth can-i"*)
    case "$*" in
      *portforward*) echo yes; exit 0 ;;
      *"get secrets"*) [ -z "${FAKE_READER_SECRETS-}" ] || { echo yes; exit 0; } ;;
    esac
    echo no; exit 1 ;;
  *"port-forward"*) exec fake-port-forward ;;
  *" run "*) if [ -n "${FAKE_REACHED-}" ]; then echo reached; else echo refused; fi ;;
esac
exit 0
"#;

/// A `curl` for observer-kind.sh: the page, the health route, and the summary of the cluster, which
/// reads the records that the stand-in `kubectl` holds. `/v1/images` says `read`, or `not-read` with
/// `FAKE_PODS_UNREAD`. The row of an image holds a digest, or a pod that never started with
/// `FAKE_NO_DIGEST`, or is a 404 with `FAKE_NO_ROW`.
const FAKE_CURL_OBSERVER: &str = r#"#!/usr/bin/env bash
args=("$@")
url=${args[${#args[@]}-1]}
out=""
for ((i = 0; i < ${#args[@]}; i++)); do [ "${args[i]}" = -o ] && out=${args[i+1]}; done
case "$url" in
  */healthz) body=ok ;;
  */v1/images/*)
    [ -z "${FAKE_NO_ROW-}" ] || exit 22
    enc=${url##*/v1/images/}
    ref=$(printf '%b' "${enc//%/\\x}")
    digests='[{"digest":"sha256:aaaa","status":"first-digest","pods":1}]'
    [ -z "${FAKE_NO_DIGEST-}" ] || digests='[{"status":"not-started","pods":1}]'
    body=$(jq -cn --arg ref "$ref" --argjson d "$digests" '{schema: "strata-observed/1", pods: "read",
      image: {ref: $ref, status: "steady", match: "none", byDigest: false, packs: [], digests: $d}}') ;;
  */v1/images)
    pods=read; [ -z "${FAKE_PODS_UNREAD-}" ] || pods=not-read
    body=$(jq -cn --arg p "$pods" '{schema: "strata-observed/1", pods: $p, readAt: "2026-11-04T10:00:00Z",
      counts: {images: 2, matched: 0, changed: 0}, images: []}') ;;
  */v1/cluster)
    meta=$(base64 -d "$FAKE_OBS/meta.b64" 2>/dev/null || echo '{}')
    cycle=$(( $(cat "$FAKE_OBS/cycle" 2>/dev/null || echo 0) + 1 ))
    echo "$cycle" > "$FAKE_OBS/cycle"
    body=$(jq -cn --argjson meta "$meta" --arg uid "$FAKE_CLUSTER_UID" \
      --argjson n "$(cat "$FAKE_OBS/count" 2>/dev/null || echo 0)" --arg at "2026-11-04T10:$(printf %02d "$cycle"):00Z" \
      '{cluster: {uid: $uid, name: "payments"}, content: {checkedAt: $at}, records: {count: $n, baseline: $meta.baseline, revision: $meta.revision}}') ;;
  */v1/alerts)
    set=true; [ -z "${FAKE_ALERTS_UNSET-}" ] || set=false
    body=$(jq -cn --argjson set "$set" '{set: $set, channels: ["platform-oncall", "platform-planning"], digestEvery: "168h", waiting: 0, sample: "x",
      rules: [{level: "cluster", news: "drift", send: "now", to: "platform-oncall", state: "inactive"},
              {level: "cluster", news: "image", send: "now", to: "platform-oncall", state: "inactive"},
              {level: "cluster", news: "lost", send: "now", to: "platform-oncall", state: "inactive"},
              {level: "cluster", news: "newer", send: "digest", to: "platform-planning", state: "inactive"},
              {level: "profile", match: "barney-base", news: "newer", muteUntil: "2027-06-30", state: "muted"}]}') ;;
  */v1/findings)
    body='{"findings":[]}'
    [ ! -f "$FAKE_OBS/edited" ] || body='{"findings":[{"id":"f1","kind":"published-changed","profile":"strata-live-addon@1.0.0","packs":["addon/strata-live-config"]}]}' ;;
  */v1/packs/*/diff*)
    unified=""
    [ ! -f "$FAKE_OBS/edited" ] || [ -n "${FAKE_NO_DIFF_TEXT-}" ] || unified='-edited: "no"
+edited: "yes"'
    body=$(jq -cn --arg u "$unified" '{values: {unified: $u}, manifests: []}') ;;
  *) body='<!doctype html><html lang="en"></html>' ;;
esac
if [ -n "$out" ]; then printf '%s' "$body" > "$out"; printf 200; else printf '%s\n' "$body"; fi
"#;

/// A `kind` for observer-kind.sh. It logs each call to `$FAKE_OBS/kind.log`, except the list of the
/// nodes, which has one node. `create cluster` copies the file of `--config` to
/// `$FAKE_OBS/kind-config.yaml`. `get kubeconfig` prints a kubeconfig.
const FAKE_KIND_OBSERVER: &str = r#"#!/usr/bin/env bash
if [ "$1 $2" = "get nodes" ]; then echo strata-observer-test-control-plane; exit 0; fi
echo "$*" >> "$FAKE_OBS/kind.log"
if [ "$1 $2" = "create cluster" ]; then
  for arg in "$@"; do
    [ "$previous" != "--config" ] || cp "$arg" "$FAKE_OBS/kind-config.yaml"
    previous=$arg
  done
fi
[ "$1 $2" != "get kubeconfig" ] || echo "apiVersion: v1 # fake-kubeconfig"
"#;

/// A `docker` for observer-kind.sh. It logs each call to `$FAKE_OBS/docker.log`, and the input of
/// `exec -i` to `hosts.log`. `FAKE_NO_IMAGE` takes the image away. `FAKE_NO_CERTS_D` gives a node
/// whose containerd reads no folder certs.d. `FAKE_NO_PUSH` refuses the push. `FAKE_DIE_AT_NODES` ends
/// the script with SIGTERM when it asks the first node.
const FAKE_DOCKER_OBSERVER: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_OBS/docker.log"
case "$*" in
  "image inspect"*) [ -z "${FAKE_NO_IMAGE-}" ] ;;
  "exec "*"grep -q config_path"*)
    [ -z "${FAKE_DIE_AT_NODES-}" ] || kill -TERM "$PPID"
    [ -z "${FAKE_NO_CERTS_D-}" ] ;;
  "exec -i "*) { echo "-- $*"; cat; } >> "$FAKE_OBS/hosts.log" ;;
  "push "*) [ -z "${FAKE_NO_PUSH-}" ] ;;
esac
"#;

/// The pod that the Deployment of the repository makes: its spec, and the status of a pod that is
/// Ready. The cluster adds no volume for a token, because the pod asks for none.
fn observer_pod() -> serde_json::Value {
    let deployment = repo_yaml("deploy/observer/deployment.yaml");
    let spec = serde_json::to_value(&deployment["spec"]["template"]["spec"]).unwrap();
    serde_json::json!({"items": [{
        "spec": spec,
        "status": {"podIP": "10.0.0.7", "containerStatuses": [{"ready": true, "restartCount": 0}]},
    }]})
}

/// A profile record, as the stand-in `strata` writes it.
fn observer_record(name: &str) -> String {
    serde_json::json!({"schema": "strata-snapshot/1", "source": {"name": name, "version": "1.0.0"}})
        .to_string()
}

/// The `api.sh` of the tree of observer-kind.sh. It logs each call to `$FAKE_OBS/api.log`. The edit
/// of the add-on version makes the file `edited`, and the edit back makes the file `cleared`. The
/// stand-ins of `kubectl` and `curl` read the two files. With `FAKE_DIE_AFTER_EDIT`, the edit ends the
/// script with SIGTERM.
const FAKE_API_KIND: &str = r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/api.log"
case "$1" in
  get-kubeconfig) echo "apiVersion: v1 # fake-kubeconfig" ;;
  edit)
    if [ "$3" = 'edited: "no"' ]; then
      touch "$obs/edited"; rm -f "$obs/cleared"
      [ -z "${FAKE_DIE_AFTER_EDIT-}" ] || kill -TERM "$PPID"
    else
      rm -f "$obs/edited"; touch "$obs/cleared"
    fi ;;
esac
exit 0
"##;

/// A stage for observer-kind.sh with the stand-ins of the tools of the script. The script runs in a
/// tree of its own, so that its `api.sh`, the scripts of [`lab_stand_ins`], and `git` are stand-ins.
/// The key of the tenant is `key-that-no-log-shows`.
fn observer_kind_stage() -> Stage {
    let mut stage = Stage::new(serde_json::json!({
        "project_uid": "p-1", "cluster_uid": "c-a",
        "release_profile_uid": "r-1", "addon_profile_uid": "ad-1",
    }));
    let tree = stage.path("tree");
    let mut files = vec![
        "examples/live/observer-kind.sh".to_string(),
        "examples/live/lib.sh".to_string(),
        "examples/live/common.sh".to_string(),
        "examples/observer-alerts/alerts.json".to_string(),
        "scripts/ci/observer-records.sh".to_string(),
        "Cargo.toml".to_string(),
    ];
    for file in [
        "kustomization",
        "namespace",
        "serviceaccount",
        "networkpolicy",
        "deployment",
        "reader-role",
        "alerts/kustomization",
    ] {
        files.push(format!("deploy/observer/{file}.yaml"));
    }
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    copy_scripts(&tree, &files);
    let live = tree.join("examples/live");
    executable(&live.join("api.sh"), FAKE_API_KIND);
    lab_stand_ins(&live);
    let obs = stage.path("obs");
    std::fs::create_dir_all(&obs).unwrap();
    std::fs::write(
        obs.join("pod.json"),
        serde_json::to_string(&observer_pod()).unwrap(),
    )
    .unwrap();
    for (pod, image) in [
        ("mirror-id", "vendor.example/product:1.0"),
        ("mirror-string", "strata-observer-registry:5000/product:1.0"),
    ] {
        let repository = image.rsplit_once(':').unwrap().0;
        std::fs::write(
            obs.join(format!("{pod}.json")),
            serde_json::json!({
                "spec": {"containers": [{"image": image}]},
                "status": {"containerStatuses": [{"image": image, "imageID": format!("{repository}@sha256:aaaa")}]},
            })
            .to_string(),
        )
        .unwrap();
    }
    let bin = stage.path("obs-bin");
    std::fs::create_dir_all(&bin).unwrap();
    for (name, body) in [
        ("kubectl", FAKE_KUBECTL_OBSERVER),
        ("curl", FAKE_CURL_OBSERVER),
        ("kind", FAKE_KIND_OBSERVER),
        ("docker", FAKE_DOCKER_OBSERVER),
        (
            "git",
            "#!/usr/bin/env bash\necho 0123456789abcdef0123456789abcdef01234567\n",
        ),
    ] {
        executable(&bin.join(name), body);
    }
    stage.strata(
        "snapshot r-1 -o release.json -q",
        0,
        &observer_record("strata-live-profile"),
    );
    stage.strata(
        "snapshot ad-1 -o addon.json -q",
        0,
        &observer_record("strata-live-addon"),
    );
    stage.strata(
        "snapshot cluster:c-a -o * -q",
        0,
        r#"{"schema":"strata-snapshot/1","source":{"cluster":{"uid":"c-a","profiles":[
            {"name":"strata-live-profile","version":"1.0.0"},
            {"name":"strata-live-addon","version":"1.0.0"}]}}}"#,
    );
    stage.strata(
        "snapshot strata-live-profile@1.0.0 -o * -q",
        0,
        &observer_record("strata-live-profile"),
    );
    stage.strata(
        "snapshot strata-live-addon@1.0.0 -o * -q",
        0,
        &observer_record("strata-live-addon"),
    );
    stage.bin_first(&bin);
    stage.env("PALETTE_API_KEY", "key-that-no-log-shows");
    stage.env("FAKE_OBS", obs.to_str().unwrap());
    stage.env("FAKE_REPO", env!("CARGO_MANIFEST_DIR"));
    stage.env("FAKE_CLUSTER_UID", "c-a");
    stage
}

/// Run observer-kind.sh of the tree of `stage`.
fn run_kind(stage: &Stage) -> (Output, String) {
    stage.run_in_tree("observer-kind.sh", &[])
}

/// Each check of observer-kind.sh, in the order that it runs.
const OBSERVER_KIND_CHECKS: [&str; 46] = [
    "kind-create",
    "image-load",
    "namespace",
    "config",
    "key",
    "record-release",
    "record-addon",
    "records-apply",
    "records-four",
    "records-meta",
    "manifests-apply",
    "rollout",
    "pod-ready",
    "pod-non-root",
    "pod-read-only-root",
    "pod-no-token",
    "pod-ready-status",
    "reader-role",
    "reader-can-forward",
    "reader-no-secret",
    "reader-no-exec",
    "reader-forward",
    "reader-health",
    "reader-page",
    "reader-cluster",
    "other-pod-refused",
    "first-seen-apply",
    "first-seen-meta",
    "mirror-registry",
    "mirror-nodes",
    "mirror-pods",
    "component-apply",
    "component-read",
    "mirror-clean",
    "alert-receiver",
    "alert-secret",
    "alert-apply",
    "alert-route",
    "alert-edit",
    "alert-open",
    "alert-no-value",
    "alert-undo",
    "alert-clear",
    "alert-one-each",
    "alert-clean",
    "kind-delete",
];

/// The checks of observer-kind.sh that record a result and judge none.
const OBSERVER_KIND_SEEN: [&str; 2] = ["mirror-image-id", "mirror-image-string"];

fn observer_log(stage: &Stage, file: &str) -> String {
    std::fs::read_to_string(stage.path("obs").join(file)).unwrap_or_default()
}

/// The stand-ins of three scripts of the lab in `live`, the `examples/live` of a tree of its own.
/// `tf.sh` prints the OpenTofu outputs of the stage, and `baseline.sh` and `diagnose.sh` pass.
fn lab_stand_ins(live: &Path) {
    executable(
        &live.join("tf.sh"),
        "#!/usr/bin/env bash\ncat \"$FAKE_OUTPUTS\"\n",
    );
    for script in ["baseline.sh", "diagnose.sh"] {
        executable(&live.join(script), "#!/usr/bin/env bash\nexit 0\n");
    }
}

#[test]
fn observer_kind_sh_installs_the_observer_on_kind_and_checks_the_pod_the_page_and_the_refusal() {
    let stage = observer_kind_stage();
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(&steps, &OBSERVER_KIND_CHECKS);
    seen(&steps, &OBSERVER_KIND_SEEN);

    let kubectl = observer_log(&stage, "kubectl.log");
    for call in [
        "create configmap strata-observer --from-literal=cluster-uid=c-a",
        "--from-literal=project-uid=p-1",
        "create secret generic strata-observer-key --from-file=api-key=/dev/stdin",
        "--as=system:serviceaccount:strata-observer:reader -n strata-observer port-forward deploy/strata-observer 18080:8080",
        "auth can-i create pods --subresource=portforward --as=system:serviceaccount:strata-observer:reader",
        "auth can-i get secrets --as=system:serviceaccount:strata-observer:reader",
        "auth can-i create pods --subresource=exec --as=system:serviceaccount:strata-observer:reader",
        "create rolebinding reader --role=strata-observer-reader --serviceaccount=strata-observer:reader",
    ] {
        assert!(kubectl.contains(call), "{call}:\n{kubectl}");
    }
    // Each apply of a namespace, a role, or a record is a server-side apply. A client-side apply copies
    // each Secret to an annotation, and it fails above 256 KiB. The ConfigMap and the Secret of the key
    // are small: `create_apply` sends each one with `apply -f -`.
    let applies: Vec<&str> = kubectl.lines().filter(|l| l.contains(" apply ")).collect();
    let (server, client): (Vec<&str>, Vec<&str>) =
        applies.iter().partition(|l| l.contains("--server-side"));
    assert_eq!(server.len(), 10, "{applies:?}");
    assert_eq!(client.len(), 2, "{applies:?}");
    assert!(
        client.iter().all(|l| l.ends_with(" apply -f -")),
        "{client:?}"
    );

    let applied = observer_log(&stage, "applied.yaml");
    assert!(
        applied.contains("image: strata-observer:dev") && !applied.contains(":VERSION"),
        "the manifests carry the image of this run"
    );
    assert_eq!(
        applied.matches("kind: Secret").count(),
        8,
        "two applies of four Secrets"
    );

    // the key reaches the Secret through standard input, and no file or call shows it
    assert_eq!(observer_log(&stage, "key.seen"), "key-that-no-log-shows");
    let mut shown = Vec::new();
    for dir in ["out", "obs"] {
        for (file, content) in files_under(&stage.path(dir)) {
            if file != "key.seen" && content.contains("key-that-no-log-shows") {
                shown.push(format!("{dir}/{file}"));
            }
        }
    }
    assert!(shown.is_empty(), "the key is in {shown:?}");

    let kind = observer_log(&stage, "kind.log");
    assert_eq!(
        kind.lines().collect::<Vec<_>>(),
        [
            "create cluster --name strata-observer-test --wait 120s --config kind-config.yaml",
            "load docker-image strata-observer:dev --name strata-observer-test",
            "get kubeconfig --name strata-observer-test",
            "delete cluster --name strata-observer-test",
        ]
    );
    // containerd reads the folder certs.d only when the config of the cluster sets config_path, and
    // the files of the mirror go to that folder
    let config: serde_yaml::Value =
        serde_yaml::from_str(&observer_log(&stage, "kind-config.yaml")).unwrap();
    assert_eq!(config["kind"], "Cluster");
    assert_eq!(config["apiVersion"], "kind.x-k8s.io/v1alpha4");
    let patches = config["containerdConfigPatches"].as_sequence().unwrap();
    assert_eq!(patches.len(), 1, "{patches:?}");
    let patch = patches[0].as_str().unwrap();
    for line in [
        r#"[plugins."io.containerd.grpc.v1.cri".registry]"#,
        r#"config_path = "/etc/containerd/certs.d""#,
    ] {
        assert!(patch.lines().any(|l| l.trim() == line), "{line}:\n{patch}");
    }
    // the kubeconfig of the port-forward is a credential: no file of it stays
    assert_eq!(
        std::fs::read_dir(stage.path("tmp")).unwrap().count(),
        0,
        "a temporary file stays"
    );
    // stage 7: the component applies as a team lists it, and the two pods wait to be Ready
    let root = stage.path("tree").display().to_string();
    for call in [
        format!("kustomize {root}/examples/observer-pods"),
        "-n strata-observer rollout status deploy/strata-observer --timeout=180s".to_string(),
        "-n default wait --for=condition=Ready pod/mirror-id --timeout=120s".to_string(),
        "-n default wait --for=condition=Ready pod/mirror-string --timeout=120s".to_string(),
        "-n default get pod mirror-id -o json".to_string(),
        "-n default get pod mirror-string -o json".to_string(),
        "-n default delete pod mirror-id --ignore-not-found --wait=false".to_string(),
        "-n default delete pod mirror-string --ignore-not-found --wait=false".to_string(),
    ] {
        assert!(kubectl.contains(&call), "{call}:\n{kubectl}");
    }
    let pods = observer_log(&stage, "applied.yaml");
    for image in [
        "image: vendor.example/product:1.0",
        "image: strata-observer-registry:5000/product:1.0",
    ] {
        assert!(pods.contains(image), "{image}:\n{pods}");
    }
    // the registry holds the image under the name that the node mirror serves, and goes at the end
    let docker = observer_log(&stage, "docker.log");
    let calls: Vec<&str> = docker
        .lines()
        .filter(|l| !l.starts_with("image inspect"))
        .collect();
    assert_eq!(
        calls,
        [
            "rm -f strata-observer-registry",
            "run -d --name strata-observer-registry --network kind -p 127.0.0.1:5001:5000 registry:2.8.3",
            "pull registry.k8s.io/pause:3.10",
            "tag registry.k8s.io/pause:3.10 localhost:5001/product:1.0",
            "push localhost:5001/product:1.0",
            "exec strata-observer-test-control-plane grep -q config_path /etc/containerd/config.toml",
            "exec -i strata-observer-test-control-plane sh -c mkdir -p /etc/containerd/certs.d/vendor.example && cat > /etc/containerd/certs.d/vendor.example/hosts.toml",
            "exec -i strata-observer-test-control-plane sh -c mkdir -p /etc/containerd/certs.d/strata-observer-registry:5000 && cat > /etc/containerd/certs.d/strata-observer-registry:5000/hosts.toml",
            "exec strata-observer-test-control-plane rm -rf /etc/containerd/certs.d/vendor.example /etc/containerd/certs.d/strata-observer-registry:5000",
            "rm -f strata-observer-registry",
        ]
    );
    let hosts = observer_log(&stage, "hosts.log");
    assert!(
        hosts.contains("server = \"https://vendor.example\"\n\n[host.\"http://strata-observer-registry:5000\"]\n  capabilities = [\"pull\", \"resolve\"]"),
        "vendor.example goes to the registry first:\n{hosts}"
    );
    assert!(
        hosts.contains("server = \"http://strata-observer-registry:5000\""),
        "the registry has no TLS:\n{hosts}"
    );
    // each report names the string of the pod, the id that the pod reports, and the row of the observer
    for (check, image, id) in [
        (
            "mirror-image-id",
            "vendor.example/product:1.0",
            "vendor.example/product@sha256:aaaa",
        ),
        (
            "mirror-image-string",
            "strata-observer-registry:5000/product:1.0",
            "strata-observer-registry:5000/product@sha256:aaaa",
        ),
    ] {
        let report = std::fs::read_to_string(stage.path(&format!("out/{check}.out"))).unwrap();
        for line in [
            format!("spec.image:   {image}"),
            format!("imageID:      {id}"),
            format!("\"ref\": \"{image}\""),
        ] {
            assert!(report.contains(&line), "{check}: {line}\n{report}");
        }
    }
    // stage 8: the receiver, the Secret, the overlay with the component, the edit and its undo, and the end
    let address = "http://alert-receiver.default.svc.cluster.local:443/cgi-bin/hook";
    for call in [
        "-n default create configmap alert-receiver --from-file=hook=hook.cgi".to_string(),
        "-n default wait --for=condition=Ready pod/alert-receiver --timeout=120s".to_string(),
        format!(
            "-n strata-observer create secret generic strata-observer-alert-channels --from-literal=platform-oncall={address} --from-literal=platform-planning={address}"
        ),
        "kustomize .".to_string(),
        "apply --server-side -f observer.yaml".to_string(),
        "-n default exec alert-receiver -- cat /data/bodies.log".to_string(),
        "-n default delete pod,service,configmap alert-receiver --ignore-not-found".to_string(),
    ] {
        assert!(kubectl.contains(&call), "{call}:\n{kubectl}");
    }
    let rendered = std::fs::read_to_string(stage.path("out/observer.yaml")).unwrap();
    assert!(
        rendered.contains("- --alerts=/alerts/alerts.json"),
        "{rendered}"
    );
    let overlay: serde_yaml::Value = serde_yaml::from_str(
        &std::fs::read_to_string(stage.path("out/kustomization.yaml")).unwrap(),
    )
    .unwrap();
    assert_eq!(overlay["components"][0], "alerts");
    assert_eq!(overlay["resources"][0], "base");
    assert_eq!(overlay["namespace"], "strata-observer");
    assert_eq!(overlay["images"][0]["newName"], "strata-observer");
    assert_eq!(overlay["images"][0]["newTag"], "dev");
    let component: serde_yaml::Value = serde_yaml::from_str(
        &std::fs::read_to_string(stage.path("out/alerts/kustomization.yaml")).unwrap(),
    )
    .unwrap();
    assert_eq!(component["kind"], "Component");
    let patch = overlay["patches"][0]["patch"].as_str().unwrap();
    for flag in ["--content-every=1m", "--alerts-allow-http"] {
        assert!(patch.contains(flag), "{flag}:\n{patch}");
    }
    assert_eq!(
        std::fs::read_to_string(stage.path("out/alerts.json")).unwrap(),
        repo_file("examples/observer-alerts/alerts.json"),
        "the overlay carries the file of the example"
    );
    assert_eq!(
        observer_log(&stage, "api.log").lines().collect::<Vec<_>>(),
        [
            "edit ad-1 edited: \"no\" edited: \"yes\"",
            "edit ad-1 edited: \"yes\" edited: \"no\""
        ],
        "the edit goes in once and comes back once"
    );
    let out =
        |check: &str| std::fs::read_to_string(stage.path(&format!("out/{check}.out"))).unwrap();
    assert!(
        out("alert-open").starts_with("strata · payments · Drift\nstrata-live-addon@1.0.0: "),
        "{}",
        out("alert-open")
    );
    assert!(out("alert-clear").contains("Drift cleared\nstrata-live-addon@1.0.0\n"));
    assert!(
        out("alert-no-value")
            .contains("the detail route holds the text of the edit for addon/strata-live-config")
    );
    assert!(
        out("alert-one-each")
            .contains("strata-live-addon@1.0.0: 1 message of the open, 1 message of the clear")
    );
    assert!(
        !out("alert-route").contains("alert-receiver"),
        "the route shows the address"
    );
    // the last records say first-seen, with no revision
    let meta = observer_log(&stage, "meta.b64");

    let o = Command::new("bash")
        .arg("-c")
        .arg(format!("echo {} | base64 -d", meta.trim()))
        .output_locked()
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text(&o.stdout)).unwrap(),
        serde_json::json!({"baseline": "first-seen", "firstSeenFrom": "c-a"})
    );
}

#[test]
fn observer_kind_sh_fails_a_check_when_the_reader_can_read_a_secret_and_still_deletes_the_cluster()
{
    let mut stage = observer_kind_stage();
    stage.env("FAKE_READER_SECRETS", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["reader-no-secret"]);
    passed(&steps, &["reader-no-exec", "reader-page", "kind-delete"]);
    assert!(observer_log(&stage, "kind.log").contains("delete cluster"));
}

#[test]
fn observer_kind_sh_fails_the_checks_of_a_pod_that_runs_as_root_with_a_token_and_a_writable_root() {
    let stage = observer_kind_stage();
    let mut pod = observer_pod();
    let spec = &mut pod["items"][0]["spec"];
    spec["securityContext"]["runAsNonRoot"] = false.into();
    spec["containers"][0]["securityContext"]["readOnlyRootFilesystem"] = false.into();
    spec["automountServiceAccountToken"] = true.into();
    spec["volumes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"name": "kube-api-access-x7k2p", "projected": {}}));
    std::fs::write(stage.path("obs/pod.json"), pod.to_string()).unwrap();
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(
        &steps,
        &["pod-non-root", "pod-read-only-root", "pod-no-token"],
    );
    passed(&steps, &["pod-ready", "pod-ready-status", "reader-page"]);
}

#[test]
fn observer_kind_sh_fails_the_refusal_when_a_pod_of_another_namespace_reaches_the_page() {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_REACHED", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["other-pod-refused"]);
}

/// The checks of observer-kind.sh that open a port-forward with `pf_start` of `lib.sh`.
const OBSERVER_KIND_FORWARDS: [&str; 3] = ["reader-forward", "component-read", "alert-route"];

#[test]
fn observer_kind_sh_waits_for_a_port_forward_that_prints_its_line_late() {
    // each port-forward prints its line half a second late. A wait of 30 looks ends before the line,
    // because the stand-in sleep returns at once
    let mut stage = observer_kind_stage();
    stage.env("FAKE_FORWARD_LATE", "0.5");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(&steps, &OBSERVER_KIND_CHECKS);
}

#[test]
fn observer_kind_sh_fails_each_port_forward_that_ends_with_no_line_and_says_why() {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_FORWARD_FAILS", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &OBSERVER_KIND_FORWARDS);
    passed(&steps, &["reader-health", "alert-edit", "kind-delete"]);
    for check in OBSERVER_KIND_FORWARDS {
        let said = std::fs::read_to_string(stage.path(&format!("out/{check}.err"))).unwrap();
        for line in [
            "the port-forward ended with no line \"Forwarding from\". Its log:",
            "error: lost connection to pod",
        ] {
            assert!(said.contains(line), "{check}: {line}\n{said}");
        }
    }
}

#[test]
fn observer_kind_sh_keeps_the_cluster_when_keep_cluster_is_1_and_stops_without_the_image() {
    let mut stage = observer_kind_stage();
    stage.env("KEEP_CLUSTER", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!observer_log(&stage, "kind.log").contains("delete"));
    assert!(steps.contains("KEEP_CLUSTER=1: the kind cluster strata-observer-test stays"));

    let mut stage = observer_kind_stage();
    stage.env("FAKE_NO_IMAGE", "1");
    let (o, _) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("no image strata-observer:dev; run just observer-image"),
        "{}",
        text(&o.stderr)
    );
    assert_eq!(observer_log(&stage, "kind.log"), "", "no cluster was made");
}

#[test]
fn observer_kind_sh_records_what_the_mirror_checks_find_and_judges_none_of_it() {
    // the row holds no digest: the check records 1 and the run still ends with 0
    let mut stage = observer_kind_stage();
    stage.env("FAKE_NO_DIGEST", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    for id in OBSERVER_KIND_SEEN {
        let line = step_line(&steps, id);
        assert!(
            line.starts_with("SEEN") && line.ends_with("expected ?, got 1"),
            "{line}"
        );
    }
    // the observer shows no row, or the pod is gone: the check records 2
    let mut stage = observer_kind_stage();
    stage.env("FAKE_NO_ROW", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(step_line(&steps, "mirror-image-id").ends_with("got 2"));
    let said = std::fs::read_to_string(stage.path("out/mirror-image-id.out")).unwrap();
    assert!(
        said.contains("the observer shows no row for vendor.example/product:1.0"),
        "{said}"
    );
}

#[test]
fn observer_kind_sh_fails_the_read_when_the_observer_says_not_read_and_still_cleans_up() {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_PODS_UNREAD", "1");
    stage.env("CYCLE_WAIT", "2");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["component-read"]);
    passed(&steps, &["component-apply", "mirror-clean", "kind-delete"]);
}

#[test]
fn observer_kind_sh_fails_the_nodes_check_for_a_containerd_without_certs_d_and_still_removes_all() {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_NO_CERTS_D", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["mirror-nodes"]);
    passed(&steps, &["mirror-registry", "mirror-clean", "kind-delete"]);
    let said = std::fs::read_to_string(stage.path("out/mirror-nodes.out")).unwrap();
    assert!(
        said.contains("strata-observer-test-control-plane: containerd reads no folder certs.d"),
        "{said}"
    );
    assert!(
        !observer_log(&stage, "hosts.log").contains("hosts.toml"),
        "no file is written to such a node"
    );
}

#[test]
fn observer_kind_sh_removes_the_registry_and_the_cluster_when_the_script_ends_in_stage_7() {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_DIE_AT_NODES", "1");
    let (o, steps) = run_kind(&stage);
    assert_ne!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(&steps, &["mirror-registry"]);
    assert!(
        !steps.contains("mirror-clean"),
        "the script ended first:\n{steps}"
    );
    let docker = observer_log(&stage, "docker.log");
    assert_eq!(
        docker.lines().last(),
        Some("rm -f strata-observer-registry"),
        "the registry goes:\n{docker}"
    );
    assert!(
        observer_log(&stage, "kind.log").contains("delete cluster"),
        "the cluster goes"
    );
}

/// The edits that the stand-in `api.sh` of observer-kind.sh got, one line each.
fn kind_edits(stage: &Stage) -> Vec<String> {
    observer_log(stage, "api.log")
        .lines()
        .filter(|l| l.starts_with("edit "))
        .map(String::from)
        .collect()
}

const KIND_EDIT: &str = "edit ad-1 edited: \"no\" edited: \"yes\"";
const KIND_UNDO: &str = "edit ad-1 edited: \"yes\" edited: \"no\"";

#[test]
fn observer_kind_sh_fails_alert_no_value_when_a_message_holds_the_text_of_the_edit_and_puts_the_edit_back()
 {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_VALUE_LEAKS", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["alert-no-value"]);
    passed(
        &steps,
        &["alert-open", "alert-clear", "alert-clean", "kind-delete"],
    );
    let said = std::fs::read_to_string(stage.path("out/alert-no-value.out")).unwrap();
    assert!(said.contains("a message holds: edited: \"yes\""), "{said}");
    assert_eq!(kind_edits(&stage), [KIND_EDIT, KIND_UNDO]);
}

#[test]
fn observer_kind_sh_fails_alert_no_value_when_the_detail_route_holds_no_text_because_the_search_proves_nothing()
 {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_NO_DIFF_TEXT", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["alert-no-value"]);
    let said = std::fs::read_to_string(stage.path("out/alert-no-value.out")).unwrap();
    assert!(said.contains("so the search proves nothing"), "{said}");
}

#[test]
fn observer_kind_sh_fails_alert_open_and_alert_one_each_for_two_messages_of_one_finding() {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_TWO_OPENS", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["alert-open", "alert-one-each"]);
    passed(&steps, &["alert-clear"]);
}

#[test]
fn observer_kind_sh_fails_alert_open_and_alert_one_each_when_the_receiver_gets_no_message() {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_NO_OPEN", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["alert-open", "alert-one-each"]);
    assert_eq!(kind_edits(&stage), [KIND_EDIT, KIND_UNDO]);
}

#[test]
fn observer_kind_sh_fails_alert_clear_when_the_receiver_gets_no_message_of_the_clear() {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_NO_CLEAR", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["alert-clear", "alert-one-each"]);
    passed(&steps, &["alert-open", "alert-no-value", "alert-undo"]);
}

#[test]
fn observer_kind_sh_fails_alert_apply_for_a_render_without_the_flag_and_alert_route_for_a_page_that_is_not_set()
 {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_NO_ALERTS_FLAG", "1");
    stage.env("FAKE_ALERTS_UNSET", "1");
    let (o, steps) = run_kind(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["alert-apply", "alert-route"]);
}

#[test]
fn observer_kind_sh_puts_the_edit_back_when_the_script_ends_with_the_edit_open() {
    let mut stage = observer_kind_stage();
    stage.env("FAKE_DIE_AFTER_EDIT", "1");
    let (o, steps) = run_kind(&stage);
    assert_ne!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(
        !steps.contains("alert-open"),
        "the script ended first:\n{steps}"
    );
    assert_eq!(
        kind_edits(&stage),
        [KIND_EDIT, KIND_UNDO],
        "the edit goes back"
    );
    assert!(
        observer_log(&stage, "kind.log").contains("delete cluster"),
        "the cluster goes"
    );
}

#[test]
fn observer_kind_sh_runs_from_stage_8_and_names_the_nine_stages() {
    let script = repo_file("examples/live/observer-kind.sh");
    for stage in 1..=9 {
        assert!(
            script.contains(&format!("\n#   {stage}  "))
                && script.contains(&format!("if stage {stage} \"")),
            "stage {stage}"
        );
    }
    assert!(script.contains("case \"$from\" in 1|2|3|4|5|6|7|8|9) ;;"));
}

// ---- observer-images.sh ------------------------------------------------------------------------------

/// The `api.sh` of the tree of observer-images.sh. It logs each call to `$FAKE_OBS/api.log`. The
/// values of the add-on pack are in `$FAKE_OBS/values.txt`. With `FAKE_DIE_AFTER_EDIT`, the first
/// edit that sets values ends the script with SIGTERM.
const FAKE_API_IMAGES: &str = r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/api.log"
case "$1" in
  get-kubeconfig) echo "apiVersion: v1 # fake-kubeconfig" ;;
  set-values)
    printf '%s' "$4" > "$obs/values.txt"
    echo "set the values of $3 in $2 in place"
    [ -z "${FAKE_DIE_AFTER_EDIT-}" ] || [ -z "$4" ] || kill -TERM "$PPID" ;;
esac
exit 0
"##;

/// The `strata` of observer-images.sh. A record of the add-on profile lists the images of
/// `values.txt` in its pack. Each other call goes to the answers that the stage gave.
const FAKE_STRATA_IMAGES: &str = r##"#!/usr/bin/env bash
out=""; prev=""
for a in "$@"; do [ "$prev" = -o ] && out=$a; prev=$a; done
case "$*" in
  "snapshot ad-1 -o "*)
    echo "$*" >> "$FAKE_STRATA/calls"
    images=$(sed -n 's/^ *- image: //p' "$FAKE_OBS/values.txt" 2> /dev/null | jq -R . | jq -cs .)
    jq -n --argjson i "$images" '{schema: "strata-snapshot/1",
      source: {uid: "ad-1", name: "strata-live-addon", version: "1.0.0", type: "add-on"},
      packs: [{key: "addon/strata-live-config", layer: "addon", name: "strata-live-config", images: $i}]}' > "$out" ;;
  *) exec "$(dirname "$0")/fake-strata-rules" "$@" ;;
esac
"##;

/// The `crane` of observer-images.sh. A registry is a folder `$FAKE_OBS/registry`, with a digest for
/// each name. The digest of a copy is the sha256 of the name of its source, so two sources give two
/// digests. With `FAKE_TAG_STAYS`, a copy to a name that holds an image changes nothing.
const FAKE_CRANE_IMAGES: &str = r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/crane.log"
file="$obs/registry/$(printf %s "${3:-$2}" | tr '/:' '__')"
case "$1" in
  copy)
    mkdir -p "$obs/registry"
    echo "copy $2 $3" >> "$obs/events.log"
    [ -z "${FAKE_TAG_STAYS-}" ] || [ ! -f "$file" ] || exit 0
    echo "sha256:$(printf %s "$2" | sha256sum | cut -d' ' -f1)" > "$file" ;;
  digest)
    [ -f "$file" ] || { echo "MANIFEST_UNKNOWN: manifest unknown" >&2; exit 1; }
    cat "$file" ;;
esac
"##;

/// The pod of the observer, as the cluster gives it after an apply of the overlay in the working
/// folder. It is `fake-observer-pod` on the `PATH` of observer.sh and of observer-images.sh. It prints
/// `$FAKE_OBS/pod.json` with the image of the overlay and an image id. `FAKE_POD_IMAGE` gives the pod
/// another image. The pod names a pull Secret when the overlay names one, or when `FAKE_PULL_SECRET`
/// names one.
const FAKE_OBSERVER_POD: &str = r##"#!/usr/bin/env bash
name=$(sed -n 's/^    newName: //p' kustomization.yaml 2> /dev/null)
pin=$(sed -n 's/^    newTag: /:/p; s/^    digest: /@/p' kustomization.yaml 2> /dev/null)
secret=${FAKE_PULL_SECRET-}
[ -n "$secret" ] || ! grep -qs imagePullSecrets kustomization.yaml || secret=ghcr-pull
jq --arg n "$name" --arg i "${FAKE_POD_IMAGE:-$name$pin}" --arg s "$secret" '.items[0].spec.containers[0].image = $i
  | .items[0].status.containerStatuses[0].imageID = ($n + "@sha256:0a1b2c3d")
  | if $s != "" then .items[0].spec.imagePullSecrets = [{name: $s}] else . end' "$FAKE_OBS/pod.json"
"##;

/// The `kubectl` of observer-images.sh. It logs each call to `$FAKE_OBS/kubectl.log`. The state of the
/// cluster is in files of `$FAKE_OBS`. A pod made with `apply -f -` gets a file in `pods/`. Its image
/// id is the digest that the registry holds at that time, as a pull with Always gives. The pod
/// `absent` waits for an image it cannot pull, and the pod `crash` has restarted.
///
/// The role of the observer gets and lists pods. `FAKE_ROLE_WIDE` adds a verb to the role.
/// `FAKE_NEVER_HAS_ID` gives the pod that cannot pull an image id. `FAKE_POLICY_STAYS` keeps
/// `IfNotPresent`. A port-forward runs [`FAKE_PORT_FORWARD`], and a read of the pod of the observer
/// runs [`FAKE_OBSERVER_POD`].
const FAKE_KUBECTL_IMAGES: &str = r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/kubectl.log"
notfound() { echo "Error from server (NotFound): $1 \"$2\" not found"; exit 1; }
if [ "$1 $2" = "auth can-i" ]; then
  verb=$3; resource=$4
  if [ "$resource" = pods ] && { [ "$verb" = get ] || [ "$verb" = list ] || [ -n "${FAKE_ROLE_WIDE-}" ]; }; then
    echo yes; exit 0
  fi
  echo no; exit 1
fi
case "$*" in
  "kustomize .")
    [ -f kustomization.yaml ] && [ -d base ] && [ -d pods ] && grep -q '^components:' kustomization.yaml \
      || { echo "no overlay here" >&2; exit 1; }
    for f in namespace serviceaccount networkpolicy deployment; do cat "base/$f.yaml"; echo "---"; done
    for f in clusterrole clusterrolebinding; do cat "pods/$f.yaml"; echo "---"; done
    cat pods/kustomization.yaml ;;
  *"apply -f "*"namespace.yaml"*) touch "$obs/ns.strata-observer" ;;
  *"create namespace strata-live-images"*) touch "$obs/ns.strata-live-images" ;;
  *"create configmap strata-observer"*) touch "$obs/config" ;;
  *"create secret generic strata-observer-key"*) cat > "$obs/key.seen" ;;
  *"apply --server-side -f -"*)
    cat > "$obs/records.yaml"
    cp "$obs/values.txt" "$obs/records.values" 2> /dev/null || : > "$obs/records.values"
    touch "$obs/records.applied" ;;
  *"apply -f observer.yaml"*)
    [ -f observer.yaml ] || exit 1
    touch "$obs/observer.applied" "$obs/role.exists" "$obs/ns.strata-observer" ;;
  *"apply -f -"*)
    body=$(cat)
    name=$(sed -n 's/^  name: //p' <<<"$body" | head -n 1)
    image=$(sed -n 's/^      image: //p' <<<"$body")
    asked=$(sed -n 's/^      imagePullPolicy: //p' <<<"$body")
    digest=$(cat "$obs/registry/$(printf %s "$image" | tr '/:' '__')" 2> /dev/null)
    [ -n "$digest" ] || digest="sha256:$(printf %s "$image" | sha256sum | cut -d' ' -f1)"
    id="${image%:*}@$digest"; restarts=0; waiting=""
    if [ "$name" = absent ]; then
      id=""; waiting=ImagePullBackOff
      [ -z "${FAKE_NEVER_HAS_ID-}" ] || id="${image%:*}@sha256:ffff"
    fi
    [ "$name" != crash ] || restarts=3
    policy=Always; [ -z "${FAKE_POLICY_STAYS-}" ] || policy=$asked
    mkdir -p "$obs/pods"
    echo "pod $name $digest" >> "$obs/events.log"
    jq -n --arg n "$name" --arg i "$image" --arg id "$id" --arg p "$policy" --argjson r "$restarts" --arg w "$waiting" \
      '{name: $n, namespace: "strata-live-images", image: $i, imageID: $id, policy: $p, restarts: $r, waiting: $w}' \
      > "$obs/pods/$name.json" ;;
  *"get pod -l app.kubernetes.io/name=strata-observer -o json"*) exec fake-observer-pod ;;
  *"get pod "*" -o json"*)
    name=$(sed -E 's/.* get pod ([a-z0-9-]+) .*/\1/' <<<"$*")
    [ -f "$obs/pods/$name.json" ] || notfound pods "$name"
    jq '{spec: {containers: [{name: "c", image: .image, imagePullPolicy: .policy}]},
         status: {containerStatuses: [{name: "c", image: .image, imageID: .imageID, restartCount: .restarts,
           state: (if .waiting != "" then {waiting: {reason: .waiting}} else {running: {}} end)}]}}' "$obs/pods/$name.json" ;;
  *"get pods --all-namespaces -o json"*)
    { cat "$obs/agents.json"; cat "$obs"/pods/*.json 2> /dev/null; } \
      | jq -s '(.[0] + .[1:]) | {items: map({metadata: {name, namespace}, spec: {containers: [{name: "c", image}]}})}' ;;
  *"delete pod "*)
    echo "delete $(sed -E 's/.*delete pod ([a-z0-9-]+).*/\1/' <<<"$*")" >> "$obs/events.log"
    rm -f "$obs/pods/$(sed -E 's/.*delete pod ([a-z0-9-]+).*/\1/' <<<"$*").json" ;;
  *"delete namespace strata-live-images"*) rm -rf "$obs/ns.strata-live-images" "$obs/pods" ;;
  *"delete -f observer.yaml"*|*"delete namespace strata-observer"*)
    rm -f "$obs/observer.applied" "$obs/role.exists" "$obs/ns.strata-observer" ;;
  *"delete clusterrole"*) rm -f "$obs/role.exists" ;;
  *"get namespace "*)
    n=${*##*get namespace }; n=${n%% *}
    [ -f "$obs/ns.$n" ] || notfound namespaces "$n"
    echo "$n Active" ;;
  *"get clusterrole"*) [ -f "$obs/role.exists" ] || notfound clusterroles strata-observer-pods; echo found ;;
  *port-forward*) exec fake-port-forward ;;
esac
exit 0
"##;

/// The `curl` of observer-images.sh: the observer, from the pods of `$FAKE_OBS`. It answers as the
/// observer does, once the observer is applied. The first digest of an image is the first one that a
/// call saw. A row is split with two digests, moved with one digest that is not the first, steady with
/// the first, and not checked with none. An image matches when the records listed it. `FAKE_NOT_READ`
/// says that the observer did not read the pods, and `FAKE_NONE_FINDING` makes a finding name an image
/// of an agent.
const FAKE_CURL_IMAGES: &str = r##"#!/usr/bin/env bash
obs=$FAKE_OBS
url=${*: -1}
case "$url" in http://127.0.0.1:*) ;; *) echo "curl: no network" >&2; exit 7 ;; esac
[ -f "$obs/observer.applied" ] || exit 7
path=/${url#http://127.0.0.1:*/}
containers=$({ cat "$obs/agents.json"; cat "$obs"/pods/*.json 2> /dev/null; } | jq -s '.[0] + .[1:]')
values=$(sed -n 's/^ *- image: //p' "$obs/records.values" 2> /dev/null | jq -R . | jq -cs .)
first=$(jq -c --argjson c "$containers" 'reduce ($c | group_by(.image)[]) as $g (.;
  $g[0].image as $ref
  | if has($ref) then . else
      ([$g[].imageID | select(contains("@sha256:")) | split("@")[1]] | sort | first) as $d
      | if $d then . + {($ref): $d} else . end
    end)' "$obs/first.json" 2> /dev/null || echo '{}')
[ -n "$first" ] || first='{}'
echo "$first" > "$obs/first.json"
rows=$(jq -c --argjson f "$first" --argjson v "$values" '
  group_by(.image) | map(
    .[0].image as $ref
    | (map(.imageID) | group_by(.) | map({id: .[0], n: length})) as $ids
    | ([$ids[] | select(.id | contains("@sha256:")) | {digest: (.id | split("@")[1]), pods: .n}]) as $real
    | ($f[$ref] // null) as $want
    | ((($v | index($ref)) != null) | if . then "exact" else "none" end) as $match
    | {ref: $ref,
       status: (if ($real | length) >= 2 then "split"
                elif ($real | length) == 1 and $real[0].digest != $want then "moved"
                elif ($real | length) == 1 then "steady" else "not-checked" end),
       match: $match, byDigest: ($ref | contains("@sha256")),
       packs: (if $match == "exact" then [{profile: "strata-live-addon@1.0.0", key: "addon/strata-live-config"}] else [] end),
       digests: ([$real[] | {digest, pods, status: (if .digest == $want then "first-digest" else "another-digest" end)}]
                 + [$ids[] | select(.id == "") | {status: "not-started", pods: .n}])})' <<<"$containers")
case "$path" in
  /v1/images)
    if [ -n "${FAKE_NOT_READ-}" ]; then
      echo '{"schema":"strata-observed/1","pods":"not-read","readAt":null,"error":{"kind":"kube-api","status":403},"counts":{"images":0,"matched":0,"changed":0},"images":[]}'
    else
      jq -c '{schema: "strata-observed/1", pods: "read", readAt: "2026-11-04T10:00:00Z",
        counts: {images: length, matched: ([.[] | select(.match != "none")] | length), changed: 0}, images: .}' <<<"$rows"
    fi ;;
  /v1/images/*)
    enc=${path#/v1/images/}
    ref=$(printf '%b' "${enc//%/\\x}")
    row=$(jq -c --arg r "$ref" '.[] | select(.ref == $r)' <<<"$rows")
    [ -n "$row" ] || exit 22
    jq -c '{schema: "strata-observed/1", pods: "read", image: .}' <<<"$row" ;;
  /v1/findings)
    jq -c --arg none "${FAKE_NONE_FINDING:+registry.k8s.io/coredns/coredns:v1.11.3}" '{findings: ([.[] | select((.status == "moved" or .status == "split") and .match == "exact" and (.byDigest | not))]
      | group_by(.status)
      | map({kind: ("image-" + .[0].status), profile: "strata-live-addon@1.0.0", packs: ["addon/strata-live-config"], images: map(.ref)})
      | . + (if $none != "" then [{kind: "image-moved", profile: "strata-live-addon@1.0.0", packs: [], images: [$none]}] else [] end))}' <<<"$rows" ;;
  *) exit 22 ;;
esac
"##;

/// The agents of Palette in the namespace of a cluster, and one pod of the system. The observer reads
/// them with the pods of the run.
const AGENT_PODS: &str = r#"[
  {"name":"crony-0","namespace":"cluster-0123456789abcdef01234567","image":"gcr.io/spectro-images-public/release/crony:4.1.0","imageID":"gcr.io/spectro-images-public/release/crony@sha256:1111111111111111111111111111111111111111111111111111111111111111"},
  {"name":"capi-0","namespace":"capi-system","image":"registry.k8s.io/cluster-api/cluster-api-controller:v1.9.0","imageID":"registry.k8s.io/cluster-api/cluster-api-controller@sha256:2222222222222222222222222222222222222222222222222222222222222222"},
  {"name":"coredns-0","namespace":"kube-system","image":"registry.k8s.io/coredns/coredns:v1.11.3","imageID":"registry.k8s.io/coredns/coredns@sha256:3333333333333333333333333333333333333333333333333333333333333333"}
]"#;

/// A stage for observer-images.sh. The script runs in a tree of its own, so that its `api.sh`,
/// `tf.sh`, and `baseline.sh` are stand-ins. Every command outside the repository is a stand-in too.
/// Cluster A is `c-a`. It runs the release profile `r-1` and the add-on profile `ad-1`.
fn images_stage() -> Stage {
    let mut stage = Stage::new(baseline_outputs());
    let tree = stage.path("tree");
    let mut files = vec![
        "examples/live/observer-images.sh".to_string(),
        "examples/live/lib.sh".to_string(),
        "examples/live/common.sh".to_string(),
        "scripts/ci/observer-records.sh".to_string(),
        "Cargo.toml".to_string(),
    ];
    for file in [
        "kustomization",
        "namespace",
        "serviceaccount",
        "networkpolicy",
        "deployment",
        "reader-role",
        "pods/kustomization",
        "pods/clusterrole",
        "pods/clusterrolebinding",
    ] {
        files.push(format!("deploy/observer/{file}.yaml"));
    }
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    copy_scripts(&tree, &files);
    let live = tree.join("examples/live");
    executable(&live.join("api.sh"), FAKE_API_IMAGES);
    lab_stand_ins(&live);

    let obs = stage.path("obs");
    std::fs::create_dir_all(&obs).unwrap();
    std::fs::write(obs.join("agents.json"), AGENT_PODS).unwrap();
    std::fs::write(
        obs.join("pod.json"),
        serde_json::to_string(&observer_pod()).unwrap(),
    )
    .unwrap();
    let bin = stage.path("obs-bin");
    std::fs::create_dir_all(&bin).unwrap();
    for (name, body) in [
        ("kubectl", FAKE_KUBECTL_IMAGES),
        ("fake-observer-pod", FAKE_OBSERVER_POD),
        ("curl", FAKE_CURL_IMAGES),
        ("crane", FAKE_CRANE_IMAGES),
        // the script never calls docker: the log of this stand-in stays empty
        (
            "docker",
            "#!/usr/bin/env bash\necho \"$*\" >> \"$FAKE_OBS/docker.log\"\nexit 1\n",
        ),
        (
            "git",
            "#!/usr/bin/env bash\necho 0123456789abcdef0123456789abcdef01234567\n",
        ),
    ] {
        executable(&bin.join(name), body);
    }
    stage.wrap_strata(FAKE_STRATA_IMAGES);
    stage.strata(
        "snapshot r-1 -o *",
        0,
        &observer_profile_record("r-1", "strata-live-profile", "cluster"),
    );
    stage.bin_first(&bin);
    stage.env("PALETTE_API_KEY", OBSERVER_KEY);
    stage.env("FAKE_OBS", obs.to_str().unwrap());
    stage.env("CYCLE_TRIES", "3");
    stage
}

/// Run observer-images.sh of the tree of `stage`.
fn run_images(stage: &Stage) -> (Output, String) {
    stage.run_in_tree("observer-images.sh", &[])
}

/// Each check of observer-images.sh, in the order that it runs on a good run.
const IMAGES_CHECKS: [&str; 21] = [
    "tag-first",
    "values-edit",
    "namespaces",
    "settings",
    "records",
    "observer-apply",
    "observer-ready",
    "no-pull-secret",
    "pods-role",
    "pods-read",
    "image-first",
    "image-split",
    "image-moved",
    "image-never-started",
    "image-crash-loop",
    "image-agents-no-finding",
    "pull-policy",
    "undo-values",
    "undo-namespaces",
    "undo-role",
    "undo-baseline",
];

/// The sha256 of `text` in hex: the digest that the stand-in `crane` gives a copy of the image `text`.
fn sha256_of(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The suffix of the names of the images of a run.
fn images_suffix(stage: &Stage) -> String {
    std::fs::read_to_string(stage.path("out/ids.env"))
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("suffix=").map(str::to_string))
        .expect("ids.env holds the suffix")
}

#[test]
fn observer_images_sh_runs_the_stages_in_order_and_each_check_passes() {
    let stage = images_stage();
    let (o, steps) = run_images(&stage);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{steps}{}{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    assert!(!steps.contains("FAIL"), "{steps}");
    assert_eq!(check_ids(&steps), IMAGES_CHECKS, "{steps}");
    let line = step_line(&steps, "pull-policy");
    assert!(
        line.starts_with("SEEN") && line.ends_with("expected ?, got 0"),
        "{line}"
    );
}

/// The tag holds the first image when the first pod starts. It moves to the second image, and a new
/// pod pulls it. Then the first pod is replaced, and the new pod pulls the second image too. The
/// digests are those of the registry, and the page of the observer shows them.
#[test]
fn observer_images_sh_moves_the_tag_between_the_pods_and_shows_the_digests_of_the_registry() {
    let stage = images_stage();
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let suffix = images_suffix(&stage);
    let moving = format!("ttl.sh/strata-live-{suffix}:2h");
    let (d1, d2) = (
        format!("sha256:{}", sha256_of("registry.k8s.io/pause:3.9")),
        format!("sha256:{}", sha256_of("registry.k8s.io/pause:3.10")),
    );
    assert_ne!(d1, d2);
    let events = observer_log(&stage, "events.log");
    let moves: Vec<&str> = events
        .lines()
        .filter(|l| {
            l.starts_with("copy registry.k8s.io/pause:3")
                || l.starts_with("pod p1 ")
                || l.starts_with("pod p2 ")
                || *l == "delete p1"
        })
        .collect();
    assert_eq!(
        moves,
        [
            format!("copy registry.k8s.io/pause:3.9 {moving}"),
            format!("pod p1 {d1}"),
            format!("copy registry.k8s.io/pause:3.10 {moving}"),
            format!("pod p2 {d2}"),
            "delete p1".to_string(),
            format!("pod p1 {d2}"),
        ],
        "the tag moves between the pods"
    );

    let said =
        |check: &str| std::fs::read_to_string(stage.path(&format!("out/{check}.out"))).unwrap();
    let first = said("image-first");
    assert!(
        first.contains(&d1) && first.contains("first-digest") && first.contains("\"steady\""),
        "{first}"
    );
    let split = said("image-split");
    assert!(
        split.contains(&d1) && split.contains(&d2) && split.contains("\"split\""),
        "{split}"
    );
    assert!(
        split.contains("another-digest") && split.contains("first-digest"),
        "{split}"
    );
    let moved = said("image-moved");
    assert!(
        moved.contains(&d2) && moved.contains("\"moved\"") && !moved.contains(&d1),
        "{moved}"
    );
    let never = said("image-never-started");
    assert!(
        never.contains("not-started") && never.contains("not-checked"),
        "{never}"
    );
    let crash = said("image-crash-loop");
    assert!(
        crash.contains("\"restartCount\":3") && crash.contains("\"steady\""),
        "{crash}"
    );
    let agents = said("image-agents-no-finding");
    assert!(
        agents.contains("3 images match no pack, and no finding names one"),
        "{agents}"
    );
    assert!(
        said("pull-policy").contains("asked IfNotPresent, the cluster set Always"),
        "{}",
        said("pull-policy")
    );
}

#[test]
fn observer_images_sh_lists_the_three_images_in_the_values_of_the_add_on_and_puts_them_back() {
    let stage = images_stage();
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let suffix = images_suffix(&stage);
    let api = observer_log(&stage, "api.log");
    let edits: Vec<&str> = api.split("set-values ").skip(1).collect();
    assert_eq!(edits.len(), 2, "one edit and one undo:\n{api}");
    for image in [
        format!("ttl.sh/strata-live-{suffix}:2h"),
        format!("ttl.sh/strata-live-{suffix}-absent:2h"),
        format!("ttl.sh/strata-live-{suffix}-crash:2h"),
    ] {
        assert!(
            edits[0].contains(&format!("- image: {image}")),
            "{image}:\n{}",
            edits[0]
        );
    }
    assert!(
        edits[0].starts_with("ad-1 strata-live-config pack:"),
        "{}",
        edits[0]
    );
    assert_eq!(
        edits[1].lines().next().map(str::trim_end),
        Some("ad-1 strata-live-config"),
        "the undo gives no values"
    );
    assert_eq!(
        observer_log(&stage, "values.txt"),
        "",
        "the values are back"
    );
    // the record that the observer got lists the tag, and the records apply with --server-side
    assert!(
        observer_log(&stage, "records.values")
            .contains(&format!("- image: ttl.sh/strata-live-{suffix}:2h")),
        "the add-on record lists the tag"
    );
    let kubectl = observer_log(&stage, "kubectl.log");
    assert!(
        kubectl.lines().any(|l| l == "apply --server-side -f -"),
        "{kubectl}"
    );
}

#[test]
fn observer_images_sh_installs_the_observer_with_the_component_and_no_pull_secret() {
    let mut stage = images_stage();
    stage.env(
        "OBSERVER_IMAGE",
        "ghcr.io/como-technologies/strata-observer:test-abc1234",
    );
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(&steps, &["no-pull-secret"]);
    let overlay = std::fs::read_to_string(stage.path("out/kustomization.yaml")).unwrap();
    for line in [
        "components:\n  - pods\n",
        "newName: ghcr.io/como-technologies/strata-observer\n",
        "newTag: test-abc1234\n",
        "value: --content-every=1m",
    ] {
        assert!(overlay.contains(line), "{line:?}:\n{overlay}");
    }
    assert!(
        !overlay.contains("ttl.sh"),
        "the observer does not come from ttl.sh:\n{overlay}"
    );
    assert!(!overlay.contains("imagePullSecrets"), "{overlay}");
    // the folders of the overlay are copies of the base and of the component
    for file in [
        "base/deployment.yaml",
        "pods/kustomization.yaml",
        "pods/clusterrole.yaml",
        "pods/clusterrolebinding.yaml",
    ] {
        assert_eq!(
            std::fs::read_to_string(stage.path(&format!("out/{file}"))).unwrap(),
            repo_file(&format!("deploy/observer/{}", file.replace("base/", ""))),
            "{file}"
        );
    }
    // the namespace of the observer comes from its file, and the one Secret holds the key
    let kubectl = observer_log(&stage, "kubectl.log");
    assert!(
        kubectl
            .lines()
            .any(|l| l.starts_with("apply -f ") && l.ends_with("/deploy/observer/namespace.yaml")),
        "{kubectl}"
    );
    let creates: Vec<&str> = kubectl
        .lines()
        .filter(|l| l.contains("create secret"))
        .collect();
    assert_eq!(creates.len(), 1, "{creates:?}");
    assert!(
        creates[0].contains("create secret generic strata-observer-key"),
        "{creates:?}"
    );
    // the key reaches the Secret through standard input, and no other file or call shows it
    assert_eq!(observer_log(&stage, "key.seen"), OBSERVER_KEY);
    let mut shown = Vec::new();
    for dir in ["out", "obs"] {
        for (file, content) in files_under(&stage.path(dir)) {
            if file != "key.seen" && content.contains(OBSERVER_KEY) {
                shown.push(format!("{dir}/{file}"));
            }
        }
    }
    assert!(shown.is_empty(), "a secret is in {shown:?}");
    // the kubeconfig is a credential: no file of it stays
    assert_eq!(
        std::fs::read_dir(stage.path("tmp")).unwrap().count(),
        0,
        "a temporary file stays"
    );
}

/// The nodes pull the image of the observer from its public package. The script never tags it, never
/// pushes it, and never copies it, so the pod runs the image that CI built. docker is not called, and
/// `crane` copies public images to `ttl.sh` only.
#[test]
fn observer_images_sh_puts_the_image_of_the_observer_on_no_registry() {
    let mut stage = images_stage();
    stage.env(
        "OBSERVER_IMAGE",
        "ghcr.io/como-technologies/strata-observer:test-abc1234",
    );
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert_eq!(observer_log(&stage, "docker.log"), "", "docker runs");
    let suffix = images_suffix(&stage);
    let crane = observer_log(&stage, "crane.log");
    let copies: Vec<&str> = crane.lines().filter(|l| l.starts_with("copy ")).collect();
    assert_eq!(
        copies,
        [
            format!("copy registry.k8s.io/pause:3.9 ttl.sh/strata-live-{suffix}:2h"),
            format!("copy docker.io/library/busybox:1.37 ttl.sh/strata-live-{suffix}-crash:2h"),
            format!("copy registry.k8s.io/pause:3.10 ttl.sh/strata-live-{suffix}:2h"),
        ],
        "only public images go to ttl.sh"
    );
    for call in crane.lines() {
        assert!(
            !call.contains("strata-observer"),
            "crane touches the observer: {call}"
        );
    }
    // the code of the script has no command that tags, pushes, or copies an image of its own
    let script = repo_file("examples/live/observer-images.sh");
    let code: Vec<&str> = script
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    for line in &code {
        assert!(!line.contains("docker "), "docker in the code: {line}");
        for verb in ["push", "append", "mutate", "pull", "export"] {
            assert!(
                !line.contains(&format!("crane {verb}")),
                "crane {verb} in the code: {line}"
            );
        }
        if line.contains("crane copy") {
            assert!(
                line.contains("crane copy \"$source_"),
                "crane copies a source that is not a public image: {line}"
            );
        }
    }
}

/// A pod of the observer that names a pull Secret fails `no-pull-secret`, and so does a pod that runs
/// another image. The run continues, and the undo runs at its end.
#[test]
fn observer_images_sh_fails_no_pull_secret_on_a_pull_secret_or_another_image() {
    for (variable, value, shown) in [
        ("FAKE_PULL_SECRET", "ghcr-pull", "\"name\": \"ghcr-pull\""),
        (
            "FAKE_POD_IMAGE",
            "ghcr.io/como-technologies/strata-observer:v0.1.0",
            "strata-observer:v0.1.0",
        ),
    ] {
        let mut stage = images_stage();
        stage.env(variable, value);
        let (o, steps) = run_images(&stage);
        assert_eq!(o.status.code(), Some(1), "{variable}:\n{steps}");
        failed(&steps, &["no-pull-secret"]);
        passed(&steps, &["observer-ready", "pods-read", "undo-baseline"]);
        let said = std::fs::read_to_string(stage.path("out/no-pull-secret.out")).unwrap();
        assert!(said.contains(shown), "{variable}: {said}");
    }
}

/// The page names the images that match no pack. A cluster with no such image fails the check, and
/// so does a finding that names one.
#[test]
fn observer_images_sh_takes_the_images_of_the_agents_from_the_answer_of_the_page() {
    let stage = images_stage();
    std::fs::write(stage.path("obs/agents.json"), "[]").unwrap();
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["image-agents-no-finding"]);
    let said = std::fs::read_to_string(stage.path("out/image-agents-no-finding.out")).unwrap();
    assert!(said.contains("no image matches no pack"), "{said}");

    // the check reads the page: it names no namespace, and the script keeps no list of them
    let script = repo_file("examples/live/observer-images.sh");
    assert!(
        !script.contains("AGENT_NAMESPACES") && !script.contains("agent_namespaces"),
        "the script keeps a list of namespaces"
    );
    let stage = images_stage();
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let list = std::fs::read_to_string(stage.path("out/agent-images.txt")).unwrap();
    assert_eq!(
        list.lines().collect::<Vec<_>>(),
        [
            "gcr.io/spectro-images-public/release/crony:4.1.0",
            "registry.k8s.io/cluster-api/cluster-api-controller:v1.9.0",
            "registry.k8s.io/coredns/coredns:v1.11.3",
        ]
    );
}

#[test]
fn observer_images_sh_removes_what_it_made_and_checks_that_it_is_gone() {
    let stage = images_stage();
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let kubectl = observer_log(&stage, "kubectl.log");
    for call in [
        "delete namespace strata-live-images --ignore-not-found",
        "delete -f observer.yaml --ignore-not-found",
        "delete namespace strata-observer --ignore-not-found",
        "delete clusterrolebinding strata-observer-pods --ignore-not-found",
        "delete clusterrole strata-observer-pods --ignore-not-found",
    ] {
        assert!(kubectl.contains(call), "{call}:\n{kubectl}");
    }
    for state in [
        "ns.strata-observer",
        "ns.strata-live-images",
        "role.exists",
        "pods",
    ] {
        assert!(!stage.path("obs").join(state).exists(), "{state} stays");
    }
}

#[test]
fn observer_images_sh_undoes_the_run_when_the_script_ends_in_stage_1() {
    let mut stage = images_stage();
    stage.env("FAKE_DIE_AFTER_EDIT", "1");
    let (o, steps) = run_images(&stage);
    assert_ne!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    passed(&steps, &["tag-first"]);
    assert!(
        !steps.contains("namespaces"),
        "the script ended first:\n{steps}"
    );
    assert_eq!(
        observer_log(&stage, "values.txt"),
        "",
        "the values are back"
    );
    let kubectl = observer_log(&stage, "kubectl.log");
    assert!(
        kubectl.contains("delete namespace strata-live-images --ignore-not-found")
            && kubectl.contains("delete clusterrole strata-observer-pods --ignore-not-found"),
        "{kubectl}"
    );
}

#[test]
fn observer_images_sh_keeps_the_run_with_keep_1_and_refuses_an_image_with_no_tag() {
    let mut stage = images_stage();
    stage.env("KEEP", "1");
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(
        steps.contains("KEEP=1: the observer, the pods, and the edit stay"),
        "{steps}"
    );
    assert!(!steps.contains("undo-values"), "{steps}");
    assert!(stage.path("obs/observer.applied").exists());
    assert_ne!(observer_log(&stage, "values.txt"), "", "the edit stays");

    let mut stage = images_stage();
    stage.env(
        "OBSERVER_IMAGE",
        "ghcr.io/como-technologies/strata-observer",
    );
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("OBSERVER_IMAGE needs a tag or a digest"),
        "{}",
        text(&o.stderr)
    );
    assert!(steps.is_empty(), "no stage ran: {steps}");
    assert_eq!(
        observer_log(&stage, "kubectl.log"),
        "",
        "nothing changed in the cluster"
    );
}

/// Each fault below makes one check fail, and the run still removes what it made.
#[test]
fn observer_images_sh_fails_the_check_that_a_fault_breaks_and_still_undoes_the_run() {
    for (fault, check) in [
        ("FAKE_NOT_READ", "pods-read"),
        ("FAKE_ROLE_WIDE", "pods-role"),
        ("FAKE_TAG_STAYS", "image-split"),
        ("FAKE_NEVER_HAS_ID", "image-never-started"),
        ("FAKE_NONE_FINDING", "image-agents-no-finding"),
    ] {
        let mut stage = images_stage();
        stage.env(fault, "1");
        let (o, steps) = run_images(&stage);
        assert_eq!(
            o.status.code(),
            Some(1),
            "{fault}: {steps}{}",
            text(&o.stderr)
        );
        failed(&steps, &[check]);
        passed(
            &steps,
            &[
                "undo-values",
                "undo-namespaces",
                "undo-role",
                "undo-baseline",
            ],
        );
        assert_eq!(
            observer_log(&stage, "values.txt"),
            "",
            "{fault}: the values are back"
        );
    }
}

#[test]
fn observer_images_sh_records_the_pull_policy_that_the_cluster_leaves_and_judges_none_of_it() {
    let mut stage = images_stage();
    stage.env("FAKE_POLICY_STAYS", "1");
    let (o, steps) = run_images(&stage);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let line = step_line(&steps, "pull-policy");
    assert!(
        line.starts_with("SEEN") && line.ends_with("expected ?, got 1"),
        "{line}"
    );
    let said = std::fs::read_to_string(stage.path("out/pull-policy.out")).unwrap();
    assert!(
        said.contains("asked IfNotPresent, the cluster set IfNotPresent"),
        "{said}"
    );
}

#[test]
fn the_scripts_of_the_digest_checks_are_valid_bash_and_refuse_a_stage_that_does_not_exist() {
    for script in ["observer-images.sh", "observer-kind.sh"] {
        let o = Command::new("bash")
            .arg("-n")
            .arg(live_script(script))
            .output_locked()
            .unwrap();
        assert!(o.status.success(), "{script}: {}", text(&o.stderr));
    }
    let stage = images_stage();
    let (o, steps) = stage.run_in_tree("observer-images.sh", &["9"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stdout).contains("observer-images.sh [FROM_STAGE]"),
        "{}",
        text(&o.stdout)
    );
    assert!(steps.is_empty(), "no stage ran: {steps}");
}

/// The scripts of the observer share their helpers. Each helper has one definition, in `lib.sh`. A copy
/// in a script fails this test. `observer-kind.sh` defines `kc` and `cluster_kubeconfig` again for its
/// kind cluster, as the comments of `lib.sh` say. `observer-up.sh` sets `KUBE_FILE` and defines none of them.
#[test]
fn the_helpers_of_the_observer_scripts_have_one_definition_in_lib_sh() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/live");
    let mut scripts: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "sh"))
        .map(|path| {
            let name = path.file_name().unwrap().to_str().unwrap().to_string();
            (name, std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    scripts.sort();
    for (helper, other) in [
        ("kc", Some("observer-kind.sh")),
        ("cluster_kubeconfig", Some("observer-kind.sh")),
        ("kj", None),
        ("can_i", None),
        ("not_found", None),
        ("poll", None),
        ("uri", None),
        ("page", None),
        ("pf_start", None),
        ("pf_stop", None),
        ("images_read", None),
        ("pods_read", None),
        ("kube", None),
        ("create_apply", None),
        ("observer_config", None),
        ("observer_key", None),
        ("observer_image", None),
        ("observer_overlay", None),
        ("observer_overlay_pods", None),
        ("observer_render", None),
        ("observer_ready", None),
        ("observer_namespace", None),
        ("no_pull_secret", None),
    ] {
        let definition = format!("{helper}() ");
        let homes: Vec<&str> = scripts
            .iter()
            .filter(|(_, text)| text.lines().any(|l| l.starts_with(&definition)))
            .map(|(name, _)| name.as_str())
            .collect();
        let mut want = vec!["lib.sh"];
        want.extend(other);
        want.sort_unstable();
        assert_eq!(homes, want, "{helper} has a copy");
    }
}

/// The image and the chart of the observer are on public packages (#732). So no file of the live
/// example reads a token for a pull, makes a pull Secret, or adds one to a pod. The test reads the
/// files that git tracks, and not the results of the runs or the providers of `tofu`.
#[test]
fn no_file_of_the_live_example_reads_a_pull_token_or_makes_a_pull_secret() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let listing = git(
        root,
        &["-c", "safe.directory=*", "ls-files", "--", "examples/live"],
    )
    .stdout;
    let listing = text(&listing);
    assert!(
        listing.lines().any(|l| l == "examples/live/lib.sh"),
        "{listing}"
    );
    let mut found = Vec::new();
    for file in listing.lines() {
        let body = std::fs::read(root.join(file)).unwrap();
        let body = text(&body);
        for word in [
            "read:packages",
            "GHCR_PULL_TOKEN_FILE",
            "ghcr-pull",
            "dockerconfigjson",
            "docker-registry",
            "/spec/template/spec/imagePullSecrets",
        ] {
            if body.contains(word) {
                found.push(format!("{word} in {file}"));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// The id and the expected exit of each check that the script `script` of `examples/live/` runs,
/// from [`checks_of`].
fn script_checks(script: &str) -> Vec<(String, String)> {
    checks_of(&repo_file(&format!("examples/live/{script}")))
}

/// The two words after each command `check` of the shell text `code`, in the order of the text. A
/// command starts a line that is no comment, or follows a word of [`a_command_follows`]. A word is
/// a word of [`shell_words`], so a `check` in a text in quotes starts no command.
fn checks_of(code: &str) -> Vec<(String, String)> {
    let mut checks = Vec::new();
    for line in code_lines(code) {
        let words = shell_words(line);
        for (at, word) in words.iter().enumerate() {
            let starts = at == 0 || a_command_follows(words[at - 1]);
            if *word == "check"
                && starts
                && let [id, want, ..] = &words[at + 1..]
            {
                checks.push((id.to_string(), want.to_string()));
            }
        }
    }
    checks
}

/// The words of the shell line `line`: each run of characters between blanks outside quotes. A word
/// keeps its quotes, so a text in quotes with blanks, such as `"a step; check x 0"`, is part of one
/// word. A `\` keeps the next character in its word, apart from in single quotes.
fn shell_words(line: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = None;
    let mut quote = None;
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        if c.is_whitespace() && quote.is_none() && !escaped {
            if let Some(from) = start.take() {
                words.push(&line[from..at]);
            }
            continue;
        }
        start.get_or_insert(at);
        if escaped {
            escaped = false;
        } else if c == '\\' && quote != Some('\'') {
            escaped = true;
        } else if quote == Some(c) {
            quote = None;
        } else if quote.is_none() && matches!(c, '"' | '\'') {
            quote = Some(c);
        }
    }
    words.extend(start.map(|from| &line[from..]));
    words
}

/// True when a command of the shell can follow the word `word` on its line. Such a word is an
/// operator such as `||`, or a keyword such as `then`. It can also end with `;`, or with the `)` of
/// a case pattern.
fn a_command_follows(word: &str) -> bool {
    word.ends_with([';', ')'])
        || [
            "||", "&&", "!", "{", "(", "if", "then", "elif", "else", "do", "while", "until",
        ]
        .contains(&word)
}

/// The ids of the checks that a script runs, in the order of [`script_checks`].
fn script_check_ids(script: &str) -> Vec<String> {
    script_checks(script)
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

/// The ids that the rows of the table of checks of a section of `live-runs.md` name: each name in
/// backticks in the first cell.
fn page_check_ids(script: &str) -> Vec<String> {
    let section = page_section(&book_file(LIVE_RUNS_PAGE), &format!("## {script}"));
    table_rows(&section, "| Check |")
        .iter()
        .flat_map(|row| code_spans(&row[0]).into_iter().map(str::to_string))
        .collect()
}

/// The section of `script` in `live-runs.md` names each check of the script, and no other check.
fn assert_page_names_each_check(script: &str) {
    let mut in_script = script_check_ids(script);
    let mut on_page = page_check_ids(script);
    in_script.sort();
    on_page.sort();
    assert_eq!(in_script, on_page, "{script}");
}

/// A check can start its line, follow `||` or `&&`, or follow the pattern of a case. A word
/// `check` in a text or in a comment starts no check.
#[test]
fn the_reader_of_the_checks_finds_a_check_after_a_list_operator_or_a_case_pattern_and_none_in_a_text()
 {
    let code = r#"check first 0 'the first check' -- true
  [ -z "$N" ] || check after-or 0 "$ref deleted" -- "$live/api.sh" delete "$N"
  [ -n "$N" ] && check after-and '?' 'a check after a test' -- true
  aws|eks) check in-case 0 "the inventory" -- true ;;
  said="the value that the check wants"
  # check in-comment 0 'a comment'
echo "== 5: delete both versions and check the baseline"
"#;
    let found = checks_of(code);
    let found: Vec<(&str, &str)> = found
        .iter()
        .map(|(id, want)| (id.as_str(), want.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("first", "0"),
            ("after-or", "0"),
            ("after-and", "'?'"),
            ("in-case", "0"),
        ]
    );
}

/// A `;` or a `)` in a text in quotes ends no command, so the word `check` after it in the text
/// starts no check. A `\"` in double quotes ends no text. A `;` outside quotes ends a command.
#[test]
fn the_reader_of_the_checks_finds_no_check_after_a_semicolon_or_a_parenthesis_in_a_text() {
    let code = r#"echo "a step; check in-double 0"
echo 'a step; check in-single 0'
echo "a (step) check in-parens 0"
echo "a \"quote\"; check after-an-escaped-quote 0"
true; check after-a-semicolon 0 'a check' -- true
"#;
    let ids: Vec<String> = checks_of(code).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["after-a-semicolon"]);
}

/// `masked-default.sh` and `observer-clusters.sh` each run a check after `||`, and the page names
/// it.
#[test]
fn the_page_of_live_runs_names_each_check_of_masked_default_sh_and_of_observer_clusters_sh() {
    for (script, after_or) in [
        ("masked-default.sh", "masked-delete"),
        ("observer-clusters.sh", "filter-delete"),
    ] {
        assert!(
            script_check_ids(script).iter().any(|id| id == after_or),
            "{script} lacks {after_or}"
        );
        assert_page_names_each_check(script);
    }
}

#[test]
fn the_page_of_live_runs_names_each_check_of_observer_images_sh_and_of_observer_kind_sh() {
    for script in ["observer-images.sh", "observer-kind.sh"] {
        assert_page_names_each_check(script);
    }
    // the eight checks of the plan, by name
    let page = script_check_ids("observer-images.sh");
    for name in [
        "pods-read",
        "image-first",
        "image-split",
        "image-moved",
        "image-never-started",
        "image-crash-loop",
        "image-agents-no-finding",
        "pull-policy",
    ] {
        assert!(
            page.iter().any(|id| id == name),
            "observer-images.sh lacks {name}"
        );
    }
    let kind = script_check_ids("observer-kind.sh");
    for name in ["mirror-image-string", "mirror-image-id"] {
        assert!(
            kind.iter().any(|id| id == name),
            "observer-kind.sh lacks {name}"
        );
    }
    // a check with ? records a result and judges none: the plan marks these three
    for (script, name) in [
        ("observer-images.sh", "pull-policy"),
        ("observer-kind.sh", "mirror-image-string"),
        ("observer-kind.sh", "mirror-image-id"),
    ] {
        let source = repo_file(&format!("examples/live/{script}"));
        assert!(
            source.contains(&format!("check {name} ? ")),
            "{script}: {name} is a check with ?"
        );
    }
}

// ---- observer.sh -------------------------------------------------------------------------------------

/// The `api.sh` of the tree of observer.sh. It logs each call to `$FAKE_OBS/api.log`. The state of
/// Palette is in files of `$FAKE_OBS`. An edit of the add-on version sets or clears `drifted`.
/// `attach` and `detach` set or clear `attached` and `deploy.exists`. `FAKE_NO_DRIFT`,
/// `FAKE_REPAVE`, and `FAKE_DIE_AFTER_EDIT` give the faults: no drift, a replaced machine, and a
/// SIGTERM after the first edit.
fn fake_api_fred() -> String {
    let (cluster, config, machines) = (
        cluster_route("c-a"),
        cloud_config_route(Cloud::Aws.as_str(), "cfg"),
        pool_machines_route(Cloud::Aws.as_str(), "cfg", "cp"),
    );
    format!(
        r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/api.log"
case "$1" in
  get-kubeconfig) echo "apiVersion: v1 # fake-kubeconfig" ;;
  edit)
    case "$3" in
      'edited: "no"')
        [ -n "${{FAKE_NO_DRIFT-}}" ] || touch "$obs/drifted"
        echo "edited $2 in place"
        [ -z "${{FAKE_DIE_AFTER_EDIT-}}" ] || kill -TERM "$PPID" ;;
      *) rm -f "$obs/drifted"; echo "edited $2 in place" ;;
    esac ;;
  manifest-profile) cp "$4" "$obs/profile-manifest.yaml"; echo op-1 ;;
  attach)
    touch "$obs/attached" "$obs/deploy.exists"
    [ -z "${{FAKE_REPAVE-}}" ] || touch "$obs/repaved" ;;
  detach) rm -f "$obs/attached" "$obs/deploy.exists" ;;
  get)
    case "$2" in
      {cluster}) echo '{{"spec":{{"cloudType":"aws","cloudConfigRef":{{"uid":"cfg"}}}}}}' ;;
      {config}) echo '{{"spec":{{"machinePoolConfig":[{{"name":"cp"}}]}}}}' ;;
      {machines})
        if [ -f "$obs/repaved" ]; then name=m-2; else name=m-1; fi
        echo "{{\"items\":[{{\"metadata\":{{\"name\":\"$name\"}},\"status\":{{\"instanceState\":\"Running\"}}}}]}}" ;;
    esac ;;
esac
exit 0
"##
    )
}

/// The `tenant.sh` of that tree, and of the tree of hand-edit.sh: cluster A is Running, and after an
/// attach with `FAKE_NOT_RUNNING` it stays in Provisioning.
const FAKE_TENANT_FRED: &str = r##"#!/usr/bin/env bash
if [ -n "${FAKE_NOT_RUNNING-}" ] && [ -f "$FAKE_OBS/attached" ]; then
  echo "fred c-a: Provisioning"
else
  echo "fred c-a: Running"
fi
"##;

/// The `kubectl` of observer.sh. It logs each call to `$FAKE_OBS/kubectl.log`. The state of the
/// cluster is in files of `$FAKE_OBS`: `ns.exists`, `deploy.exists`, `restarts`, and
/// `first-load-pending`. The key goes to `key.current`.
/// `FAKE_READER_SECRETS`, `FAKE_REACHED`, and `FAKE_LOG_LEAK` give the faults. A port-forward runs
/// [`FAKE_PORT_FORWARD`], and a read of the pod of the observer runs [`FAKE_OBSERVER_POD`].
const FAKE_KUBECTL_FRED: &str = r##"#!/usr/bin/env bash
obs=$FAKE_OBS
echo "$*" >> "$obs/kubectl.log"
notfound() { echo "Error from server (NotFound): $1 \"$2\" not found" >&2; exit 1; }
case "$*" in
  "kustomize .")
    [ -f kustomization.yaml ] && [ -d base ] || { echo "no overlay here" >&2; exit 1; }
    cat "$FAKE_REPO/deploy/observer/deployment.yaml"
    [ -z "${FAKE_KEY_IN_MANIFEST-}" ] || echo "# $PALETTE_API_KEY" ;;
  *"create secret generic strata-observer-key"*"--dry-run=client"*) printf 'kind: Secret\napi-key: %s\n' "$(cat)" ;;
  *"create secret generic strata-observer-key"*) cat > "$obs/key.current" ;;
  *"apply"*"-f -"*)
    body=$(cat)
    printf '%s\n' "$body" >> "$obs/applied.yaml"
    if grep -q '^api-key: ' <<<"$body"; then sed -n 's/^api-key: //p' <<<"$body" | tr -d '\n' > "$obs/key.current"; fi ;;
  *"apply -f "*"namespace.yaml"*) touch "$obs/ns.exists" ;;
  *"apply -f observer.yaml"*) touch "$obs/ns.exists" "$obs/deploy.exists" ;;
  *"delete -f observer.yaml"*) rm -f "$obs/ns.exists" "$obs/deploy.exists" ;;
  *"delete namespace"*) rm -f "$obs/ns.exists" "$obs/deploy.exists" ;;
  *"get namespace strata-observer -o json"*)
    [ -f "$obs/ns.exists" ] || notfound namespaces strata-observer
    echo '{"metadata":{"labels":{"pod-security.kubernetes.io/enforce":"restricted"}}}' ;;
  *"get namespace strata-observer"*)
    [ -f "$obs/ns.exists" ] || notfound namespaces strata-observer
    echo "strata-observer Active" ;;
  *"get pod -l"*jsonpath*) echo 10.0.0.7 ;;
  *"get pod -l"*"-o json"*) exec fake-observer-pod ;;
  *"get replicaset"*) echo '{"items":[]}' ;;
  *"get deployment strata-observer -o json"*)
    [ -f "$obs/deploy.exists" ] || notfound deployments.apps strata-observer
    echo '{"status":{"availableReplicas":1}}' ;;
  *"get deployment strata-observer"*)
    [ -f "$obs/deploy.exists" ] || notfound deployments.apps strata-observer
    echo "strata-observer 1/1" ;;
  *"rollout restart"*)
    n=$(cat "$obs/restarts" 2>/dev/null || echo 0); echo $((n + 1)) > "$obs/restarts"
    touch "$obs/first-load-pending" ;;
  *"auth can-i"*)
    case "$*" in
      *strata-observer-reader*)
        case "$*" in
          *portforward*) echo yes; exit 0 ;;
          *"get secrets"*) [ -z "${FAKE_READER_SECRETS-}" ] || { echo yes; exit 0; } ;;
        esac ;;
    esac
    echo no; exit 1 ;;
  *" run "*) if [ -n "${FAKE_REACHED-}" ]; then echo reached; else echo refused; fi ;;
  *" logs "*)
    echo 'time=2026-11-04T10:00:00Z level=INFO msg=strata command=verify exit=0 duration=2s'
    [ -z "${FAKE_LOG_LEAK-}" ] || echo "value strata live example" ;;
  *port-forward*) exec fake-port-forward ;;
esac
exit 0
"##;

/// The `curl` of observer.sh: the routes of the observer, from the state of `$FAKE_OBS`. The page is
/// lost with the wrong key, and first-load once after a restart. `FAKE_NO_PALETTE` keeps it in
/// first-load with a `lastError`, and `FAKE_LEAK` puts the value of a variable in `/v1/events`.
/// `FAKE_LEAK_IMAGES` puts it in `/v1/images`, which answers `pods: "off"` otherwise.
/// With `FAKE_STATE_KEPT`, the first sight of a finding does not change at a restart.
///
/// The pod is the port 18080. Any other port is the observer that the script runs on its machine. That
/// observer answers when its stand-in is up.
///
/// A click is `POST .../ask` with the header `Sec-Fetch-Site: same-origin`. Without the header, curl
/// exits 22, as it does for a 403. A click on the observer of the machine adds POST lines to the log of
/// the counter. Each is the line `$FAKE_VALIDATE_POST`, and `$FAKE_ASK_POSTS` gives their number for
/// each click (default "1 0"). A click on the pod adds none, because the counter does not see the pod.
///
/// `FAKE_ASK_POD` and `FAKE_ASK_LOCAL` give the verdict of each answer: no-error (default), refuses,
/// refuses-accepts-message, refuses-no-code, no-answer, accepts-field, or unknown. `FAKE_ACCEPTS_IN`
/// names a route whose answer holds the word accepts. `FAKE_NO_MOVE` takes the newer version from the
/// page. `FAKE_STALE_MOVE` adds a first move that a click answers with a 404.
///
/// `FAKE_NO_DIFF_TEXT` empties the text of the detail route. `FAKE_TEXT_LEAK` puts the text of the
/// edit in `/v1/events`.
const FAKE_CURL_FRED: &str = r##"#!/usr/bin/env bash
obs=$FAKE_OBS
url=${*: -1}
case "$url" in http://127.0.0.1:*) ;; *) echo "curl: no network" >&2; exit 7 ;; esac
method=GET fetch_site="" prev=""
for a in "$@"; do
  case "$prev" in
    -X) method=$a ;;
    -H) case "$a" in Sec-Fetch-Site:*) fetch_site=${a#*: } ;; esac ;;
  esac
  prev=$a
done
port=${url#http://127.0.0.1:}; port=${port%%/*}
who=POD
if [ "$port" != 18080 ]; then
  who=LOCAL
  for _ in $(seq 100); do
    [ -f "$obs/observer.up" ] && break
    [ ! -f "$obs/observer.dead" ] || exit 7
    command -p sleep 0.05
  done
  [ -f "$obs/observer.up" ] || exit 7
fi
path=${url#http://127.0.0.1:*/}
path=/${path}
answer() {
  local base='"profile":"strata-live-profile@1.0.0","key":"addon/cilium","newest":"1.1.0"'
  case "$1" in
    no-error) echo "{$base,\"verdict\":\"no-error\",\"refusals\":[],\"status\":0}" ;;
    refuses) echo "{$base,\"verdict\":\"refuses\",\"refusals\":[{\"pack\":\"cilium\",\"code\":\"DependencyPackUpgradeNotSupported\",\"message\":\"Pack cilium cannot move\",\"clusters\":[]}],\"status\":0}" ;;
    refuses-accepts-message) echo "{$base,\"verdict\":\"refuses\",\"refusals\":[{\"pack\":\"cilium\",\"code\":\"InvalidValues\",\"message\":\"Palette accepts only a list\",\"clusters\":[]}],\"status\":0}" ;;
    refuses-no-code) echo "{$base,\"verdict\":\"refuses\",\"refusals\":[{\"pack\":\"cilium\",\"code\":\"\",\"message\":\"no code\",\"clusters\":[]}],\"status\":0}" ;;
    no-answer) echo "{$base,\"verdict\":\"no-answer\",\"refusals\":[],\"status\":403}" ;;
    accepts-field) echo "{$base,\"verdict\":\"no-error\",\"refusals\":[],\"status\":0,\"accepts\":true}" ;;
    *) echo "{$base,\"verdict\":\"maybe\",\"refusals\":[],\"status\":0}" ;;
  esac
}
verdict_var=FAKE_ASK_$who; verdict=${!verdict_var:-no-error}
clicks=$(cat "$obs/$who.clicks" 2>/dev/null || echo 0)
restarts=$(cat "$obs/restarts" 2>/dev/null || echo 0)
page=ok
if [ -f "$obs/first-load-pending" ]; then page=first-load; rm -f "$obs/first-load-pending"; fi
grep -q wrong "$obs/key.current" 2>/dev/null && page=lost
checked='"2026-11-04T10:01:00Z"'; last=null; failed=0
if [ -n "${FAKE_NO_PALETTE-}" ]; then page=first-load; checked=null; last='{"kind":"transport"}'; failed=3; fi
newer=',"newer":"1.1.0"'; [ -z "${FAKE_NO_MOVE-}" ] || newer=
stale=; [ -z "${FAKE_STALE_MOVE-}" ] || stale='{"key":"addon/stale","name":"stale","layer":"addon","version":"1.0.0","newer":"2.0.0"},'
profiles='{"profiles":[
  {"name":"strata-live-profile","version":"1.0.0","status":"ok","published":{"status":"unchanged"},"clusterCopy":{"status":"same"},"packs":['"$stale"'{"key":"addon/cilium","name":"cilium","layer":"addon","version":"1.0.0"'"$newer"'}]},
  {"name":"strata-live-addon","version":"1.0.0","status":"ok","published":{"status":"unchanged"},"clusterCopy":{"status":"same"},"packs":[]}]}'
[ -f "$obs/drifted" ] && profiles=$(jq '(.profiles[] | select(.name == "strata-live-addon") | .published.status) = "drifted"' <<<"$profiles")
[ -f "$obs/attached" ] && profiles=$(jq '.profiles += [{"name":"strata-observer-live","version":"1.0.0","status":"no-record"}]' <<<"$profiles")
seen=$restarts; [ -z "${FAKE_STATE_KEPT-}" ] || seen=0
findings='{"findings":[]}'
[ -f "$obs/drifted" ] && findings=$(printf '{"findings":[{"kind":"published-changed","profile":"strata-live-addon@1.0.0","packs":["addon/strata-live-config"],"firstSeen":"2026-11-04T10:%02d:30Z","who":[{"actor":"ada@example.com","actorType":"user","action":"update"}]}]}' "$seen")
case "$path" in
  /healthz) echo ok ;;
  /v1/cluster)
    printf '{"cluster":{"uid":"c-a"},"page":"%s","records":{"count":2,"baseline":"approved","startedAt":"2026-11-04T10:%02d:00.5Z"},"content":{"checkedAt":%s,"every":"1m","failedRuns":%s,"lastError":%s},"versions":{"readAt":%s,"every":"5m","failedRuns":0,"lastError":null}}\n' \
      "$page" "$restarts" "$checked" "$failed" "$last" "$checked" ;;
  /v1/findings) echo "$findings" ;;
  /v1/profiles) echo "$profiles" ;;
  /v1/profiles/*) jq --arg n "${path#/v1/profiles/}" '.profiles[] | select(.name + "@" + .version == $n)' <<<"$profiles" ;;
  /v1/notchecked)
    if [ -f "$obs/attached" ]; then echo '{"notChecked":[{"cause":"no-record","profiles":["strata-observer-live@1.0.0"],"packs":[]}],"limits":{}}'
    else echo '{"notChecked":[],"limits":{}}'; fi ;;
  /v1/events)
    if [ -n "${FAKE_LEAK-}" ]; then echo '{"events":[{"message":"purpose is strata live example"}]}'
    elif [ -n "${FAKE_TEXT_LEAK-}" ]; then echo '{"events":[{"message":"+edited: \"yes\""}]}'
    else echo '{"events":[]}'; fi ;;
  /v1/newer) echo '{"newer":[]}' ;;
  /v1/asks)
    if [ "$clicks" -gt 0 ]; then echo "{\"asks\":[$(answer "$verdict")]}"; else echo '{"asks":[]}'; fi ;;
  /v1/images)
    if [ -n "${FAKE_LEAK_IMAGES-}" ]; then echo '{"schema":"strata-observed/1","pods":"off","images":[{"ref":"purpose is strata live example"}]}'
    else echo '{"schema":"strata-observed/1","pods":"off","readAt":null,"counts":{"images":0,"matched":0,"changed":0},"images":[]}'; fi ;;
  /v1/packs/*/addon/stale/ask) exit 22 ;;
  /v1/packs/*/ask)
    [ "$method" = POST ] && [ "$fetch_site" = same-origin ] || exit 22
    clicks=$((clicks + 1)); echo "$clicks" > "$obs/$who.clicks"
    if [ "$who" = LOCAL ]; then
      read -ra counts <<<"${FAKE_ASK_POSTS:-1 0}"
      for _ in $(seq "${counts[clicks - 1]:-0}"); do
        echo "$FAKE_VALIDATE_POST" >> "$(cat "$obs/counter.last")"
      done
    fi
    answer "$verdict" ;;
  /v1/packs/*/diff?side=published)
    unified=$'--- a: addon/strata-live-config manifest config\n+++ b: addon/strata-live-config manifest config\n@@ -1 +1 @@\n-edited: "no"\n+edited: "yes"\n'
    [ -z "${FAKE_NO_DIFF_TEXT-}" ] || unified=
    jq -n --arg u "$unified" '{values: {parseable: true, unified: ""}, manifests: [{op: "changed", name: "config", unified: $u}], textTooLarge: false}' ;;
  /v1/packs/*) echo '{"values":{}}' ;;
  /) echo '<!doctype html><html lang="en"></html>' ;;
  *) exit 22 ;;
esac
if [ "$path" = "${FAKE_ACCEPTS_IN-}" ]; then echo '{"note":"Palette accepts the move"}'; fi
"##;

/// The `go` of observer.sh: `go -C DIR build -o FILE .` writes a stand-in into FILE. The counter
/// writes `$FAKE_REQUESTS` lines `$FAKE_CLUSTER_READ` (default 3) to its log, logs its target and the
/// name of its log, and runs the command. The observer logs its arguments, the key that it got, and the files of its
/// records. It marks itself up, and it waits for a signal.
///
/// `FAKE_ASK_POSTS_BEFORE` makes the counter write that many lines `$FAKE_VALIDATE_POST` before it
/// runs the command. A cycle that sends a POST does the same. `FAKE_OBSERVER_DIES` makes the observer
/// stop at once.
const FAKE_GO_FRED: &str = r##"#!/usr/bin/env bash
echo "$*" >> "$FAKE_OBS/go.log"
[ -z "${FAKE_NO_GO-}" ] || { echo "go: cannot build" >&2; exit 1; }
out=""; prev=""
for a in "$@"; do [ "$prev" = -o ] && out=$a; prev=$a; done
case "$out" in
*/strata-observer)
cat > "$out" <<'OBSERVER'
#!/usr/bin/env bash
echo "$*" >> "$FAKE_OBS/observer.args"
echo "PALETTE_API_KEY=${PALETTE_API_KEY-}" >> "$FAKE_OBS/observer.env"
if [ -n "${FAKE_OBSERVER_DIES-}" ]; then touch "$FAKE_OBS/observer.dead"; echo "strata-observer: the flags are wrong" >&2; exit 2; fi
records=""; prev=""
for a in "$@"; do [ "$prev" = --records ] && records=$a; prev=$a; done
cp "$records/meta.json" "$FAKE_OBS/observer.meta"
ls "$records" > "$FAKE_OBS/observer.records"
for f in "$records"/*.json.gz; do gzip -dc "$f" > "$FAKE_OBS/observer.record.$(basename "$f" .json.gz)"; done
touch "$FAKE_OBS/observer.up"
exec tail -f /dev/null
OBSERVER
;;
*)
cat > "$out" <<'COUNTER'
#!/usr/bin/env bash
target=""; log=""
while [ $# -gt 0 ]; do
  case "$1" in
    -target) target=$2; shift 2 ;;
    -log) log=$2; shift 2 ;;
    --) shift; break ;;
    *) shift ;;
  esac
done
echo "$target" >> "$FAKE_OBS/counter.targets"
echo "$PWD/$log" > "$FAKE_OBS/counter.last"
: > "$log"
for _ in $(seq "${FAKE_REQUESTS:-3}"); do echo "$FAKE_CLUSTER_READ" >> "$log"; done
for _ in $(seq "${FAKE_ASK_POSTS_BEFORE:-0}"); do echo "$FAKE_VALIDATE_POST" >> "$log"; done
exec "$@"
COUNTER
;;
esac
chmod +x "$out"
"##;

/// The key of the tenant in the tests of observer.sh.
const OBSERVER_KEY: &str = "key-that-no-log-shows";

/// A profile record, as the stand-in `strata` writes it, with a uid.
fn observer_profile_record(uid: &str, name: &str, kind: &str) -> String {
    serde_json::json!({
        "schema": "strata-snapshot/1",
        "source": {"uid": uid, "name": name, "version": "1.0.0", "type": kind},
    })
    .to_string()
}

/// A stage for observer.sh. The script runs in a tree of its own, so that its `api.sh`,
/// `tenant.sh`, `tf.sh`, and `baseline.sh` are stand-ins. Every command outside the repository is
/// a stand-in too. Cluster A is `c-a` named fred. It runs the release profile `r-1` and the
/// add-on profile `ad-1`. The tree is `stage.path("tree")`.
fn observer_stage() -> Stage {
    let mut stage = Stage::new(baseline_outputs());
    let tree = stage.path("tree");
    copy_scripts(
        &tree,
        &[
            "examples/live/observer.sh",
            "examples/live/lib.sh",
            "examples/live/common.sh",
            "scripts/ci/observer-records.sh",
            "Cargo.toml",
        ],
    );
    for file in [
        "kustomization",
        "namespace",
        "serviceaccount",
        "networkpolicy",
        "deployment",
        "reader-role",
    ] {
        let path = format!("deploy/observer/{file}.yaml");
        copy_scripts(&tree, &[path.as_str()]);
    }
    let live = tree.join("examples/live");
    std::fs::create_dir_all(live.join("count-requests")).unwrap();
    executable(&live.join("api.sh"), &fake_api_fred());
    executable(&live.join("tenant.sh"), FAKE_TENANT_FRED);
    lab_stand_ins(&live);

    let obs = stage.path("obs");
    std::fs::create_dir_all(&obs).unwrap();
    std::fs::write(
        obs.join("pod.json"),
        serde_json::to_string(&observer_pod()).unwrap(),
    )
    .unwrap();
    let bin = stage.path("obs-bin");
    std::fs::create_dir_all(&bin).unwrap();
    for (name, body) in [
        ("kubectl", FAKE_KUBECTL_FRED),
        ("fake-observer-pod", FAKE_OBSERVER_POD),
        ("curl", FAKE_CURL_FRED),
        ("go", FAKE_GO_FRED),
        (
            "git",
            "#!/usr/bin/env bash\necho 0123456789abcdef0123456789abcdef01234567\n",
        ),
    ] {
        executable(&bin.join(name), body);
    }

    let cluster = serde_json::json!({
        "schema": "strata-snapshot/1",
        "source": {"cluster": {"uid": "c-a", "name": "fred", "profiles": [
            {"uid": "r-1", "name": "strata-live-profile", "version": "1.0.0", "type": "cluster"},
            {"uid": "ad-1", "name": "strata-live-addon", "version": "1.0.0", "type": "add-on"}],
            "variables": [{"name": "purpose", "value": "strata live example"}]}},
    });
    stage.strata(
        "snapshot cluster:c-a *-o cluster.json*",
        0,
        &cluster.to_string(),
    );
    stage.strata(
        "snapshot r-1 -o *",
        0,
        &observer_profile_record("r-1", "strata-live-profile", "cluster"),
    );
    stage.strata(
        "snapshot ad-1 -o *",
        0,
        &observer_profile_record("ad-1", "strata-live-addon", "add-on"),
    );
    stage.strata(
        "snapshot op-1 -o observer-profile.json*",
        0,
        &observer_profile_record("op-1", "strata-observer-live", "add-on"),
    );
    stage.strata("snapshot cluster:c-a/* --from-raw*", 0, "{}");
    stage.strata(
        "verify record-* --summary*",
        0,
        r#"{"records":[{"status":"unchanged"}]}"#,
    );
    stage.strata("compare record-* side-*", 0, r#"{"same":true}"#);
    stage.strata("compare record-* cluster:c-a/*", 0, r#"{"same":true}"#);
    stage.strata(
        "compare cluster.json cluster:c-a --json*",
        0,
        r#"{"same":true,"a":{"cluster":{"variables":[{"name":"purpose","value":"strata live example"}]}}}"#,
    );
    stage.strata(
        "behind record-*",
        0,
        r#"{"pins":[{"behind":true,"error":null,"registryUid":"reg-1","name":"cilium","version":"1.0.0","newer":[{"version":"1.1.0"}]}]}"#,
    );
    stage.strata("compare pack:*", 0, "{}");
    stage.strata(
        "list profiles --json",
        0,
        r#"{"profiles":[{"name":"strata-live-profile","uid":"r-1"},{"name":"strata-live-addon","uid":"ad-1"}]}"#,
    );

    stage.bin_first(&bin);
    stage.env("PALETTE_API_KEY", OBSERVER_KEY);
    stage.env("FAKE_OBS", obs.to_str().unwrap());
    stage.env("FAKE_REPO", env!("CARGO_MANIFEST_DIR"));
    stage.env("FAKE_VALIDATE_POST", &ask_validate_post());
    stage.env(
        "FAKE_CLUSTER_READ",
        &format!(
            "{} {}",
            Method::Get,
            cluster_route("0123456789abcdef0000c1a5")
        ),
    );
    stage
}

/// Run observer.sh of the tree of `stage`.
fn run_observer(stage: &Stage, args: &[&str]) -> (Output, String) {
    stage.run_in_tree("observer.sh", args)
}

/// Each check of observer.sh, in the order that it runs on a good run.
const OBSERVER_CHECKS: [&str; 61] = [
    "cluster-record",
    "profile-records",
    "namespace",
    "config",
    "key",
    "records-apply",
    "manifests-render",
    "manifests-apply",
    "apply-admitted",
    "pod-ready",
    "pod-hardened",
    "no-pull-secret",
    "reaches-palette",
    "no-finding-at-baseline",
    "summary-matches-strata",
    "reader-role",
    "reader-can-open",
    "reader-cannot-read",
    "nobody-cannot-open",
    "other-pod-refused",
    "page-admin",
    "requests-counted",
    "drift-edit",
    "drift-found",
    "drift-who",
    "cluster-copy-unchanged",
    "variable-in-raw",
    "no-value-leaves",
    "requests-counted-drift",
    "ask-one-post",
    "ask-words",
    "diff-text",
    "drift-undo",
    "drift-clears",
    "page-admin-again",
    "wrong-key",
    "lost-after-wrong-key",
    "key-back",
    "ok-after-key-back",
    "restart-keeps-working",
    "restart-first-load",
    "first-seen-starts-again",
    "manifests-delete",
    "removal-is-clean",
    "fred-unchanged",
    "profile-prepare",
    "nodes-before",
    "profile-create",
    "profile-attach",
    "profile-applied",
    "profile-does-not-disturb",
    "own-profile-not-checked",
    "profile-record",
    "no-key-in-profile",
    "no-repave",
    "profile-detach",
    "profile-removal",
    "undo-profile",
    "undo-namespace",
    "no-secret-in-run",
    "undo-baseline",
];

#[test]
fn observer_sh_runs_the_stages_in_order_and_each_check_passes() {
    let stage = observer_stage();
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    assert_eq!(check_ids(&steps), OBSERVER_CHECKS, "{steps}");
    // the four checks that record a result
    let recorded: Vec<String> = script_checks("observer.sh")
        .into_iter()
        .filter(|(_, want)| want == "?")
        .map(|(id, _)| id)
        .collect();
    let recorded: Vec<&str> = recorded.iter().map(String::as_str).collect();
    assert_eq!(recorded.len(), 4, "{recorded:?}");
    seen(&steps, &recorded);
}

#[test]
fn observer_sh_waits_for_a_port_forward_that_prints_its_line_late() {
    // each port-forward prints its line half a second late. A wait of 30 looks ends before the line,
    // because the stand-in sleep returns at once. ask-words opens one port-forward.
    let mut stage = observer_stage();
    stage.env("FAKE_FORWARD_LATE", "0.5");
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    assert_eq!(check_ids(&steps), OBSERVER_CHECKS, "{steps}");
}

/// What the files of `dir` hold, joined, for a search of a secret
fn all_text(dir: &Path) -> String {
    files_under(dir)
        .into_iter()
        .map(|(_, content)| content)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn observer_sh_installs_with_a_plain_apply_and_sets_the_image_and_the_periods_and_no_pull_secret() {
    let stage = observer_stage();
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));

    let kustomization = std::fs::read_to_string(stage.path("out/kustomization.yaml")).unwrap();
    for part in [
        "name: ghcr.io/como-technologies/strata-observer",
        "newName: ghcr.io/como-technologies/strata-observer",
        &format!("newTag: v{}", version_of("Cargo.toml")),
        "value: --content-every=1m",
        "value: --versions-every=5m",
    ] {
        assert!(kustomization.contains(part), "{part}:\n{kustomization}");
    }
    assert!(
        !kustomization.contains("imagePullSecrets"),
        "{kustomization}"
    );
    assert!(
        stage.path("out/base/deployment.yaml").is_file(),
        "base/ holds the manifests of the run"
    );

    let kubectl = observer_log(&stage, "kubectl.log");
    // way 1 is the plain apply of the rendered file; only the records need --server-side
    assert!(
        kubectl.lines().any(|l| l == "apply -f observer.yaml"),
        "{kubectl}"
    );
    let server_side: Vec<&str> = kubectl
        .lines()
        .filter(|l| l.contains("--server-side"))
        .collect();
    assert_eq!(
        server_side.len(),
        2,
        "records, and records again: {server_side:?}"
    );
    for call in [
        "create configmap strata-observer --from-literal=cluster-uid=c-a",
        "--from-literal=project-uid=p-1",
        "create secret generic strata-observer-key --from-file=api-key=/dev/stdin",
        "create rolebinding reader --role=strata-observer-reader --user=strata-observer-reader",
        "auth can-i -n strata-observer get secrets --as=strata-observer-reader",
        "auth can-i -n strata-observer create pods --subresource=exec --as=strata-observer-reader",
        "auth can-i -n strata-observer create pods --subresource=portforward --as=strata-observer-nobody",
        "--as=strata-observer-reader -n strata-observer port-forward deploy/strata-observer 18080:8080",
        "-n strata-observer exec deploy/strata-observer -- /usr/local/bin/strata-observer health",
        "-n strata-observer wait --for=condition=Available deploy/strata-observer --timeout=180s",
        "-n default run observer-probe --rm -i --restart=Never",
    ] {
        assert!(kubectl.contains(call), "{call}:\n{kubectl}");
    }

    // the one Secret that the run makes holds the key, and it holds the right key at the end
    let creates: Vec<&str> = kubectl
        .lines()
        .filter(|l| l.contains("create secret"))
        .collect();
    assert!(
        creates
            .iter()
            .all(|l| l.contains("create secret generic strata-observer-key")),
        "{creates:?}"
    );
    assert_eq!(observer_log(&stage, "key.current"), OBSERVER_KEY);
    assert_eq!(
        observer_log(&stage, "restarts").trim(),
        "4",
        "the wrong key, the key back, the restart, and the restart with a finding"
    );

    // way 2 sends the rendered file as the one manifest, and takes the profile off at the end
    let api = observer_log(&stage, "api.log");
    for call in [
        "manifest-profile strata-observer-live strata-observer observer.yaml",
        "attach c-a op-1",
        "detach c-a op-1",
        "delete op-1",
        "edit ad-1 edited: \"no\" edited: \"yes\"",
        "edit ad-1 edited: \"yes\" edited: \"no\"",
    ] {
        assert!(api.contains(call), "{call}:\n{api}");
    }
    assert_eq!(
        observer_log(&stage, "profile-manifest.yaml"),
        std::fs::read_to_string(stage.path("out/observer.yaml")).unwrap()
    );
    // nothing stays: not the namespace, not the Deployment, not the edit
    for file in ["ns.exists", "deploy.exists", "drifted", "attached"] {
        assert!(!stage.path("obs").join(file).exists(), "{file} stays");
    }

    // the requests are counted behind the counter, which gets the address of Palette
    let targets = observer_log(&stage, "counter.targets");
    assert_eq!(
        targets.lines().count(),
        7,
        "two counts of three commands, and the observer of the click: {targets}"
    );
    assert!(targets.lines().all(|l| l == "https://api.spectrocloud.com"));
    let counted = std::fs::read_to_string(stage.path("out/requests-counted.out")).unwrap();
    for line in [
        "content: 3 requests",
        "behind: 3 requests",
        "moves: 3 requests",
    ] {
        assert!(counted.contains(line), "{line}:\n{counted}");
    }
    // the count names a read of a cluster by the template of its route
    assert!(
        counted.contains(&format!("{} {}", Method::Get, cluster_route("{uid}"))),
        "{counted}"
    );
    let go = observer_log(&stage, "go.log");
    assert_eq!(
        go.lines().count(),
        2,
        "the counter and the observer are built once each: {go}"
    );
    assert!(go.lines().any(|l| l.contains("count-requests build -o")));
    assert!(go.lines().any(|l| l.contains("observer build -o")));

    // the script deletes no cluster
    assert!(!api.contains("delete-cluster"), "{api}");
    assert!(
        !kubectl.lines().any(|l| l.contains("delete cluster")),
        "{kubectl}"
    );
}

#[test]
fn observer_sh_puts_the_key_in_no_output_no_file_of_the_run_and_no_call() {
    let stage = observer_stage();
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let mut shown = Vec::new();
    for (name, haystack) in [
        ("stdout", text(&o.stdout)),
        ("stderr", text(&o.stderr)),
        ("the files of the run", all_text(&stage.path("out"))),
        ("the calls of kubectl", observer_log(&stage, "kubectl.log")),
        ("the calls of api.sh", observer_log(&stage, "api.log")),
        ("the calls of strata", all_text(&stage.path("strata"))),
    ] {
        if haystack.contains(OBSERVER_KEY) {
            shown.push(format!("the key in {name}"));
        }
    }
    assert!(shown.is_empty(), "{shown:?}");
    // the key reaches its Secret through standard input
    assert_eq!(observer_log(&stage, "key.current"), OBSERVER_KEY);
    // the kubeconfig is a credential: no file of it stays in the run or in the temporary directory
    let kubeconfigs: Vec<_> = files_under(&stage.path("out"))
        .into_iter()
        .filter(|(_, c)| c.contains("fake-kubeconfig"))
        .collect();
    assert!(kubeconfigs.is_empty(), "{kubeconfigs:?}");
    let left: Vec<_> = files_under(&stage.path("tmp"))
        .into_iter()
        .filter(|(_, c)| c.contains("fake-kubeconfig"))
        .collect();
    assert!(left.is_empty(), "the kubeconfig stays: {left:?}");
}

/// A pod of the observer that names a pull Secret fails `no-pull-secret`, and so does a pod that runs
/// another image. The later stages still run, because they need the page and not the check.
#[test]
fn observer_sh_fails_no_pull_secret_on_a_pull_secret_or_another_image() {
    for (variable, value, shown) in [
        ("FAKE_PULL_SECRET", "ghcr-pull", "\"name\": \"ghcr-pull\""),
        (
            "FAKE_POD_IMAGE",
            "ghcr.io/como-technologies/strata-observer:v0.1.0",
            "strata-observer:v0.1.0",
        ),
    ] {
        let mut stage = observer_stage();
        stage.env(variable, value);
        let (o, steps) = run_observer(&stage, &[]);
        assert_eq!(o.status.code(), Some(1), "{variable}:\n{steps}");
        failed(&steps, &["no-pull-secret"]);
        passed(
            &steps,
            &["pod-hardened", "reaches-palette", "undo-baseline"],
        );
        let said = std::fs::read_to_string(stage.path("out/no-pull-secret.out")).unwrap();
        assert!(said.contains(shown), "{variable}: {said}");
    }
}

#[test]
fn observer_sh_finds_the_key_in_a_manifest_or_in_the_record_of_the_profile() {
    let mut stage = observer_stage();
    stage.env("FAKE_KEY_IN_MANIFEST", "1");
    stage.wrap_strata(
        r#"#!/usr/bin/env bash
out=""; prev=""
for a in "$@"; do [ "$prev" = -o ] && out=$a; prev=$a; done
case "$*" in
  "snapshot op-1 -o "*) echo "{\"manifest\": \"$PALETTE_API_KEY\"}" > "$out"; exit 0 ;;
esac
exec "$(dirname "$0")/fake-strata-rules" "$@"
"#,
    );
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["no-key-in-profile", "no-secret-in-run"]);
    passed(&steps, &["profile-attach", "undo-namespace"]);
}

#[test]
fn observer_sh_names_the_last_error_when_the_pod_does_not_reach_palette_and_runs_no_later_stage() {
    let mut stage = observer_stage();
    stage.env("FAKE_NO_PALETTE", "1");
    stage.env("CYCLE_TRIES", "2");
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["reaches-palette"]);
    let said = std::fs::read_to_string(stage.path("out/reaches-palette.out")).unwrap();
    assert!(
        said.contains("lastError") && said.contains("transport"),
        "{said}"
    );
    // the checks that need the page wait, and stage 3 does not need Palette
    for id in [
        "no-finding-at-baseline",
        "summary-matches-strata",
        "drift-edit",
        "wrong-key",
        "profile-create",
    ] {
        assert!(!steps.contains(id), "{id} ran:\n{steps}");
    }
    assert!(
        steps.contains("reaches-palette failed: this stage needs the page"),
        "{steps}"
    );
    passed(
        &steps,
        &["reader-can-open", "other-pod-refused", "undo-namespace"],
    );
    assert!(observer_log(&stage, "kubectl.log").contains("delete namespace strata-observer"));
    assert!(!stage.path("obs/ns.exists").exists());
}

#[test]
fn observer_sh_undoes_the_edit_in_place_and_removes_the_namespace_when_a_signal_ends_the_run() {
    let mut stage = observer_stage();
    stage.env("FAKE_DIE_AFTER_EDIT", "1");
    let (o, steps) = run_observer(&stage, &[]);
    assert!(!o.status.success(), "the signal ends the run: {steps}");
    assert!(
        !steps.contains("drift-found"),
        "the run stopped at the edit:\n{steps}"
    );
    let api = observer_log(&stage, "api.log");
    let edits: Vec<&str> = api.lines().filter(|l| l.starts_with("edit ")).collect();
    assert_eq!(
        edits,
        [
            "edit ad-1 edited: \"no\" edited: \"yes\"",
            "edit ad-1 edited: \"yes\" edited: \"no\""
        ],
        "the trap puts the version back"
    );
    assert!(!stage.path("obs/drifted").exists());
    assert!(observer_log(&stage, "kubectl.log").contains("delete namespace strata-observer"));
    assert!(!stage.path("obs/ns.exists").exists());
    assert!(
        stage.path("out/summary.md").is_file(),
        "the summary is written"
    );
}

#[test]
fn observer_sh_removes_the_profile_from_cluster_a_and_the_namespace_when_the_cluster_stays_busy() {
    let mut stage = observer_stage();
    stage.env("FAKE_NOT_RUNNING", "1");
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(2), "{steps}{}", text(&o.stderr));
    // the message of the stop is in the errors of the check that stopped the run
    let said = std::fs::read_to_string(stage.path("out/profile-attach.err")).unwrap();
    assert!(said.contains("not Running after an hour"), "{said}");
    let api = observer_log(&stage, "api.log");
    let calls: Vec<&str> = api
        .lines()
        .filter(|l| {
            l.starts_with("attach ") || l.starts_with("detach ") || l.starts_with("delete ")
        })
        .collect();
    assert_eq!(
        calls,
        ["attach c-a op-1", "detach c-a op-1", "delete op-1"],
        "{api}"
    );
    assert!(observer_log(&stage, "kubectl.log").contains("delete namespace strata-observer"));
    assert!(!stage.path("obs/ns.exists").exists());
}

#[test]
fn observer_sh_fails_the_finding_checks_when_the_edit_changes_nothing_and_still_restores_the_version()
 {
    let mut stage = observer_stage();
    stage.env("FAKE_NO_DRIFT", "1");
    stage.env("CYCLE_TRIES", "2");
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["drift-found", "drift-who"]);
    passed(
        &steps,
        &[
            "drift-edit",
            "cluster-copy-unchanged",
            "drift-undo",
            "drift-clears",
            "undo-namespace",
        ],
    );
}

#[test]
fn observer_sh_fails_when_a_route_or_the_log_shows_the_value_of_a_variable() {
    for (fault, shown) in [
        ("FAKE_LEAK", "the route /v1/events shows the value"),
        ("FAKE_LEAK_IMAGES", "the route /v1/images shows the value"),
        ("FAKE_LOG_LEAK", "the log shows the value"),
    ] {
        let mut stage = observer_stage();
        stage.env(fault, "1");
        let (o, steps) = run_observer(&stage, &[]);
        assert_eq!(
            o.status.code(),
            Some(1),
            "{fault}: {steps}{}",
            text(&o.stderr)
        );
        // the raw output holds the value, so a grep that finds nothing proves something
        passed(&steps, &["variable-in-raw"]);
        failed(&steps, &["no-value-leaves"]);
        let said = std::fs::read_to_string(stage.path("out/no-value-leaves.out")).unwrap();
        assert!(said.contains(shown), "{fault}: {said}");
    }
}

#[test]
fn observer_sh_fails_the_access_checks_when_the_reader_reads_a_secret_or_a_pod_reaches_the_page() {
    let mut stage = observer_stage();
    stage.env("FAKE_READER_SECRETS", "1");
    stage.env("FAKE_REACHED", "1");
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["reader-cannot-read", "other-pod-refused"]);
    passed(&steps, &["reader-can-open", "nobody-cannot-open"]);
}

#[test]
fn observer_sh_records_what_palette_did_to_the_machines_without_judging_it() {
    let mut stage = observer_stage();
    stage.env("FAKE_REPAVE", "1");
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let line = step_line(&steps, "no-repave");
    assert!(
        line.starts_with("SEEN") && line.ends_with("got 1"),
        "{line}"
    );
    let said = std::fs::read_to_string(stage.path("out/no-repave.out")).unwrap();
    assert!(
        said.contains("before: m-1") && said.contains("after:  m-2"),
        "{said}"
    );
}

#[test]
fn observer_sh_records_a_counter_that_does_not_build_fails_the_count_of_the_click_and_goes_on() {
    let mut stage = observer_stage();
    stage.env("FAKE_NO_GO", "1");
    let (o, steps) = run_observer(&stage, &[]);
    // the count of a cycle only records a result, but the count of a click judges one
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    let line = step_line(&steps, "requests-counted");
    assert!(
        line.starts_with("SEEN") && line.ends_with("got 1"),
        "{line}"
    );
    failed(&steps, &["ask-one-post"]);
    passed(
        &steps,
        &["drift-found", "ask-words", "diff-text", "profile-removal"],
    );
    assert!(
        !stage.path("obs/observer.args").exists(),
        "no observer runs on this machine"
    );
}

// ---- the click and the text of a diff (#647) -------------------------------------------------------

/// The output of the check `id` in the run of `stage`.
fn check_out(stage: &Stage, id: &str) -> String {
    std::fs::read_to_string(stage.path(&format!("out/{id}.out"))).unwrap()
}

/// The POST lines in the log of the counter in front of the observer that the script runs.
fn ask_posts(stage: &Stage) -> Vec<String> {
    std::fs::read_to_string(stage.path("out/ask.log"))
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("POST "))
        .map(str::to_string)
        .collect()
}

/// A run of observer.sh with the variables `vars` set. Gives the exit code, the log of the steps,
/// and the stage.
fn observer_with(vars: &[(&str, &str)]) -> (Option<i32>, String, Stage) {
    let mut stage = observer_stage();
    for (key, value) in vars {
        stage.env(key, value);
    }
    let (o, steps) = run_observer(&stage, &[]);
    (o.status.code(), steps, stage)
}

/// The uid of the add-on version in the log of the stand-in counter.
const ASK_VERSION_UID: &str = "0123456789abcdef01234567";

/// The POST line of a validate request to the add-on version, as the stand-in counter writes it.
fn ask_validate_post() -> String {
    post(&update_validate_packs_route(ASK_VERSION_UID))
}

#[test]
fn observer_sh_ask_one_post_passes_when_one_click_makes_one_post_to_the_validate_route_and_a_second_click_makes_none()
 {
    let (code, steps, stage) = observer_with(&[]);
    assert_eq!(code, Some(0), "{steps}");
    passed(&steps, &["ask-one-post"]);
    let said = check_out(&stage, "ask-one-post");
    for line in [
        "the move: addon/cilium in strata-live-profile@1.0.0",
        "the cycles, before the click: 3 requests, 0 POST",
        "the first click: 1 POST, 1 of them to the validate route",
        "the second click: 0 POST",
    ] {
        assert!(said.contains(line), "{line}:\n{said}");
    }
    // the log of the counter holds the cycles and the one POST
    assert_eq!(ask_posts(&stage), [ask_validate_post()], "{said}");
    let log = std::fs::read_to_string(stage.path("out/ask.log")).unwrap();
    assert_eq!(log.lines().count(), 4, "{log}");
    // the observer of the machine got both clicks, and the pod got the one click of ask-words
    assert_eq!(observer_log(&stage, "LOCAL.clicks").trim(), "2");
    assert_eq!(observer_log(&stage, "POD.clicks").trim(), "1");
}

#[test]
fn observer_sh_ask_one_post_runs_the_observer_of_this_checkout_behind_the_counter_with_the_records_and_the_key()
 {
    let (code, steps, stage) = observer_with(&[]);
    assert_eq!(code, Some(0), "{steps}");
    // the observer is built from the directory observer/ of the checkout, once
    let go = observer_log(&stage, "go.log");
    let build: Vec<&str> = go
        .lines()
        .filter(|l| l.contains("observer build"))
        .collect();
    assert_eq!(build.len(), 1, "{go}");
    assert!(
        build[0].starts_with("-C ") && build[0].contains("/tree/observer build -o "),
        "{build:?}"
    );
    // the flags: the cluster, the records, the short periods, and the port of the script plus 1
    let args = observer_log(&stage, "observer.args");
    let out = stage.path("out");
    for part in [
        "serve --strata ",
        "--cluster-uid c-a",
        "--content-every=1m --versions-every=5m",
        "--listen 127.0.0.1:18081",
    ] {
        assert!(args.contains(part), "{part}:\n{args}");
    }
    assert_eq!(args.lines().count(), 1, "{args}");
    assert!(
        !args.contains(OBSERVER_KEY),
        "the key is no argument: {args}"
    );
    // the state and the records are outside the directory of the run, and they are gone
    assert!(!args.contains(out.to_str().unwrap()), "{args}");
    let gone: Vec<_> = files_under(&stage.path("tmp"))
        .into_iter()
        .filter(|(path, _)| path.contains("records") || path.contains("state"))
        .collect();
    assert!(gone.is_empty(), "the files of the observer stay: {gone:?}");
    // the key is in the environment of the observer, and in no file of the run
    assert_eq!(
        observer_log(&stage, "observer.env").trim(),
        format!("PALETTE_API_KEY={OBSERVER_KEY}")
    );
    assert!(!all_text(&out).contains(OBSERVER_KEY));
    // the records are the ones of the run, in the files that the observer reads
    let meta: serde_json::Value =
        serde_json::from_str(&observer_log(&stage, "observer.meta")).unwrap();
    assert_eq!(meta["baseline"], "approved");
    assert_eq!(meta["revision"], "0123456789abcdef0123456789abcdef01234567");
    let mut names: Vec<String> = observer_log(&stage, "observer.records")
        .lines()
        .map(str::to_string)
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "meta.json",
            "strata-live-addon_1.0.0.json.gz",
            "strata-live-profile_1.0.0.json.gz"
        ]
    );
    for (name, record) in [
        ("strata-live-addon_1.0.0", "record-2.json"),
        ("strata-live-profile_1.0.0", "record-1.json"),
    ] {
        assert_eq!(
            observer_log(&stage, &format!("observer.record.{name}")),
            std::fs::read_to_string(stage.path("out").join(record)).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn observer_sh_ask_one_post_fails_when_the_clicks_make_another_count_of_posts_than_one_and_none() {
    for (posts, first, second) in [("2 0", 2, 0), ("0 0", 0, 0), ("1 1", 1, 1), ("1 3", 1, 3)] {
        let (code, steps, stage) = observer_with(&[("FAKE_ASK_POSTS", posts)]);
        assert_eq!(code, Some(1), "{posts}:\n{steps}");
        failed(&steps, &["ask-one-post"]);
        passed(&steps, &["drift-found", "diff-text", "profile-removal"]);
        let said = check_out(&stage, "ask-one-post");
        assert!(
            said.contains(&format!("the first click: {first} POST")),
            "{posts}:\n{said}"
        );
        // the check shows the POST lines that it counted
        if first + second > 0 {
            assert!(said.contains(&ask_validate_post()), "{posts}:\n{said}");
        }
        if first == 1 {
            assert!(
                said.contains(&format!("the second click: {second} POST")),
                "{posts}:\n{said}"
            );
        } else {
            assert!(
                !said.contains("the second click"),
                "{posts}: the run stops at the first click:\n{said}"
            );
        }
    }
}

#[test]
fn observer_sh_ask_one_post_fails_when_a_cycle_sends_a_post_before_the_click_and_makes_no_click() {
    let (code, steps, stage) = observer_with(&[("FAKE_ASK_POSTS_BEFORE", "1")]);
    assert_eq!(code, Some(1), "{steps}");
    failed(&steps, &["ask-one-post"]);
    let said = check_out(&stage, "ask-one-post");
    assert!(
        said.contains("the cycles, before the click: 4 requests, 1 POST"),
        "{said}"
    );
    assert!(said.contains(&ask_validate_post()), "{said}");
    assert_eq!(
        observer_log(&stage, "LOCAL.clicks"),
        "",
        "no click on the observer of the machine"
    );
}

#[test]
fn observer_sh_ask_one_post_fails_when_the_first_click_gets_no_answer_because_the_second_click_asks_again()
 {
    let (code, steps, stage) = observer_with(&[("FAKE_ASK_LOCAL", "no-answer")]);
    assert_eq!(code, Some(1), "{steps}");
    failed(&steps, &["ask-one-post"]);
    let said = check_out(&stage, "ask-one-post");
    assert!(
        said.contains("the first click: 1 POST") && said.contains("the first click got no answer"),
        "{said}"
    );
    assert!(said.contains("asks again"), "{said}");
    assert_eq!(observer_log(&stage, "LOCAL.clicks").trim(), "1");
    // ask-words records the answers and does not fail for a verdict
    passed(&steps, &["ask-words"]);
}

#[test]
fn observer_sh_ask_one_post_tries_the_next_move_when_the_click_on_the_first_gets_a_404() {
    let (code, steps, stage) = observer_with(&[("FAKE_STALE_MOVE", "1")]);
    assert_eq!(code, Some(0), "{steps}");
    passed(&steps, &["ask-one-post", "ask-words"]);
    let said = check_out(&stage, "ask-one-post");
    assert!(
        said.contains("the move: addon/cilium in strata-live-profile@1.0.0"),
        "{said}"
    );
    // the click on the stale move sent nothing to Palette: the log holds the one POST
    assert_eq!(ask_posts(&stage), [ask_validate_post()], "{said}");
    assert_eq!(observer_log(&stage, "LOCAL.clicks").trim(), "2");
}

#[test]
fn observer_sh_ask_one_post_fails_when_the_observer_of_the_machine_stops_or_lists_no_move() {
    let (code, steps, stage) = observer_with(&[("FAKE_OBSERVER_DIES", "1")]);
    assert_eq!(code, Some(1), "{steps}");
    failed(&steps, &["ask-one-post"]);
    assert!(
        check_out(&stage, "ask-one-post").contains("the observer on this machine"),
        "{}",
        check_out(&stage, "ask-one-post")
    );
    assert_eq!(observer_log(&stage, "LOCAL.clicks"), "");

    let (code, steps, stage) = observer_with(&[("FAKE_NO_MOVE", "1")]);
    assert_eq!(code, Some(1), "{steps}");
    failed(&steps, &["ask-one-post", "ask-words"]);
    let said = check_out(&stage, "ask-one-post");
    assert!(
        said.contains("lists no move to a newer pack version"),
        "{said}"
    );
    // the observer of the machine stops at the end of the check, also after a failure
    assert!(
        !stage.path("obs/LOCAL.clicks").exists() && stage.path("obs/observer.up").exists(),
        "the observer ran and got no click"
    );
}

#[test]
fn observer_sh_ask_words_records_each_verdict_with_the_code_or_the_status_and_judges_none() {
    for (verdict, words) in [
        ("no-error", "no-error: Palette gave no error"),
        (
            "refuses",
            "refuses DependencyPackUpgradeNotSupported: Palette refuses: DependencyPackUpgradeNotSupported",
        ),
        ("no-answer", "no-answer, status 403: Palette gave no answer"),
    ] {
        let (code, steps, stage) = observer_with(&[("FAKE_ASK_POD", verdict)]);
        assert_eq!(code, Some(0), "{verdict}:\n{steps}");
        passed(&steps, &["ask-words"]);
        let said = check_out(&stage, "ask-words");
        assert!(
            said.contains(&format!("the pod: {words}")),
            "{verdict}:\n{said}"
        );
        // the observer of the machine answers with no error: both answers are in the record
        assert!(
            said.contains("the observer on this machine: no-error: Palette gave no error"),
            "{verdict}:\n{said}"
        );
        // the click on the pod uses the port-forward, and it carries the header of the page
        assert_eq!(observer_log(&stage, "POD.clicks").trim(), "1", "{verdict}");
        let pod: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(stage.path("out/ask-pod.json")).unwrap())
                .unwrap();
        assert_eq!(pod["verdict"], verdict);
        let asks: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(stage.path("out/asks-pod.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(asks["asks"], serde_json::json!([pod]), "/v1/asks lists it");
    }
}

#[test]
fn observer_sh_ask_words_keeps_a_refusal_whose_message_holds_the_word_accepts() {
    // the message is the text of Palette, and the word of the API is the word of the answer
    let (code, steps, stage) = observer_with(&[("FAKE_ASK_POD", "refuses-accepts-message")]);
    assert_eq!(code, Some(0), "{steps}");
    passed(&steps, &["ask-words"]);
    let said = check_out(&stage, "ask-words");
    assert!(
        said.contains("the pod: refuses InvalidValues: Palette refuses: InvalidValues"),
        "{said}"
    );
}

#[test]
fn observer_sh_ask_words_fails_on_the_word_accepts_in_an_answer_or_in_a_route() {
    for (name, vars, holder) in [
        (
            "the pod",
            vec![("FAKE_ASK_POD", "accepts-field")],
            "ask-pod.json",
        ),
        (
            "the observer of the machine",
            vec![("FAKE_ASK_LOCAL", "accepts-field")],
            "ask-first.json",
        ),
        (
            "a summary route",
            vec![("FAKE_ACCEPTS_IN", "/v1/newer")],
            "/v1/newer",
        ),
        (
            "the list of answers",
            vec![("FAKE_ASK_POD", "accepts-field")],
            "asks-pod.json",
        ),
    ] {
        let (code, steps, stage) = observer_with(&vars);
        assert_eq!(code, Some(1), "{name}:\n{steps}");
        failed(&steps, &["ask-words"]);
        let said = check_out(&stage, "ask-words");
        assert!(
            said.contains(&format!("{holder} holds the word accepts")),
            "{name}:\n{said}"
        );
        // the checks around it still run and pass
        passed(&steps, &["diff-text", "profile-removal"]);
    }
}

#[test]
fn observer_sh_ask_words_fails_on_an_answer_without_a_verdict_or_a_code() {
    for (verdict, said_part) in [
        ("unknown", "the pod: unknown verdict maybe"),
        (
            "refuses-no-code",
            "the pod: the answer has no verdict, no code, or no status",
        ),
    ] {
        let (code, steps, stage) = observer_with(&[("FAKE_ASK_POD", verdict)]);
        assert_eq!(code, Some(1), "{verdict}:\n{steps}");
        failed(&steps, &["ask-words"]);
        let said = check_out(&stage, "ask-words");
        assert!(said.contains(said_part), "{verdict}:\n{said}");
    }
}

#[test]
fn observer_sh_diff_text_passes_when_the_detail_route_holds_the_text_of_the_edit_and_no_summary_route_does()
 {
    let (code, steps, stage) = observer_with(&[]);
    assert_eq!(code, Some(0), "{steps}");
    passed(&steps, &["diff-text"]);
    let said = check_out(&stage, "diff-text");
    assert!(
        said.contains("the detail route holds the text of the edit for addon/strata-live-config"),
        "{said}"
    );
    assert!(
        said.contains("8 summary routes hold no text of the edit"),
        "{said}"
    );
    // the answer of the detail route is the one of the pack that the finding names
    let diff: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(stage.path("out/diff-1.json")).unwrap())
            .unwrap();
    assert!(
        diff["manifests"][0]["unified"]
            .as_str()
            .unwrap()
            .contains("+edited: \"yes\""),
        "{diff}"
    );
}

#[test]
fn observer_sh_diff_text_fails_when_a_summary_route_holds_the_text_of_the_edit() {
    let (code, steps, stage) = observer_with(&[("FAKE_TEXT_LEAK", "1")]);
    assert_eq!(code, Some(1), "{steps}");
    failed(&steps, &["diff-text"]);
    let said = check_out(&stage, "diff-text");
    assert!(
        said.contains("the route /v1/events holds the text of the edit"),
        "{said}"
    );
    // the detail route did hold it, so the search of the summary routes had a text to find
    assert!(
        said.contains("the detail route holds the text of the edit for addon/strata-live-config"),
        "{said}"
    );
    passed(&steps, &["no-value-leaves", "ask-words"]);
}

#[test]
fn observer_sh_diff_text_fails_when_the_detail_route_holds_no_text_of_the_edit() {
    let (code, steps, stage) = observer_with(&[("FAKE_NO_DIFF_TEXT", "1")]);
    assert_eq!(code, Some(1), "{steps}");
    failed(&steps, &["diff-text"]);
    let said = check_out(&stage, "diff-text");
    assert!(
        said.contains("the detail route holds no text of the edit for addon/strata-live-config"),
        "{said}"
    );
    assert!(!said.contains("summary routes hold no text"), "{said}");
}

#[test]
fn the_page_of_live_runs_names_each_new_check_of_observer_sh_and_of_observer_role_sh_with_its_result()
 {
    for (script, ids) in [
        (
            "observer.sh",
            vec!["ask-one-post", "ask-words", "diff-text"],
        ),
        (
            "observer-role.sh",
            vec![
                "validate-body",
                "control-validate-packs",
                "role-validate-packs",
            ],
        ),
    ] {
        let in_script = script_check_ids(script);
        let page = page_section(&book_file(LIVE_RUNS_PAGE), &format!("## {script}"));
        let on_page = page_check_ids(script);
        for id in ids {
            assert!(in_script.iter().any(|i| i == id), "{script} lacks {id}");
            assert!(on_page.iter().any(|i| i == id), "the page lacks {id}");
            rows_with_a_result(&page, &[format!("| `{id}` |").as_str()]);
        }
    }
    // the two checks that the lead named with `?` or 0
    let source = repo_file("examples/live/observer.sh");
    for id in ["ask-one-post", "ask-words", "diff-text"] {
        assert!(source.contains(&format!("check {id} 0 ")), "{id} expects 0");
    }
    assert!(
        repo_file("examples/live/observer-role.sh").contains("check role-validate-packs ? "),
        "the request of the role is a check with ?"
    );
}

#[test]
fn observer_sh_takes_the_image_by_its_tag_or_its_digest_and_refuses_a_name_with_neither() {
    let mut stage = observer_stage();
    stage.env(
        "OBSERVER_IMAGE",
        "ghcr.io/como-technologies/strata-observer@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
    );
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    let kustomization = std::fs::read_to_string(stage.path("out/kustomization.yaml")).unwrap();
    assert!(
        kustomization.contains("newName: ghcr.io/como-technologies/strata-observer\n")
            && kustomization.contains("digest: sha256:0123456789abcdef"),
        "{kustomization}"
    );
    assert!(!kustomization.contains("newTag"), "{kustomization}");

    let mut stage = observer_stage();
    stage.env(
        "OBSERVER_IMAGE",
        "registry.example.com:5000/strata-observer",
    );
    let (o, _) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("OBSERVER_IMAGE needs a tag or a digest"),
        "{}",
        text(&o.stderr)
    );
    assert!(
        observer_log(&stage, "kubectl.log").is_empty(),
        "nothing ran in the cluster"
    );
}

#[test]
fn observer_sh_keeps_the_install_for_a_resume_when_keep_is_1_and_refuses_a_stage_that_does_not_exist()
 {
    let mut stage = observer_stage();
    stage.env("FAKE_NO_PALETTE", "1");
    stage.env("CYCLE_TRIES", "2");
    stage.env("KEEP", "1");
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    assert!(!observer_log(&stage, "kubectl.log").contains("delete namespace"));
    assert!(stage.path("obs/ns.exists").exists(), "the install stays");

    let stage = observer_stage();
    let (o, _) = run_observer(&stage, &["8"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stdout).contains("examples/live/observer.sh [FROM_STAGE]"),
        "{}",
        text(&o.stdout)
    );
}

#[test]
fn observer_sh_fails_the_first_sight_check_when_a_restart_keeps_the_state_and_restores_the_version()
{
    let mut stage = observer_stage();
    stage.env("FAKE_STATE_KEPT", "1");
    let (o, steps) = run_observer(&stage, &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["first-seen-starts-again"]);
    passed(
        &steps,
        &["restart-keeps-working", "drift-clears", "undo-namespace"],
    );
    let api = observer_log(&stage, "api.log");
    let edits = api.lines().filter(|l| l.starts_with("edit ")).count();
    assert_eq!(edits, 4, "two edits and two undos: {api}");
    assert!(!stage.path("obs/drifted").exists());
}

// ---- the chart of the observer with no login (#732) ------------------------------------------------

/// The registry of observer-chart.sh, as Palette serves it. Palette makes it with the uid `reg-c`.
/// A sync ends with the status Completed, and the packs of the registry hold the chart. The registry
/// answers a read until a DELETE of it, and HTTP 404 after it.
fn chart_stage() -> Stage {
    let stage = Stage::new(serde_json::json!({}));
    let registry = oci_registry_route("reg-c", "basic");
    let sync = registry_sync_route(&registry);
    stage.route(&oci_registries_route("basic"), r#"{"uid":"reg-c"}"#);
    stage.route(&sync, "{}");
    let routes = stage.path("routes");
    executable(
        &routes.join(format!(
            "{}.sh",
            Stage::route_key(&registry_sync_status_route(&registry))
        )),
        &format!(
            r#"#!/usr/bin/env bash
if [ -f "$FAKE_ROUTES/{sent}.request" ]; then
  echo '{{"status":"Completed","lastRunTime":"2026-11-11T10:05:00Z","lastSyncedTime":"2026-11-11T10:05:00Z","message":""}}'
else
  echo '{{"status":"Completed","lastRunTime":"2026-11-11T10:00:00Z","message":""}}'
fi
"#,
            sent = Stage::sent_key(Method::Post.as_str(), &sync)
        ),
    );
    let key = Stage::route_key(&registry);
    executable(
        &routes.join(format!("{key}.sh")),
        &format!(
            r#"#!/usr/bin/env bash
deletes=$(grep -c '^DELETE {registry}$' "$FAKE_LOG")
if [ "$deletes" -gt 1 ] || {{ [ "$deletes" = 1 ] && [ "$(tail -n 1 "$FAKE_LOG")" != "DELETE {registry}" ]; }}; then
  echo 404 > "$FAKE_ROUTES/{key}.status"
fi
echo '{{"metadata":{{"name":"strata-live-observer-chart","uid":"reg-c"}}}}'
"#
        ),
    );
    stage.route(
        PACKS,
        &pack_listing_answer(serde_json::json!([
            {"spec": {"name": "strata-observer", "version": "0.32.2", "registryUid": "reg-c"}}]))
        .to_string(),
    );
    stage
}

#[test]
fn observer_chart_sh_makes_a_registry_with_no_login_syncs_it_finds_the_chart_and_deletes_it() {
    let stage = chart_stage();
    let (o, steps) = stage.run("observer-chart.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert_eq!(
        check_ids(&steps),
        [
            "registry-no-login",
            "sync-no-login",
            "chart-no-login",
            "registry-gone"
        ],
        "{steps}"
    );
    for id in ["registry-no-login", "sync-no-login", "chart-no-login"] {
        seen(&steps, &[id]);
        assert!(step_line(&steps, id).ends_with("got 0"), "{id}:\n{steps}");
    }
    passed(&steps, &["registry-gone"]);

    // the body of the create holds the auth type noAuth, and no user and no password
    let sent = stage.sent(Method::Post.as_str(), &oci_registries_route("basic"));
    assert_eq!(sent.len(), 1, "{sent:?}");
    let spec = &sent[0]["spec"];
    assert_eq!(spec["endpoint"], "https://ghcr.io/orgs/como-technologies");
    assert_eq!(spec["baseContentPath"], "charts");
    assert_eq!(spec["providerType"], "helm");
    assert_eq!(spec["isSyncSupported"], true);
    assert_eq!(spec["auth"]["type"], "noAuth");
    for field in ["username", "password", "token"] {
        assert!(spec["auth"].get(field).is_none(), "{field}: {spec}");
    }
    let name = sent[0]["metadata"]["name"].as_str().unwrap();
    assert!(
        name.starts_with("strata-live-observer-chart-"),
        "the name holds a random suffix: {name}"
    );
    // the registry is of the tenant: the create and the delete name no project
    for sent in [
        Stage::sent_key(Method::Post.as_str(), &oci_registries_route("basic")),
        Stage::sent_key("DELETE", &oci_registry_route("reg-c", "basic")),
    ] {
        let request =
            std::fs::read_to_string(stage.path(&format!("routes/{sent}.request"))).unwrap();
        assert!(!request.contains(PROJECT_UID_HEADER), "{sent}:\n{request}");
    }
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    let sync = format!(
        "{} {}",
        Method::Post,
        registry_sync_route(&oci_registry_route("reg-c", "basic"))
    );
    assert!(calls.lines().any(|l| l == sync), "{calls}");
    let chart = std::fs::read_to_string(stage.path("out/chart-no-login.out")).unwrap();
    assert!(
        chart.contains("\"version\": \"0.32.2\""),
        "the output names the version: {chart}"
    );
}

#[test]
fn observer_chart_sh_records_a_refusal_of_the_create_with_its_code_and_deletes_nothing() {
    let stage = chart_stage();
    let create = Stage::route_key(&oci_registries_route("basic"));
    std::fs::write(
        stage.path(&format!("routes/{create}")),
        r#"{"code":"InvalidRegistryCredentials","message":"the registry refused the read"}"#,
    )
    .unwrap();
    std::fs::write(stage.path(&format!("routes/{create}.status")), "500").unwrap();
    let (o, steps) = stage.run("observer-chart.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert_eq!(
        check_ids(&steps),
        ["registry-no-login", "registry-gone"],
        "{steps}"
    );
    assert!(
        !step_line(&steps, "registry-no-login").ends_with("got 0"),
        "{steps}"
    );
    let said = std::fs::read_to_string(stage.path("out/registry-no-login.err")).unwrap();
    assert!(said.contains("InvalidRegistryCredentials"), "{said}");
    passed(&steps, &["registry-gone"]);
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(!calls.contains("DELETE"), "{calls}");
}

#[test]
fn observer_chart_sh_records_a_registry_with_no_chart_and_deletes_it() {
    let stage = chart_stage();
    stage.route(
        PACKS,
        &pack_listing_answer(serde_json::json!([])).to_string(),
    );
    let (o, steps) = stage.run("observer-chart.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(
        step_line(&steps, "sync-no-login").ends_with("got 0"),
        "{steps}"
    );
    assert!(
        step_line(&steps, "chart-no-login").ends_with("got 1"),
        "{steps}"
    );
    passed(&steps, &["registry-gone"]);
    let calls = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    let delete = format!("DELETE {}", oci_registry_route("reg-c", "basic"));
    assert!(calls.lines().any(|l| l == delete), "{calls}");
}

#[test]
fn observer_chart_sh_fails_when_the_registry_stays() {
    let stage = chart_stage();
    // the registry answers each read, also after the DELETE
    let key = Stage::route_key(&oci_registry_route("reg-c", "basic"));
    executable(
        &stage.path(&format!("routes/{key}.sh")),
        "#!/usr/bin/env bash\necho '{\"metadata\":{\"uid\":\"reg-c\"}}'\n",
    );
    let (o, steps) = stage.run("observer-chart.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(&steps, &["registry-gone"]);
}

#[test]
fn the_page_of_live_runs_names_each_check_of_observer_chart_sh() {
    assert_page_names_each_check("observer-chart.sh");
    // the three questions to Palette record a result and judge none
    let source = repo_file("examples/live/observer-chart.sh");
    for id in ["registry-no-login", "sync-no-login", "chart-no-login"] {
        assert!(
            source.contains(&format!("check {id} ? ")),
            "{id} is a check with ?"
        );
    }
    assert!(source.contains("check registry-gone 0 "));
}

// ---- the least role of the key of the observer (#645) ----------------------------------------------

/// A `strata` that logs each call with the name of the key it read. The name is `role` for the
/// second key, and `lab` for the key of the example. A real key never appears in the log.
///
/// `strata preflight` prints `$FAKE_STRATA/preflight-<name>.json`, the report for that key, and
/// exits 2 when a check of it gave an error, as strata-preflight does.
const FAKE_STRATA_ROLE: &str = r#"#!/usr/bin/env bash
who=lab; [ "${PALETTE_API_KEY:-}" = role-k ] && who=role
echo "$who $*" >> "$FAKE_STRATA/keys"
if [ "$1" = preflight ]; then
  cat "$FAKE_STRATA/preflight-$who.json"
  ! grep -q '"verdict":"error"' "$FAKE_STRATA/preflight-$who.json" || exit 2
  exit 0
fi
exec "$(dirname "$0")/fake-strata-rules" "$@"
"#;

/// The rules of the validate route of the create that `observer-role.sh` runs on cluster A.
const OBSERVER_ROLE_PREFLIGHT_RULES: [&str; 3] =
    ["palette-validate", "worker-cpu-floor", "pack-dependency"];

/// The report of strata-preflight for the rules of the validate route, each with `verdict` and
/// `messages`.
fn observer_role_preflight(verdict: &str, message: Option<&str>) -> String {
    let checks: Vec<serde_json::Value> = OBSERVER_ROLE_PREFLIGHT_RULES
        .iter()
        .map(|id| serde_json::json!({"id": id, "verdict": verdict, "messages": message.map_or(vec![], |m| vec![m])}))
        .collect();
    serde_json::json!({"schema": "strata-preflight/1", "checks": checks}).to_string()
}

/// The requests of the cycles that `observer-role.sh` sends, by their names in the script. They
/// read cluster A, the add-on version `ad-1`, and the pack of its record.
fn observer_role_routes() -> [(&'static str, String); 16] {
    let record = observer_role_record();
    let pack = &record["packs"][0];
    let (name, registry) = (
        pack["name"].as_str().unwrap(),
        pack["registryUid"].as_str().unwrap(),
    );
    [
        ("cluster", cluster_route("c-a")),
        ("cluster-manifests", cluster_manifests_route("c-a")),
        ("cluster-variables", cluster_variables_route("c-a")),
        ("cluster-rbacs", cluster_rbacs_route("c-a")),
        ("cluster-namespaces", cluster_namespaces_route("c-a")),
        ("notifications", cluster_notifications_route("c-a")),
        ("profile", profile_route("ad-1")),
        ("profile-manifests", manifests_route("ad-1")),
        ("profile-variables", variables_route("ad-1")),
        (
            "audits",
            profile_audits_route("ad-1", "2020-01-01T00:00:00Z"),
        ),
        ("registries", REGISTRY_LISTING.to_string()),
        (
            "registry-pack-summary",
            registry_summary_route(RegistryKind::Pack),
        ),
        (
            "registry-helm-summary",
            registry_summary_route(RegistryKind::Helm),
        ),
        (
            "registry-oci-summary",
            registry_summary_route(RegistryKind::Oci),
        ),
        ("packs", pack_listing_route(name)),
        ("pack-tags", pack_entity_route(name, registry)),
    ]
}

/// The path of the validate request that `observer-role.sh` sends, for the add-on version `ad-1`.
fn observer_role_validate_route() -> String {
    update_validate_packs_route("ad-1")
}

/// The record of the add-on version, as strata writes it: one pack with values and one manifest. The
/// record holds more than the validate body takes, such as the hashes.
fn observer_role_record() -> serde_json::Value {
    serde_json::json!({
        "schema": "strata-snapshot/1",
        "source": {"uid": "ad-1", "name": "strata-live-addon", "version": "1.0.0", "type": "add-on",
                   "cloudType": "all"},
        "packs": [{
            "key": "addon/cert-manager", "layer": "addon", "name": "cert-manager", "type": "spectro",
            "tag": "1.21.1", "version": "1.21.1", "packUid": "pk-1", "registryUid": "reg-1",
            "values": "installCRDs: true\n", "valuesHash": "h-1",
            "manifests": [{"name": "config", "uid": "m-1", "digest": "d-1",
                           "content": "edited: \"no\"\n", "contentHash": "c-1"}],
        }],
    })
}

/// The body that the validate request must carry for `observer_role_record`: the shape that the
/// click of the observer sends.
fn observer_role_validate_body() -> serde_json::Value {
    serde_json::json!({
        "cloudType": "all", "type": "add-on",
        "packs": [{
            "name": "cert-manager", "tag": "1.21.1", "uid": "pk-1", "registryUid": "reg-1",
            "type": "spectro", "layer": "addon", "values": "installCRDs: true\n",
            "manifests": [{"name": "config", "content": "edited: \"no\"\n"}],
        }],
    })
}

/// A stage of `observer-role.sh`: Palette answers each request to the key of the example. The
/// registry listing names `Public Repo`, and the validate route takes the add-on version.
fn observer_role_stage() -> Stage {
    let mut stage = baseline_stage();
    stage.wrap_strata(FAKE_STRATA_ROLE);
    for (_, path) in observer_role_routes() {
        stage.route(&path, "{}");
    }
    stage.route(
        &observer_role_validate_route(),
        &no_pack_results().to_string(),
    );
    stage.strata("snapshot ad-1 -o *", 0, &observer_role_record().to_string());
    stage.route(
        REGISTRY_LISTING,
        r#"{"items":[{"name":"Public Repo","uid":"reg-1"}]}"#,
    );
    stage.env("OBSERVER_ROLE", "Project Viewer");
    stage.env("OBSERVER_ROLE_KEY", "role-k");
    // the rules of the validate route of the create pass with both keys
    for who in ["lab", "role"] {
        std::fs::write(
            stage.path(&format!("strata/preflight-{who}.json")),
            observer_role_preflight("passed", None),
        )
        .unwrap();
    }
    stage
}

/// #619: stage 3 runs the palette tier of preflight on cluster A with both keys. With the key of the
/// example, no check gives an error. With the key of the role, the check records each verdict and
/// message. A role with no `cluster.create` gets the 403 of the validate route of the create.
#[test]
fn observer_role_sh_stage_3_records_what_the_validate_route_of_the_create_answers_the_role() {
    let stage = observer_role_stage();
    let denied = format!(
        "{} failed with HTTP 403: {}",
        post(&aws_validate_route()),
        error_body(
            Denial::Route.as_str(),
            &access_denied_message("cluster.create", EACH_SCOPE),
        )
    );
    std::fs::write(
        stage.path("strata/preflight-role.json"),
        observer_role_preflight("error", Some(&denied)),
    )
    .unwrap();
    let (o, steps) = stage.run("observer-role.sh", &["3"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(&steps, &["preflight-control-validate"]);
    seen(&steps, &["preflight-role-validate"]);
    let said = std::fs::read_to_string(stage.path("out/preflight-role-validate.out")).unwrap();
    for id in OBSERVER_ROLE_PREFLIGHT_RULES {
        assert!(
            said.lines().any(|l| l == format!("{id} error: {denied}")),
            "{id} in:\n{said}"
        );
    }
    let line = step_line(&steps, "preflight-role-validate");
    assert!(
        line.ends_with("got 1"),
        "an error is recorded as 1:\n{steps}"
    );
    // each run reads cluster A with its own key, and no file of the run holds the key
    let keys = std::fs::read_to_string(stage.path("strata/keys")).unwrap();
    let rules: String = OBSERVER_ROLE_PREFLIGHT_RULES
        .iter()
        .map(|id| format!(" --rule {id}"))
        .collect();
    for who in ["lab", "role"] {
        let call = format!("{who} preflight cluster:c-a --tier palette{rules} --json --quiet");
        assert!(keys.lines().any(|l| l == call), "{call} in:\n{keys}");
    }
    for (name, body) in files_under(&stage.path("out")) {
        assert!(!body.contains("role-k"), "{name} holds the key");
    }
}

#[test]
fn observer_role_sh_records_the_answer_of_each_request_to_the_key_of_the_role() {
    let stage = observer_role_stage();
    let routes = observer_role_routes();
    let (_, audits) = routes.iter().find(|(name, _)| *name == "audits").unwrap();
    // the second key lacks the permission of the audit log: Palette refuses the whole route
    stage.route_as(
        audits,
        "role-k",
        403,
        &error_body(Denial::Route.as_str(), "no audit.list"),
    );
    let (o, steps) = stage.run("observer-role.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    for (name, path) in routes {
        assert!(
            has_verdict(&steps, "PASS", &format!("control-{name}")),
            "control-{name} passes:\n{steps}"
        );
        seen(&steps, &[&format!("role-{name}")]);
        // the request has the query of the route helper too
        let query = path.split_once('?').map_or("", |(_, q)| q);
        let request = last_request(&stage, Method::Get.as_str(), &path);
        assert!(
            request.starts_with(&format!("query={query}\n")),
            "{name}: {request}"
        );
    }
    let said = |id: &str| std::fs::read_to_string(stage.path(&format!("out/{id}.out"))).unwrap();
    assert_eq!(
        said("role-audits").trim(),
        format!("HTTP 403 {}", Denial::Route.as_str())
    );
    assert_eq!(said("role-cluster").trim(), "HTTP 200");
    let line = step_line(&steps, "role-audits");
    assert!(
        line.starts_with("SEEN") && line.ends_with("got 1"),
        "a refusal is recorded as a failed request:\n{steps}"
    );
    passed(
        &steps,
        &[
            "command-record",
            "command-control-verify",
            "command-control-cluster",
        ],
    );
    seen(
        &steps,
        &[
            "command-role-verify",
            "command-role-cluster",
            "command-control-behind",
            "command-role-behind",
        ],
    );
}

#[test]
fn observer_role_sh_gives_the_second_key_to_strata_in_the_environment_and_saves_it_nowhere() {
    let stage = observer_role_stage();
    let (o, steps) = stage.run("observer-role.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    let keys = std::fs::read_to_string(stage.path("strata/keys")).unwrap();
    for call in [
        "role verify addon.json --who",
        "role snapshot cluster:c-a -o cluster-role.json",
        "role behind addon.json --no-impact --json --compact",
        "lab verify addon.json --who",
    ] {
        assert!(keys.lines().any(|l| l == call), "{call} in:\n{keys}");
    }
    // the key is in no argument of a request, in no file of the run, and in no output
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(!curl.contains("role-k"), "{curl}");
    for (name, body) in files_under(&stage.path("out")) {
        assert!(!body.contains("role-k"), "{name} holds the key");
    }
    assert!(!text(&o.stdout).contains("role-k") && !text(&o.stderr).contains("role-k"));
}

#[test]
fn observer_role_sh_stops_before_any_request_when_it_has_no_key_or_no_role_name() {
    for missing in ["OBSERVER_ROLE_KEY", "OBSERVER_ROLE"] {
        let mut stage = observer_role_stage();
        stage.env.retain(|(k, _)| k != missing);
        let (o, steps) = stage.run("observer-role.sh", &[]);
        assert_eq!(o.status.code(), Some(2), "{missing}");
        assert!(
            text(&o.stderr).contains("could not check"),
            "{}",
            text(&o.stderr)
        );
        assert!(steps.is_empty(), "no stage ran: {steps}");
        assert!(!stage.path("routes/sent").exists(), "no request to Palette");
    }
}

#[test]
fn observer_role_sh_sends_the_validate_request_with_the_body_of_the_record_with_both_keys() {
    let stage = observer_role_stage();
    let (o, steps) = stage.run("observer-role.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(&steps, &["validate-body", "control-validate-packs"]);
    seen(&steps, &["role-validate-packs"]);
    // one POST for each key, and each carries the body that a record gives
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    let posts: Vec<&str> = curl.lines().filter(|l| l.starts_with("POST ")).collect();
    let want_post = post(&observer_role_validate_route());
    assert_eq!(posts, [want_post.as_str(), want_post.as_str()], "{curl}");
    let sent = stage.sent(Method::Post.as_str(), &observer_role_validate_route());
    let want_body = observer_role_validate_body();
    assert_eq!(sent, [want_body.clone(), want_body], "{sent:?}");
    // the record is the one of the add-on version, taken with the key of the example
    let keys = std::fs::read_to_string(stage.path("strata/keys")).unwrap();
    assert!(
        keys.lines().any(|l| l == "lab snapshot ad-1 -o addon.json"),
        "{keys}"
    );
    let said = |id: &str| std::fs::read_to_string(stage.path(&format!("out/{id}.out"))).unwrap();
    assert_eq!(said("control-validate-packs").trim(), "HTTP 200");
    assert_eq!(said("role-validate-packs").trim(), "HTTP 200");
}

#[test]
fn observer_role_sh_records_the_refusal_of_the_validate_request_to_the_role_and_judges_none_of_it()
{
    for (status, code) in [
        (403, Denial::Route.as_str()),
        (500, "InternalError"),
        (422, ""),
    ] {
        let stage = observer_role_stage();
        let body = if code.is_empty() {
            "{}".to_string()
        } else {
            error_body(code, "no validate")
        };
        stage.route_as(&observer_role_validate_route(), "role-k", status, &body);
        let (o, steps) = stage.run("observer-role.sh", &[]);
        assert_eq!(o.status.code(), Some(0), "{status}:\n{steps}");
        passed(&steps, &["control-validate-packs"]);
        let line = step_line(&steps, "role-validate-packs");
        assert!(
            line.starts_with("SEEN") && line.ends_with("got 1"),
            "a refusal is recorded as a failed request:\n{steps}"
        );
        let said = std::fs::read_to_string(stage.path("out/role-validate-packs.out")).unwrap();
        assert_eq!(said.trim(), format!("HTTP {status} {code}").trim());
    }
}

#[test]
fn observer_role_sh_fails_the_validate_request_of_the_example_key_when_palette_refuses_it() {
    let stage = observer_role_stage();
    stage.route_as(
        &observer_role_validate_route(),
        "k",
        400,
        r#"{"code":"ShouldNotBeEmpty"}"#,
    );
    let (o, steps) = stage.run("observer-role.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}\n{}", text(&o.stderr));
    failed(&steps, &["control-validate-packs"]);
    passed(&steps, &["validate-body", "control-cluster"]);
    let said = std::fs::read_to_string(stage.path("out/control-validate-packs.out")).unwrap();
    assert_eq!(said.trim(), "HTTP 400 ShouldNotBeEmpty");
}

#[test]
fn observer_role_sh_fails_the_body_check_and_sends_no_post_when_strata_gives_no_record() {
    let stage = observer_role_stage();
    // the only rule of the stage fails, and it writes no record for the add-on version
    std::fs::write(
        stage.path("strata/rules"),
        "snapshot ad-1 -o *\t3\tanswer-1\terr\n",
    )
    .unwrap();
    let (o, steps) = stage.run("observer-role.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}\n{}", text(&o.stderr));
    failed(&steps, &["validate-body", "control-validate-packs"]);
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(!curl.contains("POST "), "no POST without a body:\n{curl}");
}

/// A `strata` for who.sh stage 3. It knows the key `noaudit-k`, which cannot read the audit log:
/// the verdict stays, and `--who` says that it could not read the log. Each call goes to the log
/// `calls` with the key that it got.
const FAKE_STRATA_NO_AUDIT: &str = r#"#!/usr/bin/env bash
echo "key=${PALETTE_API_KEY:-} $*" >> "$FAKE_STRATA/calls"
refused=; [ "${PALETTE_API_KEY:-}" = noaudit-k ] && refused=1
case "$*" in
  "snapshot prof-1 -o noaudit.json") echo '{"source":{"fetchedAt":"2026-11-04T09:00:00Z"}}' > noaudit.json ;;
  "verify noaudit.json --who")
    if [ -n "$refused" ]; then
      echo 'DRIFT: published version strata-live-addon@1.0.0 differs'
      echo 'who: not read: HTTP 403: AccessDenied: audit.list operation is not permitted'
      exit 1
    fi ;;
  "verify noaudit.json --who --json")
    if [ -n "$refused" ]; then
      echo '{"verify":{"status":"drifted","whoError":"HTTP 403: {\"code\":\"AccessDenied\"}"}}'
      exit 1
    fi ;;
esac
exit 0
"#;

/// A stage of who.sh whose add-on version is `prof-1`. The manifest of the version says what the
/// last `PUT` sent, so that an edit and its undo both find their text.
fn no_audit_stage() -> Stage {
    let stage = Stage::new(serde_json::json!({}));
    stage.command("fake-strata", FAKE_STRATA_NO_AUDIT);
    let routes = stage.path("routes");
    addon_profile_routes(&routes);
    let put = Stage::sent_key("PUT", &profile_route("prof-1"));
    executable(
        &routes.join(format!(
            "{}.sh",
            Stage::route_key(&manifests_route("prof-1"))
        )),
        &format!(
            r#"#!/usr/bin/env bash
content='edited: "no"'
sent="$FAKE_ROUTES/{put}"
[ -f "$sent" ] && content=$(jq -r '.spec.template.packs[0].manifests[0].content' "$sent")
jq -n --arg c "$content" '{{metadata: {{}}, spec: {{packs: [{{metadata: {{}}, spec: {{name: "config", manifests: [{{name: "config", uid: "m-1", digest: "d", content: $c}}]}}}}]}}}}'
"#
        ),
    );
    // stage 1 saved the uid of the version in an earlier run
    std::fs::create_dir_all(stage.path("out")).unwrap();
    std::fs::write(stage.path("out/ids.env"), "AD=prof-1\n").unwrap();
    stage
}

#[test]
fn who_sh_stage_3_makes_sure_that_a_key_with_no_audit_permission_keeps_the_verdict() {
    let mut stage = no_audit_stage();
    stage.env("STRATA_LIVE_NO_AUDIT_KEY", "noaudit-k");

    let (o, steps) = stage.run("who.sh", &["3"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(!steps.contains("FAIL"), "{steps}");
    passed(
        &steps,
        &[
            "noaudit-record",
            "noaudit-edit",
            "noaudit-who",
            "noaudit-who-verdict",
            "noaudit-who-says",
            "noaudit-who-json",
            "noaudit-undo",
            "noaudit-restored",
        ],
    );
    // the key is for the two reads of the verdict, and the edit and the record use the key of the lab
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    assert_eq!(
        calls
            .lines()
            .filter(|l| !l.ends_with("--version"))
            .collect::<Vec<_>>(),
        [
            "key=k snapshot prof-1 -o noaudit.json",
            "key=noaudit-k verify noaudit.json --who",
            "key=noaudit-k verify noaudit.json --who --json",
            "key=k verify noaudit.json",
        ]
    );
    // the edit and its undo each sent one PUT
    let texts: Vec<_> = stage
        .sent("PUT", &profile_route("prof-1"))
        .iter()
        .map(|b| b["spec"]["template"]["packs"][0]["manifests"][0]["content"].clone())
        .collect();
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert_ne!(texts[0], texts[1], "the undo puts the text back: {texts:?}");
    let printed = format!("{}{}", text(&o.stdout), text(&o.stderr));
    assert!(
        !printed.contains("noaudit-k"),
        "the key is not printed: {printed}"
    );
    for (name, content) in files_under(&stage.path("out")) {
        assert!(!content.contains("noaudit-k"), "{name} holds the key");
    }
}

#[test]
fn who_sh_stage_3_fails_the_check_of_the_verdict_when_the_key_still_reads_the_audit_log() {
    let mut stage = no_audit_stage();
    // a key that reads the log: the fake gives no refusal to it
    stage.env("STRATA_LIVE_NO_AUDIT_KEY", "reader-k");

    let (o, steps) = stage.run("who.sh", &["3"]);
    assert_eq!(o.status.code(), Some(1), "{steps}{}", text(&o.stderr));
    failed(
        &steps,
        &["noaudit-who", "noaudit-who-says", "noaudit-who-json"],
    );
}

#[test]
fn who_sh_stage_3_records_nothing_and_says_so_without_the_key() {
    let stage = no_audit_stage();

    let (o, steps) = stage.run("who.sh", &["3"]);
    assert_eq!(o.status.code(), Some(0), "{steps}{}", text(&o.stderr));
    assert!(steps.contains("STRATA_LIVE_NO_AUDIT_KEY"), "{steps}");
    assert!(!steps.contains("noaudit-"), "{steps}");
    // only the report of the run asks strata for its version
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap_or_default();
    assert!(
        calls.lines().all(|l| l.ends_with("--version")),
        "no call to strata without the key: {calls}"
    );
}

/// A recipe of the justfile runs a script of `examples/live/` by its path, so Git must record the
/// script with the mode 100755. With the mode 100644, the recipe stops with "Permission denied".
/// The tests run each script with `bash`, so only this test sees the fault.
#[test]
fn each_script_of_the_live_example_that_a_recipe_runs_has_the_mode_100755_in_git() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let listing = git(
        root,
        &[
            "-c",
            "safe.directory=*",
            "ls-files",
            "-s",
            "--",
            "examples/live",
        ],
    )
    .stdout;
    let listing = text(&listing);
    // a line of the listing: `<mode> <hash> <stage>\t<path>`
    let modes: std::collections::BTreeMap<&str, &str> = listing
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(info, path)| (path, info.split(' ').next().unwrap_or_default()))
        .collect();

    let justfile = repo_file("justfile");
    let run: std::collections::BTreeSet<&str> = code_lines(&justfile)
        .flat_map(str::split_whitespace)
        .filter(|word| word.starts_with("examples/live/") && word.ends_with(".sh"))
        .collect();
    assert!(
        run.contains("examples/live/observer-up.sh"),
        "the scan finds the scripts of the recipes: {run:?}"
    );

    let wrong: Vec<String> = run
        .iter()
        .filter(|path| modes.get(*path) != Some(&"100755"))
        .map(|path| format!("{path}: {}", modes.get(*path).unwrap_or(&"not in Git")))
        .collect();
    assert!(
        wrong.is_empty(),
        "a recipe runs these scripts, and Git does not record them as 100755 \
         (git update-index --chmod=+x <file>): {wrong:?}"
    );
}

// ---- export.sh -------------------------------------------------------------------------------------

/// A stage of `export.sh` 4 for the version `aws-stack@1.2.0`, whose download holds `packs`. The
/// record names the Kubernetes pack at `1.36.2`, the CSI pack of a private registry, and a manifest
/// pack. It also names the chart `nginx` of a Helm registry at `15.0.0`.
fn download_stage(packs: &[DownloadPack]) -> Stage {
    let mut stage = Stage::new(serde_json::json!({}));
    stage.env("PROFILES", "aws-stack@1.2.0");
    stage.strata(
        "snapshot aws-stack@1.2.0 -q -o aws-stack.version.json",
        0,
        r#"{"source":{"uid":"u-1"},"root":"sha256:r1","packs":[
            {"name":"kubernetes","type":"spectro","version":"1.36.2","hash":{"node":"n1"}},
            {"name":"csi-aws-ebs","type":"spectro","version":"1.65.0"},
            {"name":"platform-rules","type":"manifest","version":"1.0.0"},
            {"name":"nginx","type":"helm","version":"15.0.0","hash":{"identity":"i4","upstream":"u4","node":"n4"}}]}"#,
    );
    let file = profile_download("u-1", "aws-stack", packs);
    stage.route_file(&download_route("u-1"), &file, FILE_FOR_JSON);
    stage
}

/// The answer of Palette to a request for a file that accepts JSON alone, as the export shows.
const FILE_FOR_JSON: &[u8] = br#"{"Reader":{}}"#;

/// The packs of the download of `aws-stack@1.2.0`. The `pack.json` of the archive of the Kubernetes
/// pack names `built`. The CSI pack has no archive, and the manifest pack has none. The chart
/// `nginx` of a Helm registry is the last pack, and its `Chart.yaml` names its version.
fn downloaded(built: &str) -> Vec<DownloadPack<'_>> {
    let none = |name, version, kind, private| DownloadPack {
        name,
        version,
        kind,
        private,
        archive: None,
        manifests: &[],
    };
    vec![
        DownloadPack {
            archive: Some(pack_archive(
                "kubernetes",
                built,
                "k8s",
                "kubernetes-0123456789ab",
                &[("values.yaml", "pack: {}\n")],
            )),
            ..none("kubernetes", "1.36.2", PackType::Spectro, false)
        },
        none("csi-aws-ebs", "1.65.0", PackType::Spectro, true),
        DownloadPack {
            manifests: &[("extra-rules", "kind: ConfigMap\n")],
            ..none("platform-rules", "1.0.0", PackType::Manifest, false)
        },
        DownloadPack {
            archive: Some(chart_archive(
                "nginx",
                &[("Chart.yaml", &chart_file("nginx", "15.0.0", None))],
            )),
            ..none("nginx", "15.0.0", PackType::Helm, false)
        },
    ]
}

/// The line of the check `id` in `steps` records the exit `code`: the check judges nothing.
fn seen_with(steps: &str, id: &str, code: i32) {
    let line = step_line(steps, id);
    assert!(
        line.starts_with("SEEN ") && line.ends_with(&format!("got {code}")),
        "{id}: {steps}"
    );
}

/// Stage 4 records the file of each chart of a Helm registry (#817, #828). A chart has one top
/// folder and no `pack.json`, and its `Chart.yaml` names the version of its entry. A file that is
/// no archive gets its size and its start on one line, such as the error answer of the host. The
/// check exits 1 for a chart that names another version, and for a chart with `pack.json`. It
/// also exits 1 for a file that is no archive, and for a download with no chart.
#[test]
fn export_sh_stage_4_records_the_file_of_each_chart_of_a_helm_registry() {
    let stage = download_stage(&downloaded("1.36.2"));
    let (_, steps) = stage.run("export.sh", &["4"]);
    seen_with(&steps, "download-chart", 0);
    let out = std::fs::read_to_string(stage.path("out/download-chart.out")).unwrap();
    assert_eq!(out, "nginx 15.0.0: nginx/Chart.yaml\n");
    let chart = |file: Vec<u8>| {
        let mut packs = downloaded("1.36.2");
        packs[3].archive = Some(file);
        packs
    };
    let (named, other) = (
        chart_file("nginx", "15.0.0", None),
        chart_file("nginx", "15.0.1", None),
    );
    let mut private = downloaded("1.36.2");
    (private[3].archive, private[3].private) = (None, true);
    let start = CHART_HOST_REFUSAL[..200].replace('\n', " ");
    for (packs, recorded) in [
        (
            chart(chart_archive("nginx", &[("Chart.yaml", &other)])),
            "nginx 15.0.0: Chart.yaml does not name 15.0.0\n".to_string(),
        ),
        (
            chart(chart_archive(
                "nginx",
                &[("Chart.yaml", &named), ("pack.json", "{}")],
            )),
            "nginx 15.0.0: the chart holds pack.json\n".to_string(),
        ),
        (
            chart(CHART_HOST_REFUSAL.as_bytes().to_vec()),
            format!("nginx 15.0.0: no archive: 263 bytes: {start}\n"),
        ),
        (private, String::new()),
    ] {
        let stage = download_stage(&packs);
        let (_, steps) = stage.run("export.sh", &["4"]);
        passed(&steps, &["download-archive-aws-stack"]);
        seen_with(&steps, "download-chart", 1);
        let out = std::fs::read_to_string(stage.path("out/download-chart.out")).unwrap();
        assert_eq!(out, recorded);
    }
}

/// Stage 4 records the reason that strata gives for each chart whose file is no archive (#828).
/// The check copies the record with each chart at another version and with other hashes. Then it
/// runs `same-release --allow renumber` on the two, so strata reads the file of the chart. It
/// records `archivesNotReadable` and `archivesNotCompared`, and exits 1 when the pair does not pass.
#[test]
fn export_sh_stage_4_records_the_reason_that_strata_gives_for_a_chart_whose_file_is_no_archive() {
    let mut packs = downloaded("1.36.2");
    packs[3].archive = Some(CHART_HOST_REFUSAL.as_bytes().to_vec());
    let mut stage = download_stage(&packs);
    let reason = r#"{"key":"addon/nginx","version":"15.0.0","reason":"263 bytes of text: <?xml"}"#;
    stage.strata(
        "same-release --allow renumber ./aws-stack.version.json ./aws-stack.renumber.json --json",
        1,
        &format!(r#"{{"pairs":[{{"status":"different","archivesNotReadable":[{reason}]}}]}}"#),
    );
    let (o, steps) = stage.run("export.sh", &["4"]);
    assert_eq!(o.status.code(), Some(0), "{steps}");
    seen_with(&steps, "download-chart-reason", 1);
    let out = std::fs::read_to_string(stage.path("out/download-chart-reason.out")).unwrap();
    assert_eq!(
        out,
        format!(
            "./aws-stack.version.json\t{{\"archivesNotReadable\":[{reason}],\"archivesNotCompared\":null}}\n"
        )
    );
    // the copy names the chart at another version, with other hashes and another root. The other
    // packs stay as they are
    let copy: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(stage.path("out/aws-stack.renumber.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(copy["root"], "renumber");
    assert_eq!(copy["packs"][3]["version"], "15.0.0-renumber");
    for hash in ["identity", "upstream", "node"] {
        assert_eq!(copy["packs"][3]["hash"][hash], "renumber", "{hash}");
    }
    assert_eq!(copy["packs"][0]["version"], "1.36.2");
    assert_eq!(copy["packs"][0]["hash"]["node"], "n1");
}

/// Stage 4 reads the layout of the download of each version, and the archive of each pack. A
/// request that accepts JSON gets `{"Reader":{}}`, and not the file. The stage records the top
/// folders of each archive, a Helm chart too, the packs with no archive, and two downloads at once.
/// A list or an archive that names another version fails its check. The file as the answer to a
/// request that accepts JSON fails its check too.
#[test]
fn export_sh_stage_4_reads_the_layout_of_the_download_and_the_archive_of_each_pack() {
    let stage = download_stage(&downloaded("1.36.2"));
    let (o, steps) = stage.run("export.sh", &["4"]);
    assert_eq!(o.status.code(), Some(0), "{steps}");
    passed(
        &steps,
        &[
            "download-aws-stack",
            "download-layout-aws-stack",
            "download-archive-aws-stack",
            "download-accepts-json",
            "download-accepts-json-no-file",
        ],
    );
    seen(
        &steps,
        &[
            "download-top-folders",
            "download-no-archive",
            "download-limit",
        ],
    );
    let tops = std::fs::read_to_string(stage.path("out/download-top-folders.out")).unwrap();
    assert_eq!(
        tops,
        "./aws-stack.list.json\tkubernetes\tspectro\tkubernetes-0123456789ab\n\
         ./aws-stack.list.json\tnginx\thelm\tnginx\n"
    );
    let none = std::fs::read_to_string(stage.path("out/download-no-archive.out")).unwrap();
    assert_eq!(none, "./aws-stack.list.json\tcsi-aws-ebs\tspectro\ttrue\n");
    let request = last_request(&stage, Method::Get.as_str(), &download_route("u-1"));
    assert!(
        request.contains(&format!("Accept: {FILE_TYPE}")),
        "{request}"
    );
    // a build whose pack.json names another version
    let stage = download_stage(&downloaded("1.36.2-rc.1"));
    let (_, steps) = stage.run("export.sh", &["4"]);
    passed(&steps, &["download-layout-aws-stack"]);
    failed(&steps, &["download-archive-aws-stack"]);
    // a list that names another version of a pack of the record
    let mut packs = downloaded("1.36.3");
    packs[0].version = "1.36.3";
    let stage = download_stage(&packs);
    let (_, steps) = stage.run("export.sh", &["4"]);
    failed(&steps, &["download-layout-aws-stack"]);
    // a route that gives the file also to a request that accepts JSON alone
    let packs = downloaded("1.36.2");
    let stage = download_stage(&packs);
    let file = profile_download("u-1", "aws-stack", &packs);
    stage.route_file(&download_route("u-1"), &file, &file);
    let (_, steps) = stage.run("export.sh", &["4"]);
    passed(&steps, &["download-accepts-json"]);
    failed(&steps, &["download-accepts-json-no-file"]);
}

/// `download-limit` starts its two downloads before it waits for either, and records the status
/// of each. A refusal of Palette gives exit 2, and the record names its code and its message.
#[test]
fn export_sh_stage_4_starts_the_two_downloads_of_download_limit_before_either_ends() {
    let stage = download_stage(&downloaded("1.36.2"));
    let key = Stage::route_key(&download_route("u-1"));
    // the route logs `start` and `end` for each request that accepts a file. The download of the
    // version is the first such request, and the two of download-limit follow it. The route holds
    // the second request until a third starts, for 10 seconds at most. So two downloads one after
    // the other log `start` and `end` for each in turn
    executable(
        &stage.path("routes").join(format!("{key}.sh")),
        &format!(
            r#"#!/usr/bin/env bash
if grep -qix 'Accept: {JSON_TYPE}' "$FAKE_ROUTES/sent/GET_{key}.request"; then
  cat "$FAKE_ROUTES/{key}.for-json"
  exit 0
fi
order="$FAKE_ROUTES/{key}.order"
echo start >> "$order"
if [ "$(grep -c start "$order")" -ge 2 ]; then
  for _ in $(seq 200); do
    [ "$(grep -c start "$order")" -ge 3 ] && break
    command -p sleep 0.05
  done
fi
cat "$FAKE_ROUTES/{key}.file"
echo end >> "$order"
"#
        ),
    );
    let (o, steps) = stage.run("export.sh", &["4"]);
    assert_eq!(o.status.code(), Some(0), "{steps}");
    seen(&steps, &["download-limit"]);
    let order = std::fs::read_to_string(stage.path(&format!("routes/{key}.order"))).unwrap();
    assert_eq!(
        order, "start\nend\nstart\nstart\nend\nend\n",
        "the two downloads of download-limit start before either ends"
    );
    let record = std::fs::read_to_string(stage.path("out/download-limit.out")).unwrap();
    assert_eq!(record, "download 1: HTTP 200\ndownload 2: HTTP 200\n");
    // Palette refuses each download
    let stage = download_stage(&downloaded("1.36.2"));
    stage.route_as(&download_route("u-1"), "k", 429, DOWNLOAD_LIMIT_REFUSAL);
    let (_, steps) = stage.run("export.sh", &["4"]);
    let line = step_line(&steps, "download-limit");
    assert!(
        line.starts_with("SEEN ") && line.ends_with("got 2"),
        "{steps}"
    );
    let answer: serde_json::Value = serde_json::from_str(DOWNLOAD_LIMIT_REFUSAL).unwrap();
    let refused = format!(
        "HTTP 429 {}: {}",
        answer["code"].as_str().unwrap(),
        answer["message"].as_str().unwrap()
    );
    let record = std::fs::read_to_string(stage.path("out/download-limit.out")).unwrap();
    assert_eq!(
        record,
        format!("download 1: {refused}\ndownload 2: {refused}\n")
    );
}

// ---- cluster.sh (#66) ---------------------------------------------------------------------------

/// The message of the audit entry of a change of the cluster variables.
const CLUSTER_VARIABLES_AUDITED: &str =
    "fred@example.com updated the cluster variables on the cluster fred";

/// The path of the audit log of Palette, from the line of the request of `cluster.sh`.
fn audit_path() -> String {
    let script = repo_file("examples/live/cluster.sh");
    let request = script
        .lines()
        .find(|l| l.contains("resourceKind=spectrocluster"))
        .expect("cluster.sh reads the audit log of the cluster");
    let route = request.split('"').find(|s| s.starts_with('/')).unwrap();
    route.split('?').next().unwrap().to_string()
}

/// A `strata` of `cluster.sh`. `consumers` gives cluster A with its state in the stand-in of
/// Palette: Running, or Deleting after the delete. After the cluster is gone, it gives no consumer.
/// Each other call goes to the answers that `strata` gave.
const CLUSTER_STRATA: &str = r#"#!/usr/bin/env bash
if [ "$1" = consumers ]; then
  if [ -f "$FAKE_ROUTES/gone" ]; then echo '{"consumers":[]}'; exit 0; fi
  state=Running
  [ ! -f "$FAKE_ROUTES/deleting" ] || state=Deleting
  echo "{\"consumers\":[{\"uid\":\"c-a\",\"state\":\"$state\"}]}"
  exit 1
fi
exec fake-strata-rules "$@"
"#;

/// The audit log of the cluster for the stand-in, newest first: `old` reads of the kubeconfig. With
/// `changed`, the change of the cluster variables is newer, and a read of the kubeconfig is newer
/// still.
fn cluster_audits(old: usize, changed: bool) -> serde_json::Value {
    let entry = |uid: String, minute: usize, message: &str| {
        serde_json::json!({"metadata": {"uid": uid, "creationTimestamp": format!("2026-11-30T10:{minute:02}:00Z")},
            "spec": {"actionType": "update", "actionMsg": message}})
    };
    let mut items = Vec::new();
    if changed {
        items.push(entry(
            "read-new".into(),
            59,
            "fred@example.com read the kubeconfig",
        ));
        items.push(entry("change".into(), 58, CLUSTER_VARIABLES_AUDITED));
    }
    items.extend((0..old).map(|i| {
        entry(
            format!("read-{i}"),
            57 - i % 50,
            "fred@example.com read the kubeconfig",
        )
    }));
    serde_json::Value::Array(items)
}

/// A stage of `cluster.sh`: cluster A, its add-on profile, and the audit log of the cluster.
/// The audit route pages its entries by `continue`, with the `limit` of the query. After the apply
/// of the change, it gives the log `audits.after`, and before it `audits.before`. After the delete,
/// the first read of the listing gives the state Deleting. The next read of the cluster gives the
/// state Deleted.
fn cluster_stage(old_audits: usize) -> Stage {
    let mut stage = Stage::new(serde_json::json!({
        "cluster_uid": "c-a", "addon_profile_uid": "ad-1", "addon_profile_name": "strata-live-addon",
        "project_uid": "p-1",
    }));
    stage.wrap_strata(CLUSTER_STRATA);
    stage.strata(
        "snapshot * -o copy-after.json",
        0,
        r#"{"source":{"cluster":{"variables":[{"name":"purpose","value":"changed"}]}}}"#,
    );
    stage.strata(
        "verify record-before-delete.json",
        1,
        "DRIFT: cluster fred no longer exists: deleted 2026-11-30T11:00:00Z\n",
    );
    let routes = stage.path("routes");
    let script = |path: &str, body: &str| {
        executable(
            &routes.join(format!("{}.sh", Stage::route_key(path))),
            &format!("#!/usr/bin/env bash\n{body}"),
        );
    };
    let deleted = format!(
        "$FAKE_ROUTES/sent/DELETE_{}.request",
        Stage::route_key(&cluster_route("c-a"))
    );
    script(
        &cluster_route("c-a"),
        r#"state=Running
if [ -f "$FAKE_ROUTES/deleting" ]; then state=Deleted; touch "$FAKE_ROUTES/gone"; fi
echo "{\"metadata\":{\"name\":\"fred\"},\"status\":{\"state\":\"$state\"}}"
"#,
    );
    script(
        CLUSTER_LISTING,
        &format!(
            r#"if [ -f "$FAKE_ROUTES/gone" ]; then echo '{{"items":[]}}'; exit 0; fi
state=Running
if [ -f "{deleted}" ]; then state=Deleting; touch "$FAKE_ROUTES/deleting"; fi
echo "{{\"items\":[{{\"metadata\":{{\"uid\":\"c-a\"}},\"status\":{{\"state\":\"$state\"}}}}]}}"
"#
        ),
    );
    script(
        &cluster_variables_route("c-a"),
        r#"value=before
! grep -q 'addon_purpose=changed' "$FAKE_TOFU_LOG" 2> /dev/null || value=changed
echo "{\"variables\":[{\"name\":\"purpose\",\"value\":\"$value\"}]}"
"#,
    );
    stage.paged_route(
        &audit_path(),
        r#"list=audits.before
! grep -q 'addon_purpose=changed' "$FAKE_TOFU_LOG" 2> /dev/null || list=audits.after"#,
    );
    for (log, changed) in [("before", false), ("after", true)] {
        std::fs::write(
            routes.join(format!("audits.{log}")),
            cluster_audits(old_audits, changed).to_string(),
        )
        .unwrap();
    }
    stage
}

/// #970: `cluster.sh` reads each page of the audit log of the cluster. The log holds more than 100
/// entries, and a read of the kubeconfig is newer than the change of the variables. The new entries
/// are those that the read before the change does not hold, and one of them names the change.
#[test]
fn cluster_sh_finds_the_change_of_the_variables_among_the_new_entries_of_each_page_of_the_audit_log()
 {
    let stage = cluster_stage(150);
    let (o, steps) = stage.run("cluster.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "audits-before",
            "audits-after",
            "audit-records-change",
            "audit-says",
            "listing-deleting",
            "doc-after-deleted",
            "state-has-no-cluster",
        ],
    );
    let read = |file: &str| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(stage.path(&format!("out/{file}"))).unwrap())
            .unwrap()
    };
    assert_eq!(read("audits-before.out").as_array().unwrap().len(), 150);
    assert_eq!(read("audits-after.out").as_array().unwrap().len(), 152);
    assert_eq!(
        std::fs::read_to_string(stage.path("out/audit-records-change.out")).unwrap(),
        "2 new entries\n"
    );
    assert_eq!(
        read("audit-says.out")[0]["spec"]["actionMsg"],
        CLUSTER_VARIABLES_AUDITED
    );
    let query = last_request(&stage, Method::Get.as_str(), &audit_path());
    assert!(
        query.contains("startTime=") && query.contains("&limit=50&continue=150"),
        "{query}"
    );
}

/// #970: with no entry of the change in the audit log, `audit-says` fails, also when other entries
/// are new.
#[test]
fn cluster_sh_fails_audit_says_when_no_new_entry_names_the_change_of_the_variables() {
    let stage = cluster_stage(150);
    let after: Vec<serde_json::Value> = cluster_audits(150, true)
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["metadata"]["uid"] != "change")
        .cloned()
        .collect();
    std::fs::write(
        stage.path("routes/audits.after"),
        serde_json::Value::Array(after).to_string(),
    )
    .unwrap();
    let (o, steps) = stage.run("cluster.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    passed(&steps, &["audit-records-change"]);
    failed(&steps, &["audit-says"]);
}

// ---- macro-repave.sh (#72) ----------------------------------------------------------------------

/// #970: `macro-repave.sh` runs from stage 4, and reads an audit log of 150 entries since the change
/// of the macro, on two pages of 100. Cluster A gives the macro the value two, and has no open
/// notification. Stage 5 runs after it with no stand-in, so the test judges the checks of stage 4
/// that expect 0.
#[test]
fn macro_repave_sh_writes_one_line_for_each_audit_entry_of_each_page_since_the_change() {
    let stage = Stage::new(serde_json::json!({
        "cluster_uid": "c-a", "release_profile_uid": "rel-1", "project_uid": "p-1",
        "cluster_names": {"a": "fred"},
    }));
    stage.route(
        &cluster_resolved_values_route("c-a"),
        r#"{"profiles":[{"resolved":{"{{.spectro.macro.strata_probe}}":"two"}}]}"#,
    );
    stage.route(&cluster_notifications_route("c-a"), r#"{"items":[]}"#);
    stage.paged_route(&audit_path(), "list=audits");
    std::fs::write(
        stage.path("routes/audits"),
        cluster_audits(148, true).to_string(),
    )
    .unwrap();
    std::fs::create_dir_all(stage.path("out")).unwrap();
    for (file, body) in [
        ("changed-at.txt", "2026-11-30T10:00:00Z\n"),
        ("instances-1.txt", "i-1\n"),
        ("instances-2.txt", "i-1\n"),
    ] {
        std::fs::write(stage.path(&format!("out/{file}")), body).unwrap();
    }
    let (_, steps) = stage.run("macro-repave.sh", &["4"]);
    let stage_4 = steps.split("== stage 5").next().unwrap();
    let ran = check_ids(stage_4);
    let checks = script_checks("macro-repave.sh");
    let judged: Vec<&str> = checks
        .iter()
        .filter(|(id, want)| want == "0" && ran.contains(&id.as_str()))
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(
        judged.len(),
        3,
        "the three checks of stage 4 that judge:\n{steps}"
    );
    passed(stage_4, &judged);
    let audits = std::fs::read_to_string(stage.path("out/audits.out")).unwrap();
    assert_eq!(audits.lines().count(), 150, "{audits}");
    assert_eq!(
        audits.lines().nth(1).unwrap(),
        format!("2026-11-30T10:58:00Z\t\t-\tupdate\t\t-\t{CLUSTER_VARIABLES_AUDITED}")
    );
    let query = last_request(&stage, Method::Get.as_str(), &audit_path());
    assert!(
        query.contains("startTime=2026-11-30T10:00:00Z&limit=100&continue=100"),
        "{query}"
    );
}

// ---- the platform cluster wilma (#700) --------------------------------------------------------

/// The teams of the profiles of wilma, with the packs of each, from the local `all_teams` of
/// `terraform-platform/main.tf`.
fn platform_teams() -> Vec<(String, Vec<String>)> {
    let main = std::fs::read_to_string(live_script("terraform-platform/main.tf")).unwrap();
    let block = main
        .split("  all_teams = {\n")
        .nth(1)
        .expect("main.tf has the local all_teams")
        .split("\n  }\n")
        .next()
        .unwrap();
    block
        .lines()
        .map(|line| {
            let (team, packs) = line.split_once('=').unwrap();
            let packs = packs
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split(',')
                .map(|p| p.trim().trim_matches('"').to_string())
                .collect();
            (team.trim().to_string(), packs)
        })
        .collect()
}

/// The list of a line of `terraform-platform/main.tf` that starts with `start` and ends with
/// `end`, such as the local `domain_teams`.
fn platform_main_list(start: &str, end: &str) -> Vec<String> {
    let main = std::fs::read_to_string(live_script("terraform-platform/main.tf")).unwrap();
    let list = main
        .lines()
        .find_map(|l| l.trim().strip_prefix(start)?.strip_suffix(end))
        .unwrap_or_else(|| panic!("main.tf has no line {start}<list>{end}"));
    serde_json::from_str(list).unwrap()
}

/// The teams whose profiles declare the variable `domain`: the local `domain_teams` of `main.tf`.
fn platform_domain_teams() -> Vec<String> {
    platform_main_list("domain_teams = ", "")
}

/// The packs that leave the platform with `packs_from_oci`: the list of the local `left_out` of
/// `main.tf` (#1053).
fn platform_left_out() -> Vec<String> {
    platform_main_list("left_out = var.packs_from_oci ? ", " : []")
}

/// The packs that come from `move_registry_name` with `packs_from_oci`: the local `oci_pins` of
/// `main.tf` (#1053).
fn platform_oci_pins() -> Vec<String> {
    platform_main_list("oci_pins = ", "")
}

/// #970: the tests of `terraform-platform/` read each profile from the local `profiles` of
/// `main.tf`. Its keys are each profile resource of the module, and each call of the module
/// `profile/`. So the tests read a new one too.
#[test]
fn the_local_profiles_of_the_platform_names_each_profile_resource_and_each_call_of_its_module() {
    let dir = live_script("terraform-platform");
    let mut makers = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "tf") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if let Some(name) = line.strip_prefix("resource \"spectrocloud_cluster_profile\" \"") {
                makers.push(format!(
                    "spectrocloud_cluster_profile.{}",
                    name.trim_end_matches("\" {")
                ));
            }
            let module = line.strip_prefix("module \"");
            let source = lines
                .get(i + 1)
                .is_some_and(|l| l.contains("\"./profile\""));
            if let (Some(name), true) = (module, source) {
                makers.push(format!("module.{}", name.trim_end_matches("\" {")));
            }
        }
    }
    let main = std::fs::read_to_string(dir.join("main.tf")).unwrap();
    let block = main
        .split("  profiles = {\n")
        .nth(1)
        .expect("main.tf has the local profiles")
        .split("\n  }\n")
        .next()
        .unwrap();
    let mut named: Vec<String> = block
        .lines()
        .map(|line| {
            let (key, value) = line.split_once('=').unwrap();
            let key = key.trim();
            [
                format!("spectrocloud_cluster_profile.{key}"),
                format!("module.{key}"),
            ]
            .into_iter()
            .find(|m| value.contains(m.as_str()))
            .unwrap_or_else(|| panic!("the key {key} names no maker of its name: {line}"))
        })
        .collect();
    makers.sort();
    named.sort();
    assert!(makers.len() >= 6, "{makers:?}");
    assert_eq!(named, makers);
}

/// The packs that the tests of `platform.sh` give a registry of Bitnami. Each other pack is in
/// `Public Repo`.
const PLATFORM_BITNAMI: [&str; 2] = ["keycloak", "grafana"];

/// The packs that the pins of the tests of `platform.sh` mark `# behind`.
const PLATFORM_BEHIND: [&str; 2] = ["cert-manager", "argo-cd"];

/// The OpenTofu outputs of wilma at its baseline. The profile of a team has the uid `t-<team>`.
fn platform_outputs() -> serde_json::Value {
    let teams = platform_teams();
    let uids: serde_json::Map<String, serde_json::Value> = teams
        .iter()
        .map(|(team, _)| (team.clone(), serde_json::json!(format!("t-{team}"))))
        .collect();
    let packs: serde_json::Map<String, serde_json::Value> = teams
        .iter()
        .flat_map(|(_, packs)| packs)
        .map(|pack| {
            let registry = if PLATFORM_BITNAMI.contains(&pack.as_str()) {
                "Bitnami"
            } else {
                "Public Repo"
            };
            (
                pack.clone(),
                serde_json::json!({"registry": registry, "version": "1.0.0", "type": "spectro"}),
            )
        })
        .collect();
    let by_team: serde_json::Map<String, serde_json::Value> = teams
        .iter()
        .map(|(team, packs)| (team.clone(), serde_json::json!(packs)))
        .collect();
    serde_json::json!({
        "project_uid": "p-1", "cluster_uid": "w-1", "cluster_name": "wilma",
        "release_profile_uid": "r-1", "profile_uids": uids, "on_cluster": uids,
        "domain_teams": platform_domain_teams(), "domain": "wilma.strata-live.internal",
        "network_next_uid": "nn-1", "moved_uids": {"observability": "mo-1", "logging": "lg-1"},
        "packs": packs, "teams": by_team, "left_out": [],
        "profile_names": teams.iter().map(|(team, _)| format!("wilma-{team}"))
            .chain(["wilma-logging".to_string()]).collect::<Vec<_>>(),
    })
}

/// The OpenTofu outputs of wilma with `packs_from_oci`: [`platform_outputs`], with the packs of
/// [`platform_left_out`] in the output `left_out`. A team with no pack left has no profile (#1053).
fn platform_outputs_from_oci() -> serde_json::Value {
    let left = platform_left_out();
    let mut outputs = platform_outputs();
    for (team, packs) in platform_teams() {
        if packs.iter().all(|p| left.contains(p)) {
            for by_team in ["profile_uids", "on_cluster"] {
                outputs[by_team].as_object_mut().unwrap().remove(&team);
            }
        }
    }
    outputs["left_out"] = serde_json::json!(left);
    outputs
}

/// A `tofu` for `platform.sh`. It answers the outputs, a plan with no change, and the variables of
/// `inventory.sh --platform`. It logs the second project that a command gets, on a line of its own.
/// A plan with `-out` writes its file, and `show -json` prints
/// `$FAKE_PLAN`. With `$FAKE_PLAN_CHANGES`, a plan with `-detailed-exitcode` exits 2, as for a
/// plan with a change. It refuses the edit in place of case 2 as Palette does, unless
/// `$FAKE_IN_PLACE_TAKEN` has a value, and it refuses the first `$FAKE_APPLY_REFUSALS` applies.
///
/// With `$FAKE_NO_VPC`, each apply and each destroy with a refresh fails at the read of the VPC of
/// wilma. [`platform_tofu`] puts the code of the refusal in place of `CODE_IN_CONFLICT`.
const PLATFORM_TOFU: &str = r#"#!/usr/bin/env bash
echo "tofu $*" >> "$FAKE_TOFU_LOG"
[ -z "${TF_VAR_second_project-}" ] || echo "second project $TF_VAR_second_project" >> "$FAKE_TOFU_LOG"
case "$*" in
  *-refresh=false*) ;;
  *apply* | *destroy*)
    [ -z "${FAKE_NO_VPC-}" ] || { printf 'Error: no matching EC2 VPC found\n\n  with data.aws_vpc.wilma,\n'; exit 1; } ;;
esac
case "$*" in
  *"output -json"*) cat "$FAKE_OUTPUTS" ;;
  *"show -json"*) cat "$FAKE_PLAN" ;;
  *console*)
    printf '{\n  "a" = "wilma"\n  "b" = "pebbles"\n  "domain" = "wilma.strata-live.internal"\n  "policy" = "strata-live-wilma-external-dns"\n'
    printf '  "region" = "us-east-2"\n  "role" = "nodes.cluster-api-provider-aws.sigs.k8s.io"\n}\n' ;;
  *plan*)
    for a in "$@"; do case "$a" in -out=*) echo "a plan" > "${a#-out=}" ;; esac; done
    if [ -n "${FAKE_PLAN_CHANGES-}" ] && [[ "$*" == *-detailed-exitcode* ]]; then echo "Changes to Outputs:"; exit 2; fi
    echo "No changes." ;;
  *network_cert_manager_in_place=true*)
    if [ -n "${FAKE_IN_PLACE_TAKEN-}" ]; then echo "Apply complete! Resources: 0 added, 1 changed, 0 destroyed."; exit 0; fi
    echo "Error: error updating cluster profile: Code:CODE_IN_CONFLICT Update of cluster profile will cause one or more pack conflicts in the spectroclusters wilma"
    exit 1 ;;
  *apply*)
    refused=$(cat "$FAKE_TOFU_LOG.refused" 2> /dev/null || echo 0)
    if [ "$refused" -lt "${FAKE_APPLY_REFUSALS:-0}" ]; then
      echo $((refused + 1)) > "$FAKE_TOFU_LOG.refused"
      echo "Error: error updating cluster profile: Code:InvalidArgument"
      exit 1
    fi
    echo "Apply complete! Resources: 0 added, 1 changed, 0 destroyed." ;;
  *destroy*) echo "Apply complete! Resources: 0 added, 1 changed, 0 destroyed." ;;
esac
"#;

/// [`PLATFORM_TOFU`] with the code of the refusal of an edit in place.
fn platform_tofu() -> String {
    PLATFORM_TOFU.replace("CODE_IN_CONFLICT", PACKS_IN_CONFLICT_CODE)
}

/// A `kubectl` of wilma. It logs each call to `$FAKE_KUBECTL_LOG`. It answers from the files of
/// `$FAKE_KUBE`: the pod of the observer, the summary of a node, and the pods.
const PLATFORM_KUBECTL: &str = r#"#!/usr/bin/env bash
echo "kubectl $*" >> "$FAKE_KUBECTL_LOG"
case "$*" in
  *port-forward*) exec fake-port-forward ;;
  *"get pod -l app.kubernetes.io/name=strata-observer -o json"*) cat "$FAKE_KUBE/observer-pod.json" ;;
  *"get --raw /api/v1/nodes/"*) cat "$FAKE_KUBE/summary.json" ;;
  *"get pods -A -o json"*) cat "$FAKE_KUBE/pods.json" ;;
  *"get pv -o json"*) echo '{"items":[]}' ;;
  *"get crd"*) echo 'Error from server (NotFound): customresourcedefinitions "clusters.postgresql.cnpg.io" not found'; exit 1 ;;
  *) echo "done: $*" ;;
esac
"#;

/// The document of wilma: Running, with each pack of each team and its layer of glue. `condition`
/// gives the condition of each pack.
fn wilma_document(condition: impl Fn(&str) -> serde_json::Value) -> String {
    let mut packs = Vec::new();
    for (team, names) in platform_teams() {
        for name in names.iter().cloned().chain([format!("wilma-{team}-glue")]) {
            packs.push(serde_json::json!({
                "name": name, "profileUid": format!("t-{team}"), "condition": condition(&name),
            }));
        }
    }
    let templates: Vec<serde_json::Value> = platform_teams()
        .iter()
        .map(|(team, _)| serde_json::json!({"uid": format!("t-{team}")}))
        .collect();
    serde_json::json!({
        "metadata": {"name": "wilma", "uid": "w-1"},
        "spec": {"clusterProfileTemplates": templates},
        "status": {"state": "Running", "packs": packs},
    })
    .to_string()
}

/// The condition of a pack that is ready.
fn pack_ready(_: &str) -> serde_json::Value {
    serde_json::json!({"type": "Healthy", "status": "True", "reason": "WorkloadsReady"})
}

/// The output `images` of a plan of `terraform-platform/`: one image of `registry` for each pack
/// of [`PLATFORM_BITNAMI`], and one of `quay.io/team` for each other pack.
fn platform_images(registry: &str) -> serde_json::Map<String, serde_json::Value> {
    platform_teams()
        .into_iter()
        .flat_map(|(_, packs)| packs)
        .map(|pack| {
            let image = if PLATFORM_BITNAMI.contains(&pack.as_str()) {
                format!("{registry}/{pack}:1.0.0")
            } else {
                format!("quay.io/team/{pack}:1.0.0")
            };
            (pack, serde_json::json!([image]))
        })
        .collect()
}

/// A plan of `terraform-platform/`, as `tofu show -json` prints it, with the output `images`.
fn platform_plan(images: serde_json::Map<String, serde_json::Value>) -> String {
    serde_json::json!({"planned_values": {"outputs": {"images": {"sensitive": false, "value": images}}}})
        .to_string()
}

/// A stage of `platform.sh` at the baseline of wilma. It has the outputs, the pins, the profile of
/// each team, and the document of wilma with each pack ready. Its plan names the images of
/// `docker.io/bitnamilegacy`. It also has a kubeconfig and the stand-ins of `tofu`, `crane`,
/// `kubectl`, and `observer-up.sh`.
fn platform_stage() -> Stage {
    let mut stage = Stage::new(platform_outputs());
    let live = stage.copy_live();
    let dir = live.join("terraform-platform");
    std::fs::create_dir_all(&dir).unwrap();
    let mut pins = String::from("packs = {\n");
    for (pack, pin) in platform_outputs()["packs"].as_object().unwrap() {
        let mark = if PLATFORM_BEHIND.contains(&pack.as_str()) {
            " # behind"
        } else {
            ""
        };
        pins.push_str(&format!(
            "  {pack} = {{ registry = \"{}\", version = \"1.0.0\", type = \"spectro\" }}{mark}\n",
            pin["registry"].as_str().unwrap()
        ));
    }
    pins.push_str("}\n");
    std::fs::write(dir.join("terraform.tfvars"), pins).unwrap();
    executable(
        &live.join("observer-up.sh"),
        "#!/usr/bin/env bash\necho \"observer-up $*\" >> \"$FAKE_TOFU_LOG\"\n",
    );
    stage.command("tofu", &platform_tofu());
    stage.command("crane", FAKE_CRANE);
    let plan = stage.path("plan.json");
    std::fs::write(
        &plan,
        platform_plan(platform_images("docker.io/bitnamilegacy")),
    )
    .unwrap();
    stage.env("FAKE_PLAN", plan.to_str().unwrap());
    let crane_log = stage.path("crane.log");
    stage.env("FAKE_TOOL_LOG", crane_log.to_str().unwrap());
    let bin = stage.path("platform-bin");
    std::fs::create_dir_all(&bin).unwrap();
    executable(&bin.join("kubectl"), PLATFORM_KUBECTL);
    let kube = stage.path("kube");
    std::fs::create_dir_all(&kube).unwrap();
    stage.bin_first(&bin);
    stage.env("FAKE_KUBE", kube.to_str().unwrap());
    stage.route(&cluster_route("w-1"), &wilma_document(pack_ready));
    stage.route(
        &cluster_kubeconfig_route("w-1"),
        "apiVersion: v1 # fake-kubeconfig\n",
    );
    for (team, packs) in platform_teams() {
        let uid = format!("t-{team}");
        let packs: Vec<serde_json::Value> = packs
            .iter()
            .cloned()
            .chain([format!("wilma-{team}-glue")])
            .map(|name| serde_json::json!({"name": name, "tag": "1.0.0", "type": "spectro", "values": ""}))
            .collect();
        stage.route(
            &profile_route(&uid),
            &serde_json::json!({"metadata": {"uid": uid, "name": format!("wilma-{team}")},
                "spec": {"published": {"type": "add-on", "packs": packs}}})
            .to_string(),
        );
        stage.route(&manifests_route(&uid), "{}");
    }
    stage
}

/// A version of the answer of `strata packs`: the version, whether strata marks it latest, and the
/// state that Spectro Cloud gives it.
type ListedVersion<'a> = (&'a str, bool, Option<PackState>);

/// The answer of `strata packs NAME --json` in the registries `registries`. Each registry is a
/// name and its versions, newest first, as `(version, latest, state)`.
fn packs_answer(name: &str, registries: &[(&str, &[ListedVersion])]) -> String {
    let registries: Vec<serde_json::Value> = registries
        .iter()
        .map(|(registry, versions)| {
            let versions: Vec<serde_json::Value> = versions
                .iter()
                .map(|(version, latest, state)| {
                    let mut v = serde_json::json!({"version": version, "type": "spectro", "latest": latest});
                    if let Some(state) = state {
                        v["state"] = serde_json::json!(state);
                    }
                    v
                })
                .collect();
            serde_json::json!({"registry": registry, "versions": versions})
        })
        .collect();
    serde_json::json!({"name": name, "registries": registries}).to_string()
}

/// A stage of `platform.sh pins`, with `lab` as the text of `terraform/terraform.tfvars`. Its
/// folder `terraform-platform/` holds `main.tf`, `variables.tf`, and `terraform.tfvars.example` of
/// the repository. The second value is that folder, where pins writes its file.
fn platform_pins_stage(lab: &str) -> (Stage, PathBuf) {
    let mut stage = Stage::new(serde_json::json!({}));
    let live = stage.copy_live();
    let dir = live.join("terraform-platform");
    std::fs::create_dir_all(&dir).unwrap();
    for file in ["main.tf", "variables.tf", "terraform.tfvars.example"] {
        std::fs::copy(
            live_script(&format!("terraform-platform/{file}")),
            dir.join(file),
        )
        .unwrap();
    }
    std::fs::create_dir_all(live.join("terraform")).unwrap();
    std::fs::write(live.join("terraform/terraform.tfvars"), lab).unwrap();
    (stage, dir)
}

/// A line of `terraform-platform/terraform.tfvars.example` that pins a pack: the name of the pack,
/// its registry, and whether the line has the mark `# behind`.
type ExamplePin = (String, String, bool);

/// Each line of `terraform-platform/terraform.tfvars.example` that pins a pack.
fn platform_example_pins() -> Vec<ExamplePin> {
    std::fs::read_to_string(live_script("terraform-platform/terraform.tfvars.example"))
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let (name, rest) = line.split_once('=')?;
            let (_, registry) = rest.split_once("registry = \"")?;
            let registry = registry.split_once('"')?.0;
            Some((
                name.trim().to_string(),
                registry.to_string(),
                line.ends_with("# behind"),
            ))
        })
        .collect()
}

/// #700: `platform.sh pins` writes a pin for each line of the example. It takes the version that
/// strata marks latest, or the first version after it with no state for a line with `# behind`.
/// A pre-release above the latest version and a deprecated version are no pin. A registry that
/// does not hold the pack stops the run, names the registries that do, and leaves no file.
#[test]
fn platform_sh_pins_takes_the_newest_version_or_the_version_before_it_in_the_order_of_strata() {
    let [behind, _] = PLATFORM_BEHIND;
    let [bitnami, _] = PLATFORM_BITNAMI;
    let width = behind.len();
    let (mut stage, dir) = platform_pins_stage("");
    std::fs::write(
        dir.join("terraform.tfvars.example"),
        format!(
            "# the pins\npacks = {{\n  {behind} = {{ registry = \"Public Repo\", version = \"\", type = \"\" }} # behind\n  \
             {bitnami:<width$} = {{ registry = \"Bitnami\", version = \"\", type = \"\" }}\n}}\n"
        ),
    )
    .unwrap();
    stage.strata(
        &format!("packs {behind} *"),
        0,
        &packs_answer(
            behind,
            &[
                ("Bitnami", &[("9.0.0", true, None)]),
                (
                    "Public Repo",
                    &[
                        ("1.22.0-rc.1", false, None),
                        ("1.21.1", true, None),
                        ("1.21.0", false, Some(PackState::Deprecated)),
                        ("1.20.3", false, None),
                    ],
                ),
            ],
        ),
    );
    stage.strata(
        &format!("packs {bitnami} *"),
        0,
        &packs_answer(
            bitnami,
            &[(
                "Bitnami",
                &[("25.1.0", true, None), ("25.0.0", false, None)],
            )],
        ),
    );
    let (o, _) = stage.run("platform.sh", &["pins"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let pins = std::fs::read_to_string(dir.join("terraform.tfvars")).unwrap();
    assert!(
        pins.contains(&format!(
            "  {behind} = {{ registry = \"Public Repo\", version = \"1.20.3\", type = \"spectro\" }} # behind\n"
        )),
        "{pins}"
    );
    assert!(
        pins.contains(&format!(
            "  {bitnami} = {{ registry = \"Bitnami\", version = \"25.1.0\", type = \"spectro\" }}\n"
        )),
        "{pins}"
    );
    assert!(pins.starts_with('#') && pins.ends_with("}\n"), "{pins}");

    // a file of pins stays
    let (o, _) = stage.run("platform.sh", &["pins"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("exists"), "{}", text(&o.stderr));

    // a registry that does not hold the pack
    std::fs::remove_file(dir.join("terraform.tfvars")).unwrap();
    std::fs::write(
        dir.join("terraform.tfvars.example"),
        format!(
            "packs = {{\n  {bitnami} = {{ registry = \"Public Repo\", version = \"\", type = \"\" }}\n}}\n"
        ),
    )
    .unwrap();
    let (o, _) = stage.run("platform.sh", &["pins"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains(&format!("the registries of {bitnami}: Bitnami")),
        "{}",
        text(&o.stderr)
    );
    assert!(!dir.join("terraform.tfvars").exists());
    assert!(!dir.join("terraform.tfvars.new").exists());
}

/// #1004: `platform.sh pins` passes on `terraform.tfvars.example` against the catalog of the
/// tenant. The catalog holds each pack that moved in the registries of the tenant, and each other
/// pack in the registry of its line. The example pins each pack that moved to its registry.
#[test]
fn platform_sh_pins_passes_on_the_example_with_the_registries_that_hold_each_pack() {
    // each pack that moved: its name, the registry of its line, and each registry that holds it
    let moved: [(&str, &str, &[&str]); 3] = [
        (
            "external-secrets-operator",
            "Public Repo",
            &["Public Repo", "Palette Registry"],
        ),
        ("envoy-gateway", "Bitnami", &["Bitnami"]),
        ("cloudnative-pg", "Bitnami", &["Bitnami"]),
    ];
    let lines = platform_example_pins();
    let (mut stage, dir) = platform_pins_stage("");
    let versions: &[ListedVersion] = &[("2.1.0", true, None), ("2.0.0", false, None)];
    for (name, registry, _) in &lines {
        let line = [registry.as_str()];
        let held = moved
            .iter()
            .find(|(pack, ..)| pack == name)
            .map_or(&line[..], |(.., held)| held);
        let registries: Vec<(&str, &[ListedVersion])> =
            held.iter().map(|r| (*r, versions)).collect();
        stage.strata(
            &format!("packs {name} *"),
            0,
            &packs_answer(name, &registries),
        );
    }
    let (o, _) = stage.run("platform.sh", &["pins"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let pins = std::fs::read_to_string(dir.join("terraform.tfvars")).unwrap();
    assert_eq!(
        pins.lines().filter(|l| l.contains("registry = ")).count(),
        lines.len(),
        "{pins}"
    );
    for (name, registry, _) in moved {
        assert!(
            lines.iter().any(|(n, r, _)| n == name && r == registry),
            "{name}: {lines:?}"
        );
        assert!(
            pins.contains(&format!(
                "  {name} = {{ registry = \"{registry}\", version = "
            )),
            "{name}:\n{pins}"
        );
    }
}

/// A strata for case 1. `verify` of the record of the security profile gives a finding while the
/// last `PUT` of that profile holds the edit. Each other call goes to the answers of the stage.
fn platform_strata_edit() -> String {
    let put = Stage::sent_key("PUT", &profile_route("t-security"));
    format!(
        r#"#!/usr/bin/env bash
put="$FAKE_ROUTES/{put}"
if [ "$*" = "verify records/security.json" ] && [ -f "$put" ] && grep -q cert-manager-edited "$put"; then
  echo "DRIFT wilma-security"
  exit 1
fi
exec fake-strata-rules "$@"
"#
    )
}

/// A stage of case 1 of `platform.sh`: [`platform_stage`], with [`platform_strata_edit`]. The
/// security profile holds cert-manager with the line of its values that case 1 edits.
fn platform_edit_stage() -> Stage {
    let stage = platform_stage();
    stage.published(
        "t-security",
        r#"[{"name":"cert-manager","tag":"1.21.1","type":"spectro","values":"pack:\n  releaseNameOverride: \"cert-manager\"\n"}]"#,
        "{}",
    );
    stage.wrap_strata(&platform_strata_edit());
    stage
}

/// #700: case 1 edits a value of cert-manager in the security profile in place, and puts it back.
/// `verify` gives a finding for the record of that profile, and each other record passes. A second
/// record with a finding fails the check of the other records.
#[test]
fn platform_sh_case_1_finds_the_edit_in_the_record_of_the_security_profile_alone() {
    let stage = platform_edit_stage();
    let (o, steps) = stage.run("platform.sh", &["1"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "records",
            "verify-before",
            "edit-security",
            "verify-security",
            "verify-others",
            "undo-security",
            "verify-after",
        ],
    );
    seen(&steps, &["verify-cluster"]);
    assert!(!steps.contains("== stage 2"), "case 1 runs alone:\n{steps}");
    let puts = stage.sent("PUT", &profile_route("t-security"));
    assert_eq!(puts.len(), 2, "the edit and its undo");
    assert!(puts[0].to_string().contains("cert-manager-edited"));
    assert!(!puts[1].to_string().contains("cert-manager-edited"));

    let mut stage = platform_edit_stage();
    stage.strata("verify records/network.json", 1, "");
    let (o, steps) = stage.run("platform.sh", &["1"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["verify-others"]);
    let out = std::fs::read_to_string(stage.path("out/verify-others.out")).unwrap();
    assert!(out.contains("network: verify exits 1"), "{out}");
}

/// The routes of case 2: version 1.1.0 `nn-1` of the network profile, and the manifests of wilma.
/// Palette answers the move with `status` and `body`.
fn platform_move_routes(stage: &Stage, status: u16, body: &str) {
    let next = serde_json::json!({"metadata": {"uid": "nn-1", "name": "wilma-network"},
        "spec": {"version": "1.1.0", "published": {"type": "add-on", "packs": [
            {"name": "cert-manager", "tag": "1.21.1", "type": "spectro", "values": ""}]}}});
    stage.route(&profile_route("nn-1"), &next.to_string());
    stage.route(&manifests_route("nn-1"), "{}");
    stage.route(&cluster_manifests_route("w-1"), "{}");
    stage.route(&cluster_profiles_route("w-1"), body);
    std::fs::write(
        stage.path(&format!(
            "routes/{}.status",
            Stage::route_key(&cluster_profiles_route("w-1"))
        )),
        status.to_string(),
    )
    .unwrap();
}

/// #700: case 2 makes version 1.1.0 of the network profile with a second version of cert-manager.
/// It expects each refusal that the code of Palette gives: `ClusterProfilePacksInConflict` for the
/// edit in place, and `DuplicateClusterPacksForbidden` for the move. A Palette that takes the edit
/// and the move fails both checks.
#[test]
fn platform_sh_case_2_expects_each_refusal_of_palette_for_one_pack_in_two_profiles() {
    let [cert_manager, _] = PLATFORM_BEHIND;
    let message = format!("Duplicate packs '{cert_manager}' in multiple profiles are forbidden");
    let refusal =
        serde_json::json!({"code": DUPLICATE_CLUSTER_PACKS_CODE, "message": message}).to_string();
    let listing = packs_answer(
        cert_manager,
        &[(
            "Public Repo",
            &[("1.21.1", true, None), ("1.0.0", false, None)],
        )],
    );
    let mut stage = platform_stage();
    platform_move_routes(&stage, 500, &refusal);
    stage.strata(&format!("packs {cert_manager} *"), 0, &listing);
    stage.strata(
        &format!("compare {CLUSTER_PREFIX}w-1 nn-1 --validate"),
        1,
        &format!("palette    refuses  {DUPLICATE_CLUSTER_PACKS_CODE}: {message}\n"),
    );
    let (o, steps) = stage.run("platform.sh", &["2"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "network-next",
            "in-place-refused",
            "in-place-unchanged",
            "record-network-next",
            "validate-names-duplicate",
            "move-refused",
            "network-next-gone",
        ],
    );
    seen(&steps, &["validate-move", "behind-network"]);
    let applies: Vec<String> = stage
        .tofu_calls()
        .lines()
        .filter(|l| l.contains(" apply "))
        .map(str::to_string)
        .collect();
    assert!(
        applies[0].ends_with("-var network_cert_manager=1.21.1"),
        "{applies:?}"
    );
    assert!(
        applies[1]
            .ends_with("-var network_cert_manager=1.21.1 -var network_cert_manager_in_place=true"),
        "{applies:?}"
    );
    assert!(
        applies
            .last()
            .unwrap()
            .ends_with("-var immutable_profiles=false"),
        "the last apply takes the defaults: {applies:?}"
    );
    let patch = stage.sent("PATCH", &cluster_profiles_route("w-1"));
    assert_eq!(patch[0]["profiles"][0]["uid"], "nn-1");
    assert_eq!(patch[0]["profiles"][0]["replaceWithProfile"], "t-network");

    // a Palette that takes the edit in place and the move
    let mut stage = platform_stage();
    platform_move_routes(&stage, 200, "{}");
    stage.strata(&format!("packs {cert_manager} *"), 0, &listing);
    stage.env("FAKE_IN_PLACE_TAKEN", "1");
    let (o, steps) = stage.run("platform.sh", &["2"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(
        &steps,
        &[
            "in-place-refused",
            "move-refused",
            "validate-names-duplicate",
        ],
    );
}

/// #700: case 3 moves fluentbit to a profile of its own and back. It records the two new
/// versions and wilma, and gives the roots and the node of fluentbit of each record.
#[test]
fn platform_sh_case_3_moves_fluentbit_and_gives_the_root_of_each_record() {
    let mut stage = platform_stage();
    stage.strata(
        "snapshot *",
        0,
        r#"{"root":"aa11","packs":[{"key":"addon/fluentbit","version":"1.0.0","hash":{"node":"ff22"}}]}"#,
    );
    let (o, steps) = stage.run("platform.sh", &["3"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(&steps, &["move-fluentbit", "record-moved", "move-back"]);
    seen(
        &steps,
        &[
            "move-ready",
            "move-roots",
            "move-same-release",
            "move-compare-cluster",
            "move-compare-records",
        ],
    );
    let roots = std::fs::read_to_string(stage.path("out/move-roots.out")).unwrap();
    assert!(
        roots.contains("records/logging.json: root aa11\n  addon/fluentbit 1.0.0 node ff22\n"),
        "{roots}"
    );
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    for call in [
        "snapshot mo-1 -o records/observability-moved.json -q",
        "snapshot lg-1 -o records/logging.json -q",
        "same-release records/observability.json records/observability-moved.json",
    ] {
        assert!(calls.contains(call), "{call}:\n{calls}");
    }
    assert!(stage.tofu_calls().contains("-var move_fluentbit=true"));
    assert!(!steps.contains("packs_from_oci"), "{steps}");
}

/// #1053: with `packs_from_oci`, the output `left_out` names the packs that leave the platform.
/// `platform.sh` names them in `steps.log`, and case 3 does not run, because it moves fluentbit. The
/// check `images` names them from the output of its plan.
#[test]
fn platform_sh_names_the_packs_that_leave_with_packs_from_oci_and_skips_case_3() {
    let left = platform_left_out();
    assert!(left.iter().any(|p| p == "fluentbit"), "{left:?}");
    let stage = platform_stage();
    std::fs::write(
        stage.path("outputs.json"),
        tofu_output_json(&platform_outputs_from_oci()),
    )
    .unwrap();
    let (o, steps) = stage.run("platform.sh", &["3"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    let note = left_out_note(&steps);
    assert!(note.starts_with("== "), "{note}");
    assert!(
        steps.contains("== case 3 skipped: packs_from_oci omits fluentbit from the platform\n"),
        "{steps}"
    );
    assert!(!steps.contains("move-fluentbit"), "{steps}");
    assert!(
        !stage.tofu_calls().contains("move_fluentbit"),
        "{}",
        stage.tofu_calls()
    );

    let mut plan: serde_json::Value =
        serde_json::from_str(&platform_plan(platform_images("docker.io/bitnamilegacy"))).unwrap();
    plan["planned_values"]["outputs"]["left_out"] =
        serde_json::json!({"sensitive": false, "value": left});
    std::fs::write(stage.path("plan.json"), plan.to_string()).unwrap();
    let (o, steps) = stage.run("platform.sh", &["images"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(&steps, &["images"]);
    let out = std::fs::read_to_string(stage.path("out/images.out")).unwrap();
    assert_eq!(format!("== {}", left_out_note(&out)), note);
}

/// The line of `text` that names the packs that leave the platform with `packs_from_oci`, as
/// `left_out_line` of `platform-lib.sh` writes it. The line names each pack of
/// [`platform_left_out`].
fn left_out_note(text: &str) -> &str {
    let note = text
        .lines()
        .find(|l| l.contains("packs_from_oci: "))
        .unwrap_or_else(|| panic!("no line names the packs that leave:\n{text}"));
    assert!(
        platform_left_out()
            .iter()
            .all(|p| note.contains(p.as_str()))
            && note.ends_with(" leave the platform, and no check reads them"),
        "{note}"
    );
    note
}

/// The words of the check `id` in `checks.tsv` of a run of `stage`, as `check` of `lib.sh` writes
/// them.
fn check_label(stage: &Stage, id: &str) -> String {
    let checks = std::fs::read_to_string(stage.path("out/checks.tsv")).unwrap();
    checks
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{id}\t")))
        .unwrap_or_else(|| panic!("no words of {id}:\n{checks}"))
        .to_string()
}

/// #1055: the words of `verify-others` of case 1 and of `behind-scale` of case 5 give the count of
/// the profiles of the run. With `packs_from_oci`, the run has fewer profiles.
#[test]
fn platform_sh_gives_the_count_of_the_profiles_of_the_run_in_the_words_of_two_checks() {
    let mut counts = Vec::new();
    for outputs in [platform_outputs(), platform_outputs_from_oci()] {
        let profiles = outputs["profile_uids"].as_object().unwrap().len();
        let mut stage = platform_edit_stage();
        std::fs::write(stage.path("outputs.json"), tofu_output_json(&outputs)).unwrap();
        let pins: Vec<(&str, bool)> = PLATFORM_BEHIND.iter().map(|p| (*p, true)).collect();
        stage.strata("behind *", 1, &platform_behind_answer(&pins));
        count_requests_in_run(&stage);
        for case in ["1", "5"] {
            let (o, steps) = stage.run("platform.sh", &[case]);
            assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
        }
        assert_eq!(
            check_label(&stage, "verify-others"),
            format!(
                "#700: verify passes on the record of each of the other {} profiles, and of the release",
                profiles - 1
            )
        );
        assert!(
            check_label(&stage, "behind-scale").starts_with(&format!(
                "#700: behind on the records of the {profiles} profiles: "
            )),
            "{}",
            check_label(&stage, "behind-scale")
        );
        counts.push(profiles);
    }
    assert!(counts[1] < counts[0], "{counts:?}");
}

/// #1055: `tofu plan -detailed-exitcode` exits 2 for a plan that changes outputs alone. The output
/// `left_out` of #1053 gives such a plan for a platform that was built before it. `platform.sh`
/// takes such a plan as the baseline, and says so in `steps.log`. A plan that changes a resource, or that finds
/// a resource changed outside OpenTofu, stops the run before its case.
#[test]
fn platform_sh_takes_a_plan_that_changes_outputs_alone_as_the_baseline() {
    let wilma = |action: &str| serde_json::json!({"address": "spectrocloud_cluster_aws.wilma", "change": {"actions": [action]}});
    // a plan with the new output left_out, and the change of wilma and the drift of wilma
    let plan = |change: &str, drift: &[&str]| {
        let drift: Vec<serde_json::Value> = drift.iter().map(|a| wilma(a)).collect();
        serde_json::json!({"resource_changes": [wilma(change)], "resource_drift": drift,
            "output_changes": {"left_out": {"actions": ["create"]}}})
    };
    let outputs_alone = plan("no-op", &[]);
    let changes = [plan("update", &[]), plan("no-op", &["update"])];
    let run = |plan: &serde_json::Value| {
        let mut stage = platform_stage();
        stage.env("FAKE_PLAN_CHANGES", "1");
        std::fs::write(stage.path("plan.json"), plan.to_string()).unwrap();
        let (o, steps) = stage.run("platform.sh", &["8"]);
        (o, steps, stage.tofu_calls())
    };

    let (o, steps, tofu) = run(&outputs_alone);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    assert!(
        steps.contains("== the plan of the baseline changes outputs alone, "),
        "{steps}"
    );
    seen(&steps, &["bitnami-images"]);
    assert!(tofu.contains("-detailed-exitcode"), "{tofu}");
    assert!(tofu.contains("show -json"), "{tofu}");

    for changed in &changes {
        let (o, steps, _) = run(changed);
        assert_eq!(o.status.code(), Some(2), "{changed}\n{steps}");
        assert!(
            text(&o.stderr).contains("the platform is not at its baseline"),
            "{}",
            text(&o.stderr)
        );
        assert!(
            !steps.contains("changes outputs alone"),
            "{changed}\n{steps}"
        );
        not_run(&steps, &["bitnami-images"]);
    }
}

/// #1055: `platform.sh pins` writes a pin of each pack that leaves the platform with
/// `packs_from_oci`, also with the variable in `terraform/terraform.tfvars`. Its output and the file
/// of the pins say that the plan does not use such a pin. They also say to write the pins again
/// after a change of the variable (#1077).
#[test]
fn platform_sh_pins_writes_a_pin_of_each_pack_that_leaves_with_packs_from_oci_and_says_why() {
    let left = platform_left_out();
    let (mut stage, dir) = platform_pins_stage("packs_from_oci = true\n");
    let mut example = String::from("packs = {\n");
    for pack in &left {
        example.push_str(&format!(
            "  {pack} = {{ registry = \"Public Repo\", version = \"\", type = \"\" }}\n"
        ));
        stage.strata(
            &format!("packs {pack} *"),
            0,
            &packs_answer(pack, &[("Public Repo", &[("1.0.0", true, None)])]),
        );
    }
    example.push_str("}\n");
    std::fs::write(dir.join("terraform.tfvars.example"), example).unwrap();
    let (o, _) = stage.run("platform.sh", &["pins"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let pins = std::fs::read_to_string(dir.join("terraform.tfvars")).unwrap();
    for pack in &left {
        assert!(
            pins.contains(&format!(
                "  {pack} = {{ registry = \"Public Repo\", version = \"1.0.0\", "
            )),
            "{pack}:\n{pins}"
        );
    }
    let out = text(&o.stdout);
    let why = out.lines().last().unwrap_or_default();
    assert!(
        why.starts_with("packs_from_oci: ") && why.ends_with(" write the pins again."),
        "{out}"
    );
    assert_eq!(
        pins.lines().nth(1),
        Some(format!("# {why}").as_str()),
        "{pins}"
    );
}

/// #1077: `platform.sh pins` takes each version from the registry that the plan reads. With
/// `packs_from_oci` in `terraform/terraform.tfvars`, the plan reads each pack of `oci_pins` in
/// `move_registry_name`: the value in that file, or the default of the variable. So the pin takes
/// its version there, and names that registry. Each other pack, and each pack with no
/// `packs_from_oci`, keeps the registry of its line. The registry of each line holds other versions.
#[test]
fn platform_sh_pins_takes_each_version_from_the_registry_that_the_plan_reads() {
    let oci_pins = platform_oci_pins();
    let example = platform_example_pins();
    let default_registry = variable_default("terraform-platform", "move_registry_name").unwrap();
    let lab_registry = "lab-oci-registry";
    let in_example: &[ListedVersion] = &[("2.3.0", true, None), ("2.2.0", false, None)];
    let in_oci: &[ListedVersion] = &[("1.5.0", true, None), ("1.4.0", false, None)];
    for (lab, oci_registry) in [
        ("packs_from_oci = false\n".to_string(), None),
        (
            "packs_from_oci = true\n".to_string(),
            Some(default_registry.as_str()),
        ),
        (
            format!("packs_from_oci = true # a window\nmove_registry_name = \"{lab_registry}\"\n"),
            Some(lab_registry),
        ),
    ] {
        let (mut stage, dir) = platform_pins_stage(&lab);
        for (name, registry, _) in &example {
            let mut held = vec![(registry.as_str(), in_example)];
            if oci_pins.contains(name) {
                held.extend([(default_registry.as_str(), in_oci), (lab_registry, in_oci)]);
            }
            stage.strata(&format!("packs {name} *"), 0, &packs_answer(name, &held));
        }
        let (o, _) = stage.run("platform.sh", &["pins"]);
        assert_eq!(o.status.code(), Some(0), "{lab}{}", text(&o.stderr));
        let pins = std::fs::read_to_string(dir.join("terraform.tfvars")).unwrap();
        let out = text(&o.stdout);
        for (name, registry, behind) in &example {
            let (registry, versions) = match oci_registry {
                Some(oci) if oci_pins.contains(name) => (oci, in_oci),
                _ => (registry.as_str(), in_example),
            };
            let (version, ..) = versions[usize::from(*behind)];
            assert!(
                pins.contains(&format!(
                    "  {name} = {{ registry = \"{registry}\", version = \"{version}\", "
                )),
                "{lab}{name}:\n{pins}"
            );
            assert!(
                out.contains(&format!("{name}: {version} from {registry}")),
                "{lab}{name}:\n{out}"
            );
        }
    }
}

/// #700: case 4 gives the variable `domain` another value on wilma, through OpenTofu. The
/// variables route must give the value to each profile of `domain_teams` in `main.tf`. A route
/// that gives it to one profile less fails the check.
#[test]
fn platform_sh_case_4_gives_the_variable_domain_a_value_in_each_profile_that_declares_it() {
    let value = "edited.wilma.strata-live.internal";
    let teams = platform_domain_teams().len();
    let variables = |profiles: usize| {
        let entries: Vec<serde_json::Value> = platform_domain_teams()
            .iter()
            .take(profiles)
            .map(|team| {
                serde_json::json!({"profileUid": format!("t-{team}"),
                    "variables": [{"name": "domain", "value": value}]})
            })
            .collect();
        serde_json::json!({"variables": entries}).to_string()
    };
    let stage = platform_stage();
    stage.route(&cluster_variables_route("w-1"), &variables(teams));
    stage.route("/v1/profiles", r#"{"profiles":[{"name":"wilma-network@1.0.0","status":"ok","clusterCopy":{"status":"same"}}]}"#);
    stage.route("/v1/findings", r#"{"findings":[]}"#);
    let (o, steps) = stage.run("platform.sh", &["4"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "domain-observer-on",
            "domain-set",
            "domain-variables",
            "domain-record",
            "domain-back",
            "domain-observer-off",
        ],
    );
    seen(&steps, &["domain-observer"]);
    let tofu = stage.tofu_calls();
    assert!(
        tofu.contains(&format!("-var cluster_domain={value}")),
        "{tofu}"
    );
    assert!(
        tofu.contains("observer-up up --cluster wilma"),
        "the observer reads wilma: {tofu}"
    );
    assert!(
        tofu.contains("observer-up down --cluster wilma"),
        "the end removes the observer: {tofu}"
    );

    let stage = platform_stage();
    stage.route(&cluster_variables_route("w-1"), &variables(teams - 1));
    let (_, steps) = stage.run("platform.sh", &["4"]);
    failed(&steps, &["domain-variables"]);
}

/// A `count-requests` for the folder of a run. It writes two requests to its log, and runs the
/// command after `--`.
fn fake_count_requests() -> String {
    let (get, profile) = (Method::Get, profile_route("6a0000000000000000000001"));
    format!(
        r#"#!/usr/bin/env bash
while [ "$1" != -- ]; do
  [ "$1" = -log ] && log=$2
  shift
done
shift
printf '{get} {PACKS}\n{get} {profile}\n' > "$log"
exec "$@"
"#
    )
}

/// [`fake_count_requests`] in the folder of the run of `stage`, where `counter_built` of `lib.sh`
/// finds it.
fn count_requests_in_run(stage: &Stage) {
    std::fs::create_dir_all(stage.path("out")).unwrap();
    executable(&stage.path("out/count-requests"), &fake_count_requests());
}

/// The answer of `strata behind --json` for the pins `pins`, each a name and whether it is behind.
/// A pin that is behind has the newer version 2.0.0.
fn platform_behind_answer(pins: &[(&str, bool)]) -> String {
    let pins: Vec<serde_json::Value> = pins
        .iter()
        .map(|(name, behind)| {
            let newer = if *behind {
                serde_json::json!([{"version": "2.0.0"}])
            } else {
                serde_json::json!([])
            };
            serde_json::json!({"name": name, "behind": behind, "newer": newer})
        })
        .collect();
    serde_json::json!({"pins": pins}).to_string()
}

/// #700: case 5 runs `behind` on the records of the seven profiles behind the counter. Each pin
/// that the pins mark `# behind` must have a newer version. A marked pin with none fails.
#[test]
fn platform_sh_case_5_counts_the_requests_of_behind_and_finds_each_pin_behind() {
    let [cert_manager, argo_cd] = PLATFORM_BEHIND;
    let mut stage = platform_stage();
    count_requests_in_run(&stage);
    stage.strata(
        "behind *",
        1,
        &platform_behind_answer(&[(cert_manager, true), (argo_cd, true), ("vault", false)]),
    );
    let (o, steps) = stage.run("platform.sh", &["5"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(&steps, &["behind-rows"]);
    seen(&steps, &["behind-scale"]);
    let out = std::fs::read_to_string(stage.path("out/behind-scale.out")).unwrap();
    assert!(out.contains("with 2 requests"), "{out}");
    assert!(out.contains("3 pins, 2 behind"), "{out}");
    let calls = std::fs::read_to_string(stage.path("strata/calls")).unwrap();
    // the script reads the teams from the outputs, which OpenTofu sorts by name
    let mut teams: Vec<String> = platform_teams()
        .iter()
        .map(|(team, _)| format!("records/{team}.json"))
        .collect();
    teams.sort();
    assert!(
        calls.contains(&format!("behind {} --json -q", teams.join(" "))),
        "{calls}"
    );

    let mut stage = platform_stage();
    count_requests_in_run(&stage);
    stage.strata(
        "behind *",
        1,
        &platform_behind_answer(&[(cert_manager, true), (argo_cd, false)]),
    );
    let (_, steps) = stage.run("platform.sh", &["5"]);
    failed(&steps, &["behind-rows"]);
    let out = std::fs::read_to_string(stage.path("out/behind-rows.out")).unwrap();
    assert!(
        out.contains(&format!("{argo_cd}: no newer version")),
        "{out}"
    );
}

/// #700: case 6 removes the data profile from wilma, and then gives it back. The record of the
/// identity profile must pass `verify`, because its content did not change. The CRD of a Cluster is
/// gone.
#[test]
fn platform_sh_case_6_removes_the_data_profile_and_reads_the_identity_profile() {
    let stage = platform_stage();
    let (o, steps) = stage.run("platform.sh", &["6"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "data-off",
            "data-identity-content",
            "data-record",
            "data-back",
        ],
    );
    seen(&steps, &["data-crd", "data-compare", "data-pack-status"]);
    let status = std::fs::read_to_string(stage.path("out/data-pack-status.out")).unwrap();
    assert!(status.contains(r#""name":"keycloak""#), "{status}");
    assert!(
        stage.tofu_calls().contains("-var data_profile=false"),
        "{}",
        stage.tofu_calls()
    );
}

/// #700: case 7 counts the requests of the cycles of the observer on wilma, and groups the images
/// by the host of the registry. It reads the diff of prometheus-operator after an edit in place. A
/// container that ended with `OOMKilled` fails the check of the memory.
#[test]
fn platform_sh_case_7_reads_the_observer_on_wilma_at_scale() {
    let pod = |reason: Option<&str>| {
        let last = match reason {
            Some(r) => serde_json::json!({"terminated": {"reason": r}}),
            None => serde_json::json!({}),
        };
        serde_json::json!({"items": [{"metadata": {"name": "strata-observer-1"},
            "spec": {"nodeName": "node-1", "containers": [{"name": "observer", "resources": {"limits": {"memory": "512Mi"}}}]},
            "status": {"containerStatuses": [{"name": "observer", "restartCount": if reason.is_some() { 1 } else { 0 }, "lastState": last}]}}]})
        .to_string()
    };
    let observer_stage = |reason: Option<&str>| {
        let mut stage = platform_stage();
        stage.published(
            "t-observability",
            r#"[{"name":"prometheus-operator","tag":"1.0.0","type":"spectro","values":"retention: 10d\n"}]"#,
            "{}",
        );
        // the count copies the records of the baseline
        stage.strata("snapshot *", 0, "{}");
        std::fs::create_dir_all(stage.path("out/cycles")).unwrap();
        executable(
            &stage.path("out/cycles/count-requests"),
            &fake_count_requests(),
        );
        std::fs::write(stage.path("kube/observer-pod.json"), pod(reason)).unwrap();
        std::fs::write(
            stage.path("kube/summary.json"),
            r#"{"pods":[{"podRef":{"name":"strata-observer-1"},"containers":[{"name":"observer","memory":{"workingSetBytes":104857600}}]}]}"#,
        )
        .unwrap();
        stage.route(
            "/v1/images",
            r#"{"pods":"read","readAt":"2026-11-22T00:00:00Z","counts":{"images":4},"images":[
                {"ref":"quay.io/jetstack/cert-manager-controller:v1.21.1","match":"exact"},
                {"ref":"bitnami/keycloak:26.0.0","match":"exact"},
                {"ref":"nginx:1.27","match":"name-and-tag"},
                {"ref":"registry.k8s.io/pause:3.10","match":"none"}]}"#,
        );
        stage.route(
            "/v1/findings",
            r#"{"findings":[{"kind":"published-changed","profile":"wilma-observability@1.0.0","packs":["addon/prometheus-operator"]}]}"#,
        );
        stage.route(
            "/v1/packs/wilma-observability@1.0.0/addon/prometheus-operator/diff",
            r#"{"textTooLarge":true,"values":{},"manifests":[]}"#,
        );
        stage.env("CYCLE_TRIES", "3");
        stage
    };
    let stage = observer_stage(None);
    let (o, steps) = stage.run("platform.sh", &["7"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "observer-pods",
            "prometheus-edit",
            "prometheus-undo",
            "observer-no-oom",
            "observer-off",
        ],
    );
    seen(
        &steps,
        &[
            "observer-requests",
            "observer-images",
            "text-limit",
            "observer-memory",
        ],
    );
    let images = std::fs::read_to_string(stage.path("out/observer-images.out")).unwrap();
    for line in [
        "docker.io: 2 images, 0 with no pack",
        "quay.io: 1 images, 0 with no pack",
        "registry.k8s.io: 1 images, 1 with no pack",
        "no pack: registry.k8s.io/pause:3.10",
    ] {
        assert!(images.contains(line), "{line}:\n{images}");
    }
    let limit = std::fs::read_to_string(stage.path("out/text-limit.out")).unwrap();
    assert!(limit.contains(r#""textTooLarge":true"#), "{limit}");
    let memory = std::fs::read_to_string(stage.path("out/observer-memory.out")).unwrap();
    assert!(
        memory.contains("observer: working set 104857600 bytes"),
        "{memory}"
    );
    assert!(memory.contains("observer: limit 512Mi"), "{memory}");
    let requests = std::fs::read_to_string(stage.path("out/observer-requests.out")).unwrap();
    let errors = std::fs::read_to_string(stage.path("out/observer-requests.err")).unwrap();
    assert!(
        requests.contains("content: 2 requests"),
        "{requests}\n{errors}"
    );
    assert!(
        stage
            .tofu_calls()
            .contains("observer-up up --cluster wilma --read-pods"),
        "{}",
        stage.tofu_calls()
    );

    let stage = observer_stage(Some("OOMKilled"));
    let (_, steps) = stage.run("platform.sh", &["7"]);
    failed(&steps, &["observer-no-oom"]);
}

/// #700: for each pack of a Bitnami registry, case 8 lists the lines of its values that name an
/// image. It also lists the image and the state of each container of its pods.
#[test]
fn platform_sh_case_8_names_the_image_of_each_bitnami_chart_and_what_its_pods_run() {
    let stage = platform_stage();
    stage.route(
        &profile_route("t-identity"),
        r#"{"metadata":{"uid":"t-identity"},"spec":{"published":{"packs":[{"name":"keycloak","values":"image:\n  registry: docker.io\n  repository: bitnami/keycloak\n  tag: 26.0.0\n"}]}}}"#,
    );
    std::fs::write(
        stage.path("kube/pods.json"),
        r#"{"items":[{"metadata":{"namespace":"keycloak","labels":{"app.kubernetes.io/instance":"keycloak"}},
            "status":{"containerStatuses":[{"image":"docker.io/bitnami/keycloak:26.0.0","ready":false,
            "state":{"waiting":{"reason":"ImagePullBackOff"}}}]}}]}"#,
    )
    .unwrap();
    let (o, steps) = stage.run("platform.sh", &["8"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    seen(&steps, &["bitnami-images"]);
    let out = std::fs::read_to_string(stage.path("out/bitnami-images.out")).unwrap();
    for line in [
        "== keycloak, in wilma-identity",
        "3:  repository: bitnami/keycloak",
        "  keycloak docker.io/bitnami/keycloak:26.0.0 ready=false ImagePullBackOff",
        "== grafana, in wilma-observability",
    ] {
        assert!(out.contains(line), "{line}:\n{out}");
    }
}

/// #700: `platform.sh up` resolves the images first, then builds wilma and waits until each pack
/// of each add-on profile is ready. A pack that waits, or that Palette reports no status for,
/// fails the check, and its line says why. With no file of pins, `up` stops before it applies.
#[test]
fn platform_sh_up_waits_until_each_pack_is_ready_and_names_each_pack_that_is_not() {
    let [cert_manager, _] = PLATFORM_BEHIND;
    let [keycloak, _] = PLATFORM_BITNAMI;
    let stage = platform_stage();
    let (o, steps) = stage.run("platform.sh", &["up"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(&steps, &["images", "packs-ready"]);
    let ready = std::fs::read_to_string(stage.path("out/packs-ready.out")).unwrap();
    assert!(
        ready.contains(&format!("ready {cert_manager}: WorkloadsReady")),
        "{ready}"
    );
    assert!(
        ready.contains("ready wilma-security-glue: WorkloadsReady"),
        "{ready}"
    );
    assert!(stage.tofu_calls().contains("init -input=false"));

    let mut stage = platform_stage();
    stage.route(
        &cluster_route("w-1"),
        &wilma_document(|name| {
            if name == keycloak {
                serde_json::json!({"type": "Healthy", "status": "False",
                    "reason": "InstallingWorkloads", "message": "Back-off pulling image docker.io/bitnami/keycloak"})
            } else {
                pack_ready(name)
            }
        }),
    );
    stage.env("READY_TRIES", "2");
    let (o, steps) = stage.run("platform.sh", &["up"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["packs-ready"]);
    let ready = std::fs::read_to_string(stage.path("out/packs-ready.out")).unwrap();
    assert!(
        ready.contains(&format!(
            "waiting {keycloak}: InstallingWorkloads Back-off pulling image docker.io/bitnami/keycloak"
        )),
        "{ready}"
    );

    let stage = platform_stage();
    std::fs::remove_file(stage.path("live/terraform-platform/terraform.tfvars")).unwrap();
    let (o, _) = stage.run("platform.sh", &["up"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("run examples/live/platform.sh pins first"),
        "{}",
        text(&o.stderr)
    );
    let tofu = std::fs::read_to_string(stage.path("tofu.log")).unwrap_or_default();
    assert!(!tofu.contains(" apply"), "{tofu}");
}

/// #700: `platform.sh images` asks crane for the digest of each image of the output `images` of a
/// plan. It passes when each image resolves, applies nothing, and leaves no plan file. With images
/// of `docker.io/bitnami` that crane does not resolve, `platform.sh up` stops before the apply. Its
/// standard error names each image with the error of crane.
#[test]
fn platform_sh_images_passes_when_each_image_resolves_and_up_stops_when_one_does_not() {
    let stage = platform_stage();
    let (o, steps) = stage.run("platform.sh", &["images"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(&steps, &["images"]);
    let out = std::fs::read_to_string(stage.path("out/images.out")).unwrap();
    let images = platform_images("docker.io/bitnamilegacy");
    for (pack, refs) in &images {
        let image = refs[0].as_str().unwrap();
        assert!(
            out.contains(&format!("{pack}: {image} {IMAGE_DIGEST}")),
            "{out}"
        );
    }
    assert!(!out.contains("packs_from_oci"), "{out}");
    let crane = std::fs::read_to_string(stage.path("crane.log")).unwrap();
    assert_eq!(crane.lines().count(), images.len(), "{crane}");
    let tofu = stage.tofu_calls();
    assert!(
        tofu.contains(" plan ") && tofu.contains(" show -json "),
        "{tofu}"
    );
    assert!(!tofu.contains(" apply"), "{tofu}");
    let left: Vec<_> = std::fs::read_dir(stage.path("tmp")).unwrap().collect();
    assert!(left.is_empty(), "the plan file stays: {left:?}");

    let mut stage = platform_stage();
    let gone = platform_images("docker.io/bitnami");
    let missing: Vec<&str> = PLATFORM_BITNAMI
        .iter()
        .map(|pack| gone[*pack][0].as_str().unwrap())
        .collect();
    stage.env("FAKE_CRANE_MISSING", &missing.join(" "));
    std::fs::write(stage.path("plan.json"), platform_plan(gone.clone())).unwrap();
    let (o, steps) = stage.run("platform.sh", &["up"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["images"]);
    assert!(!steps.contains("packs-ready"), "{steps}");
    let stderr = text(&o.stderr);
    for (pack, image) in PLATFORM_BITNAMI.iter().zip(&missing) {
        let start = format!("does not resolve: {image}, of {pack}: ");
        let line = stderr
            .lines()
            .find(|line| line.starts_with(&start))
            .unwrap_or_else(|| panic!("{start}\n{stderr}"));
        // the last line of the answer of the stand-in is the error, and not the warning before it
        assert!(
            line.contains("MANIFEST_UNKNOWN") && !line.contains("falling back"),
            "{line}"
        );
    }
    assert_eq!(
        stderr.matches("does not resolve").count(),
        missing.len(),
        "{stderr}"
    );
    assert!(!stage.tofu_calls().contains(" apply"));
    let [_, fail, _] = VERDICTS;
    let summary = std::fs::read_to_string(stage.path("out/summary.md")).unwrap();
    assert!(
        summary.contains(&format!("| {fail} | `images` |")),
        "{summary}"
    );
}

/// #700: `platform.sh down` removes the add-on profiles from wilma first. Then it deletes each claim
/// of a volume while the CSI driver runs, and then it destroys. It deletes each version of each
/// profile name. The inventory counts the objects that the workloads, the zone, and the policy
/// leave. #1004: with outputs that have no `cluster_uid`, `down` runs the destroy with no apply
/// and no `kubectl`. It deletes each version of each profile name, and the inventory finds nothing.
#[test]
fn platform_sh_down_removes_the_add_ons_and_the_claims_first_or_only_destroys_with_no_cluster() {
    let mut stage = platform_stage();
    stage.route(
        &cluster_route("w-1"),
        r#"{"metadata":{"name":"wilma"},"status":{"state":"Running","packs":[{"name":"ubuntu-aws","profileUid":"r-1"}]}}"#,
    );
    stage.route(
        PROFILE_LISTING,
        r#"{"items":[{"metadata":{"name":"wilma-security","uid":"t-security"}},
            {"metadata":{"name":"wilma-logging","uid":"lg-1"}}]}"#,
    );
    stage.command("aws", FAKE_AWS);
    let log = stage.path("tofu.log");
    stage.env("FAKE_KUBECTL_LOG", log.to_str().unwrap());
    let (o, steps) = stage.run("platform.sh", &["down"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{steps}\n{}\n{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    let calls = stage.tofu_calls();
    let at = |needle: &str| {
        calls
            .lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("{needle}:\n{calls}"))
    };
    assert!(at("-var addons=false") < at("delete pvc --all -A --wait=true"));
    assert!(at("delete pvc --all -A --wait=true") < at(" destroy"));
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    for uid in ["t-security", "lg-1"] {
        let delete = format!("DELETE {}", profile_route(uid));
        assert!(curl.contains(&delete), "{delete}:\n{curl}");
    }
    let aws = std::fs::read_to_string(stage.path("aws/calls.log")).unwrap();
    for call in [
        "resourcegroupstaggingapi get-resources --tag-filters Key=kubernetes.io/cluster/wilma",
        "ec2 describe-volumes --filters Name=tag-key,Values=ebs.csi.aws.com/cluster",
        "route53 list-hosted-zones-by-name --dns-name wilma.strata-live.internal",
        "iam list-role-policies --role-name nodes.cluster-api-provider-aws.sigs.k8s.io",
        "Name=tag-key,Values=sigs.k8s.io/cluster-api-provider-aws/cluster/wilma",
    ] {
        assert!(aws.contains(call), "{call}:\n{aws}");
    }
    assert!(
        aws.contains("PolicyNames[?@ == 'strata-live-wilma-external-dns']"),
        "{aws}"
    );

    // the state of an up that stopped at the create of the profiles: no cluster_uid
    let mut outputs = platform_outputs();
    for name in [
        "cluster_uid",
        "profile_uids",
        "on_cluster",
        "network_next_uid",
        "moved_uids",
    ] {
        outputs.as_object_mut().unwrap().remove(name);
    }
    std::fs::write(stage.path("outputs.json"), tofu_output_json(&outputs)).unwrap();
    for file in ["tofu.log", "curl.log"] {
        std::fs::remove_file(stage.path(file)).unwrap();
    }
    let (o, steps) = stage.run("platform.sh", &["down"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{steps}\n{}\n{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    assert!(steps.contains("== the state has no cluster"), "{steps}");
    let calls = stage.tofu_calls();
    assert!(calls.contains(" destroy "), "{calls}");
    assert!(
        !calls.contains(" apply ") && !calls.contains("kubectl"),
        "{calls}"
    );
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        curl.contains(&format!("DELETE {}", profile_route("t-security"))),
        "{curl}"
    );
    assert!(
        text(&o.stdout).contains("== aws, cluster wilma"),
        "{}",
        text(&o.stdout)
    );
}

/// #1051: `platform.sh down` with a `tofu` that fails the read of the VPC of wilma. The add-on step
/// fails, and `down` says that wilma has no VPC. It runs no `kubectl`, and each destroy has no
/// refresh. It deletes each version of each profile name, and the inventory reads AWS. Then a
/// `tofu` that refuses the add-on step with another error stops `down` before the destroy.
#[test]
fn platform_sh_down_destroys_with_no_refresh_when_the_read_of_the_vpc_fails_and_stops_at_another_failure()
 {
    let mut stage = platform_stage();
    stage.route(
        PROFILE_LISTING,
        r#"{"items":[{"metadata":{"name":"wilma-security","uid":"t-security"}}]}"#,
    );
    stage.command("aws", FAKE_AWS);
    let log = stage.path("tofu.log");
    stage.env("FAKE_KUBECTL_LOG", log.to_str().unwrap());
    stage.env("FAKE_NO_VPC", "1");
    let (o, steps) = stage.run("platform.sh", &["down"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{steps}\n{}\n{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    assert!(
        steps.contains("== wilma has no VPC") && steps.contains("== the destroy, with no refresh"),
        "{steps}"
    );
    let calls = stage.tofu_calls();
    assert!(calls.contains("-var addons=false"), "{calls}");
    assert!(!calls.contains("kubectl"), "{calls}");
    let destroys: Vec<&str> = calls.lines().filter(|l| l.contains(" destroy ")).collect();
    assert!(
        !destroys.is_empty() && destroys.iter().all(|l| l.contains(" -refresh=false")),
        "{calls}"
    );
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        curl.contains(&format!("DELETE {}", profile_route("t-security"))),
        "{curl}"
    );
    assert!(
        text(&o.stdout).contains("== aws, cluster wilma"),
        "{}",
        text(&o.stdout)
    );

    // the add-on step fails with an error that is not the read of the VPC
    stage.env("FAKE_NO_VPC", "");
    stage.env("FAKE_APPLY_REFUSALS", "1");
    std::fs::remove_file(stage.path("tofu.log")).unwrap();
    let (o, steps) = stage.run("platform.sh", &["down"]);
    assert_ne!(o.status.code(), Some(0), "{steps}");
    assert!(
        text(&o.stderr).contains("tofu apply failed"),
        "{}",
        text(&o.stderr)
    );
    let calls = stage.tofu_calls();
    assert!(
        calls.contains("-var addons=false") && !calls.contains(" destroy "),
        "{calls}"
    );
}

/// #1053: `platform.sh down` with pebbles in the state and a `tofu` that fails the read of the VPC
/// of wilma. The failed add-on step leaves the add-on profiles on pebbles, and `down` says so. It
/// reads neither cluster for its add-ons, runs no `kubectl`, and each destroy has no refresh. It
/// deletes each profile name of pebbles in the second project.
#[test]
fn platform_sh_down_with_no_vpc_of_wilma_waits_for_no_add_on_and_deletes_no_claim_of_pebbles() {
    let mut stage = boundary_stage();
    stage.route(
        PROFILE_LISTING,
        r#"{"items":[{"metadata":{"name":"pebbles-apps","uid":"pa-1"}}]}"#,
    );
    stage.command("aws", FAKE_AWS);
    let log = stage.path("tofu.log");
    stage.env("FAKE_KUBECTL_LOG", log.to_str().unwrap());
    stage.env("FAKE_NO_VPC", "1");
    let (o, steps) = stage.run("platform.sh", &["down"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{steps}\n{}\n{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    assert!(
        steps.contains("== wilma has no VPC")
            && steps.contains(" stay on pebbles, and its workloads keep their claims: ")
            && steps.contains("== the destroy, with no refresh"),
        "{steps}"
    );
    assert!(!steps.contains("still on"), "{steps}");
    let calls = stage.tofu_calls();
    assert!(!calls.contains("kubectl"), "{calls}");
    let destroys: Vec<&str> = calls.lines().filter(|l| l.contains(" destroy ")).collect();
    assert!(
        !destroys.is_empty() && destroys.iter().all(|l| l.contains(" -refresh=false")),
        "{calls}"
    );
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    for uid in ["w-1", PEBBLES_UID] {
        assert!(!curl.contains(&cluster_route(uid)), "{uid}:\n{curl}");
    }
    assert!(
        curl.contains(&format!("DELETE {}", profile_route("pa-1"))),
        "{curl}"
    );
}

/// #700: the options of `aws-inventory.sh` count what a cluster with workloads leaves. Each count
/// of an option has its own line, and a hosted zone that is left gives the exit 1.
#[test]
fn aws_inventory_counts_the_objects_of_each_option() {
    let root = tempfile::tempdir().unwrap();
    let bin = fake_bin(root.path(), &[("aws", FAKE_AWS)]);
    let fake = root.path().join("aws");
    std::fs::create_dir_all(&fake).unwrap();
    std::fs::write(fake.join("list-hosted-zones-by-name"), "/hostedzone/Z1\n").unwrap();
    let o = Command::new("bash")
        .arg(live_script("aws-inventory.sh"))
        .args([
            "wilma",
            "us-east-2",
            "--kubernetes-tags",
            "--csi-volumes",
            "--zone",
            "wilma.strata-live.internal.",
            "--role-policy",
            "nodes:strata-live-wilma-external-dns",
        ])
        .env("PATH", path_with(&bin))
        .env("FAKE_AWS", &fake)
        .output_locked()
        .unwrap();
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    for line in ["kubernetes tags", "csi volumes", "role policies"] {
        assert!(
            out.lines()
                .any(|l| l.starts_with(line) && l.trim_end().ends_with(" 0")),
            "{line}: {out}"
        );
    }
    assert!(
        out.lines()
            .any(|l| l.starts_with("hosted zones") && l.trim_end().ends_with(" 1")),
        "{out}"
    );
    let calls = std::fs::read_to_string(fake.join("calls.log")).unwrap();
    assert!(
        calls.contains("--query HostedZones[?Name == 'wilma.strata-live.internal.'].Id"),
        "the name loses its last dot, and the query gives it back: {calls}"
    );

    // an option that the script does not know
    let o = Command::new("bash")
        .arg(live_script("aws-inventory.sh"))
        .args(["wilma", "us-east-2", "--zones"])
        .env("PATH", path_with(&bin))
        .env("FAKE_AWS", &fake)
        .output_locked()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}

/// The ARNs that the Resource Groups Tagging API lists for wilma after a destroy in the live window.
/// They are 4 instances, 4 volumes, and 4 network interfaces.
fn tagged_after_destroy() -> String {
    ["instance/i-", "volume/vol-", "network-interface/eni-"]
        .iter()
        .flat_map(|kind| {
            (1..=4).map(move |i| format!("arn:aws:ec2:us-east-2:123456789012:{kind}{i}"))
        })
        .collect::<Vec<_>>()
        .join("\t")
}

/// The line `kubernetes tags` of `aws-inventory.sh` with `--kubernetes-tags`, with the stand-in
/// answers `answers`, and the exit of the script.
fn kubernetes_tags(answers: &[(&str, &str)]) -> (Option<i32>, String) {
    let (o, _) = aws_inventory(&["--kubernetes-tags"], answers);
    let line = text(&o.stdout)
        .lines()
        .find(|l| l.starts_with("kubernetes tags"))
        .unwrap_or_else(|| panic!("no line kubernetes tags: {}", text(&o.stdout)))
        .to_string();
    (o.status.code(), line)
}

/// #970: after a destroy, the Resource Groups Tagging API still lists 12 resources of wilma, and
/// `describe-tags` of EC2 still lists the id of each. The describe call of each type finds no
/// volume and no network interface of them, and each instance is terminated. So the line
/// `kubernetes tags` counts 0, and the inventory exits 0. A volume that `describe-volumes` still
/// finds counts. A security group that `describe-tags` lists counts, and so does a load balancer,
/// which is not a resource of EC2.
#[test]
fn aws_inventory_counts_no_tagged_resource_that_ec2_no_longer_finds() {
    let tagged = tagged_after_destroy();
    let ids: Vec<&str> = tagged
        .split('\t')
        .filter_map(|arn| arn.rsplit('/').next())
        .collect();
    let deleted = ids.join("\t");
    let (code, line) = kubernetes_tags(&[("get-resources", &tagged), ("describe-tags", &deleted)]);
    assert_eq!(
        (code, line.split_whitespace().last()),
        (Some(0), Some("0")),
        "{line}"
    );

    let group = "arn:aws:ec2:us-east-2:123456789012:security-group/sg-1";
    let balancer = "arn:aws:elasticloadbalancing:us-east-2:123456789012:loadbalancer/net/a/1";
    let (code, line) = kubernetes_tags(&[
        ("get-resources", &format!("{tagged}\t{group}\t{balancer}")),
        ("describe-tags", &format!("{deleted}\tsg-1")),
        ("describe-volumes", "vol-2\n"),
    ]);
    assert_eq!(
        (code, line.split_whitespace().last()),
        (Some(1), Some("3")),
        "{line}"
    );
}

/// #700: the section of `platform.sh` in `live-runs.md` names each check of the script, and no
/// other check.
#[test]
fn the_page_of_live_runs_names_each_check_of_platform_sh() {
    assert_page_names_each_check("platform.sh");
}

/// The key of the role in the tests of `observer-clusters.sh`: a user whose one role is Project
/// Viewer in the project `p-1` of cluster A.
const SET_ROLE_KEY: &str = "set-role-k";

/// A stand-in for the observer, which logs its arguments to `$FAKE_STRATA/observer.log`. It prints
/// the summary of a set with the row of cluster A and the selector. The observer checked cluster A,
/// with one cause of Not checked. The status of the row is `$FAKE_ROW_STATUS`, or `ok`. The key
/// `api-key` of `--keys` must be the key of the role, and `PALETTE_PROJECT_UID` must name the
/// project of the role.
const FAKE_SET_OBSERVER: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_STRATA/observer.log"
keys=""; prev=""
for a in "$@"; do [ "$prev" = --keys ] && keys=$a; prev=$a; done
[ "$(cat "$keys/api-key")" = set-role-k ] && [ "$PALETTE_PROJECT_UID" = p-1 ] || exit 2
row='{"uid":"c-a","project":{"uid":"p-1"},"status":"'"${FAKE_ROW_STATUS:-ok}"'","notChecked":1,"checkedAt":"2026-11-23T12:00:00Z"}'
echo '{"page":"ok","clusters":['"$row"'],"selectors":[{"selector":"tag:env=prod","clusters":1}]}'
"#;

/// The search of the clusters: the key of the example gets cluster A at each scope. The key of the
/// role gets HTTP 403 with `AccessDenied` at tenant scope, and cluster A in the project `p-1`. The
/// stand-in logs the project of each search to `$FAKE_ROUTES/searches`.
fn fake_set_search() -> String {
    let (key, asked) = (
        Stage::route_key(CLUSTER_SEARCH),
        Stage::sent_key(Method::Post.as_str(), CLUSTER_SEARCH),
    );
    let denied = error_body(
        Denial::Route.as_str(),
        "project.list operation is not permitted",
    );
    format!(
        r#"#!/usr/bin/env bash
key={key}
project=$(sed -n 's/^{PROJECT_UID_HEADER}: //p' "$FAKE_ROUTES/{asked}.request")
echo "${{project:-tenant}}" >> "$FAKE_ROUTES/searches"
items='{{"items":[{{"metadata":{{"uid":"c-a","name":"fred","labels":{{"env":"prod"}}}},"specSummary":{{"projectMeta":{{"uid":"p-1","name":"dev"}}}}}}]}}'
if [ -n "$project" ]; then
  echo 200 > "$FAKE_ROUTES/$key.as-{SET_ROLE_KEY}.status"; echo "$items" > "$FAKE_ROUTES/$key.as-{SET_ROLE_KEY}"
else
  echo 403 > "$FAKE_ROUTES/$key.as-{SET_ROLE_KEY}.status"
  echo '{denied}' > "$FAKE_ROUTES/$key.as-{SET_ROLE_KEY}"
fi
echo "$items"
"#
    )
}

/// A stage of `observer-clusters.sh`: Palette answers the key of the example, and answers the key of
/// the role as the code of Palette says. strata answers the commands of the key of the role, and the
/// stand-in of the observer runs stage 4.
fn observer_clusters_stage() -> Stage {
    let mut stage = baseline_stage();
    stage.strata(
        &format!("snapshot {CLUSTER_PREFIX}c-a -o a.json"),
        0,
        r#"{"source":{"cluster":{"uid":"c-a","labels":{"purpose":"strata-live-example"}}}}"#,
    );
    stage.route(&cluster_metadata_route("c-a"), "{}");
    stage.route(TAG_FILTERS, r#"{"uid":"f-1"}"#);
    stage.route(TAG_FILTER_LISTING, r#"{"items":[]}"#);
    stage.route_as(
        TAG_FILTER_LISTING,
        SET_ROLE_KEY,
        403,
        &error_body(
            Denial::Route.as_str(),
            &access_denied_message("filter.list", "tenant"),
        ),
    );
    stage.route(&tag_filter_route("f-1"), "{}");
    stage.route_as(
        &tag_filter_route("f-1"),
        SET_ROLE_KEY,
        500,
        &error_body(
            Denial::Object.as_str(),
            &operation_forbidden_message("filter.get"),
        ),
    );
    executable(
        &stage
            .path("routes")
            .join(format!("{}.sh", Stage::route_key(CLUSTER_SEARCH))),
        &fake_set_search(),
    );
    let listed = r#"{"projectUid":"p-1","clusters":[{"uid":"c-a","projectUid":"p-1"}]}"#;
    stage.strata(
        "list clusters --tag env=prod --project p-1 --json",
        0,
        listed,
    );
    stage.strata_err("list clusters --tag env=prod --json", 2, "error: HTTP 403");
    stage.strata_err(
        "list clusters --filter strata-live-set *",
        2,
        "error: HTTP 403",
    );
    stage.strata(
        "list clusters --detail --cluster c-a --json",
        0,
        r#"{"clusters":[{"uid":"c-a","profiles":[{"uid":"r-1"}]}]}"#,
    );
    stage.strata(
        "snapshot r-1 -o records/r-1.json",
        0,
        r#"{"schema":"strata-snapshot/1","source":{"uid":"r-1"}}"#,
    );
    stage.command("fake-set-observer", FAKE_SET_OBSERVER);
    let observer = stage.path("bin/fake-set-observer").display().to_string();
    stage.env("OBSERVER_BIN", &observer);
    stage.env("OBSERVER_ROLE_KEY", SET_ROLE_KEY);
    stage
}

/// #702: each check of `observer-clusters.sh` passes against a stand-in with the answers that the code
/// of Palette gives the key of the role. The search of the role at tenant scope has no project, and the
/// search of its project names `p-1`. The observer gets the key of the role as `api-key`, and no file
/// of the run holds the key at the end.
#[test]
fn observer_clusters_sh_passes_each_check_when_palette_answers_the_key_of_the_role_as_its_code_says()
 {
    let stage = observer_clusters_stage();
    let (o, steps) = stage.run("observer-clusters.sh", &[]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "record",
            "label",
            "filter-create",
            "filters-control",
            "filters-control-says",
            "filters-role",
            "filters-role-says",
            "filter-role",
            "filter-role-says",
            "search-body",
            "search-control",
            "search-control-says",
            "search-role-tenant",
            "search-role-tenant-says",
            "search-role-project",
            "search-role-project-says",
            "list-role-project",
            "list-role-project-row",
            "list-role-tenant",
            "list-role-filter",
            "observer-records",
            "observer-once",
            "observer-row",
            "observer-selector",
            "observer-no-key",
            "unlabel",
            "filter-delete",
            "baseline",
        ],
    );
    let searches = std::fs::read_to_string(stage.path("routes/searches")).unwrap();
    assert_eq!(searches, "tenant\ntenant\np-1\n", "{searches}");
    let calls = std::fs::read_to_string(stage.path("strata/observer.log")).unwrap();
    assert!(
        calls.contains("once --strata ")
            && calls.contains(&format!(
                "--clusters {TAG_PREFIX}env=prod --keys keys --cluster-uid c-a"
            )),
        "{calls}"
    );
    // the records are gzipped, so the test reads each file as bytes
    for path in walk(&stage.path("out")) {
        let body = std::fs::read(&path).unwrap();
        assert!(
            !body
                .windows(SET_ROLE_KEY.len())
                .any(|w| w == SET_ROLE_KEY.as_bytes()),
            "{} holds the key of the role",
            path.display()
        );
    }
    assert!(
        !stage.path("out/keys").exists(),
        "the file of the keys stays"
    );
}

/// The script judges the answer that the code of Palette gives. So with a key that Palette does not
/// refuse at tenant scope, the check of that refusal fails.
#[test]
fn observer_clusters_sh_fails_the_checks_of_the_refusals_when_palette_answers_the_key_of_the_role()
{
    let stage = observer_clusters_stage();
    let refusal = format!(
        "{}.as-{SET_ROLE_KEY}.status",
        Stage::route_key(TAG_FILTER_LISTING)
    );
    std::fs::remove_file(stage.path("routes").join(refusal)).unwrap();
    let (o, steps) = stage.run("observer-clusters.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["filters-role-says"]);
    passed(&steps, &["filter-role-says", "search-role-tenant-says"]);
}

/// #1003: the stand-in of the observer checked cluster A, with one cause of Not checked. It gives
/// the row the status `not-checked`, as the observer did before #1003. So `observer-row` fails.
#[test]
fn observer_clusters_sh_fails_observer_row_when_the_row_of_a_checked_cluster_is_not_checked() {
    let mut stage = observer_clusters_stage();
    stage.env("FAKE_ROW_STATUS", "not-checked");
    let (o, steps) = stage.run("observer-clusters.sh", &[]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["observer-row"]);
    passed(&steps, &["observer-once", "observer-selector"]);
}

#[test]
fn observer_clusters_sh_says_could_not_check_with_no_key_of_the_role() {
    let mut stage = observer_clusters_stage();
    stage.env("OBSERVER_ROLE_KEY", "");
    let (o, _) = stage.run("observer-clusters.sh", &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("could not check"),
        "{}",
        text(&o.stderr)
    );
}

// ---- the boundary of a project (#701) ---------------------------------------------------------

/// The made-up names of the projects in the tests of pebbles: the lab project, and the second
/// project of pebbles, with its uid.
const LAB_PROJECT_NAME: &str = "bedrock";
const SECOND_PROJECT: &str = "quarry";
const SECOND_PROJECT_UID: &str = "p-quarry";

/// The key of the user with the one role Project Viewer in the second project, and its name and uid
/// in Palette.
const SECOND_ROLE_KEY: &str = "second-role-k";
const SECOND_KEY_NAME: &str = "second-viewer";
const SECOND_KEY_UID: &str = "ak-2";

/// The uids of pebbles, and of the profile of the tenant on both clusters.
const PEBBLES_UID: &str = "pb-1";
const SHARED_UID: &str = "sh-1";

/// The packs of the team of pebbles: the local `workload_packs` of `terraform-platform/pebbles.tf`.
fn pebbles_team() -> Vec<String> {
    let file = std::fs::read_to_string(live_script("terraform-platform/pebbles.tf")).unwrap();
    let line = file
        .lines()
        .find_map(|l| l.trim().strip_prefix("workload_packs = "))
        .expect("pebbles.tf has the local workload_packs");
    serde_json::from_str(line).unwrap()
}

/// The add-on profiles that pebbles runs, by key, with the packs of each, as in `pebbles.tf`. The
/// key `shared` is the profile of the tenant.
fn pebbles_profiles() -> Vec<(&'static str, &'static str, Vec<String>)> {
    let team = |t: &str| {
        platform_teams()
            .into_iter()
            .find(|(name, _)| name == t)
            .unwrap()
            .1
            .into_iter()
            .chain([format!("wilma-{t}-glue")])
            .collect::<Vec<_>>()
    };
    vec![
        (
            "apps",
            "pa-1",
            pebbles_team()
                .into_iter()
                .chain(["pebbles-apps-glue".to_string()])
                .collect(),
        ),
        ("data", "cd-1", team("data")),
        ("control", "cc-1", team("control")),
        ("shared", SHARED_UID, vec!["wilma-shared".to_string()]),
    ]
}

/// The OpenTofu outputs of wilma and pebbles at their baseline. wilma also runs the profile of the
/// tenant.
fn boundary_outputs() -> serde_json::Value {
    let on: serde_json::Map<String, serde_json::Value> = pebbles_profiles()
        .into_iter()
        .map(|(key, uid, _)| (key.to_string(), serde_json::json!(uid)))
        .collect();
    let copies: serde_json::Map<String, serde_json::Value> = pebbles_profiles()
        .into_iter()
        .filter(|(key, _, _)| *key == "data" || *key == "control")
        .map(|(key, uid, _)| {
            let copy = serde_json::json!({"name": format!("wilma-{key}"), "version": "1.0.0",
                "uid": uid, "wilma_uid": format!("t-{key}")});
            (key.to_string(), copy)
        })
        .collect();
    let extra = serde_json::json!({
        "second_project": SECOND_PROJECT, "second_project_uid": SECOND_PROJECT_UID,
        "workload_uid": PEBBLES_UID, "workload_name": "pebbles", "workload_release_uid": "pr-1",
        "workload_on_cluster": on, "copies": copies,
        "shared_profile_uid": SHARED_UID, "shared_profile_name": "wilma-shared",
        "set_selector": format!("{TAG_PREFIX}hub=wilma"),
        "workload_profile_names": ["pebbles-release", "pebbles-apps", "wilma-data", "wilma-control"],
    });
    let mut outputs = merged(platform_outputs(), extra);
    outputs["on_cluster"]["shared"] = serde_json::json!(SHARED_UID);
    outputs
}

/// The document of pebbles: Running, with each pack of each profile of [`pebbles_profiles`].
/// `condition` gives the condition of each pack.
fn pebbles_document(condition: impl Fn(&str) -> serde_json::Value) -> String {
    let mut packs = Vec::new();
    for (_, uid, names) in pebbles_profiles() {
        for name in names {
            packs.push(
                serde_json::json!({"name": name, "profileUid": uid, "condition": condition(&name)}),
            );
        }
    }
    serde_json::json!({"metadata": {"name": "pebbles", "uid": PEBBLES_UID},
        "status": {"state": "Running", "packs": packs}})
    .to_string()
}

/// A stage of `platform.sh` and `platform-boundary.sh` with wilma and pebbles at their baseline. Each
/// pack of each cluster is ready. Both clusters run the profile of the tenant. The lab project is
/// [`LAB_PROJECT_NAME`], and the second project is [`SECOND_PROJECT`].
fn boundary_stage() -> Stage {
    let mut stage = platform_stage();
    std::fs::write(
        stage.path("outputs.json"),
        tofu_output_json(&boundary_outputs()),
    )
    .unwrap();
    let mut wilma: serde_json::Value = serde_json::from_str(&wilma_document(pack_ready)).unwrap();
    wilma["status"]["packs"].as_array_mut().unwrap().push(serde_json::json!({
        "name": "wilma-shared", "profileUid": SHARED_UID, "condition": pack_ready("wilma-shared"),
    }));
    stage.route(&cluster_route("w-1"), &wilma.to_string());
    stage.route(&cluster_route(PEBBLES_UID), &pebbles_document(pack_ready));
    stage.route(
        &cluster_kubeconfig_route(PEBBLES_UID),
        "apiVersion: v1 # fake-kubeconfig\n",
    );
    for (_, uid, packs) in pebbles_profiles() {
        let packs: Vec<serde_json::Value> = packs
            .iter()
            .map(|name| serde_json::json!({"name": name, "tag": "1.0.0", "type": "spectro", "values": ""}))
            .collect();
        stage.route(
            &profile_route(uid),
            &serde_json::json!({"metadata": {"uid": uid}, "spec": {"published": {"type": "add-on", "packs": packs}}})
                .to_string(),
        );
    }
    let tfvars = stage.path("lab.tfvars");
    std::fs::write(
        &tfvars,
        format!("palette_project = \"{LAB_PROJECT_NAME}\"\n"),
    )
    .unwrap();
    stage.env("TFVARS", tfvars.to_str().unwrap());
    stage.env("STRATA_LIVE_SECOND_PROJECT", SECOND_PROJECT);
    stage
}

/// The last request of `METHOD path` that the stand-in of Palette got: its query and its headers.
fn last_request(stage: &Stage, method: &str, path: &str) -> String {
    let file = format!("{}.request", Stage::sent_key(method, path));
    std::fs::read_to_string(stage.path("routes").join(file)).unwrap()
}

/// #701: with a second project, `platform.sh up` gives each command of OpenTofu that project. It
/// waits until each pack of wilma and of pebbles is ready, and it reads pebbles in the second
/// project. A pack of pebbles that waits fails the check of pebbles alone.
#[test]
fn platform_sh_up_builds_pebbles_in_the_second_project_and_waits_until_each_of_its_packs_is_ready()
{
    let stage = boundary_stage();
    let (o, steps) = stage.run("platform.sh", &["up"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(&steps, &["images", "packs-ready", "workload-packs-ready"]);
    let calls = stage.tofu_calls();
    let applies = calls.lines().filter(|l| l.contains(" apply")).count();
    let projects = calls
        .lines()
        .filter(|l| *l == format!("second project {SECOND_PROJECT}"))
        .count();
    assert!(applies > 0 && projects >= applies, "{calls}");
    let read = last_request(&stage, Method::Get.as_str(), &cluster_route(PEBBLES_UID));
    assert!(
        read.contains(&format!("{PROJECT_UID_HEADER}: {SECOND_PROJECT_UID}")),
        "{read}"
    );
    let ready = std::fs::read_to_string(stage.path("out/workload-packs-ready.out")).unwrap();
    assert!(ready.contains("ready wilma-shared"), "{ready}");

    let [_, grafana] = PLATFORM_BITNAMI;
    let stage = boundary_stage();
    stage.route(
        &cluster_route(PEBBLES_UID),
        &pebbles_document(|name| {
            if name == grafana {
                serde_json::json!({"status": "False", "reason": "ImagePullBackOff"})
            } else {
                pack_ready(name)
            }
        }),
    );
    let (o, steps) = stage.run("platform.sh", &["up"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    passed(&steps, &["packs-ready"]);
    failed(&steps, &["workload-packs-ready"]);
    let ready = std::fs::read_to_string(stage.path("out/workload-packs-ready.out")).unwrap();
    assert!(
        ready.contains(&format!("waiting {grafana}: ImagePullBackOff")),
        "{ready}"
    );
}

/// #701: `platform.sh down` with no `STRATA_LIVE_SECOND_PROJECT` takes the second project from the
/// state. The add-on profiles leave both clusters, and the claims of both go before the destroy. It
/// deletes each profile name of pebbles in the second project, and each name of wilma in the lab
/// project. The inventory reads pebbles too. The project stays: no request deletes a project.
#[test]
fn platform_sh_down_removes_pebbles_and_each_of_its_profile_names_in_the_second_project() {
    let mut stage = boundary_stage();
    stage.env.retain(|(k, _)| k != "STRATA_LIVE_SECOND_PROJECT");
    stage.route(
        &cluster_route("w-1"),
        r#"{"metadata":{"name":"wilma"},"status":{"state":"Running","packs":[{"name":"ubuntu-aws","profileUid":"r-1"}]}}"#,
    );
    stage.route(
        &cluster_route(PEBBLES_UID),
        r#"{"metadata":{"name":"pebbles"},"status":{"state":"Running","packs":[{"name":"ubuntu-aws","profileUid":"pr-1"}]}}"#,
    );
    // the listing of each project names its own profiles
    let listing = |items: &[(&str, &str)]| {
        let items: Vec<serde_json::Value> = items
            .iter()
            .map(|(name, uid)| serde_json::json!({"metadata": {"name": name, "uid": uid}}))
            .collect();
        serde_json::json!({ "items": items }).to_string()
    };
    let key = Stage::route_key(PROFILE_LISTING);
    std::fs::write(
        stage.path(&format!("routes/{key}.second")),
        listing(&[("wilma-data", "cd-1"), ("pebbles-apps", "pa-1")]),
    )
    .unwrap();
    std::fs::write(
        stage.path(&format!("routes/{key}.lab")),
        listing(&[("wilma-security", "t-security")]),
    )
    .unwrap();
    executable(
        &stage.path(&format!("routes/{key}.sh")),
        &format!(
            "#!/usr/bin/env bash\nif grep -qx '{PROJECT_UID_HEADER}: {SECOND_PROJECT_UID}' \"$FAKE_ROUTES/sent/GET_{key}.request\"; then\n  cat \"$FAKE_ROUTES/{key}.second\"\nelse\n  cat \"$FAKE_ROUTES/{key}.lab\"\nfi\n"
        ),
    );
    stage.command("aws", FAKE_AWS);
    let log = stage.path("tofu.log");
    stage.env("FAKE_KUBECTL_LOG", log.to_str().unwrap());
    let (o, steps) = stage.run("platform.sh", &["down"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{steps}\n{}\n{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    let calls = stage.tofu_calls();
    let at = |needle: &str| {
        calls
            .lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("{needle}:\n{calls}"))
    };
    assert!(at("-var addons=false") < at("delete pvc --all -A --wait=true"));
    let claims = calls
        .lines()
        .filter(|l| l.contains("delete pvc --all -A --wait=true"))
        .count();
    assert_eq!(claims, 2, "the claims of each cluster:\n{calls}");
    let destroy = at(" destroy");
    assert_eq!(
        calls.lines().nth(destroy + 1),
        Some(format!("second project {SECOND_PROJECT}").as_str()),
        "the destroy gets the project of the state:\n{calls}"
    );
    for (uid, project) in [
        ("cd-1", SECOND_PROJECT_UID),
        ("pa-1", SECOND_PROJECT_UID),
        ("t-security", "p-1"),
    ] {
        let delete = last_request(&stage, "DELETE", &profile_route(uid));
        assert!(
            delete.contains(&format!("{PROJECT_UID_HEADER}: {project}")),
            "{uid}: {delete}"
        );
    }
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(!curl.lines().any(|l| l.contains(PROJECTS)), "{curl}");
    let aws = std::fs::read_to_string(stage.path("aws/calls.log")).unwrap();
    assert!(
        aws.contains(
            "resourcegroupstaggingapi get-resources --tag-filters Key=kubernetes.io/cluster/pebbles"
        ),
        "{aws}"
    );
    assert!(
        text(&o.stdout).contains("== aws, cluster pebbles"),
        "{}",
        text(&o.stdout)
    );
}

/// #701: a second project that differs from the project of the state stops `platform.sh` before a
/// plan, because a plan with another project replaces pebbles.
#[test]
fn platform_sh_stops_when_the_second_project_differs_from_the_project_of_the_state() {
    let mut stage = boundary_stage();
    stage.env("STRATA_LIVE_SECOND_PROJECT", "another");
    let (o, _) = stage.run("platform.sh", &["up"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("another project than STRATA_LIVE_SECOND_PROJECT"),
        "{}",
        text(&o.stderr)
    );
    let calls = stage.tofu_calls();
    assert!(
        !calls.contains(" plan") && !calls.contains(" apply"),
        "{calls}"
    );
}

/// A `strata` for `platform-boundary.sh`. It logs the project and the arguments of each call to
/// `$FAKE_STRATA/projects`. With the key `$FAKE_ROLE_KEY`, the command COMMAND answers from the files
/// `role-COMMAND.out`, `role-COMMAND.err`, and `role-COMMAND.code` of `$FAKE_STRATA`, when they exist.
/// Each other call goes to the answers of the stage.
const BOUNDARY_STRATA: &str = r#"#!/usr/bin/env bash
echo "${PALETTE_PROJECT_UID-} $*" >> "$FAKE_STRATA/projects"
if [ "${PALETTE_API_KEY-}" = "$FAKE_ROLE_KEY" ] && [ -f "$FAKE_STRATA/role-$1.code" ]; then
  [ ! -f "$FAKE_STRATA/role-$1.out" ] || cat "$FAKE_STRATA/role-$1.out"
  [ ! -f "$FAKE_STRATA/role-$1.err" ] || cat "$FAKE_STRATA/role-$1.err" >&2
  exit "$(cat "$FAKE_STRATA/role-$1.code")"
fi
exec fake-strata-rules "$@"
"#;

/// A stand-in for the observer of the set. It logs its arguments to `$FAKE_STRATA/observer.log`.
/// The key `api-key` of `--keys` must be `$FAKE_ROLE_KEY`, and the key of the second project
/// `$FAKE_SECOND_KEY`. It prints `$FAKE_STRATA/set-ok.json`. After the delete of the key, whose
/// sent request `$FAKE_KEY_DELETE` names, it prints `$FAKE_STRATA/set-refused.json` and exits 2,
/// as the observer does when a check fails. With `$FAKE_KEY_STAYS`, Palette takes the deleted key,
/// and the answer stays.
const FAKE_BOUNDARY_OBSERVER: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_STRATA/observer.log"
keys=""; prev=""
for a in "$@"; do [ "$prev" = --keys ] && keys=$a; prev=$a; done
[ "$(cat "$keys/api-key")" = "$FAKE_ROLE_KEY" ] && [ "$(cat "$keys/$FAKE_SECOND_UID")" = "$FAKE_SECOND_KEY" ] || exit 9
if [ -f "$FAKE_ROUTES/$FAKE_KEY_DELETE.request" ] && [ -z "${FAKE_KEY_STAYS-}" ]; then
  cat "$FAKE_STRATA/set-refused.json"
  exit 2
fi
cat "$FAKE_STRATA/set-ok.json"
"#;

/// The summary of the set that the stand-in of the observer prints. With `refused`, Palette refused
/// the key of the second project with HTTP 401, as in the live run. The state of the cycle before
/// names pebbles, so a cycle of `strata-observer once` keeps its row, with the error of its project
/// (#1022). It also keeps `checkedAt`, the time of the last good check of pebbles, from that state.
/// The search of the second project failed, so the selector counts wilma alone, and says
/// that it is unread. No read of pebbles ended well, so the profile of the tenant is on wilma alone.
fn set_summary(refused: bool) -> serde_json::Value {
    let checked = serde_json::json!("2026-11-24T12:00:00Z");
    let wilma = serde_json::json!({"uid": "w-1", "name": "wilma", "project": {"uid": "p-1"},
        "status": "ok", "checkedAt": checked, "here": true});
    let mut second = serde_json::json!({"uid": SECOND_PROJECT_UID, "name": SECOND_PROJECT});
    let mut pebbles = serde_json::json!({"uid": PEBBLES_UID, "name": "pebbles",
        "project": {"uid": SECOND_PROJECT_UID}, "status": "ok", "checkedAt": checked});
    let mut selector =
        serde_json::json!({"selector": format!("{TAG_PREFIX}hub=wilma"), "clusters": 2});
    let mut shared = serde_json::json!({"uid": SHARED_UID, "name": "wilma-shared", "version": "1.0.0",
        "scope": "tenant", "clusters": 2, "projects": ["p-1", SECOND_PROJECT_UID]});
    if refused {
        let error = serde_json::json!({"kind": "api", "status": 401});
        second["lastError"] = error.clone();
        pebbles["status"] = serde_json::json!("not-checked");
        pebbles["lastError"] = error;
        selector["clusters"] = serde_json::json!(1);
        selector["unread"] = serde_json::json!(true);
        shared["clusters"] = serde_json::json!(1);
        shared["projects"] = serde_json::json!(["p-1"]);
    }
    serde_json::json!({
        "page": "ok",
        "projects": [{"uid": "p-1", "name": LAB_PROJECT_NAME}, second],
        "selectors": [selector],
        "clusters": [wilma, pebbles],
        "shared": [shared],
    })
}

/// A stage of `platform-boundary.sh`: wilma and pebbles at their baseline, the keys of the two roles,
/// and the stand-ins of strata and of the observer. strata answers the key of the role as the code
/// of Palette says, and the observer answers as [`FAKE_BOUNDARY_OBSERVER`] says.
fn platform_boundary_stage() -> Stage {
    let mut stage = boundary_stage();
    stage.wrap_strata(BOUNDARY_STRATA);
    stage.command("fake-boundary-observer", FAKE_BOUNDARY_OBSERVER);
    let observer = stage
        .path("bin/fake-boundary-observer")
        .display()
        .to_string();
    stage.env("OBSERVER_BIN", &observer);
    let delete = Stage::sent_key("DELETE", &api_key_route(SECOND_KEY_UID));
    for (key, value) in [
        ("OBSERVER_ROLE_KEY", SET_ROLE_KEY),
        ("OBSERVER_SECOND_KEY", SECOND_ROLE_KEY),
        ("OBSERVER_SECOND_KEY_NAME", SECOND_KEY_NAME),
        ("FAKE_ROLE_KEY", SET_ROLE_KEY),
        ("FAKE_SECOND_KEY", SECOND_ROLE_KEY),
        ("FAKE_SECOND_UID", SECOND_PROJECT_UID),
        ("FAKE_KEY_DELETE", delete.as_str()),
    ] {
        stage.env(key, value);
    }
    // case 1: the key of the lab reads both projects, and the key of the role one
    let not_found = serde_json::json!({"error": {"kind": "project-not-found", "name": SECOND_PROJECT,
        "available": [LAB_PROJECT_NAME]}});
    let incomplete = serde_json::json!({"consumers": [{"uid": "w-1", "projectUid": "p-1"}],
        "projectsRead": {"read": 1, "tenantError": {"kind": "api", "status": 403}}});
    for (file, text) in [
        ("set-ok.json", set_summary(false).to_string()),
        ("set-refused.json", set_summary(true).to_string()),
        ("role-same-release.err", not_found.to_string()),
        ("role-same-release.code", "2".to_string()),
        ("role-consumers.out", incomplete.to_string()),
        ("role-consumers.code", "1".to_string()),
    ] {
        std::fs::write(stage.path(&format!("strata/{file}")), text).unwrap();
    }
    let records = serde_json::json!({"same": true, "records": [{"projectUid": "p-1"}, {"projectUid": SECOND_PROJECT_UID}]});
    stage.strata("same-release *", 0, &records.to_string());
    let consumers = serde_json::json!({"consumers": [{"uid": "w-1", "projectUid": "p-1"},
        {"uid": PEBBLES_UID, "projectUid": SECOND_PROJECT_UID}]});
    stage.strata("consumers *", 1, &consumers.to_string());
    // cases 3 and 4: the profiles of each cluster, and the key of the second project in Palette
    for (cluster, profiles) in [
        ("w-1", vec!["r-1", "t-data", SHARED_UID]),
        (PEBBLES_UID, vec!["pr-1", "cd-1", SHARED_UID]),
    ] {
        let profiles: Vec<serde_json::Value> = profiles
            .iter()
            .map(|uid| serde_json::json!({ "uid": uid }))
            .collect();
        stage.strata(
            &format!("list clusters --detail --cluster {cluster} --json"),
            0,
            &serde_json::json!({"clusters": [{"uid": cluster, "profiles": profiles}]}).to_string(),
        );
    }
    stage.strata(
        "snapshot * -o records/*",
        0,
        r#"{"schema":"strata-snapshot/1"}"#,
    );
    stage.route(
        API_KEYS,
        &serde_json::json!({"items": [{"metadata": {"name": SECOND_KEY_NAME, "uid": SECOND_KEY_UID}},
            {"metadata": {"name": "another-key", "uid": "ak-9"}}]})
        .to_string(),
    );
    stage.route(&api_key_route(SECOND_KEY_UID), "{}");
    stage
}

/// The calls of the stand-in of strata, each with its project first.
fn boundary_strata_calls(stage: &Stage) -> String {
    std::fs::read_to_string(stage.path("strata/projects")).unwrap()
}

/// #701: case 1 asks same-release of the copy of wilma-data in the two projects, and consumers of
/// the profile of the tenant. The key of the lab sees both clusters. With the key of the role, the
/// same-release stops with project-not-found, and consumers says that a project is not checked. A
/// key of the role that sees the second project fails both checks of the role.
#[test]
fn platform_boundary_sh_case_1_asks_each_command_with_the_key_of_the_lab_and_with_a_key_of_one_project()
 {
    let stage = platform_boundary_stage();
    let (o, steps) = stage.run("platform-boundary.sh", &["1"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "same-release-lab-key",
            "same-release-sides",
            "same-release-role-key",
            "same-release-role-error",
            "consumers-lab-key",
            "consumers-both",
            "consumers-role-incomplete",
        ],
    );
    seen(&steps, &["consumers-role-key"]);
    assert!(!steps.contains("== stage 2"), "case 1 runs alone:\n{steps}");
    let calls = boundary_strata_calls(&stage);
    let refs = [LAB_PROJECT_NAME, SECOND_PROJECT]
        .map(|project| in_project(project, "wilma-data@1.0.0"))
        .join(" ");
    assert!(
        calls.contains(&format!("same-release {refs} --json")),
        "{calls}"
    );
    assert!(
        calls.contains("consumers wilma-shared@1.0.0 --json"),
        "{calls}"
    );

    // a key of the role that sees the second project
    let stage = platform_boundary_stage();
    for file in ["role-same-release.err", "role-same-release.code"] {
        std::fs::remove_file(stage.path(&format!("strata/{file}"))).unwrap();
    }
    std::fs::write(
        stage.path("strata/role-consumers.out"),
        r#"{"consumers":[]}"#,
    )
    .unwrap();
    let (o, steps) = stage.run("platform-boundary.sh", &["1"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(
        &steps,
        &[
            "same-release-role-key",
            "same-release-role-error",
            "consumers-role-incomplete",
        ],
    );
}

/// #1053: with `packs_from_oci`, pebbles runs no copy of wilma-control, and `platform-boundary.sh`
/// names the packs that leave the platform in `steps.log`. Case 1 reads the copy of wilma-data alone.
#[test]
fn platform_boundary_sh_names_the_packs_that_leave_with_packs_from_oci() {
    let left = platform_left_out();
    let stage = platform_boundary_stage();
    let mut outputs = boundary_outputs();
    outputs["left_out"] = serde_json::json!(left);
    outputs["copies"].as_object_mut().unwrap().remove("control");
    outputs["workload_on_cluster"]
        .as_object_mut()
        .unwrap()
        .remove("control");
    std::fs::write(stage.path("outputs.json"), tofu_output_json(&outputs)).unwrap();
    let (o, steps) = stage.run("platform-boundary.sh", &["1"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    assert!(left_out_note(&steps).starts_with("== "), "{steps}");
    passed(&steps, &["same-release-lab-key", "same-release-sides"]);
}

/// A stage of case 2 of `platform-boundary.sh`. The registry of the pin of vault holds 1.21.1, the
/// newest version, and 1.0.0, the pin. The copy of wilma-security on wilma names vault 1.0.0. With
/// `moves`, it names 1.21.1 after an apply with the variable `vault_version`, as a move of wilma to
/// wilma-security 1.1.0 does. Without it, the copy keeps 1.0.0, as an edit in place does (#970).
fn vault_stage(moves: bool) -> Stage {
    let mut stage = platform_boundary_stage();
    let listing = packs_answer(
        "vault",
        &[(
            "Public Repo",
            &[("1.21.1", true, None), ("1.0.0", false, None)],
        )],
    );
    stage.strata("packs vault *", 0, &listing);
    let wilma = Stage::route_key(&cluster_route("w-1"));
    std::fs::copy(
        stage.path(&format!("routes/{wilma}")),
        stage.path("routes/wilma.base"),
    )
    .unwrap();
    let moved = if moves { "1.21.1" } else { "1.0.0" };
    executable(
        &stage.path(&format!("routes/{wilma}.sh")),
        &format!(
            r#"#!/usr/bin/env bash
tag=1.0.0
case "$(grep ' apply ' "$FAKE_TOFU_LOG" | tail -n 1)" in *vault_version=*) tag={moved} ;; esac
jq --arg t "$tag" '.spec.clusterProfileTemplates |= map(if .uid == "t-security" then . + {{packs: [{{name: "vault", tag: $t}}]}} else . end)' \
  "$FAKE_ROUTES/wilma.base"
"#
        ),
    );
    stage
}

/// #701: case 2 records wilma, and pebbles in the second project. It moves wilma to the newest vault
/// of the registry of its pin. The copy of wilma names that vault, and then the case reads the
/// answer of each cluster after the move, each in its project. Then it gives the platform its
/// baseline again.
#[test]
fn platform_boundary_sh_case_2_moves_vault_on_wilma_and_reads_the_answer_of_each_cluster() {
    let stage = vault_stage(true);
    let (o, steps) = stage.run("platform-boundary.sh", &["2"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &["move-records", "vault-move", "vault-runs", "vault-back"],
    );
    assert_eq!(
        std::fs::read_to_string(stage.path("out/vault-runs.out")).unwrap(),
        "[\"1.21.1\"]\n"
    );
    seen(
        &steps,
        &[
            "vault-ready",
            "vault-wilma",
            "vault-workload",
            "vault-workload-verify",
        ],
    );
    let applies: Vec<String> = stage
        .tofu_calls()
        .lines()
        .filter(|l| l.contains(" apply "))
        .map(str::to_string)
        .collect();
    assert!(
        applies[0].ends_with("-var vault_version=1.21.1"),
        "{applies:?}"
    );
    assert!(
        applies
            .last()
            .unwrap()
            .ends_with("-var immutable_profiles=false"),
        "the last apply takes the defaults: {applies:?}"
    );
    let calls = boundary_strata_calls(&stage);
    for call in [
        format!("p-1 snapshot {CLUSTER_PREFIX}w-1 -o records/wilma.json -q"),
        format!(
            "{SECOND_PROJECT_UID} snapshot {CLUSTER_PREFIX}{PEBBLES_UID} -o records/pebbles.json -q"
        ),
        format!("{SECOND_PROJECT_UID} compare records/pebbles.json {CLUSTER_PREFIX}{PEBBLES_UID}"),
        format!("{SECOND_PROJECT_UID} verify records/pebbles.json"),
    ] {
        assert!(calls.lines().any(|l| l == call), "{call}:\n{calls}");
    }
}

/// #701: when Palette refuses the move of vault, case 2 reads no answer of a cluster, and
/// `vault-back` gives the platform its baseline again. When Palette also refuses that apply, the
/// end of the script applies the defaults once more.
#[test]
fn platform_boundary_sh_case_2_gives_the_baseline_again_after_a_refused_move() {
    for (refusals, applies) in [("1", 2), ("2", 3)] {
        let mut stage = vault_stage(true);
        stage.env("FAKE_APPLY_REFUSALS", refusals);
        let (o, steps) = stage.run("platform-boundary.sh", &["2"]);
        assert_eq!(o.status.code(), Some(1), "{refusals}: {steps}");
        failed(&steps, &["vault-move"]);
        if refusals == "1" {
            passed(&steps, &["move-records", "vault-back"]);
        } else {
            failed(&steps, &["vault-back"]);
        }
        for check in [
            "vault-ready",
            "vault-runs",
            "vault-wilma",
            "vault-workload",
            "vault-workload-verify",
        ] {
            assert!(!steps.contains(check), "{refusals}: {check} ran:\n{steps}");
        }
        let tofu = stage.tofu_calls();
        let applied: Vec<&str> = tofu.lines().filter(|l| l.contains(" apply ")).collect();
        assert_eq!(applied.len(), applies, "{refusals}: {applied:?}");
        assert!(
            applied[0].ends_with("-var vault_version=1.21.1"),
            "{applied:?}"
        );
        assert!(
            applied
                .last()
                .unwrap()
                .ends_with("-var immutable_profiles=false"),
            "{refusals}: the last apply takes the defaults: {applied:?}"
        );
    }
}

/// #970: when the copy of wilma keeps the pin of vault after the apply of the move, `vault-runs`
/// fails, and case 2 runs no compare. `vault-back` gives the platform its baseline again.
#[test]
fn platform_boundary_sh_case_2_runs_no_compare_when_the_copy_of_wilma_keeps_the_pin_of_vault() {
    let stage = vault_stage(false);
    let (o, steps) = stage.run("platform-boundary.sh", &["2"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    passed(&steps, &["move-records", "vault-move", "vault-back"]);
    failed(&steps, &["vault-runs"]);
    assert_eq!(
        std::fs::read_to_string(stage.path("out/vault-runs.out")).unwrap(),
        "[\"1.0.0\"]\n"
    );
    not_run(
        &steps,
        &["vault-wilma", "vault-workload", "vault-workload-verify"],
    );
}

/// #701: case 3 runs the observer of the set on wilma with a key for each project, and no file
/// holds a key. The rows name each cluster in its project, and #shared shows the profile of the
/// tenant on 2 clusters in 2 projects. Then the key of the second project goes from Palette, at
/// tenant scope. The next cycle gives the error 401 to the second project and to the row of
/// pebbles, and wilma stays checked. These fail the check of the refusal: a Palette that takes the
/// deleted key, a wilma that is not checked, and no row of pebbles. With no key of the name, no
/// cycle follows.
#[test]
fn platform_boundary_sh_case_3_shows_each_cluster_in_its_project_and_a_refused_key_of_one_project()
{
    let stage = platform_boundary_stage();
    let (o, steps) = stage.run("platform-boundary.sh", &["3"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(
        &steps,
        &[
            "set-records",
            "set-once",
            "set-rows",
            "set-projects",
            "set-selector",
            "set-shared",
            "key-delete",
            "set-refused-rows",
            "set-no-key",
        ],
    );
    seen(&steps, &["set-refused"]);
    let observer = std::fs::read_to_string(stage.path("strata/observer.log")).unwrap();
    assert!(
        observer.contains(&format!(
            "--clusters {TAG_PREFIX}hub=wilma --keys keys --cluster-uid w-1"
        )),
        "{observer}"
    );
    // the profile of the tenant on both clusters is one record
    let calls = boundary_strata_calls(&stage);
    let shared = calls
        .lines()
        .filter(|l| l.contains(&format!("snapshot {SHARED_UID} ")))
        .count();
    assert_eq!(shared, 1, "{calls}");
    assert!(
        calls
            .lines()
            .any(|l| l == format!("{SECOND_PROJECT_UID} snapshot cd-1 -o records/cd-1.json")),
        "{calls}"
    );
    let delete = last_request(&stage, "DELETE", &api_key_route(SECOND_KEY_UID));
    assert!(!delete.contains(PROJECT_UID_HEADER), "{delete}");
    let curl = std::fs::read_to_string(stage.path("curl.log")).unwrap();
    assert!(
        !curl.contains(&format!("DELETE {}", api_key_route("ak-9"))),
        "{curl}"
    );
    for path in walk(&stage.path("out")) {
        let body = std::fs::read(&path).unwrap();
        for key in [SET_ROLE_KEY, SECOND_ROLE_KEY] {
            assert!(
                !body.windows(key.len()).any(|w| w == key.as_bytes()),
                "{} holds a key",
                path.display()
            );
        }
    }
    assert!(
        !stage.path("out/keys").exists(),
        "the file of the keys stays"
    );

    let mut stage = platform_boundary_stage();
    stage.env("FAKE_KEY_STAYS", "1");
    let (o, steps) = stage.run("platform-boundary.sh", &["3"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["set-refused-rows"]);
    passed(&steps, &["key-delete"]);
    let cycles = std::fs::read_to_string(stage.path("strata/observer.log"))
        .unwrap()
        .lines()
        .count();
    assert_eq!(cycles, 11, "one cycle, then 10 after the delete");

    // the refusal of one key leaves the row of wilma not checked too
    let stage = platform_boundary_stage();
    let mut summary = set_summary(true);
    summary["clusters"][0]["status"] = serde_json::json!("not-checked");
    std::fs::write(stage.path("strata/set-refused.json"), summary.to_string()).unwrap();
    let (o, steps) = stage.run("platform-boundary.sh", &["3"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["set-refused-rows"]);
    let out = std::fs::read_to_string(stage.path("out/set-refused.out")).unwrap();
    assert!(
        out.contains(&format!(
            r#"{{"project":"{SECOND_PROJECT_UID}","lastError":{{"kind":"api","status":401}}}}"#
        )),
        "the output names the error of the second project: {out}"
    );

    // a cycle that drops the row of pebbles, as the observer did before #1022, fails the check
    let stage = platform_boundary_stage();
    let mut summary = set_summary(true);
    summary["clusters"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r["uid"] != PEBBLES_UID);
    std::fs::write(stage.path("strata/set-refused.json"), summary.to_string()).unwrap();
    let (o, steps) = stage.run("platform-boundary.sh", &["3"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["set-refused-rows"]);

    // no key of Palette has the name, so no cycle follows the delete
    let mut stage = platform_boundary_stage();
    stage.env("OBSERVER_SECOND_KEY_NAME", "no-such-key");
    let (o, steps) = stage.run("platform-boundary.sh", &["3"]);
    assert_eq!(o.status.code(), Some(1), "{steps}");
    failed(&steps, &["key-delete"]);
    assert!(!steps.contains("set-refused"), "{steps}");
}

/// #701: case 4 counts the requests of one cycle of the observer of the set, with the keys of the two
/// projects, behind the counter. It runs before case 3 in a run of each case, because case 3 deletes
/// the key of the second project.
#[test]
fn platform_boundary_sh_case_4_counts_the_requests_of_a_cycle_of_the_set_before_case_3() {
    let stage = platform_boundary_stage();
    count_requests_in_run(&stage);
    let (o, steps) = stage.run("platform-boundary.sh", &["4"]);
    assert_eq!(o.status.code(), Some(0), "{steps}\n{}", text(&o.stderr));
    passed(&steps, &["set-records"]);
    seen(&steps, &["set-requests"]);
    let out = std::fs::read_to_string(stage.path("out/set-requests.out")).unwrap();
    assert!(out.contains("set: 2 requests"), "{out}");
    assert!(
        out.contains(&format!("{} {PROFILE_TEMPLATE}", Method::Get)),
        "{out}"
    );

    let source = repo_file("examples/live/platform-boundary.sh");
    let at = |stage: &str| source.find(&format!("case_stage {stage} ")).unwrap();
    assert!(at("4") < at("3"), "case 4 runs before case 3");
}

/// #701: with no key of a role, `platform-boundary.sh` says "could not check" and exits 2. With no
/// pebbles in the state, it stops before a case.
#[test]
fn platform_boundary_sh_needs_the_keys_of_the_roles_and_pebbles() {
    for key in ["OBSERVER_ROLE_KEY", "OBSERVER_SECOND_KEY"] {
        let mut stage = platform_boundary_stage();
        stage.env(key, "");
        let (o, steps) = stage.run("platform-boundary.sh", &[]);
        assert_eq!(o.status.code(), Some(2), "{key}");
        assert!(
            text(&o.stderr).contains("could not check"),
            "{key}: {}",
            text(&o.stderr)
        );
        assert!(steps.is_empty(), "{steps}");
    }
    let stage = platform_boundary_stage();
    std::fs::write(
        stage.path("outputs.json"),
        tofu_output_json(&platform_outputs()),
    )
    .unwrap();
    let (o, steps) = stage.run("platform-boundary.sh", &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o.stderr).contains("the state holds no pebbles"),
        "{}",
        text(&o.stderr)
    );
    assert!(!steps.contains("== stage"), "{steps}");
}

/// #701: the section of `platform-boundary.sh` in `live-runs.md` names each check of the script, and
/// no other check.
#[test]
fn the_page_of_live_runs_names_each_check_of_platform_boundary_sh() {
    assert_page_names_each_check("platform-boundary.sh");
}
